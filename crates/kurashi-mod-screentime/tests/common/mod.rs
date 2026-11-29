//! The shell around the screen time mod in its tests (the mods' harness, `kurashi_testkit::mods`): the documents it
//! follows (the test moves them), the actions it calls and the settings it writes (recorded), the mod enabled with the
//! shipped manifest's provides and uses, its job running and its document served to a subscriber — on tokio's paused
//! clock, which the mod's clock follows.

#![allow(dead_code)]

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use kurashi_mod_api::{ActionError, Values};
use kurashi_mod_kit::notify::Recorder;
use kurashi_mod_kit::texts::{Texts, i18n_root};
use kurashi_mod_screentime::{Clock, ScreentimeMod, TEXTS};
use kurashi_testkit::mods::{Enable, Enabled, Shell, Subscriber};
use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::task::JoinHandle;

/// What screen time reads of the shell, set the way the tests say it.
pub trait Desk {
    /// The idle stage (`active`, `dimmed`, …) with the inhibitors given.
    fn stage(&self, stage: &str, inhibitors: Value);
    fn locked(&self, on: bool);
    /// The windows, the one named focused (none: `""`); `sharing` as niri says it.
    fn focus(&self, app: &str, sharing: bool);
}

impl Desk for Shell {
    fn stage(&self, stage: &str, inhibitors: Value) {
        self.set(
            "svc.idle",
            json!({"enabled": true, "stage": stage, "caffeine": false, "inhibitors": inhibitors}),
        );
    }

    fn locked(&self, on: bool) {
        self.set("runtime.lock", json!({"locked": on}));
    }

    fn focus(&self, app: &str, sharing: bool) {
        let windows: Vec<Value> = ["firefox", "foot", "org.gnome.Nautilus"]
            .iter()
            .enumerate()
            .map(|(i, a)| json!({"id": i + 1, "app_id": a, "focused": *a == app, "workspace": 1, "output": "DP-1", "urgent": false}))
            .collect();
        self.set(
            "svc.workspaces",
            json!({"outputs": {"DP-1": [{"id": 1, "idx": 1, "focused": true, "occupied": true}]}, "windows": windows, "sharing": sharing}),
        );
    }
}

pub struct Running {
    pub fake: Arc<Shell>,
    pub server: Arc<Recorder>,
    pub clock: Clock,
    pub values: watch::Sender<Values>,
    pub job: Option<JoinHandle<()>>,
    e: Enabled,
    /// The document as its subscriber sees it.
    sub: Subscriber,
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
pub fn shell() -> Arc<Shell> {
    let f = Shell::new();
    f.stage("active", json!([]));
    f.locked(false);
    f.focus("firefox", false);
    f.set(
        "config",
        json!({"values": {"idle.enabled": {"value": true}, "idle.dim_after": {"value": 240}, "idle.lock_after": {"value": 300}}}),
    );
    f
}

pub async fn start(dir: &Path, clock: &Clock, fake: Arc<Shell>, values: Values) -> Running {
    let server = Arc::new(Recorder::default());
    let module = ScreentimeMod::with(
        dir.to_path_buf(),
        clock.clone(),
        server.clone(),
        Texts::load(&i18n_root(), "en", TEXTS),
    );
    let e = Enable::new().values(values).shell(&fake).run(&module);
    assert_eq!(e.jobs.len(), 1, "one job: count");
    let job = e.start_job(0);
    let sub = e.subscribe_with("screentime", e.settings.clone());
    settle().await;
    Running {
        fake,
        server,
        clock: clock.clone(),
        values: e.values.clone(),
        job: Some(job),
        e,
        sub,
    }
}

impl Running {
    pub fn doc(&self) -> Value {
        self.sub.last()
    }

    pub fn published(&self) -> usize {
        self.sub.count()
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
        let out = self.e.action(id, args).await;
        settle().await;
        out
    }

    pub fn launcher(&self, q: &str) -> Vec<kurashi_mod_api::LauncherRow> {
        self.e.launcher(q)
    }

    /// The mod switched off: the job ends (what it counted is written), the document's service with it.
    pub async fn stop(mut self) {
        if let Some(job) = self.job.take() {
            job.abort();
            let _ = job.await;
        }
        drop(self.sub);
    }
}
