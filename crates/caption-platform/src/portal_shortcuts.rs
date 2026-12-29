//! XDG Desktop Portal GlobalShortcuts support for Wayland.

use std::sync::Arc;

use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use futures_util::StreamExt;
use tokio::sync::oneshot;

#[derive(Debug, thiserror::Error)]
pub enum PortalError {
    #[error("global shortcuts portal: {0}")]
    Portal(String),
}

/// Keeps a portal shortcut session alive. Dropping it ends the listener and
/// closes the portal session.
pub struct PortalShortcut {
    cancel: Option<oneshot::Sender<()>>,
    task: tokio::task::JoinHandle<()>,
    trigger: String,
}

impl PortalShortcut {
    /// Human-readable trigger the desktop actually bound.
    pub fn trigger(&self) -> &str {
        &self.trigger
    }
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
pub async fn register_toggle<F, G>(
    shortcut_id: &str,
    description: &str,
    preferred_trigger: Option<&str>,
    on_activated: F,
    on_trigger_changed: G,
) -> Result<PortalShortcut, PortalError>
where
    F: Fn() + Send + Sync + 'static,
    G: Fn(String) + Send + Sync + 'static,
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
    let trigger = response
        .shortcuts()
        .iter()
        .find(|shortcut| shortcut.id() == shortcut_id)
        .map(|shortcut| shortcut.trigger_description().to_string())
        .unwrap_or_default();

    let activated = portal
        .receive_activated()
        .await
        .map_err(|error| PortalError::Portal(error.to_string()))?;
    let changed = match portal.receive_shortcuts_changed().await {
        Ok(stream) => stream,
        Err(_) => {
            // Version 1 portals do not expose ShortcutsChanged. In that case
            // the shortcut still works, we just cannot observe later changes.
            return finish_registration(
                portal,
                session,
                activated,
                trigger,
                shortcut_id,
                on_activated,
                on_trigger_changed,
            );
        }
    };
    let (cancel_tx, mut cancel_rx) = oneshot::channel::<()>();
    let on_trigger_changed = Arc::new(on_trigger_changed);
    let mut current_trigger = trigger.clone();
    let changed_shortcut_id = shortcut_id.to_string();
    let changed = changed.map(move |event| {
        let trigger = event
            .shortcuts()
            .iter()
            .find(|shortcut| shortcut.id() == changed_shortcut_id)
            .map(|shortcut| shortcut.trigger_description().to_string())
            .unwrap_or_default();
        (false, trigger)
    });
    let activated = activated.map(|event| (true, event.shortcut_id().to_string()));
    let mut events = futures_util::stream::select(activated.boxed(), changed.boxed());
    let shortcut_id = shortcut_id.to_string();
    let on_activated = Arc::new(on_activated);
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
                event = events.next() => {
                    match event {
                        Some((true, id)) if id == shortcut_id => on_activated(),
                        Some((true, _)) => {}
                        Some((false, trigger)) => {
                            if trigger != current_trigger {
                                current_trigger = trigger.clone();
                                on_trigger_changed(trigger);
                            }
                        }
                        None => break,
                    }
                }
            }
        }
    });

    Ok(PortalShortcut {
        cancel: Some(cancel_tx),
        task,
        trigger,
    })
}

fn finish_registration<F, G>(
    portal: GlobalShortcuts,
    session: ashpd::desktop::Session<GlobalShortcuts>,
    activated: impl futures_util::Stream<Item = ashpd::desktop::global_shortcuts::Activated>
    + Unpin
    + Send
    + 'static,
    trigger: String,
    shortcut_id: &str,
    on_activated: F,
    _on_trigger_changed: G,
) -> Result<PortalShortcut, PortalError>
where
    F: Fn() + Send + Sync + 'static,
    G: Fn(String) + Send + Sync + 'static,
{
    let (cancel_tx, mut cancel_rx) = oneshot::channel::<()>();
    let on_activated = Arc::new(on_activated);
    let shortcut_id = shortcut_id.to_string();
    let task = tokio::spawn(async move {
        let _portal = portal;
        let session = session;
        let mut activated = activated;
        loop {
            tokio::select! {
                _ = &mut cancel_rx => {
                    let _ = session.close().await;
                    break;
                }
                event = activated.next() => {
                    match event {
                        Some(event) if event.shortcut_id() == shortcut_id => on_activated(),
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
        trigger,
    })
}

/// Ask the desktop's shortcut settings UI to configure Captionr's shortcut.
///
/// The portal opens the desktop's own configuration surface; the user remains
/// in control of the final trigger.
pub async fn configure_shortcuts() -> Result<(), PortalError> {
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
    portal
        .configure_shortcuts(&session, None, Default::default())
        .await
        .map_err(|error| PortalError::Portal(error.to_string()))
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
