//! Ambient time and do-not-disturb holds (W103, docs/ux/time-and-weather.md): the core ends of the points `ambient:` and
//! `quiet:` (`ModCtx::ambient`, `ModCtx::quiet`).
//!
//! `svc.ambient` carries the one claim the frame and the bars draw, chosen among every mod's claims by the daemon's rule
//! (never a mod's): the highest level (alert, session, schedule, sky), then the newest. The others are listed so the
//! clock's peek can say what waits. An alert must say when it ends and is cut to [`AMBIENT_ALERT_MAX_MS`]; a claim's
//! `until_ms` ends it by itself (one timer, the earliest end, only while a claim has one: Ma). A mod that goes off takes
//! its claims and its holds with it.
//!
//! `svc.ambient`: `{available: true, current?: Claim, others: [Claim…]}` with `Claim = {by: "<mod>:<name>", mod, level,
//! role, label, icon?, start_ms?, end_ms?, value?, pulse?, until_ms?}` (no nulls: an absent field is not set).
//!
//! The holds go to the notification server (`kurashid::wiring::notifications`), which keeps do-not-disturb on while one
//! that is not waived lasts and names them in `svc.notifications` `held_by`.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use kurashi_mod_api::{AMBIENT_ALERT_MAX_MS, Ambient, AmbientLevel, QuietHold};
use serde_json::{Map, Value, json};
use tokio::sync::watch;

use crate::hub::Hub;

pub const DOC: &str = "svc.ambient";

/// Unix ms of the wall clock.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

#[derive(Debug, Clone, PartialEq)]
struct Claim {
    mod_id: String,
    name: String,
    ambient: Ambient,
    /// Raised order: the newest wins among equals.
    seq: u64,
}

#[derive(Default)]
struct Inner {
    claims: BTreeMap<String, Claim>,
    seq: u64,
    timer: Option<tokio::task::JoinHandle<()>>,
    last: Option<Value>,
}

/// The mods' ambient claims (held by the hub: `Hub::ambient`).
#[derive(Default)]
pub struct Board {
    inner: Mutex<Inner>,
}

/// Registers `svc.ambient` with nothing to show. Call once at start, before the mods.
pub fn register(hub: &Hub) {
    hub.register(DOC, document(&BTreeMap::new(), 0), None);
}

impl Board {
    /// Mod `mod_id`'s claim `name` is now `claim` (or none). An alert without an end, or one past the longest an alert
    /// may last, ends [`AMBIENT_ALERT_MAX_MS`] from now.
    pub fn set(&self, hub: &Arc<Hub>, mod_id: &str, name: &str, claim: Option<Ambient>) {
        let now = now_ms();
        {
            let mut inner = self.inner.lock().expect("ambient lock");
            let key = format!("{mod_id}:{name}");
            match claim {
                Some(mut a) => {
                    if a.level == AmbientLevel::Alert {
                        let cap = now + AMBIENT_ALERT_MAX_MS;
                        a.until_ms = Some(a.until_ms.map_or(cap, |u| u.min(cap)));
                    }
                    if a.until_ms.is_some_and(|u| u <= now) {
                        inner.claims.remove(&key);
                    } else {
                        // An unchanged claim keeps its place (a mod re-sending the same session is not "newer").
                        let seq = match inner.claims.get(&key) {
                            Some(c) if c.ambient == a => c.seq,
                            _ => {
                                inner.seq += 1;
                                inner.seq
                            }
                        };
                        inner.claims.insert(
                            key,
                            Claim {
                                mod_id: mod_id.into(),
                                name: name.into(),
                                ambient: a,
                                seq,
                            },
                        );
                    }
                }
                None => {
                    inner.claims.remove(&key);
                }
            }
        }
        self.publish(hub, now);
    }

    /// Every claim of `mod_id` goes (the mod was switched off).
    pub fn drop_mod(&self, hub: &Arc<Hub>, mod_id: &str) {
        let had = {
            let mut inner = self.inner.lock().expect("ambient lock");
            let before = inner.claims.len();
            inner.claims.retain(|_, c| c.mod_id != mod_id);
            inner.claims.len() != before
        };
        if had {
            self.publish(hub, now_ms());
        }
    }

    /// Drops the claims that ran out by `now`, publishes the document when it changed, and arms the one timer at the
    /// earliest end still to come.
    fn publish(&self, hub: &Arc<Hub>, now: u64) {
        let doc = {
            let mut inner = self.inner.lock().expect("ambient lock");
            inner
                .claims
                .retain(|_, c| c.ambient.until_ms.is_none_or(|u| u > now));
            let doc = document(&inner.claims, now);
            let next = inner
                .claims
                .values()
                .filter_map(|c| c.ambient.until_ms)
                .min();
            if let Some(t) = inner.timer.take() {
                t.abort();
            }
            if let (Some(at), Ok(rt)) = (next, tokio::runtime::Handle::try_current()) {
                let weak: Weak<Hub> = Arc::downgrade(hub);
                inner.timer = Some(rt.spawn(async move {
                    tokio::time::sleep(Duration::from_millis(at.saturating_sub(now_ms()) + 1))
                        .await;
                    if let Some(hub) = weak.upgrade() {
                        hub.ambient.publish(&hub, now_ms());
                    }
                }));
            }
            if inner.last.as_ref() == Some(&doc) {
                return;
            }
            inner.last = Some(doc.clone());
            doc
        };
        if hub.set(DOC, doc.clone(), None).is_err() {
            hub.register(DOC, doc, None);
        }
    }
}

/// The document for these claims at `now`: the winner as `current`, the rest as `others` (winner's order).
fn document(claims: &BTreeMap<String, Claim>, now: u64) -> Value {
    let mut live: Vec<&Claim> = claims
        .values()
        .filter(|c| c.ambient.until_ms.is_none_or(|u| u > now))
        .collect();
    live.sort_by(|a, b| {
        b.ambient
            .level
            .cmp(&a.ambient.level)
            .then(b.seq.cmp(&a.seq))
    });
    let mut d = Map::new();
    d.insert("available".into(), json!(true));
    let mut it = live.into_iter();
    if let Some(first) = it.next() {
        d.insert("current".into(), claim_json(first));
    }
    d.insert("others".into(), Value::Array(it.map(claim_json).collect()));
    Value::Object(d)
}

fn claim_json(c: &Claim) -> Value {
    let a = &c.ambient;
    let mut m = Map::new();
    m.insert("by".into(), json!(format!("{}:{}", c.mod_id, c.name)));
    m.insert("mod".into(), json!(c.mod_id));
    m.insert("level".into(), json!(a.level.key()));
    m.insert("role".into(), json!(a.role.key()));
    m.insert("label".into(), json!(a.label));
    if !a.icon.is_empty() {
        m.insert("icon".into(), json!(a.icon));
    }
    if let (Some(s), Some(e)) = (a.start_ms, a.end_ms) {
        m.insert("start_ms".into(), json!(s));
        m.insert("end_ms".into(), json!(e));
    } else if let Some(v) = a.value {
        m.insert("value".into(), json!(v));
    }
    if a.pulse {
        m.insert("pulse".into(), json!(true));
    }
    if let Some(u) = a.until_ms {
        m.insert("until_ms".into(), json!(u));
    }
    Value::Object(m)
}

/// The mods' do-not-disturb holds, keyed `<mod>:<name>` (held by the hub: `Hub::quiet`). The notification server
/// follows [`Quiet::watch`].
pub struct Quiet {
    tx: watch::Sender<BTreeMap<String, QuietHold>>,
}

impl Default for Quiet {
    fn default() -> Self {
        Self {
            tx: watch::channel(BTreeMap::new()).0,
        }
    }
}

impl Quiet {
    pub fn set(&self, mod_id: &str, name: &str, hold: Option<QuietHold>) {
        let key = format!("{mod_id}:{name}");
        self.tx.send_if_modified(|m| match hold {
            Some(h) => m.insert(key, h.clone()).is_none_or(|old| old != h),
            None => m.remove(&key).is_some(),
        });
    }

    pub fn drop_mod(&self, mod_id: &str) {
        let prefix = format!("{mod_id}:");
        self.tx.send_if_modified(|m| {
            let before = m.len();
            m.retain(|k, _| !k.starts_with(&prefix));
            m.len() != before
        });
    }

    pub fn watch(&self) -> watch::Receiver<BTreeMap<String, QuietHold>> {
        self.tx.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurashi_mod_api::AmbientRole;

    fn claims(list: &[(&str, Ambient, u64)]) -> BTreeMap<String, Claim> {
        list.iter()
            .map(|(by, a, seq)| {
                let (m, n) = by.split_once(':').unwrap();
                (
                    by.to_string(),
                    Claim {
                        mod_id: m.into(),
                        name: n.into(),
                        ambient: a.clone(),
                        seq: *seq,
                    },
                )
            })
            .collect()
    }

    #[test]
    fn the_highest_level_wins_then_the_newest_and_the_rest_wait() {
        let sky = Ambient::new(AmbientLevel::Sky, AmbientRole::Secondary, "Rain in 15 min");
        let event = Ambient::new(
            AmbientLevel::Schedule,
            AmbientRole::Tertiary,
            "Standup in 10 min",
        );
        let focus = Ambient::new(AmbientLevel::Session, AmbientRole::Accent, "Focus").span(1, 100);
        let c = claims(&[
            ("weather:sky", sky.clone(), 3),
            ("calendar:moments", event, 1),
            ("timer:focus", focus, 2),
        ]);
        let d = document(&c, 50);
        assert_eq!(
            d["current"]["by"], "timer:focus",
            "a session over the schedule and the sky"
        );
        assert_eq!(d["current"]["start_ms"], 1);
        assert_eq!(d["others"][0]["by"], "calendar:moments");
        assert_eq!(d["others"][1]["by"], "weather:sky");
        let two_skies = claims(&[("weather:sky", sky.clone(), 3), ("timer:day", sky, 4)]);
        assert_eq!(
            document(&two_skies, 0)["current"]["by"],
            "timer:day",
            "the newest among equals"
        );
    }

    /// The golden fixture is what the board publishes for the same claims (rule 6: contracts are code).
    #[test]
    fn the_document_matches_the_golden_fixture() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../fixtures/ipc/server/snap_ambient.json"
        ))
        .unwrap();
        let focus = Ambient::new(
            AmbientLevel::Session,
            AmbientRole::Accent,
            "Focus · Write the report · 2 of 4",
        )
        .icon("self_improvement")
        .span(1_795_000_000_000, 1_795_001_500_000);
        let event = Ambient::new(
            AmbientLevel::Schedule,
            AmbientRole::Tertiary,
            "Standup at 10:30",
        )
        .icon("schedule")
        .span(1_795_001_400_000, 1_795_002_000_000);
        let rain = Ambient::new(
            AmbientLevel::Sky,
            AmbientRole::Secondary,
            "Rain in 45 min · light",
        )
        .icon("rainy")
        .span(1_794_999_900_000, 1_795_003_500_000)
        .until(1_795_003_500_000);
        let c = claims(&[
            ("timer:session", focus, 3),
            ("calendar:moments", event, 2),
            ("weather:sky", rain, 1),
        ]);
        assert_eq!(document(&c, 1_795_000_600_000), fixture["data"]);
    }

    #[test]
    fn a_claim_past_its_end_is_not_shown_and_none_leaves_no_current() {
        let alert = Ambient::new(AmbientLevel::Alert, AmbientRole::Accent, "Time is up")
            .pulse()
            .until(100);
        let c = claims(&[("timer:end", alert, 1)]);
        let d = document(&c, 99);
        assert_eq!(d["current"]["pulse"], true);
        assert_eq!(d["current"]["until_ms"], 100);
        let gone = document(&c, 100);
        assert!(gone.get("current").is_none());
        assert_eq!(gone["others"], json!([]));
        assert_eq!(gone["available"], true);
    }

    #[test]
    fn a_mark_carries_neither_span_nor_value_and_no_nulls() {
        let mark = Ambient::new(
            AmbientLevel::Sky,
            AmbientRole::Warning,
            "Thunderstorm from 16:00",
        );
        let d = document(&claims(&[("weather:sky", mark, 1)]), 0);
        let cur = d["current"].as_object().unwrap();
        assert!(!cur.contains_key("start_ms") && !cur.contains_key("value"));
        assert!(!cur.contains_key("icon"), "an empty icon is left out");
        assert!(cur.values().all(|v| !v.is_null()));
    }

    #[tokio::test]
    async fn the_board_caps_alerts_drops_a_mod_and_publishes() {
        let hub = Hub::new();
        register(&hub);
        let alert = Ambient::new(AmbientLevel::Alert, AmbientRole::Accent, "Ended").pulse();
        hub.ambient.set(&hub, "timer", "end", Some(alert));
        let (_, d) = hub.snapshot(DOC).unwrap();
        let until = d["current"]["until_ms"].as_u64().unwrap();
        assert!(
            until <= now_ms() + AMBIENT_ALERT_MAX_MS,
            "an alert is cut to a minute"
        );
        hub.ambient.drop_mod(&hub, "timer");
        let (_, d) = hub.snapshot(DOC).unwrap();
        assert!(d.get("current").is_none(), "the mod took its claim with it");
    }

    #[test]
    fn holds_change_only_when_they_differ() {
        let q = Quiet::default();
        let mut rx = q.watch();
        q.set(
            "timer",
            "focus",
            Some(QuietHold {
                label: "Focus".into(),
                until_ms: Some(9),
            }),
        );
        assert!(rx.has_changed().unwrap());
        rx.borrow_and_update();
        q.set(
            "timer",
            "focus",
            Some(QuietHold {
                label: "Focus".into(),
                until_ms: Some(9),
            }),
        );
        assert!(
            !rx.has_changed().unwrap(),
            "the same hold again is no change"
        );
        q.drop_mod("timer");
        assert!(rx.borrow_and_update().is_empty());
    }
}
