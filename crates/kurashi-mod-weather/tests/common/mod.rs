//! Shared test helpers: enabling the mod the way the daemon does (the mods' harness, `kurashi_testkit::mods`), what it
//! asked of the island, its slot and the frame's edge as lines, and forecast fixtures with chosen steps.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use chrono::{Duration, NaiveDateTime};
use kurashi_mod_api::{ActionFn, FaceUpdate, Values};
use kurashi_mod_weather::{Endpoints, WeatherMod, places::Place};
use kurashi_testkit::mods::{Enabled, values};
use serde_json::{Value, json};

pub const FORECAST: &str = include_str!("../fixtures/forecast_tokyo.json");
pub const GEOCODE_JA: &str = include_str!("../fixtures/geocode_tokyo_ja.json");

/// 2026-10-09 14:00 in Tokyo (UTC+9): the fixture's `current` time.
pub const TOKYO_1400: i64 = 1_791_522_000;

/// The island's raises and clears, one line each (`<face> raise <relevance> <ttl s>`, `<face> clear`).
pub fn faces(e: &Enabled) -> Vec<String> {
    e.shell
        .faces()
        .into_iter()
        .map(|(face, update)| match update {
            FaceUpdate::Raise { relevance, ttl } => format!(
                "{face} raise {relevance} {}",
                ttl.map_or(0, |t| t.as_secs())
            ),
            FaceUpdate::Clear => format!("{face} clear"),
        })
        .collect()
}

/// The slot reasons asked so far, oldest first (`clock.expanded.aside Some("…")` or `… None`).
pub fn slot_calls(e: &Enabled) -> Vec<String> {
    e.shell
        .slots()
        .into_iter()
        .map(|(slot, reason)| format!("{slot} {reason:?}"))
        .collect()
}

/// W103: the sky's claims on the frame's edge, one line each (`show <label>` or `clear`).
pub fn sky(e: &Enabled) -> Vec<String> {
    e.shell
        .ambients()
        .into_iter()
        .map(|(_, claim)| claim.map_or("clear".to_owned(), |a| format!("show {}", a.label)))
        .collect()
}

pub fn settings(pairs: &[(&str, Value)]) -> Values {
    values(pairs)
}

/// The mod enabled as the daemon enables it (the harness's, I626). The daemon starts a job while its setting wants
/// it (I23): the rain job while alerts are on.
pub fn enable(m: &WeatherMod, values: Values) -> Enabled {
    let wanted = values.get("rain_alerts") == Some(&json!(true));
    let e = kurashi_testkit::mods::enable(m, values);
    if wanted {
        for i in 0..e.jobs.len() {
            drop(e.start_job(i));
        }
    }
    e
}

pub async fn call(
    handler: &ActionFn,
    args: Value,
) -> Result<Option<Value>, kurashi_mod_api::ActionError> {
    handler(args).await
}

pub fn endpoints(base: &str) -> Endpoints {
    Endpoints {
        forecast: format!("{base}/v1/forecast"),
        geocode: format!("{base}/v1/search"),
    }
}

/// A fresh state dir per test, holding the mod's `places.json` with the given places.
pub fn state_dir(name: &str, places: &[Place]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kmw-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("state dir");
    kurashi_mod_weather::places::save(&dir.join("places.json"), places).expect("places saved");
    dir
}

pub fn tokyo() -> Place {
    Place {
        id: "1850147".into(),
        name: "東京".into(),
        admin: Some("東京都".into()),
        country: Some("日本".into()),
        country_code: Some("JP".into()),
        lat: 35.6895,
        lon: 139.69171,
        tz: "Asia/Tokyo".into(),
    }
}

pub fn chicago() -> Place {
    Place {
        id: "4887398".into(),
        name: "シカゴ".into(),
        admin: Some("イリノイ州".into()),
        country: Some("アメリカ合衆国".into()),
        country_code: Some("US".into()),
        lat: 41.85003,
        lon: -87.65005,
        tz: "America/Chicago".into(),
    }
}

/// The fixture forecast with its 15-minute steps replaced: `precip` from local time `start`.
pub fn forecast_with_steps(start: &str, precip: &[f64]) -> String {
    let mut v: Value = serde_json::from_str(FORECAST).expect("fixture");
    let start = NaiveDateTime::parse_from_str(start, "%Y-%m-%dT%H:%M").expect("start");
    let times: Vec<String> = (0..precip.len())
        .map(|i| {
            (start + Duration::minutes(15 * i as i64))
                .format("%Y-%m-%dT%H:%M")
                .to_string()
        })
        .collect();
    v["minutely_15"]["time"] = json!(times);
    v["minutely_15"]["precipitation"] = json!(precip);
    v.to_string()
}

pub fn path_of(dir: &Path) -> PathBuf {
    dir.to_path_buf()
}
