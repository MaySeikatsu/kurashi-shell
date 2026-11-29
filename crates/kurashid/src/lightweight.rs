//! The Lightweight mode (W108, I608, `docs/ux/light-core.md`): one switch, `lightweight.on`, over the heavy effects. What
//! it turns off is the schema's: every key it holds declares `overridden_by = "lightweight.on => …"`, so the daemon forces
//! it in the `forced:lightweight` layer with `forced_by = "lightweight.on"` (config.rs `apply_couplings`) — each control
//! says it is held and why, and the list of what the mode turned off is the `config` document's keys forced by it
//! (Shōjiki). Everything comes back when the mode ends: the layer is cleared and the values beneath take effect.
//!
//! This module is the automatic part (`lightweight.auto = battery`): while it is chosen, the daemon follows `svc.power`
//! (a subscriber like a view, so UPower is watched only then — Ma) and holds `lightweight.on` on in `forced:power` while
//! the computer runs on its battery (`forced_by = "lightweight.auto"`, reason `settings.inert.on_battery`); plugged in,
//! or `auto` back to off, the hold is released and the user's own switch decides again.

use std::sync::Arc;

use serde_json::Value;
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::config::{ConfigStore, LIGHTWEIGHT_AUTO_KEY, REASON_ON_BATTERY};
use crate::hub::Hub;

/// The document whose `on_battery` the automatic mode follows.
pub const POWER_DOC: &str = "svc.power";

/// Whether `lightweight.auto` asks for the battery rule.
fn wants_battery(store: &ConfigStore) -> bool {
    store
        .get(LIGHTWEIGHT_AUTO_KEY, None)
        .is_some_and(|p| p.value == "battery")
}

/// What the battery says: hold the mode on (`Some(reason)`) or not.
pub fn hold_for(power: &Value) -> Option<&'static str> {
    (power["available"] != false && power["on_battery"] == true).then_some(REASON_ON_BATTERY)
}

/// Follows `lightweight.auto` and, while it is `battery`, `svc.power`.
pub fn register(rt: &Handle, hub: &Arc<Hub>, store: &Arc<ConfigStore>) {
    let (tx, mut auto) = watch::channel(wants_battery(store));
    store.on_change(move |s| {
        let want = wants_battery(s);
        tx.send_if_modified(|v| {
            let changed = *v != want;
            *v = want;
            changed
        });
    });
    let (hub, store, handle) = (hub.clone(), store.clone(), rt.clone());
    rt.spawn(async move {
        loop {
            if *auto.borrow_and_update() {
                let mut power = crate::follow::feed(hub.clone(), &handle, POWER_DOC);
                loop {
                    let hold = hold_for(&power.borrow_and_update());
                    let s = store.clone();
                    // The hold republishes the config (theme and the other listeners): off the runtime's threads.
                    let _ = tokio::task::spawn_blocking(move || s.hold_lightweight(hold)).await;
                    tokio::select! {
                        r = power.changed() => if r.is_err() { break },
                        r = auto.changed() => {
                            if r.is_err() {
                                return;
                            }
                            if !*auto.borrow() {
                                break;
                            }
                        }
                    }
                }
                // `auto` went back to off: the feed goes (UPower is no longer watched for this) and the hold with it.
                drop(power);
                let s = store.clone();
                let _ = tokio::task::spawn_blocking(move || s.hold_lightweight(None)).await;
            }
            if auto.changed().await.is_err() {
                return;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_battery_holds_the_mode_only_while_it_is_known_to_be_on() {
        assert_eq!(
            hold_for(&json!({"available": true, "present": true, "on_battery": true})),
            Some(REASON_ON_BATTERY)
        );
        assert_eq!(
            hold_for(&json!({"available": true, "present": true, "on_battery": false})),
            None
        );
        // Nothing known (no UPower): no hold, never a guess.
        assert_eq!(
            hold_for(&json!({"available": false, "on_battery": true})),
            None
        );
    }

    #[test]
    fn the_hold_turns_the_mode_on_with_its_reason_and_gives_everything_back() {
        use kurashi_core::Source;
        let root =
            std::env::temp_dir().join(format!("kurashid-lightweight-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let hub = Hub::new();
        let s = ConfigStore::open(
            hub.clone(),
            kurashi_schema::v1::registry(),
            kurashi_config::Paths::rooted(&root),
            kurashi_config::Options::default(),
        );
        let texture = || s.get("theme.texture.kind", None).unwrap();
        let before = texture();

        s.hold_lightweight(Some(REASON_ON_BATTERY));
        let on = s.get("lightweight.on", None).unwrap();
        assert_eq!(on.value, json!(true));
        assert_eq!(on.source, Source::Forced("power".into()));
        assert_eq!(on.forced_by.as_deref(), Some("lightweight.auto"));
        assert_eq!(on.reason.as_deref(), Some(REASON_ON_BATTERY));
        // The mode's couplings follow in the same pass, each naming the mode.
        let t = texture();
        assert_eq!(t.value, json!("none"));
        assert_eq!(t.source, Source::Forced("lightweight".into()));
        assert_eq!(t.forced_by.as_deref(), Some("lightweight.on"));
        assert_eq!(
            s.get("theme.motion.profile", None).unwrap().value,
            json!("reduced")
        );

        s.hold_lightweight(None);
        assert_eq!(s.get("lightweight.on", None).unwrap().value, json!(false));
        let t = texture();
        assert_eq!((t.value, t.source), (before.value, before.source));
        let _ = std::fs::remove_dir_all(&root);
    }
}
