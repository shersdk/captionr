//! KDE global shortcut support without the XDG portal confirmation flow.
//!
//! KDE exposes its own D-Bus shortcut service (`org.kde.kglobalaccel`). Using
//! it directly lets Captionr install its default shortcut on first launch and
//! avoids the portal's extra confirmation step. Other Wayland desktops keep
//! using `portal_shortcuts`.

use std::sync::Arc;

use futures_util::StreamExt;
use tokio::sync::oneshot;
use zbus::{Connection, OwnedObjectPath, Proxy};

const SHIFT: i32 = 0x0200_0000;
const CTRL: i32 = 0x0400_0000;
const ALT: i32 = 0x0800_0000;
const META: i32 = 0x1000_0000;

/// Keeps the KGlobalAccel listener alive. Dropping it stops listening.
pub struct KdeShortcut {
    cancel: Option<oneshot::Sender<()>>,
    task: tokio::task::JoinHandle<()>,
    trigger: String,
}

impl KdeShortcut {
    /// Human-readable shortcut currently assigned by KDE.
    pub fn trigger(&self) -> &str {
        &self.trigger
    }
}

impl Drop for KdeShortcut {
    fn drop(&mut self) {
        if let Some(cancel) = self.cancel.take() {
            let _ = cancel.send(());
        }
        self.task.abort();
    }
}

/// Convert `Ctrl+Alt+C` (and common variants) into KGlobalAccel's Qt key
/// sequence representation. Returns `None` for unknown key names.
pub fn keycode(shortcut: &str) -> Option<i32> {
    let mut modifiers = 0i32;
    let mut key: Option<i32> = None;
    for part in shortcut.split('+') {
        let part = part.trim();
        if part.is_empty() {
            // `Ctrl++` splits into "Ctrl", "", ""; treat the last empty part as plus.
            key = Some('+' as i32);
            continue;
        }
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => modifiers |= CTRL,
            "alt" | "altgr" => modifiers |= ALT,
            "shift" => modifiers |= SHIFT,
            "meta" | "super" | "win" | "cmd" | "command" => modifiers |= META,
            other => key = named_key(other),
        }
    }
    key.map(|key| modifiers | key)
}

fn named_key(name: &str) -> Option<i32> {
    let mut chars = name.chars();
    if let (Some(ch), None) = (chars.next(), chars.next()) {
        if ch.is_ascii_alphabetic() {
            return Some(ch.to_ascii_uppercase() as i32);
        }
        if ch.is_ascii_digit() {
            return Some(ch as i32);
        }
    }
    let value = match name {
        "space" => 0x20,
        "tab" => 0x0100_0001,
        "backtab" => 0x0100_0002,
        "backspace" => 0x0100_0003,
        "return" => 0x0100_0004,
        "enter" => 0x0100_0005,
        "insert" => 0x0100_0006,
        "delete" => 0x0100_0007,
        "esc" | "escape" => 0x0100_0000,
        "home" => 0x0100_0010,
        "end" => 0x0100_0011,
        "left" => 0x0100_0012,
        "up" => 0x0100_0013,
        "right" => 0x0100_0014,
        "down" => 0x0100_0015,
        "pageup" | "pgup" => 0x0100_0016,
        "pagedown" | "pgdn" => 0x0100_0017,
        "plus" => '+' as i32,
        "minus" => '-' as i32,
        "comma" => ',' as i32,
        "period" | "dot" => '.' as i32,
        "slash" => '/' as i32,
        "backslash" => '\\' as i32,
        "semicolon" => ';' as i32,
        "apostrophe" | "quote" => '\'' as i32,
        "grave" | "backtick" => '`' as i32,
        "bracketleft" => '[' as i32,
        "bracketright" => ']' as i32,
        other if other.starts_with('f') => {
            let number: u32 = other[1..].parse().ok()?;
            if (1..=35).contains(&number) {
                0x0100_0030 + number as i32 - 1
            } else {
                return None;
            }
        }
        _ => return None,
    };
    Some(value)
}

/// Convert a KGlobalAccel keycode back to a conventional display string.
pub fn shortcut_string(code: i32) -> String {
    let mut parts = Vec::new();
    if code & CTRL != 0 {
        parts.push("Ctrl".to_string());
    }
    if code & ALT != 0 {
        parts.push("Alt".to_string());
    }
    if code & SHIFT != 0 {
        parts.push("Shift".to_string());
    }
    if code & META != 0 {
        parts.push("Meta".to_string());
    }
    let key = code & 0x01ff_ffff;
    let named = match key {
        0x20 => Some("Space".to_string()),
        0x0100_0000 => Some("Esc".to_string()),
        0x0100_0001 => Some("Tab".to_string()),
        0x0100_0002 => Some("Backtab".to_string()),
        0x0100_0003 => Some("Backspace".to_string()),
        0x0100_0004 => Some("Return".to_string()),
        0x0100_0005 => Some("Enter".to_string()),
        0x0100_0006 => Some("Insert".to_string()),
        0x0100_0007 => Some("Delete".to_string()),
        0x0100_0010 => Some("Home".to_string()),
        0x0100_0011 => Some("End".to_string()),
        0x0100_0012 => Some("Left".to_string()),
        0x0100_0013 => Some("Up".to_string()),
        0x0100_0014 => Some("Right".to_string()),
        0x0100_0015 => Some("Down".to_string()),
        0x0100_0016 => Some("PageUp".to_string()),
        0x0100_0017 => Some("PageDown".to_string()),
        0x0100_0030..=0x0100_0052 => Some(format!("F{}", key - 0x0100_0030 + 1)),
        _ => None,
    };
    let name = named.unwrap_or_else(|| {
        char::from_u32(key as u32)
            .filter(|ch| ch.is_ascii_graphic())
            .map(|ch| ch.to_ascii_uppercase().to_string())
            .unwrap_or_else(|| format!("Key{key}"))
    });
    parts.push(name);
    parts.join("+")
}

/// Register one shortcut with KDE's global shortcut service. If the action has
/// no key assigned, `preferred_trigger` becomes its active binding.
pub async fn register_toggle<F>(
    component_unique: &str,
    shortcut_id: &str,
    description: &str,
    preferred_trigger: &str,
    on_activated: F,
) -> Result<KdeShortcut, String>
where
    F: Fn() + Send + Sync + 'static,
{
    let connection = Connection::session()
        .await
        .map_err(|error| error.to_string())?;
    let global = Proxy::new(
        &connection,
        "org.kde.kglobalaccel",
        "/kglobalaccel",
        "org.kde.KGlobalAccel",
    )
    .await
    .map_err(|error| error.to_string())?;

    let action_id: Vec<String> = vec![
        component_unique.to_string(),
        shortcut_id.to_string(),
        "Captionr".to_string(),
        description.to_string(),
    ];
    global
        .call::<_, _, ()>("doRegister", &(action_id.clone(),))
        .await
        .map_err(|error| error.to_string())?;

    let component_path: OwnedObjectPath = global
        .call("getComponent", &(component_unique.to_string(),))
        .await
        .map_err(|error| error.to_string())?;

    let current: Vec<i32> = global
        .call("shortcut", &(action_id.clone(),))
        .await
        .map_err(|error| error.to_string())?;
    let keys = if current.is_empty() {
        vec![
            keycode(preferred_trigger)
                .ok_or_else(|| format!("unsupported shortcut {preferred_trigger}"))?,
        ]
    } else {
        current
    };
    // Re-assert the binding on every start. KGlobalAccel needs SetPresent (2)
    // for the action to be active for the new client; it also preserves an
    // existing user-chosen key because we pass that key back in.
    let set: Vec<i32> = global
        .call("setShortcut", &(action_id.clone(), keys.clone(), 2u32))
        .await
        .map_err(|error| error.to_string())?;
    let active = if set.is_empty() {
        global
            .call("shortcut", &(action_id.clone(),))
            .await
            .map_err(|error| error.to_string())?
    } else {
        set
    };
    let first = active
        .first()
        .copied()
        .ok_or_else(|| "KDE did not assign the shortcut".to_string())?;
    let trigger = shortcut_string(first);

    let component = Proxy::new_owned(
        connection.clone(),
        "org.kde.kglobalaccel",
        component_path,
        "org.kde.kglobalaccel.Component",
    )
    .await
    .map_err(|error| error.to_string())?;
    let mut activated = component
        .receive_signal("globalShortcutPressed")
        .await
        .map_err(|error| error.to_string())?;

    let (cancel_tx, mut cancel_rx) = oneshot::channel::<()>();
    let component_unique = component_unique.to_string();
    let shortcut_id = shortcut_id.to_string();
    let on_activated = Arc::new(on_activated);
    let task = tokio::spawn(async move {
        // Keep the connection and proxies alive for the signal stream.
        let _connection = connection;
        let _global = global;
        let _component = component;
        loop {
            tokio::select! {
                _ = &mut cancel_rx => break,
                message = activated.next() => {
                    match message {
                        Some(message) => {
                            let parsed = message.body().deserialize::<(String, String, i64)>();
                            match parsed {
                                Ok((component, action, _timestamp))
                                    if component == component_unique && action == shortcut_id =>
                                {
                                    on_activated();
                                }
                                Ok(_) => {}
                                Err(error) => {
                                    log::debug!("ignoring malformed KDE shortcut signal: {error}");
                                }
                            }
                        }
                        None => break,
                    }
                }
            }
        }
    });

    Ok(KdeShortcut {
        cancel: Some(cancel_tx),
        task,
        trigger,
    })
}

#[cfg(test)]
mod tests {
    use super::{keycode, shortcut_string};

    #[test]
    fn round_trips_common_shortcuts() {
        for shortcut in ["Ctrl+Alt+C", "Shift+Meta+Space", "Ctrl+Shift+F11"] {
            let code = keycode(shortcut).unwrap();
            assert_eq!(
                shortcut_string(code).to_ascii_lowercase(),
                shortcut.to_ascii_lowercase()
            );
        }
    }

    #[test]
    fn handles_punctuation() {
        assert_eq!(keycode("Ctrl++"), Some(0x0400_002b));
        assert_eq!(keycode("Ctrl+Alt+C"), Some(0x0c00_0043));
    }
}
