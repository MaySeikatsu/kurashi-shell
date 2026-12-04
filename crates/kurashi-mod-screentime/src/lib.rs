//! Screen time, a native mod (W104; docs/ux/screen-time.md). How long the screen was in use today and on what — the
//! apps by time, the hours, pickups, first and last use, the week against the last — and how long the machine and the
//! session have been up; gentle limits the user sets. Counted from the shell's own documents (`svc.idle`,
//! `runtime.lock`, `svc.workspaces`, `config`), event-driven; kept in a private history by month (the mod kit's, K153).
//!
//! Linked into kurashid by `native::linked()`; the manifest and the QML live in `mods/screentime/`. It registers what the
//! manifest's `provides` lists: the document `mod.screentime`, the actions `screentime.*`, the job `count` and the
//! launcher provider.

pub mod actions;
pub mod count;
pub mod doc;
pub mod job;
pub mod limits;
pub mod model;
pub mod settings;
pub mod shared;
pub mod uptime;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use kurashi_mod_api::{LauncherSpec, ModCtx, ModError, NativeMod, Publish, Settings};
use kurashi_mod_kit::history::{Months, data_dir, parse_date};
use kurashi_mod_kit::notify::{DbusNotifier, Notifier};
use kurashi_mod_kit::texts::Texts;
use serde_json::Value;

pub use kurashi_mod_kit::clock::Clock;
pub use settings::Cfg;
pub use shared::Shared;

/// The daemon-side strings (the reminders, the launcher's rows).
pub const TEXTS: &str = "mod-screentime.toml";

#[derive(Clone)]
pub struct ScreentimeMod {
    dir: Option<PathBuf>,
    clock: Clock,
    notifier: Arc<dyn Notifier>,
    texts: Option<Texts>,
    uptime: Option<(Option<i64>, Option<i64>)>,
}

impl ScreentimeMod {
    pub fn new() -> Self {
        Self {
            dir: None,
            clock: Clock::system(),
            notifier: Arc::new(DbusNotifier::new("hourglass-symbolic")),
            texts: None,
            uptime: None,
        }
    }

    /// For the tests: a folder for the history, the state and the exports, a clock, a notification server and words
    /// of their own; the uptime as given.
    pub fn with(dir: PathBuf, clock: Clock, notifier: Arc<dyn Notifier>, texts: Texts) -> Self {
        let now = clock.now_ms();
        Self {
            dir: Some(dir),
            clock,
            notifier,
            texts: Some(texts),
            // Booted three days ago, the session two hours ago.
            uptime: Some((Some(now - 3 * 86_400_000), Some(now - 7_200_000))),
        }
    }
}

impl Default for ScreentimeMod {
    fn default() -> Self {
        Self::new()
    }
}

fn state_file() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")
        })
        .join("kurashi")
        .join("screentime.json")
}

/// `mod.screentime`: published on every change, and on each minute boundary while use is counted and a view watches
/// (the running total; the stretch is checkpointed into the history then).
async fn run_doc(s: Arc<Shared>, publish: Publish, mut settings: Settings) {
    let mut version = s.subscribe();
    let mut last = Value::Null;
    loop {
        let cfg = Cfg::read(&settings);
        let (doc, counting) = {
            let mut g = s.lock();
            if g.scene.counting() {
                s.step(&mut g);
            }
            (doc::document(&s, &g, &cfg), g.scene.counting())
        };
        // `at_ms` moves every time: compare without it.
        let mut bare = doc.clone();
        bare["at_ms"] = Value::Null;
        if bare != last {
            publish(doc);
            last = bare;
        }
        let now = s.clock.now_ms();
        let tick = counting.then(|| 60_000 - now.rem_euclid(60_000) as u64 + 50);
        tokio::select! {
            changed = version.changed() => if changed.is_err() { return },
            changed = settings.changed() => if !changed { return },
            () = async { match tick { Some(ms) => tokio::time::sleep(Duration::from_millis(ms)).await, None => std::future::pending().await } } => {}
        }
    }
}

impl NativeMod for ScreentimeMod {
    fn id(&self) -> &'static str {
        "screentime"
    }

    fn enable(&self, ctx: &mut ModCtx) -> Result<(), ModError> {
        let settings = ctx.settings().clone();
        let cfg = Cfg::read(&settings);
        let texts = self.texts.clone().unwrap_or_else(|| Texts::from_env(TEXTS));
        let root = self.dir.clone().unwrap_or_else(|| data_dir("screentime"));
        let history = Months::open(root.join("history"), |d: &model::Day| parse_date(&d.date));
        let state = match &self.dir {
            Some(d) => d.join("state.json"),
            None => state_file(),
        };
        let mut shared = Shared::new(
            self.clock.clone(),
            history,
            state,
            texts,
            self.notifier.clone(),
            self.uptime.unwrap_or_else(uptime::read),
        );
        shared.export_to = self.dir.as_ref().map(|d| d.join("export"));
        let shared = Arc::new(shared);
        let initial = doc::document(&shared, &shared.lock(), &cfg);

        let s = shared.clone();
        ctx.service("screentime", initial, move |publish, settings| {
            run_doc(s.clone(), publish, settings)
        })?;
        let act_uses = actions::Uses {
            panel: ctx.calls("mod.panel.open")?,
            ui: ctx.follow("runtime.ui")?,
            writer: ctx.settings_writer(),
        };
        actions::register(ctx, &shared, act_uses)?;
        let uses = job::Uses {
            idle: ctx.follow("svc.idle")?,
            lock: ctx.follow("runtime.lock")?,
            workspaces: ctx.follow("svc.workspaces")?,
            config: ctx.follow("config")?,
        };
        let s = shared.clone();
        ctx.background("count", "mods.running.screentime.count", "", move |job| {
            job::count(s.clone(), job, uses.clone())
        })?;
        let s = shared.clone();
        let words = shared.texts.clone();
        ctx.launcher(
            "screentime",
            LauncherSpec {
                prefix: Arc::new(|| None),
                query: Arc::new(move |q| actions::launcher_rows(&s, &words, q)),
            },
        )?;
        Ok(())
    }
}
