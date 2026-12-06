//! A system-wide shortcut (`global_hotkey`, e.g. "alt+space") that brings the
//! app to the front from anywhere, and hides it again when it is already in front.

use ::window::{ApplicationEvent, Connection, ConnectionOps, WindowOps};
use config::keyassignment::KeyAssignment;
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::cell::RefCell;
use std::str::FromStr;

struct Registered {
    manager: GlobalHotKeyManager,
    hotkey: Option<HotKey>,
}

thread_local! {
    static REGISTERED: RefCell<Option<Registered>> = const { RefCell::new(None) };
}

/// Parses a shortcut like "alt+space" or "cmd+shift+t".
pub fn parse(spec: &str) -> Option<HotKey> {
    let spec = spec
        .split('+')
        .map(|part| match part.trim().to_ascii_lowercase().as_str() {
            "opt" | "option" => "alt".to_string(),
            "cmd" | "command" | "super" | "win" => "super".to_string(),
            "ctrl" | "control" => "control".to_string(),
            other => other.to_string(),
        })
        .collect::<Vec<_>>()
        .join("+");
    HotKey::from_str(&spec).ok()
}

fn toggle() {
    let Some(conn) = Connection::get() else {
        return;
    };
    let windows = crate::frontend::front_end().gui_windows();
    if windows.is_empty() {
        conn.activate_application();
        conn.dispatch_app_event(ApplicationEvent::PerformKeyAssignment(
            KeyAssignment::SpawnWindow,
        ));
        return;
    }
    if conn.is_application_active() {
        #[cfg(target_os = "macos")]
        conn.hide_application();
        #[cfg(not(target_os = "macos"))]
        for w in &windows {
            w.window.hide();
        }
    } else {
        conn.activate_application();
        for w in &windows {
            w.window.show();
        }
        if let Some(w) = windows.first() {
            w.window.focus();
        }
    }
}

/// (Re)registers the shortcut from the current configuration. Main thread only.
pub fn apply(config: &config::ConfigHandle) {
    let wanted = config.global_hotkey.as_deref().filter(|s| !s.trim().is_empty());
    let hotkey = wanted.and_then(|spec| {
        let parsed = parse(spec);
        if parsed.is_none() {
            log::error!("global_hotkey: cannot understand {spec:?}");
        }
        parsed
    });

    REGISTERED.with(|cell| {
        let mut cell = cell.borrow_mut();
        if cell.is_none() {
            if hotkey.is_none() {
                return;
            }
            match GlobalHotKeyManager::new() {
                Ok(manager) => {
                    GlobalHotKeyEvent::set_event_handler(Some(|event: GlobalHotKeyEvent| {
                        if event.state() == HotKeyState::Pressed {
                            promise::spawn::spawn_into_main_thread(async { toggle() }).detach();
                        }
                    }));
                    *cell = Some(Registered {
                        manager,
                        hotkey: None,
                    });
                }
                Err(err) => {
                    log::error!("global_hotkey: {err:#}");
                    return;
                }
            }
        }
        let Some(reg) = cell.as_mut() else { return };
        if reg.hotkey == hotkey {
            return;
        }
        if let Some(old) = reg.hotkey.take() {
            let _ = reg.manager.unregister(old);
        }
        if let Some(new) = hotkey {
            match reg.manager.register(new) {
                Ok(()) => reg.hotkey = Some(new),
                Err(err) => log::error!("global_hotkey: {err:#}"),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn understands_common_spellings() {
        assert_eq!(parse("alt+space"), parse("Option+Space"));
        assert_eq!(parse("cmd+shift+t"), parse("super+shift+KeyT"));
        assert!(parse("alt+space").is_some());
        assert!(parse("nonsense+").is_none());
    }
}
