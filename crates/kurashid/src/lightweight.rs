//! The Lightweight mode (W108, I608, `docs/ux/light-core.md`): one switch, `lightweight.on`, over the heavy effects. What
//! it turns off is the schema's: every key it holds declares `overridden_by = "lightweight.on => …"`, so the daemon forces
//! it in the `forced:lightweight` layer with `forced_by = "lightweight.on"` (config.rs `apply_couplings`) — each control
//! says it is held and why, and the list of what the mode turned off is the `config` document's keys forced by it
//! (Shōjiki). Everything comes back when the mode ends: the layer is cleared and the values beneath take effect.
//!
//! This module is the automatic part (`lightweight.auto`): while `battery` or `low` is chosen, the daemon follows
//! `svc.power` (a subscriber like a view, so UPower is watched only then — Ma) and holds `lightweight.on` on in
//! `forced:power` (`forced_by = "lightweight.auto"`): `battery` while the computer runs on its battery (reason
//! `settings.inert.on_battery`); `low` from the moment the charge falls to `lightweight.low_at` on battery until it is
//! plugged in (reason `settings.inert.low_battery`; session 38, the user: "go into lightweight mode if on battery and
//! charge is low") — a charge that climbs back a little does not end it, so the mode does not flicker at the line.
//! Plugged in, or `auto` back to off, the hold is released and the user's own switch decides again.

use std::sync::Arc;

use serde_json::Value;
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::config::{
    ConfigStore, LIGHTWEIGHT_AUTO_KEY, LIGHTWEIGHT_LOW_AT_KEY, REASON_LOW_BATTERY,
    REASON_ON_BATTERY,
};
use crate::hub::Hub;

/// The document whose `on_battery` and `percent` the automatic mode follows.
pub const POWER_DOC: &str = "svc.power";

/// What `lightweight.auto` asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rule {
    /// On battery.
    Battery,
    /// On battery at or under this charge (percent), until plugged in.
    Low(f64),
}

fn rule_of(store: &ConfigStore) -> Option<Rule> {
    let auto = store.get(LIGHTWEIGHT_AUTO_KEY, None)?.value;
    match auto.as_str()? {
        "battery" => Some(Rule::Battery),
        "low" => Some(Rule::Low(
            store
                .get(LIGHTWEIGHT_LOW_AT_KEY, None)
                .and_then(|p| p.value.as_f64())
                .unwrap_or(20.0),
        )),
        _ => None,
    }
}

/// What the battery says under `rule`: hold the mode on (`Some(reason)`) or not. `held`: the mode is held now (a low
/// battery's hold lasts until the computer is plugged in).
pub fn hold_for(power: &Value, rule: Rule, held: bool) -> Option<&'static str> {
    if power["available"] == false || power["on_battery"] != true {
        return None;
    }
    match rule {
        Rule::Battery => Some(REASON_ON_BATTERY),
        Rule::Low(at) => {
            let low = power["percent"]
                .as_f64()
                .is_some_and(|p| p > 0.0 && p <= at);
            (held || low).then_some(REASON_LOW_BATTERY)
        }
    }
}

/// Follows `lightweight.auto` (and `lightweight.low_at`) and, while a rule is chosen, `svc.power`.
pub fn register(rt: &Handle, hub: &Arc<Hub>, store: &Arc<ConfigStore>) {
    let (tx, mut auto) = watch::channel(rule_of(store));
    store.on_change(move |s| {
        let want = rule_of(s);
        tx.send_if_modified(|v| {
            let changed = *v != want;
            *v = want;
            changed
        });
    });
    let (hub, store, handle) = (hub.clone(), store.clone(), rt.clone());
    rt.spawn(async move {
        loop {
            if auto.borrow_and_update().is_some() {
                let mut power = crate::follow::feed(hub.clone(), &handle, POWER_DOC);
                let mut held: Option<&'static str> = None;
                loop {
                    let Some(rule) = *auto.borrow_and_update() else {
                        break;
                    };
                    // A change of rule starts from the battery as it is.
                    let hold = hold_for(&power.borrow_and_update(), rule, held.is_some());
                    if hold != held {
                        held = hold;
                        let s = store.clone();
                        // The hold republishes the config (theme and the other listeners): off the runtime's threads.
                        let _ = tokio::task::spawn_blocking(move || s.hold_lightweight(hold)).await;
                    }
                    tokio::select! {
                        r = power.changed() => if r.is_err() { break },
                        r = auto.changed() => {
                            if r.is_err() {
                                return;
                            }
                            if auto.borrow().is_none() {
                                break;
                            }
                            // Another rule: judged afresh (a `battery` hold is not a low battery's).
                            held = None;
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
        let b = Rule::Battery;
        assert_eq!(
            hold_for(
                &json!({"available": true, "present": true, "on_battery": true}),
                b,
                false
            ),
            Some(REASON_ON_BATTERY)
        );
        assert_eq!(
            hold_for(
                &json!({"available": true, "present": true, "on_battery": false}),
                b,
                false
            ),
            None
        );
        // Nothing known (no UPower): no hold, never a guess.
        assert_eq!(
            hold_for(&json!({"available": false, "on_battery": true}), b, false),
            None
        );
    }

    #[test]
    fn a_low_battery_holds_the_mode_until_plugged_in() {
        let low = Rule::Low(20.0);
        let at = |p: f64, bat: bool, held: bool| {
            hold_for(
                &json!({"available": true, "on_battery": bat, "percent": p}),
                low,
                held,
            )
        };
        assert_eq!(at(55.0, true, false), None);
        assert_eq!(at(20.0, true, false), Some(REASON_LOW_BATTERY));
        // Climbing back over the line on battery (a reading that wobbles) keeps it: no flicker.
        assert_eq!(at(23.0, true, true), Some(REASON_LOW_BATTERY));
        // Plugged in: released, whatever the charge.
        assert_eq!(at(12.0, false, true), None);
        // An unknown charge (0) is not a low one.
        assert_eq!(at(0.0, true, false), None);
    }

    #[test]
    fn the_hold_turns_the_mode_on_with_its_reason_and_gives_everything_back() {
        use kurashi_core::Source;
        let (_hub, s) = crate::config::test_store("lightweight");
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
    }
}
