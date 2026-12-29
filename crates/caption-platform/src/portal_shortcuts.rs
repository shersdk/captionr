//! XDG Desktop Portal GlobalShortcuts support for Wayland.

use std::sync::Arc;

use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use futures_util::StreamExt;
use tokio::sync::oneshot;

#[derive(Debug, thiserror::Error)]
pub enum PortalError {
    #[error("global shortcuts portal: {0}")]
    Portal(String),
    #[error("the compositor did not bind the shortcut")]
    NotBound,
}

/// Keeps a portal shortcut session alive. Dropping it ends the listener and
/// closes the portal session.
pub struct PortalShortcut {
    cancel: Option<oneshot::Sender<()>>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for PortalShortcut {
    fn drop(&mut self) {
        if let Some(cancel) = self.cancel.take() {
            let _ = cancel.send(());
        }
        self.task.abort();
    }
}

/// Convert a conventional shortcut string (`Ctrl+Alt+C`) into the XDG trigger
/// syntax (`<Ctrl><Alt>c`) expected by the GlobalShortcuts portal.
pub fn xdg_trigger(shortcut: &str) -> String {
    let mut out = String::new();
    let mut key = String::new();
    let parts: Vec<&str> = shortcut.split('+').collect();
    for (index, part) in parts.iter().enumerate() {
        match *part {
            "Ctrl" | "Control" => out.push_str("<Ctrl>"),
            "Alt" => out.push_str("<Alt>"),
            "Shift" => out.push_str("<Shift>"),
            "Super" | "Meta" => out.push_str("<Super>"),
            "Space" => key = "space".into(),
            "" if index + 1 < parts.len() => key = "plus".into(),
            "" => {}
            other if other.chars().count() == 1 => key = other.to_lowercase(),
            other => key = other.to_string(),
        }
    }
    out.push_str(&key);
    out
}

/// Register one global shortcut through the XDG portal and invoke
/// `on_activated` every time the compositor activates it.
///
/// The call awaits the portal's user-confirmation dialog. Run it from a
/// background task (Tauri's async runtime is already Tokio).
pub async fn register_toggle<F>(
    shortcut_id: &str,
    description: &str,
    preferred_trigger: Option<&str>,
    on_activated: F,
) -> Result<PortalShortcut, PortalError>
where
    F: Fn() + Send + Sync + 'static,
{
    // Portals identify host (non-sandboxed) applications by an explicit
    // registered app ID. The registration is bound to the D-Bus connection, so
    // use the same connection for both the registry and the portal interface.
    let connection = ashpd::zbus::Connection::session()
        .await
        .map_err(|error| PortalError::Portal(error.to_string()))?;
    let app_id: ashpd::AppID = "io.github.shersdk.captionr"
        .parse()
        .map_err(|error: ashpd::Error| PortalError::Portal(error.to_string()))?;
    ashpd::register_host_app_with_connection(connection.clone(), app_id)
        .await
        .map_err(|error| PortalError::Portal(error.to_string()))?;
    let portal = GlobalShortcuts::with_connection(connection)
        .await
        .map_err(|error| PortalError::Portal(error.to_string()))?;
    let session = portal
        .create_session(Default::default())
        .await
        .map_err(|error| PortalError::Portal(error.to_string()))?;

    let normalized = preferred_trigger.map(xdg_trigger);
    let shortcut = {
        let shortcut = NewShortcut::new(shortcut_id, description);
        match normalized.as_deref() {
            Some(trigger) => shortcut.preferred_trigger(trigger),
            None => shortcut,
        }
    };

    let request = portal
        .bind_shortcuts(&session, &[shortcut], None, Default::default())
        .await
        .map_err(|error| PortalError::Portal(error.to_string()))?;

    let response = request
        .response()
        .map_err(|error| PortalError::Portal(error.to_string()))?;
    if response.shortcuts().is_empty() {
        return Err(PortalError::NotBound);
    }

    let mut activated = portal
        .receive_activated()
        .await
        .map_err(|error| PortalError::Portal(error.to_string()))?;
    let (cancel_tx, mut cancel_rx) = oneshot::channel::<()>();
    let on_activated = Arc::new(on_activated);
    let shortcut_id = shortcut_id.to_string();

    let task = tokio::spawn(async move {
        // The portal and session must stay alive for as long as the listener.
        let _portal = portal;
        let session = session;
        loop {
            tokio::select! {
                _ = &mut cancel_rx => {
                    let _ = session.close().await;
                    break;
                }
                event = activated.next() => {
                    match event {
                        Some(event) if event.shortcut_id() == shortcut_id => {
                            on_activated();
                        }
                        Some(_) => {}
                        None => break,
                    }
                }
            }
        }
    });

    Ok(PortalShortcut {
        cancel: Some(cancel_tx),
        task,
    })
}

#[cfg(test)]
mod tests {
    use super::xdg_trigger;

    #[test]
    fn converts_accelerators() {
        assert_eq!(xdg_trigger("Ctrl+Alt+C"), "<Ctrl><Alt>c");
        assert_eq!(xdg_trigger("Super+Shift+Space"), "<Super><Shift>space");
        assert_eq!(xdg_trigger("Ctrl++"), "<Ctrl>plus");
    }
}
