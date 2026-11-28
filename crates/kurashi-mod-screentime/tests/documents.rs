//! The document against its fixture (rule 6: `fixtures/ipc/server/snap_mod_screentime.json`): every key the fixture has,
//! the mod's document has, at every level. A changed shape is a contract change:
//! `KURASHI_WRITE_FIXTURES=1 cargo nextest run -p kurashi-mod-screentime` writes it anew, with docs/ux/screen-time.md
//! and the crate's `doc.rs` beside it.

mod common;

use common::{pass, shell, start};
use kurashi_mod_kit::history::{Months, parse_date};
use kurashi_mod_screentime::Clock;
use kurashi_mod_screentime::model::{Day, Owner};
use serde_json::{Value, json};

fn missing(fixture: &Value, doc: &Value, at: String, out: &mut Vec<String>) {
    match (fixture, doc) {
        (Value::Object(f), Value::Object(d)) => f.iter().for_each(|(k, v)| match d.get(k) {
            Some(x) => missing(v, x, format!("{at}.{k}"), out),
            None => out.push(format!("{at}.{k}")),
        }),
        (Value::Array(f), Value::Array(d)) if !f.is_empty() && !d.is_empty() => {
            missing(&f[0], &d[0], format!("{at}[0]"), out)
        }
        _ => {}
    }
}

/// A Thursday afternoon with a week behind it: three apps, a limit, a video held awake, the day marks on.
async fn moment() -> Value {
    let dir = tempfile::tempdir().unwrap();
    // Ten days behind it, written as the history keeps them.
    let mut past: Months<Day> =
        Months::open(dir.path().join("history"), |d: &Day| parse_date(&d.date));
    for n in 16..26 {
        let date = format!("2026-11-{n}");
        let mut day = Day::new(&date);
        for (i, (app, min)) in [
            ("firefox", 50 + n),
            ("foot", 90 - n),
            ("org.gnome.Nautilus", 10),
        ]
        .into_iter()
        .enumerate()
        {
            day.add(
                &Owner::App(app.into()),
                false,
                9 + i,
                min * 60_000,
                1_795_000_000_000 + n as i64 * 86_400_000,
            );
        }
        day.pickups = 6;
        past.insert(parse_date(&date).unwrap(), day);
    }
    past.flush().unwrap();
    let clock = Clock::starting("2026-11-26T09:00:00+01:00");
    let fake = shell();
    let values = [
        ("limits", json!([{"app": "firefox", "minutes": 120}])),
        ("daily_limit", json!(360)),
        ("daymarks", json!(true)),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    let r = start(dir.path(), &clock, fake, values).await;
    for (app, secs) in [
        ("firefox", 2400),
        ("foot", 1500),
        ("org.gnome.Nautilus", 300),
        ("foot", 900),
    ] {
        r.fake.focus(app, false);
        pass(secs).await;
    }
    r.fake
        .stage("active", json!([{"who": "mpv", "why": "video"}]));
    r.fake.focus("firefox", false);
    pass(600).await;
    r.doc()
}

#[tokio::test(start_paused = true)]
async fn the_document_keeps_its_fixtures_shape() {
    let doc = moment().await;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/ipc/server/snap_mod_screentime.json");
    if std::env::var_os("KURASHI_WRITE_FIXTURES").is_some() {
        let snap = json!({"t": "snap", "id": "s1", "doc": "mod.screentime", "rev": 1, "data": doc});
        std::fs::write(&path, serde_json::to_string(&snap).unwrap() + "\n").unwrap();
        return;
    }
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let mut out = Vec::new();
    missing(&fixture["data"], &doc, String::new(), &mut out);
    assert!(out.is_empty(), "the document lacks {out:?}");
}

#[tokio::test(start_paused = true)]
async fn a_day_adds_up_and_the_week_is_stacked_by_its_top_apps() {
    let doc = moment().await;
    let t = &doc["today"];
    let apps: u64 = t["apps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["ms"].as_u64().unwrap())
        .sum();
    let total = t["total_ms"].as_u64().unwrap();
    assert_eq!(
        apps + t["bare_ms"].as_u64().unwrap() + t["private_ms"].as_u64().unwrap(),
        total
    );
    assert_eq!(
        t["hours"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h.as_u64().unwrap())
            .sum::<u64>(),
        total
    );
    assert_eq!(t["apps"][0]["app"], "firefox");
    assert_eq!(t["apps"][0]["limit_min"], 120);
    assert_eq!(doc["week"]["top"][0], "firefox");
    assert!(t["awake_ms"].as_u64().unwrap() >= 590_000);
    assert_eq!(doc["limit"]["daily_min"], 360);
    assert!(doc["daymarks"]["2026-11-26"].as_u64().unwrap() >= 90);
    assert!(doc["avg7_ms"].as_u64().unwrap() > 0);
    assert!(doc["week"]["change_pct"].is_i64());
}
