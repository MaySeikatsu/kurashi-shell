//! Screen time as the daemon runs it (W104, docs/ux/screen-time.md "Definition of done"): enabled with the manifest's
//! provides and uses, its job counting on a paused clock from the shell's documents the test moves — focus, idle, lock,
//! sharing — its document read as a subscriber sees it, its actions called, the reminders recorded.

mod common;

use common::{pass, settle, shell, start};
use kurashi_mod_api::Values;
use kurashi_mod_screentime::Clock;
use serde_json::{Value, json};

fn values(pairs: &[(&str, Value)]) -> Values {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

#[tokio::test(start_paused = true)]
async fn focus_idle_and_the_lock_are_counted_to_the_second_split_at_the_hour() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::starting("2026-11-28T09:59:00+01:00");
    let r = start(dir.path(), &clock, shell(), Values::new()).await;
    assert_eq!(r.doc()["state"], "counting");
    assert_eq!(r.doc()["app"], "firefox");
    pass(30).await;
    r.fake.focus("foot", false);
    settle().await;
    assert_eq!(r.ms("firefox"), 30_000);
    // Five minutes in foot, the last four without input: the idle policy dims, and those four are taken back.
    pass(300).await;
    r.fake.stage("dimmed", json!([]));
    settle().await;
    let d = r.doc();
    assert_eq!(d["state"], "idle");
    assert_eq!(r.ms("foot"), 60_000);
    assert_eq!(d["today"]["total_ms"], 90_000);
    let hours = d["today"]["hours"].as_array().unwrap();
    assert_eq!(
        (hours[9].as_u64(), hours[10].as_u64()),
        (Some(60_000), Some(30_000)),
        "split at 10:00"
    );
    assert_eq!(d["today"]["pickups"], 1);
    // Idle for ten minutes counts nothing; back is a pickup.
    pass(600).await;
    assert_eq!(
        r.doc()["today"]["total_ms"],
        90_000,
        "idle is not screen time"
    );
    r.fake.stage("active", json!([]));
    settle().await;
    pass(20).await;
    r.fake.locked(true);
    settle().await;
    assert_eq!(r.doc()["state"], "locked");
    assert_eq!(r.ms("foot"), 80_000, "a lock by hand takes nothing back");
    pass(1800).await;
    r.fake.locked(false);
    settle().await;
    let d = r.doc();
    assert_eq!(
        (
            d["today"]["pickups"].as_u64(),
            d["today"]["unlocks"].as_u64()
        ),
        (Some(3), Some(1))
    );
    assert_eq!(
        d["today"]["total_ms"], 110_000,
        "half an hour locked counts nothing"
    );
    // The running stretch shows before it ends: the document follows on the minute.
    pass(60).await;
    let running = r.ms("foot");
    assert!(running > 80_000 && running <= 140_000, "{running}");
    assert!(d["today"]["first_ms"].as_i64().unwrap() < d["today"]["last_ms"].as_i64().unwrap());
}

#[tokio::test(start_paused = true)]
async fn kept_awake_is_said_apart_a_suspend_counts_nothing_and_idle_off_is_noted() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::starting("2026-11-28T08:00:00+01:00");
    let fake = shell();
    fake.stage("active", json!([{"who": "mpv", "why": "video"}]));
    let r = start(dir.path(), &clock, fake, Values::new()).await;
    pass(600).await;
    assert_eq!(r.doc()["awake"], true);
    // The lid closes without a lock: eight hours pass on the wall, none on the monotonic clock.
    clock.suspend(8 * 3_600_000);
    r.fake.stage("active", json!([]));
    settle().await;
    let d = r.doc();
    assert_eq!(
        d["today"]["total_ms"], 600_000,
        "the night asleep is not screen time"
    );
    assert_eq!(d["today"]["awake_ms"], 600_000);
    assert_eq!(d["awake"], false);
    assert_eq!(d["notes"], json!([]));
    r.fake.doc(
        "svc.idle",
        json!({"enabled": false, "stage": "active", "inhibitors": []}),
    );
    settle().await;
    assert_eq!(r.doc()["notes"], json!(["idle_off"]));
    r.fake.doc("svc.workspaces", json!({"available": false}));
    settle().await;
    assert_eq!(r.doc()["notes"], json!(["idle_off", "apps_unknown"]));
}

#[tokio::test(start_paused = true)]
async fn nothing_wakes_while_idle_and_a_view_is_published_on_the_minute_only_while_counting() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::starting("2026-11-28T11:00:00+01:00");
    let r = start(dir.path(), &clock, shell(), Values::new()).await;
    let before = r.published();
    for _ in 0..4 {
        pass(60).await;
    }
    assert!(
        r.published() >= before + 2,
        "a minute's republish while counting: {} then {}",
        before,
        r.published()
    );
    r.fake.stage("dimmed", json!([]));
    settle().await;
    let idle = r.published();
    for _ in 0..12 {
        pass(300).await;
    }
    assert_eq!(r.published(), idle, "an hour idle: not one publish (Ma)");
    // The churn of svc.workspaces (a window opens, a workspace switches) is not a change of focus.
    r.fake.stage("active", json!([]));
    settle().await;
    let n = r.published();
    r.fake.focus("firefox", false);
    settle().await;
    assert_eq!(r.published(), n, "the same focus again wakes nothing");
}

#[tokio::test(start_paused = true)]
async fn the_history_outlives_a_restart_is_private_exports_and_forgets() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::starting("2026-11-28T14:00:00+01:00");
    let r = start(dir.path(), &clock, shell(), Values::new()).await;
    pass(120).await;
    r.fake.focus("org.gnome.Nautilus", false);
    pass(60).await;
    r.stop().await;
    let file = dir.path().join("history/2026-11.json");
    assert!(file.exists(), "the stop writes what was counted");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    let r = start(dir.path(), &clock, shell(), Values::new()).await;
    assert_eq!(r.ms("firefox"), 120_000, "read back after the restart");
    assert_eq!(r.ms("org.gnome.Nautilus"), 60_000);
    let out = r
        .act("screentime.export", json!({"format": "csv"}))
        .await
        .unwrap()
        .unwrap();
    let csv = std::fs::read_to_string(out["path"].as_str().unwrap()).unwrap();
    assert!(csv.contains("2026-11-28,app:firefox,120"), "{csv}");
    assert!(csv.contains("2026-11-28,first_use,14:00"), "{csv}");
    let json_out = r
        .act("screentime.export", json!({"format": "json"}))
        .await
        .unwrap()
        .unwrap();
    assert!(
        std::fs::read_to_string(json_out["path"].as_str().unwrap())
            .unwrap()
            .contains("\"apps\"")
    );
    r.act("screentime.forget", json!({"app": "org.gnome.Nautilus"}))
        .await
        .unwrap();
    assert_eq!(r.ms("org.gnome.Nautilus"), 0);
    assert!(r.doc()["today"]["total_ms"].as_u64().unwrap() >= 120_000);
    r.act("screentime.forget", json!({})).await.unwrap();
    assert!(
        r.doc()["history"]["days"].as_u64().unwrap() <= 1,
        "at most the day being counted now"
    );
    assert!(r.doc()["today"]["total_ms"].as_u64().unwrap() < 5_000);
}

#[tokio::test(start_paused = true)]
async fn a_limit_is_said_at_its_moment_once_more_after_fifteen_minutes_and_never_while_idle() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::starting("2026-11-28T15:00:00+01:00");
    let limits = json!([{"app": "firefox", "minutes": 5}]);
    let r = start(dir.path(), &clock, shell(), values(&[("limits", limits)])).await;
    pass(240).await;
    assert!(r.server.shown().is_empty(), "{:?}", r.server.shown());
    // Idle at 4 min (the four minutes before were without input: back to nothing) — never said while idle.
    r.fake.stage("dimmed", json!([]));
    pass(600).await;
    assert!(r.server.shown().is_empty(), "nothing while idle");
    r.fake.stage("active", json!([]));
    settle().await;
    pass(240).await;
    assert!(r.server.shown().is_empty());
    pass(60).await;
    let shown = r.server.shown();
    assert_eq!(shown.len(), 1, "said once the limit is reached");
    assert_eq!(shown[0].summary, "Firefox: 5 min today");
    assert_eq!(shown[0].actions[0].0, "more");
    r.server.press(1, "more");
    settle().await;
    pass(14 * 60).await;
    assert_eq!(r.server.shown().len(), 1);
    pass(60).await;
    assert_eq!(r.server.shown().len(), 2, "15 more minutes, then once more");
    r.server.press(2, "ok");
    pass(3600).await;
    assert_eq!(r.server.shown().len(), 2, "OK ends it for the day");
    // Another app is not held to Firefox's limit.
    r.fake.focus("foot", false);
    pass(3600).await;
    assert_eq!(r.server.shown().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn sharing_and_privacy_hide_the_names_everywhere_and_pause_stops_the_count() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::starting("2026-11-28T16:00:00+01:00");
    let r = start(dir.path(), &clock, shell(), Values::new()).await;
    pass(120).await;
    assert_eq!(r.launcher("firefox").len(), 1);
    assert_eq!(r.launcher("screen time")[0].action, "screentime.show");
    r.fake.focus("firefox", true);
    settle().await;
    let d = r.doc();
    assert_eq!(d["hidden"], "sharing");
    assert!(d.get("app").is_none());
    assert_eq!(d["today"]["apps"], json!([]));
    assert_eq!(d["week"]["top"], json!([]));
    assert!(
        r.launcher("firefox").is_empty(),
        "no names in the launcher either"
    );
    r.fake.focus("firefox", false);
    settle().await;
    assert!(r.doc().get("hidden").is_none());
    r.act("screentime.privacy", json!({"on": true}))
        .await
        .unwrap();
    assert_eq!(r.doc()["hidden"], "manual");
    r.act("screentime.privacy", json!({})).await.unwrap();
    assert!(r.doc().get("hidden").is_none());
    // Pause: nothing counts until resumed, and the state survives a restart.
    let total = r.doc()["today"]["total_ms"].as_u64().unwrap();
    r.act("screentime.pause", json!({"on": true}))
        .await
        .unwrap();
    pass(600).await;
    assert_eq!(r.doc()["state"], "paused");
    assert_eq!(r.doc()["today"]["total_ms"].as_u64().unwrap(), total);
    r.stop().await;
    let r = start(dir.path(), &clock, shell(), Values::new()).await;
    assert_eq!(r.doc()["state"], "paused");
    r.act("screentime.pause", json!({})).await.unwrap();
    pass(60).await;
    assert_eq!(r.doc()["state"], "counting");
    // A private app counts without its name.
    r.values
        .send_replace(values(&[("private", json!(["firefox"]))]));
    settle().await;
    pass(120).await;
    let d = r.doc();
    assert_eq!(d["private_now"], true);
    assert!(d["today"]["private_ms"].as_u64().unwrap() >= 60_000);
}

#[tokio::test(start_paused = true)]
async fn the_actions_open_the_panel_browse_the_days_and_weeks_and_write_limits() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::starting("2026-11-28T17:00:00+01:00");
    let r = start(dir.path(), &clock, shell(), Values::new()).await;
    pass(300).await;
    r.act("screentime.show", json!({"tab": "week"}))
        .await
        .unwrap();
    assert_eq!(
        r.fake.calls("mod.panel.open"),
        [json!({"id": "screentime", "panel": "screentime"})]
    );
    assert_eq!(r.doc()["view"]["tab"], "week");
    assert_eq!(r.doc()["view"]["seq"], 1);
    // Open already: the panel turns to the tab asked for and stays open.
    r.fake
        .doc("runtime.ui", json!({"panel": "mod:screentime:screentime"}));
    r.act("screentime.show", json!({"tab": "day"}))
        .await
        .unwrap();
    assert_eq!(r.fake.calls("mod.panel.open").len(), 1);
    assert_eq!(r.doc()["view"]["seq"], 2);
    let day = r
        .act("screentime.day", json!({"date": "2026-11-28"}))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(day["day"]["apps"][0]["app"], "firefox");
    let empty = r
        .act("screentime.day", json!({"date": "2026-11-01"}))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(empty["day"]["total_ms"], 0);
    assert!(
        r.act("screentime.day", json!({"date": "yesterday"}))
            .await
            .is_err()
    );
    let w = r
        .act("screentime.week", json!({"offset": -1}))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (w["week"]["from"].as_str(), w["week"]["to"].as_str()),
        (Some("2026-11-16"), Some("2026-11-22"))
    );
    let now = r.doc()["week"].clone();
    assert_eq!(now["from"], "2026-11-23");
    assert_eq!(now["days"].as_array().unwrap().len(), 7);
    assert_eq!(now["days"][6]["future"], true, "Sunday is still to come");
    assert_eq!(now["top"], json!(["firefox"]));
    r.act("screentime.limit", json!({"app": "firefox", "minutes": 90}))
        .await
        .unwrap();
    r.act("screentime.limit", json!({"minutes": 180}))
        .await
        .unwrap();
    assert_eq!(
        r.fake.calls("setting limits"),
        [json!([{"app": "firefox", "minutes": 90}])]
    );
    assert_eq!(r.fake.calls("setting daily_limit"), [json!(180)]);
    let d = r.doc();
    assert!(d["uptime"]["boot_ms"].as_i64() < d["uptime"]["session_ms"].as_i64());
    assert!(d["uptime"]["session_ms"].as_i64() < d["at_ms"].as_i64());
}
