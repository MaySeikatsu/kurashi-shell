//! Health, a native mod (K168; docs/ux/health.md). The body's figures where the user works: live heart rate, last night,
//! today's stress and energy, the last run, the trends; a morning brief, breaks that fit the day, a guided breath, a walk
//! and a wind-down; the week and the patterns only a desktop can count. Garmin's Personal API is its first source (built,
//! its answers' shapes unverified until a real account is tried, I618); the demo source makes every part work, marked as
//! demo data everywhere.
//!
//! Linked into kurashid by `native::linked()`; the manifest and the QML live in `mods/health/`. It registers what the
//! manifest's `provides` lists: the documents `mod.health` and `mod.health.live`, the actions `health.*`, the jobs
//! `live` and `watch`, the island face and the launcher provider. The views are QML and read the documents.

pub mod actions;
pub mod demo;
pub mod doc;
pub mod garmin;
pub mod history;
pub mod insights;
pub mod jobs;
pub mod model;
pub mod nudges;
pub mod settings;
pub mod shared;
pub mod source;
pub mod time;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use kurashi_mod_api::{FaceSpec, LauncherSpec, ModCtx, ModError, NativeMod, Publish, Settings};
use kurashi_mod_kit::http::{Http, Ureq};
use kurashi_mod_kit::notify::{DbusNotifier, Notifier};
use kurashi_mod_kit::secret::{SecretTool, Secrets};
use kurashi_mod_kit::texts::Texts;
use serde_json::Value;

pub use settings::Cfg;
pub use shared::Shared;
pub use time::Clock;

/// The daemon-side strings (notifications, launcher rows).
pub const TEXTS: &str = "mod-health.toml";

#[derive(Clone)]
pub struct HealthMod {
    data_dir: Option<PathBuf>,
    state_file: Option<PathBuf>,
    clock: Clock,
    notifier: Arc<dyn Notifier>,
    texts: Option<Texts>,
    http: Arc<dyn Http>,
    secrets: Arc<dyn Secrets>,
    garmin_base: String,
}

impl HealthMod {
    pub fn new() -> Self {
        Self {
            data_dir: None,
            state_file: None,
            clock: Clock::system(),
            notifier: Arc::new(DbusNotifier::new("emblem-favorite-symbolic")),
            texts: None,
            http: Arc::new(Ureq::named("kurashi-mod-health")),
            secrets: Arc::new(SecretTool::default()),
            garmin_base: garmin::BASE_URL.into(),
        }
    }

    /// For the tests: the data folder, the state file, a clock and a notifier of their own. Garmin is unreachable and
    /// the keyring empty until [`HealthMod::with_garmin`] gives fakes of the test's own.
    pub fn with(dir: PathBuf, clock: Clock, notifier: Arc<dyn Notifier>, texts: Texts) -> Self {
        Self {
            state_file: Some(dir.join("state.json")),
            data_dir: Some(dir),
            clock,
            notifier,
            texts: Some(texts),
            http: Arc::new(garmin::Unreachable),
            secrets: Arc::new(garmin::EmptyKeyring),
            garmin_base: "https://garmin.invalid".into(),
        }
    }

    /// For the tests: Garmin's transport, the keyring and the API's address.
    pub fn with_garmin(
        mut self,
        http: Arc<dyn Http>,
        secrets: Arc<dyn Secrets>,
        base: &str,
    ) -> Self {
        self.http = http;
        self.secrets = secrets;
        self.garmin_base = base.into();
        self
    }
}

impl Default for HealthMod {
    fn default() -> Self {
        Self::new()
    }
}

fn state_file() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")
        });
    base.join("kurashi").join("health.json")
}

/// `mod.health`: fetches when due while a view watches it, publishes on every change.
async fn run_doc(s: Arc<Shared>, publish: Publish, mut settings: Settings) {
    let mut version = s.subscribe();
    let mut last = Value::Null;
    loop {
        let cfg = Cfg::read(&settings);
        if s.sync_due(&cfg) {
            s.sync(&cfg).await;
        }
        let doc = s.document(&cfg);
        if doc != last {
            publish(doc.clone());
            last = doc;
        }
        let now = s.clock.now_ms();
        let mut wait = (s.next_sync_ms(&cfg) - now).max(1000) as u64;
        if let Some(pace) = s.backfill_pace(&cfg) {
            wait = wait.min(pace);
            // The backfill's next step is a fetch whatever the refresh says.
            if wait == pace {
                s.lock().last_sync_ms = 0;
            }
        }
        tokio::select! {
            changed = version.changed() => if changed.is_err() { return },
            changed = settings.changed() => if !changed { return },
            () = tokio::time::sleep(Duration::from_millis(wait)) => {}
        }
    }
}

/// `mod.health.live`: publishes on every change of what moves.
async fn run_live(s: Arc<Shared>, publish: Publish, mut settings: Settings) {
    let mut version = s.subscribe_live();
    let mut last = Value::Null;
    loop {
        let cfg = Cfg::read(&settings);
        let doc = s.live_document(&cfg);
        if doc != last {
            publish(doc.clone());
            last = doc;
        }
        tokio::select! {
            changed = version.changed() => if changed.is_err() { return },
            changed = settings.changed() => if !changed { return },
        }
    }
}

impl NativeMod for HealthMod {
    fn id(&self) -> &'static str {
        "health"
    }

    fn enable(&self, ctx: &mut ModCtx) -> Result<(), ModError> {
        let face = ctx.face("health", FaceSpec::RELEVANCE)?;
        let settings = ctx.settings().clone();
        let cfg = Cfg::read(&settings);
        let texts = self.texts.clone().unwrap_or_else(|| Texts::from_env(TEXTS));
        let mut shared = Shared::new(
            self.clock.clone(),
            self.data_dir.clone().unwrap_or_else(history::default_dir),
            self.state_file.clone().unwrap_or_else(state_file),
            texts,
            self.notifier.clone(),
            Some(face),
            garmin::Garmin::new(
                &self.garmin_base,
                self.http.clone(),
                self.secrets.clone(),
                self.clock.clone(),
            ),
        );
        shared.export_to = self.data_dir.as_ref().map(|d| d.join("export"));
        let shared = Arc::new(shared);
        // The source's history is opened now; the first fetch waits for a view or a nudge (Ma).
        let _ = shared.sync_due(&cfg);
        let initial = shared.document(&cfg);
        let initial_live = shared.live_document(&cfg);

        let s = shared.clone();
        ctx.service("health", initial, move |publish, settings| {
            run_doc(s.clone(), publish, settings)
        })?;
        let s = shared.clone();
        ctx.service("health.live", initial_live, move |publish, settings| {
            run_live(s.clone(), publish, settings)
        })?;

        let uses = actions::Uses {
            panel: ctx.calls("mod.panel.open")?,
            timer: ctx.calls("timer.start")?,
            nightlight: ctx.calls("nightlight.toggle")?,
            ai: ctx.calls("ai.ask")?,
            ai_doc: ctx.follow("mod.ai")?,
            weather: ctx.follow("mod.weather")?,
            calendar: ctx.follow("mod.calendar")?,
            writer: ctx.settings_writer(),
        };
        actions::register(ctx, &shared, Arc::new(uses))?;

        let s = shared.clone();
        ctx.background("live", "mods.running.health.live", "", move |job| {
            let s = s.clone();
            async move { jobs::live(s, job).await }
        })?;
        let watch_uses = jobs::Uses {
            idle: ctx.follow("svc.idle")?,
            lock: ctx.follow("runtime.lock")?,
            notes: ctx.follow("svc.notifications")?,
            night: ctx.follow("svc.nightlight")?,
            workspaces: ctx.follow("svc.workspaces")?,
            calendar: ctx.follow("mod.calendar")?,
            weather: ctx.follow("mod.weather")?,
            timer: ctx.calls("timer.start")?,
            nightlight: ctx.calls("nightlight.toggle")?,
        };
        let s = shared.clone();
        ctx.background("watch", "mods.running.health.watch", "", move |job| {
            let s = s.clone();
            let uses = watch_uses.clone();
            async move { jobs::watch(s, job, uses).await }
        })?;

        let s = shared.clone();
        let words = shared.texts.clone();
        ctx.launcher(
            "health",
            LauncherSpec {
                prefix: Arc::new(|| None),
                query: Arc::new(move |q| actions::launcher_rows(&s, &words, q)),
            },
        )?;
        Ok(())
    }
}
