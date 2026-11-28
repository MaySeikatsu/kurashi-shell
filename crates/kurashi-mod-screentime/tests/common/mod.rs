//! The shell around the screen time mod in its tests: the documents it follows (the test moves them), the actions it
//! calls and the settings it writes (recorded), the mod enabled through `ModCtx` with the shipped manifest's provides
//! and uses (read by the daemon's own validator), its job running and its document served to a subscriber — on tokio's
//! paused clock, which the mod's clock follows.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kurashi_mod_api::{
    ActionError, BoxFuture, FaceUpdate, Hooks, JobCtx, ModCtx, NativeMod, Registration, Settings,
    SettingsError, Values,
};
use kurashi_mod_kit::notify::Recorder;
use kurashi_mod_kit::texts::{Texts, i18n_root};
use kurashi_mod_screentime::{Clock, ScreentimeMod, TEXTS};
use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::task::JoinHandle;

#[derive(Default)]
pub struct Fake {
    feeds: Mutex<BTreeMap<String, watch::Sender<Value>>>,
    pub called: Mutex<Vec<(String, Value)>>,
}

impl Fake {
    fn feed(&self, doc: &str) -> watch::Sender<Value> {
        let mut feeds = self.feeds.lock().unwrap();
        feeds
            .entry(doc.to_string())
            .or_insert_with(|| watch::Sender::new(json!({"available": false})))
            .clone()
    }

    /// The shell's document `doc` is now `data`.
    pub fn doc(&self, doc: &str, data: Value) {
        self.feed(doc).send_replace(data);
    }

    /// The idle stage (`active`, `dimmed`, …) with the inhibitors given.
    pub fn stage(&self, stage: &str, inhibitors: Value) {
        self.doc(
            "svc.idle",
            json!({"enabled": true, "stage": stage, "caffeine": false, "inhibitors": inhibitors}),
        );
    }

    pub fn locked(&self, on: bool) {
        self.doc("runtime.lock", json!({"locked": on}));
    }

    /// The windows, the one named focused (none: `""`); `sharing` as niri says it.
    pub fn focus(&self, app: &str, sharing: bool) {
        let windows: Vec<Value> = ["firefox", "foot", "org.gnome.Nautilus"]
            .iter()
            .enumerate()
            .map(|(i, a)| json!({"id": i + 1, "app_id": a, "focused": *a == app, "workspace": 1, "output": "DP-1", "urgent": false}))
            .collect();
        self.doc(
            "svc.workspaces",
            json!({"outputs": {"DP-1": [{"id": 1, "idx": 1, "focused": true, "occupied": true}]}, "windows": windows, "sharing": sharing}),
        );
    }

    pub fn calls(&self, action: &str) -> Vec<Value> {
        let called = self.called.lock().unwrap();
        called
            .iter()
            .filter(|c| c.0 == action)
            .map(|c| c.1.clone())
            .collect()
    }
}

impl Hooks for Fake {
    fn face(&self, _face: &str, _update: FaceUpdate) {}
    fn choices_changed(&self, _source: &str) {}
    fn follow(&self, doc: &str) -> watch::Receiver<Value> {
        self.feed(doc).subscribe()
    }
    fn call(&self, action: &str, args: Value) -> BoxFuture<Result<Option<Value>, ActionError>> {
        self.called.lock().unwrap().push((action.to_string(), args));
        Box::pin(async { Ok(None) })
    }
    fn set_setting(&self, key: &str, value: Value) -> Result<(), SettingsError> {
        self.called
            .lock()
            .unwrap()
            .push((format!("setting {key}"), value));
        Ok(())
    }
}

/// The manifest as the daemon reads it.
pub fn manifest() -> kurashi_mods::Manifest {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods/screentime/mod.toml"),
    )
    .unwrap();
    kurashi_mods::manifest::parse("screentime", &text, &semver::Version::new(0, 7, 0))
        .expect("the manifest is valid")
}

pub struct Running {
    pub fake: Arc<Fake>,
    pub server: Arc<Recorder>,
    pub clock: Clock,
    pub regs: Vec<Registration>,
    pub values: watch::Sender<Values>,
    pub settings: Settings,
    pub job: Option<JoinHandle<()>>,
    /// The document as its subscriber last saw it, and how often it was published.
    pub seen: Arc<Mutex<(Value, usize)>>,
    service: JoinHandle<()>,
}

/// Lets the job and the service run until they wait.
pub async fn settle() {
    for _ in 0..32 {
        tokio::task::yield_now().await;
    }
}

/// Moves the clocks on by `secs` and lets the mod see it.
pub async fn pass(secs: u64) {
    settle().await;
    tokio::time::advance(Duration::from_secs(secs)).await;
    settle().await;
}

/// The shell of a working morning: active, unlocked, Firefox focused, the idle policy's defaults.
pub fn shell() -> Arc<Fake> {
    let f = Arc::new(Fake::default());
    f.stage("active", json!([]));
    f.locked(false);
    f.focus("firefox", false);
    f.doc(
        "config",
        json!({"values": {"idle.enabled": {"value": true}, "idle.dim_after": {"value": 240}, "idle.lock_after": {"value": 300}}}),
    );
    f
}

pub async fn start(dir: &Path, clock: &Clock, fake: Arc<Fake>, values: Values) -> Running {
    let server = Arc::new(Recorder::default());
    let module = ScreentimeMod::with(
        dir.to_path_buf(),
        clock.clone(),
        server.clone(),
        Texts::load(&i18n_root(), "en", TEXTS),
    );
    let m = manifest();
    let provides: Vec<String> = m.provides.iter().map(|p| p.to_string()).collect();
    let uses: Vec<String> = m
        .contract
        .uses
        .iter()
        .map(|u| format!("doc:{}{}", u.id, if u.optional { "?" } else { "" }))
        .chain(
            kurashi_mods::contract::BASE_DOCS
                .iter()
                .map(|d| format!("doc:{d}")),
        )
        .chain(
            kurashi_mods::contract::BASE_ACTIONS
                .iter()
                .map(|a| format!("action:{a}")),
        )
        .collect();
    let (tx, rx) = watch::channel(values);
    let settings = Settings::new(rx);
    let mut ctx = ModCtx::new(&provides, settings.clone(), fake.clone()).with_uses(&uses);
    module.enable(&mut ctx).expect("the mod enables");
    let jobs = ctx.take_jobs();
    let regs = ctx.finish().expect("every registration is declared");
    assert_eq!(jobs.len(), 1, "one job: count");
    let job = tokio::spawn((jobs[0].run)(JobCtx::new(settings.clone())));
    let seen = Arc::new(Mutex::new((Value::Null, 0)));
    let into = seen.clone();
    let run = Registration::service(&regs, "screentime").expect("the document is served");
    let service = tokio::spawn(run(
        Arc::new(move |v| {
            let mut s = into.lock().unwrap();
            *s = (v, s.1 + 1);
        }),
        settings.clone(),
    ));
    settle().await;
    Running {
        fake,
        server,
        clock: clock.clone(),
        regs,
        values: tx,
        settings,
        job: Some(job),
        seen,
        service,
    }
}

impl Running {
    pub fn doc(&self) -> Value {
        self.seen.lock().unwrap().0.clone()
    }

    pub fn published(&self) -> usize {
        self.seen.lock().unwrap().1
    }

    /// Today's ms for `app` in the document.
    pub fn ms(&self, app: &str) -> u64 {
        self.doc()["today"]["apps"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|a| a["app"] == app)
            .and_then(|a| a["ms"].as_u64())
            .unwrap_or(0)
    }

    pub async fn act(&self, id: &str, args: Value) -> Result<Option<Value>, ActionError> {
        let run =
            Registration::action(&self.regs, id).unwrap_or_else(|| panic!("{id} is registered"));
        let out = run(args).await;
        settle().await;
        out
    }

    pub fn launcher(&self, q: &str) -> Vec<kurashi_mod_api::LauncherRow> {
        let spec = self.regs.iter().find_map(|r| match r {
            Registration::Launcher { spec, .. } => Some(spec.clone()),
            _ => None,
        });
        (spec.expect("the launcher provider").query)(q)
    }

    /// The mod switched off: the job ends (what it counted is written), the document's service with it.
    pub async fn stop(mut self) {
        if let Some(job) = self.job.take() {
            job.abort();
            let _ = job.await;
        }
        self.service.abort();
    }
}
