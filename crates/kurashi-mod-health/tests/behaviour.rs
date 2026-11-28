//! The health mod as the daemon runs it (K168): enabled through `ModCtx` with the manifest's provides and uses, its
//! documents read through the registered services, its jobs running on a paused clock, the shell's documents (idle,
//! lock, do not disturb, night light, calendar, weather, the AI mod) fed by the test, the notification server and the
//! other mods' actions recorded. The demo source gives the data.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kurashi_mod_api::{
    ActionError, BoxFuture, FaceUpdate, Hooks, Job, JobCtx, ModCtx, NativeMod, Registration,
    Settings, SettingsError, Values,
};
use kurashi_mod_health::{Clock, HealthMod};
use kurashi_mod_kit::http::{Http, HttpError, Lines, Request};
use kurashi_mod_kit::notify::Recorder as Server;
use kurashi_mod_kit::secret::{MemoryKeyring, Secrets};
use kurashi_mod_kit::texts::{Texts, i18n_root};
use serde_json::{Value, json};
use tokio::sync::watch;

/// The shell around the mod: its documents (a sender each) and the actions the mod calls.
struct Shell {
    docs: Mutex<BTreeMap<String, watch::Sender<Value>>>,
    calls: Mutex<Vec<(String, Value)>>,
    faces: Mutex<Vec<FaceUpdate>>,
}

impl Shell {
    fn new() -> Arc<Self> {
        let s = Arc::new(Shell {
            docs: Mutex::default(),
            calls: Mutex::default(),
            faces: Mutex::default(),
        });
        s.set(
            "svc.idle",
            json!({"enabled": true, "stage": "active", "inhibitors": []}),
        );
        s.set("runtime.lock", json!({"locked": false}));
        s.set("svc.notifications", json!({"dnd": false}));
        s.set(
            "svc.nightlight",
            json!({"available": true, "enabled": false}),
        );
        s.set("svc.workspaces", json!({"outputs": {}, "sharing": false}));
        s.set("mod.calendar", json!({"available": false}));
        s.set("mod.weather", json!({"available": false}));
        s.set("mod.ai", json!({"available": false}));
        s
    }
    fn sender(&self, doc: &str) -> watch::Sender<Value> {
        self.docs
            .lock()
            .unwrap()
            .entry(doc.into())
            .or_insert_with(|| watch::channel(json!({"available": false})).0)
            .clone()
    }
    fn set(&self, doc: &str, v: Value) {
        self.sender(doc).send_replace(v);
    }
    fn calls(&self, action: &str) -> Vec<Value> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(a, _)| a == action)
            .map(|(_, v)| v.clone())
            .collect()
    }
    fn face_up(&self) -> bool {
        matches!(
            self.faces.lock().unwrap().last(),
            Some(FaceUpdate::Raise { .. })
        )
    }
}

impl Hooks for Shell {
    fn face(&self, _face: &str, update: FaceUpdate) {
        self.faces.lock().unwrap().push(update);
    }
    fn choices_changed(&self, _source: &str) {}
    fn follow(&self, doc: &str) -> watch::Receiver<Value> {
        self.sender(doc).subscribe()
    }
    fn call(&self, action: &str, args: Value) -> BoxFuture<Result<Option<Value>, ActionError>> {
        self.calls.lock().unwrap().push((action.into(), args));
        Box::pin(async { Ok(None) })
    }
    fn set_setting(&self, key: &str, value: Value) -> Result<(), SettingsError> {
        self.calls
            .lock()
            .unwrap()
            .push((format!("set {key}"), value));
        Ok(())
    }
}

struct Enabled {
    regs: Vec<Registration>,
    jobs: Vec<Job>,
    settings: Settings,
    feed: watch::Sender<Values>,
    _tasks: Vec<tokio::task::JoinHandle<()>>,
}

impl Enabled {
    async fn action(&self, id: &str, args: Value) -> Result<Option<Value>, ActionError> {
        let handler = Registration::action(&self.regs, id)
            .unwrap_or_else(|| panic!("action {id} is registered"));
        handler(args).await
    }

    async fn doc(&self, id: &str) -> Value {
        let run = Registration::service(&self.regs, id).expect("the document is registered");
        let last = Arc::new(Mutex::new(Value::Null));
        let slot = last.clone();
        let publish: kurashi_mod_api::Publish = Arc::new(move |v| *slot.lock().unwrap() = v);
        let task = tokio::spawn(run(publish, self.settings.clone()));
        settle().await;
        task.abort();
        last.lock().unwrap().clone()
    }

    fn launcher(&self, q: &str) -> Vec<kurashi_mod_api::LauncherRow> {
        self.regs
            .iter()
            .find_map(|r| match r {
                Registration::Launcher { spec, .. } => Some((spec.query)(q)),
                _ => None,
            })
            .expect("the launcher provider is registered")
    }
}

/// Lets the jobs and services run until they wait.
/// (A job may wait up to 3 s for another mod's document to come; the clock is paused, so this costs nothing.)
async fn settle() {
    for _ in 0..20 {
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

fn manifest_list(key: &str) -> Vec<String> {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../mods/health/mod.toml"
    ))
    .unwrap();
    let doc: toml_lite::Doc = toml_lite::parse(&text);
    doc.list(key)
}

/// A tiny reader for the manifest's two top-level string lists (the crate has no TOML dependency of its own).
mod toml_lite {
    pub struct Doc(String);
    pub fn parse(s: &str) -> Doc {
        Doc(s.to_string())
    }
    impl Doc {
        pub fn list(&self, key: &str) -> Vec<String> {
            let start = self
                .0
                .find(&format!("\n{key} = ["))
                .expect("the list is in the manifest");
            let rest = &self.0[start..];
            let end = rest.find("\n]").expect("the list ends");
            rest[..end]
                .lines()
                .skip(1)
                .filter_map(|l| {
                    l.trim()
                        .strip_prefix('"')
                        .and_then(|l| l.split('"').next())
                        .map(String::from)
                })
                .collect()
        }
    }
}

fn enable(
    dir: &std::path::Path,
    clock: &Clock,
    server: &Arc<Server>,
    shell: &Arc<Shell>,
    values: Values,
) -> Enabled {
    enable_with(dir, clock, server, shell, values, None)
}

fn enable_with(
    dir: &std::path::Path,
    clock: &Clock,
    server: &Arc<Server>,
    shell: &Arc<Shell>,
    values: Values,
    garmin: Option<(Arc<dyn Http>, Arc<dyn Secrets>)>,
) -> Enabled {
    let mut module = HealthMod::with(
        dir.to_path_buf(),
        clock.clone(),
        server.clone(),
        Texts::load(&i18n_root(), "en", kurashi_mod_health::TEXTS),
    );
    if let Some((http, secrets)) = garmin {
        module = module.with_garmin(http, secrets, "https://garmin.test");
    }
    let (feed, rx) = watch::channel(values);
    let settings = Settings::new(rx);
    let mut ctx =
        ModCtx::new(&manifest_list("provides"), settings.clone(), shell.clone()).with_uses(&uses());
    module.enable(&mut ctx).expect("the mod enables");
    let jobs = ctx.take_jobs();
    let regs = ctx.finish().expect("nothing is left behind");
    let tasks = jobs
        .iter()
        .map(|j| {
            let ctx = JobCtx::with_active(settings.clone(), Arc::new(|_| {}));
            tokio::spawn((j.run)(ctx))
        })
        .collect();
    Enabled {
        regs,
        jobs,
        settings,
        feed,
        _tasks: tasks,
    }
}

/// The manifest's uses and the base set every mod may use (as `kurashid::native` passes them).
fn uses() -> Vec<String> {
    let mut u = manifest_list("uses");
    u.extend(
        ["mod.panel.open", "settings.open", "ui.close", "ui.keep"].map(|a| format!("action:{a}")),
    );
    u
}

fn values(pairs: &[(&str, Value)]) -> Values {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

#[tokio::test(start_paused = true)]
async fn the_first_unlock_of_the_morning_brings_the_brief_once_and_it_goes_when_dismissed() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::fixed("2026-11-26T08:10:00+01:00");
    let (server, shell) = (Arc::new(Server::default()), Shell::new());
    shell.set("runtime.lock", json!({"locked": true}));
    shell.set("mod.weather", json!({"available": true, "units": "metric", "now": {"temp": 6, "code": "cloudy"}, "hours": []}));
    let e = enable(dir.path(), &clock, &server, &shell, values(&[]));
    assert_eq!(e.jobs.len(), 2);
    settle().await;
    assert_eq!(
        e.doc("health.live").await["brief"]["due"],
        false,
        "locked: no brief yet"
    );
    shell.set("runtime.lock", json!({"locked": false}));
    settle().await;
    let live = e.doc("health.live").await;
    assert_eq!(live["brief"]["due"], true, "{live}");
    assert!(live["brief"]["sleep"]["score"].is_u64());
    assert_eq!(live["brief"]["weather"]["code"], "cloudy");
    assert!(shell.face_up(), "the island face is raised for the brief");
    e.action("health.brief.dismiss", json!({})).await.unwrap();
    assert_eq!(e.doc("health.live").await["brief"]["due"], false);
    // A second unlock the same morning brings nothing.
    shell.set("runtime.lock", json!({"locked": true}));
    settle().await;
    shell.set("runtime.lock", json!({"locked": false}));
    settle().await;
    assert_eq!(
        e.doc("health.live").await["brief"]["due"],
        false,
        "once a day"
    );
    let _ = &e.feed;
}

#[tokio::test(start_paused = true)]
async fn a_stressful_meeting_owes_a_break_that_comes_when_it_ends_stays_past_its_toast_and_snoozes()
{
    let dir = tempfile::tempdir().unwrap();
    // A demo weekday with a meeting of an hour or more: the stress in it is high all through.
    let mut date = chrono::NaiveDate::from_ymd_opt(2026, 11, 18).unwrap();
    let (from, to) = loop {
        let blocks = kurashi_mod_health::demo::meetings(date);
        // An hour or longer, and no meeting right after it.
        if let Some(b) = blocks
            .iter()
            .copied()
            .find(|(a, b)| b - a >= 60 && !blocks.iter().any(|(c, _)| *c >= *b && *c < b + 20))
        {
            break b;
        }
        date += chrono::Duration::days(1);
    };
    let at = |m: u16| {
        format!(
            "{}T{:02}:{:02}:00+01:00",
            date.format("%Y-%m-%d"),
            m / 60,
            m % 60
        )
    };
    // In the meeting, late enough for half an hour of high stress to have synced.
    let clock = Clock::fixed(&at(from + 30 + 15 + 12));
    let (server, shell) = (Arc::new(Server::default()), Shell::new());
    let e = enable(
        dir.path(),
        &clock,
        &server,
        &shell,
        values(&[
            ("breaks", json!(true)),
            ("break_stress", json!(40)),
            ("brief", json!(false)),
        ]),
    );
    settle().await;
    if from + 30 + 15 + 12 < to {
        let live = e.doc("health.live").await;
        assert_eq!(
            live["brk"]["waiting"], true,
            "in the meeting it waits: {live}"
        );
        assert!(server.shown().is_empty());
    }
    // The meeting ends: the break comes.
    clock.set(&at(to + 2));
    tokio::time::sleep(Duration::from_secs(61)).await;
    settle().await;
    let shown = server.shown();
    assert_eq!(shown.len(), 1, "one reminder");
    assert_eq!(shown[0].summary, "Time for a break?");
    let keys: Vec<&str> = shown[0].actions.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, ["breathe", "pause", "later", "off"]);
    assert_eq!(e.doc("health.live").await["brk"]["due"], true);
    // The toast runs out: not an answer, the break stays on the Island and no second reminder comes.
    server.close(1);
    tokio::time::sleep(Duration::from_secs(61)).await;
    settle().await;
    assert_eq!(
        e.doc("health.live").await["brk"]["due"],
        true,
        "a closed toast is not an answer"
    );
    assert_eq!(server.shown().len(), 1);
    // "Later" from the Island's card: snoozed an hour.
    e.action("health.break.snooze", json!({"minutes": 60}))
        .await
        .unwrap();
    let live = e.doc("health.live").await;
    assert_eq!(live["brk"]["due"], false);
    assert!(live["brk"]["snoozed_until_ms"].is_i64(), "{live}");
}

#[tokio::test(start_paused = true)]
async fn the_walk_comes_on_a_dry_afternoon_with_few_steps_and_its_button_starts_a_timer() {
    let dir = tempfile::tempdir().unwrap();
    // A Saturday: no meetings in the demo's calendar.
    let clock = Clock::fixed("2026-11-28T15:10:00+01:00");
    let (server, shell) = (Arc::new(Server::default()), Shell::new());
    let hours: Vec<Value> = (15..19)
        .map(|h| json!({"t": format!("2026-11-28T{h}:00"), "pop": 10, "is_day": h < 17}))
        .collect();
    shell.set(
        "mod.weather",
        json!({"available": true, "hours": hours, "now": {"temp": 8, "code": "clear"}}),
    );
    let e = enable(
        dir.path(),
        &clock,
        &server,
        &shell,
        values(&[
            ("walk", json!(true)),
            ("walk_steps", json!(10000)),
            ("brief", json!(false)),
        ]),
    );
    settle().await;
    let shown = server.shown();
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(
        shown[0].body.contains("Dry until 17:00"),
        "{}",
        shown[0].body
    );
    server.press(1, "go");
    settle().await;
    assert_eq!(
        shell.calls("timer.start"),
        [json!({"minutes": 15, "label": "Walk"})]
    );
    assert_eq!(e.doc("health.live").await["walk"]["due"], false);
}

#[tokio::test(start_paused = true)]
async fn the_wind_down_offers_the_warm_light_and_turns_it_on() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::fixed("2026-11-26T22:40:00+01:00");
    let (server, shell) = (Arc::new(Server::default()), Shell::new());
    let _e = enable(
        dir.path(),
        &clock,
        &server,
        &shell,
        values(&[("winddown", json!(true)), ("brief", json!(false))]),
    );
    settle().await;
    let shown = server.shown();
    assert_eq!(shown.len(), 1);
    assert!(shown[0].actions.iter().any(|(k, _)| k == "warm"));
    server.press(1, "warm");
    settle().await;
    assert_eq!(shell.calls("nightlight.toggle"), [json!({"on": true})]);
}

#[tokio::test(start_paused = true)]
async fn a_breath_with_live_heart_rate_ends_on_time_and_keeps_before_and_after() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::fixed("2026-11-26T11:00:00+01:00");
    let (server, shell) = (Arc::new(Server::default()), Shell::new());
    let e = enable(
        dir.path(),
        &clock,
        &server,
        &shell,
        values(&[("brief", json!(false))]),
    );
    e.action("health.live", json!({"on": true})).await.unwrap();
    // Some beats first.
    for _ in 0..5 {
        clock.advance(chrono::Duration::seconds(1));
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    let live = e.doc("health.live").await;
    assert_eq!(live["live"]["state"], "on", "{live}");
    e.action(
        "health.breath.start",
        json!({"pattern": "box", "rounds": 2}),
    )
    .await
    .unwrap();
    let live = e.doc("health.live").await;
    assert_eq!(live["breath"]["active"], true);
    assert!(shell.face_up());
    for _ in 0..34 {
        clock.advance(chrono::Duration::seconds(1));
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    settle().await;
    let live = e.doc("health.live").await;
    assert_eq!(live["breath"]["active"], false, "{live}");
    assert!(live["breath"]["last"]["hr_from"].is_u64() && live["breath"]["last"]["hr_to"].is_u64());
    e.action("health.live", json!({"on": false})).await.unwrap();
    settle().await;
    assert_eq!(e.doc("health.live").await["live"]["state"], "off");
}

#[tokio::test(start_paused = true)]
async fn the_launcher_answers_and_hides_with_the_figures() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::fixed("2026-11-26T11:00:00+01:00");
    let (server, shell) = (Arc::new(Server::default()), Shell::new());
    let e = enable(
        dir.path(),
        &clock,
        &server,
        &shell,
        values(&[("brief", json!(false))]),
    );
    e.action("health.refresh", json!({})).await.unwrap();
    let rows = e.launcher("sleep");
    assert_eq!(rows.len(), 1);
    assert!(rows[0].name.starts_with("Sleep "), "{}", rows[0].name);
    assert!(rows[0].sub.ends_with("demo data"));
    assert_eq!(rows[0].action, "health.show");
    assert!(e.launcher("zz").is_empty());
    e.action("health.privacy", json!({"on": true}))
        .await
        .unwrap();
    assert!(
        e.launcher("sleep").is_empty(),
        "hidden figures stay out of the launcher too"
    );
    assert_eq!(e.doc("health.live").await["privacy"]["hidden"], true);
}

#[tokio::test(start_paused = true)]
async fn asking_needs_a_local_model_and_sends_the_week_not_the_raw_data() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::fixed("2026-11-26T11:00:00+01:00");
    let (server, shell) = (Arc::new(Server::default()), Shell::new());
    let e = enable(
        dir.path(),
        &clock,
        &server,
        &shell,
        values(&[("brief", json!(false))]),
    );
    e.action("health.refresh", json!({})).await.unwrap();
    let refused = |r: Result<Option<Value>, ActionError>| match r {
        Err(ActionError::Unavailable(k)) | Err(ActionError::Invalid(k)) => k,
        other => panic!("refused, not {other:?}"),
    };
    assert_eq!(
        refused(e.action("health.ask", json!({"text": "why?"})).await),
        "mod-health.ask.no_ai"
    );
    shell.set(
        "mod.ai",
        json!({"available": true, "provider": {"id": "openai", "local": false}}),
    );
    assert_eq!(
        refused(e.action("health.ask", json!({"text": "why?"})).await),
        "mod-health.ask.cloud"
    );
    shell.set(
        "mod.ai",
        json!({"available": true, "provider": {"id": "ollama", "local": true}}),
    );
    e.action("health.ask", json!({"text": "Why was Tuesday hard?"}))
        .await
        .unwrap();
    let asked = shell.calls("ai.ask");
    assert_eq!(asked.len(), 1);
    let text = asked[0]["text"].as_str().unwrap();
    assert!(text.ends_with("My question: Why was Tuesday hard?"));
    assert!(
        text.contains("sleep_score") && !text.contains("stages"),
        "the week's figures only"
    );
    assert_eq!(
        shell.calls("mod.panel.open"),
        [json!({"id": "ai", "panel": "ai"})]
    );
}

#[tokio::test(start_paused = true)]
async fn the_export_is_private_and_forget_removes_everything() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::fixed("2026-11-26T11:00:00+01:00");
    let (server, shell) = (Arc::new(Server::default()), Shell::new());
    let e = enable(
        dir.path(),
        &clock,
        &server,
        &shell,
        values(&[("brief", json!(false))]),
    );
    e.action("health.refresh", json!({})).await.unwrap();
    let out = e
        .action("health.export", json!({"format": "csv"}))
        .await
        .unwrap()
        .unwrap();
    let path = std::path::PathBuf::from(out["path"].as_str().unwrap());
    assert!(
        path.file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("health-demo-")
    );
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("date,resting_hr,"));
    assert_eq!(text.lines().count(), 367, "a header and a year and today");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    assert!(dir.path().join("history-demo").exists());
    e.action("health.forget", json!({})).await.unwrap();
    assert!(!dir.path().join("history-demo").exists());
}

#[tokio::test(start_paused = true)]
async fn sharing_the_screen_hides_the_figures_and_a_window_change_does_not_wake_anything() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::fixed("2026-11-26T11:00:00+01:00");
    let (server, shell) = (Arc::new(Server::default()), Shell::new());
    let e = enable(
        dir.path(),
        &clock,
        &server,
        &shell,
        values(&[("brief", json!(false))]),
    );
    settle().await;
    let live = e.doc("health.live").await;
    assert_eq!(live["privacy"]["hidden"], false);
    assert_eq!(live["privacy"]["sharing_known"], true);
    shell.set("svc.workspaces", json!({"outputs": {}, "sharing": true}));
    settle().await;
    let live = e.doc("health.live").await;
    assert_eq!(
        (
            live["privacy"]["hidden"].clone(),
            live["privacy"]["reason"].clone()
        ),
        (json!(true), json!("sharing"))
    );
    shell.set("svc.workspaces", json!({"outputs": {}, "sharing": false}));
    settle().await;
    assert_eq!(e.doc("health.live").await["privacy"]["hidden"], false);
    // Off in the settings: sharing shows them.
    e.feed.send_modify(|v| {
        v.insert("hide_when_sharing".into(), json!(false));
    });
    shell.set("svc.workspaces", json!({"outputs": {}, "sharing": true}));
    settle().await;
    assert_eq!(e.doc("health.live").await["privacy"]["hidden"], false);
    // A compositor that cannot tell: said so.
    shell.set("svc.workspaces", json!({"outputs": {}}));
    settle().await;
    assert_eq!(
        e.doc("health.live").await["privacy"]["sharing_known"],
        false
    );
}

/// Garmin as the test plays it: the token for any key, the day's summary, nothing for the other parts.
struct FakeGarmin;

impl Http for FakeGarmin {
    fn fetch(&self, req: Request) -> BoxFuture<Result<String, HttpError>> {
        let url = req.url.clone();
        Box::pin(async move {
            if url.contains("personal-api-key/token") {
                // A JWT that runs out in a day (2026-11-27): only `exp` is read.
                return Ok("eyJhbGciOiJub25lIn0.eyJleHAiOjE3OTk5OTk5OTl9.c2ln".into());
            }
            if url.contains("dailysummaries") {
                return Ok(r#"{"data":[{"totalSteps":5100,"restingHeartRate":54}]}"#.into());
            }
            Err(HttpError::Status {
                code: 404,
                body: String::new(),
                retry_after: None,
            })
        })
    }
    fn stream(&self, _req: Request) -> BoxFuture<Result<Lines, HttpError>> {
        Box::pin(async { Err(HttpError::Offline("no stream".into())) })
    }
}

#[tokio::test(start_paused = true)]
async fn a_garmin_key_goes_to_the_keyring_switches_the_source_and_the_day_comes_from_garmin() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::fixed("2026-11-26T15:00:00+01:00");
    let (server, shell) = (Arc::new(Server::default()), Shell::new());
    let keyring = Arc::new(MemoryKeyring::default());
    let e = enable_with(
        dir.path(),
        &clock,
        &server,
        &shell,
        values(&[]),
        Some((Arc::new(FakeGarmin), keyring.clone())),
    );
    assert!(matches!(
        e.action("health.garmin.key", json!({"key": "  "})).await,
        Err(ActionError::Invalid(k)) if k == "mod-health.garmin.key_empty"
    ));
    let r = e
        .action(
            "health.garmin.key",
            json!({"key": " key-from-garmin-0001 "}),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r, json!({"ok": true, "reason": null}));
    assert_eq!(keyring.key().as_deref(), Some("key-from-garmin-0001"));
    assert_eq!(
        *keyring.stored_with.lock().unwrap(),
        [
            "service",
            "kurashi-health",
            "account",
            "garmin-personal-api"
        ]
    );
    assert_eq!(
        shell.calls("set source"),
        vec![json!("garmin")],
        "the source follows the key"
    );

    // The daemon writes the setting; the feed brings it.
    e.feed.send_replace(values(&[("source", json!("garmin"))]));
    let doc = e.doc("health").await;
    assert_eq!(doc["demo"], false);
    assert_eq!(doc["source"]["id"], "garmin");
    assert_eq!(doc["source"]["state"], "ok", "{}", doc["source"]);
    assert_eq!(doc["source"]["garmin"]["key"], "set");
    assert_eq!(doc["source"]["garmin"]["unverified"], true);
    assert_eq!(doc["source"]["garmin"]["test"]["ok"], true);
    assert_eq!(doc["today"]["date"], "2026-11-26");
    assert_eq!(
        doc["metrics"]["steps"]["v"], 5100,
        "{}",
        doc["metrics"]["steps"]
    );
    assert!(
        !doc.to_string().contains("key-from-garmin-0001"),
        "the key never reaches a view"
    );

    e.action("health.garmin.forget_key", json!({}))
        .await
        .unwrap();
    assert_eq!(keyring.key(), None);
    let doc = e.doc("health").await;
    assert_eq!(doc["source"]["garmin"]["key"], "missing");
    let t = e
        .action("health.garmin.test", json!({}))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(t["reason"], "mod-health.garmin.no_key");
}
