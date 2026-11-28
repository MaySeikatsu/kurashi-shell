//! The documents against their fixtures (rule 6: `fixtures/ipc/server/snap_mod_health.json`,
//! `snap_mod_health_live.json`): every key the fixture has, the crate's document has, at every level. A changed shape
//! is a contract change: `KURASHI_WRITE_FIXTURES=1 cargo nextest run -p kurashi-mod-health` writes them anew, with a
//! DECISIONS entry and docs/ux/health.md beside it.

use std::sync::{Arc, Mutex};

use kurashi_mod_health::garmin::{EmptyKeyring, Garmin, Unreachable};
use kurashi_mod_health::nudges::{Break, BreakSignal};
use kurashi_mod_health::{Cfg, Clock, Shared};
use kurashi_mod_kit::notify::{BoxFut, Notice, Notifier, Signal};
use kurashi_mod_kit::texts::Texts;
use serde_json::{Value, json};
use tokio::sync::mpsc;

#[derive(Default)]
pub struct Recorder(pub Mutex<Vec<Notice>>);

impl Notifier for Recorder {
    fn show(&self, notice: Notice) -> BoxFut<Option<u32>> {
        let mut list = self.0.lock().unwrap();
        list.push(notice);
        let id = list.len() as u32;
        Box::pin(async move { Some(id) })
    }
    fn signals(&self) -> mpsc::UnboundedReceiver<Signal> {
        mpsc::unbounded_channel().1
    }
}

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ipc/server")
}

/// Every key path of `fixture` is in `doc` (arrays: their first element).
fn same_shape(fixture: &Value, doc: &Value, path: &str, missing: &mut Vec<String>) {
    match (fixture, doc) {
        (Value::Object(f), Value::Object(d)) => {
            for (k, v) in f {
                match d.get(k) {
                    Some(dv) => same_shape(v, dv, &format!("{path}.{k}"), missing),
                    None => missing.push(format!("{path}.{k}")),
                }
            }
        }
        (Value::Array(f), Value::Array(d)) => {
            if let (Some(a), Some(b)) = (f.first(), d.first()) {
                same_shape(a, b, &format!("{path}[0]"), missing);
            }
        }
        _ => {}
    }
}

/// A shell in a believable moment: the demo's data, live heart rate on, a break due, a breath just done.
async fn moment() -> (Value, Value) {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::fixed("2026-11-26T15:05:00+01:00");
    let s = Shared::new(
        clock.clone(),
        dir.path().join("data"),
        dir.path().join("state.json"),
        Texts::default(),
        Arc::new(Recorder::default()),
        None,
        Garmin::new(
            "https://garmin.invalid",
            Arc::new(Unreachable),
            Arc::new(EmptyKeyring),
            clock.clone(),
        ),
    );
    let cfg = Cfg {
        breaks: true,
        ..Cfg::default()
    };
    s.sync(&cfg).await;
    {
        let mut g = s.lock();
        g.live.manual = true;
        let now = clock.now_ms();
        for i in 0..60 {
            g.live.beat(now - (60 - i) * 1000, 78 + (i % 5) as u16);
        }
        g.brk = Some(Break {
            signal: BreakSignal::Stress { avg: 68 },
            since_ms: now - 32 * 60_000,
            wait_until_ms: None,
        });
        g.breath_last = Some((Some(84), Some(72), now - 120_000));
        g.busy = vec![(now - 3_600_000, now - 1_800_000)];
        g.brief = Some(
            json!({"due": true, "date": "2026-11-26", "sleep": {"score": 82, "band": "good", "asleep_min": 431},
            "hrv": {"status": "balanced", "last": 47}, "battery": {"v": 71, "band": "good"},
            "weather": {"temp": 7, "code": "cloudy", "units": "metric"},
            "event": {"title": "Design review", "start_ms": now + 3_600_000},
            "note": {"k": "mod-health.note.deep_good", "a": {"pct": 21}}}),
        );
        g.walk = Some((2100, Some(16 * 60)));
        g.winddown = Some(30);
    }
    (s.document(&cfg), s.live_document(&cfg))
}

#[tokio::test]
async fn the_documents_keep_their_fixtures_shape() {
    let (doc, live) = moment().await;
    for (name, id, data) in [
        ("snap_mod_health.json", "mod.health", &doc),
        ("snap_mod_health_live.json", "mod.health.live", &live),
    ] {
        let path = root().join(name);
        if std::env::var_os("KURASHI_WRITE_FIXTURES").is_some() {
            let snap = json!({"t": "snap", "id": "s1", "doc": id, "rev": 1, "data": data});
            std::fs::write(&path, serde_json::to_string(&snap).unwrap() + "\n").unwrap();
            continue;
        }
        let fixture: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let mut missing = Vec::new();
        same_shape(&fixture["data"], data, "", &mut missing);
        assert!(missing.is_empty(), "{name}: the document lacks {missing:?}");
    }
}

#[tokio::test]
async fn a_demo_document_says_it_is_demo_and_every_chosen_figure_is_there() {
    let (doc, live) = moment().await;
    assert_eq!(doc["demo"], true);
    assert_eq!(live["demo"], true);
    for id in doc["card"].as_array().unwrap() {
        assert!(doc["metrics"][id.as_str().unwrap()].is_object(), "{id}");
    }
    assert_eq!(
        doc["history"]["days"].as_u64().unwrap(),
        366,
        "a year and today, backfilled"
    );
    assert_eq!(doc["patterns"]["state"], "ok");
    assert_eq!(live["live"]["state"], "on");
    assert_eq!(live["brk"]["due"], true);
    assert_eq!(doc["activities"][0]["route"].as_array().unwrap().len(), 96);
}
