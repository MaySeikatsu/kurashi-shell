//! Timer and pomodoro native mod (K73; docs/ux/timer.md; card W43-timer). Linked into kurashid by `native::linked()`; its
//! manifest and QML live in `mods/timer/`. It registers what that manifest's `provides` lists: the document `mod.timer`,
//! the actions `timer.*`, the deadline job (one daemon timer, the earliest end) and the island face. The views are QML:
//! they read the document and send the actions, and they interpolate from `ends_at_ms`.

pub mod actions;
pub mod family;
mod job;
pub mod model;
mod service;
pub mod settings;
pub mod shared;
pub mod store;

use std::path::PathBuf;

pub use kurashi_mod_kit::notify;

/// The timer's daemon-side strings (K153: the catalogue reader is the kit's).
pub mod texts {
    pub use kurashi_mod_kit::texts::{Texts, i18n_root, locale_from_env};
    pub const FILE: &str = "mod-timer.toml";
}
use std::sync::Arc;

use kurashi_mod_api::{FaceSpec, ModCtx, ModError, NativeMod};

pub use model::State;
pub use settings::Cfg;

use shared::{Clock, Family, Shared};

/// The timer mod. `new()` is what the daemon links; `with` is for the tests (a state file, a clock, a notifier).
#[derive(Clone)]
pub struct TimerMod {
    state_path: Option<PathBuf>,
    clock: Clock,
    notifier: Arc<dyn notify::Notifier>,
    texts: Option<texts::Texts>,
}

impl TimerMod {
    pub fn new() -> Self {
        Self {
            state_path: None,
            clock: shared::system_clock(),
            notifier: Arc::new(notify::DbusNotifier::new("alarm-symbolic")),
            texts: None,
        }
    }

    pub fn with(
        state_path: PathBuf,
        clock: Clock,
        notifier: Arc<dyn notify::Notifier>,
        texts: texts::Texts,
    ) -> Self {
        Self {
            state_path: Some(state_path),
            clock,
            notifier,
            texts: Some(texts),
        }
    }
}

impl Default for TimerMod {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeMod for TimerMod {
    fn id(&self) -> &'static str {
        "timer"
    }

    fn enable(&self, ctx: &mut ModCtx) -> Result<(), ModError> {
        let face = ctx.face("timer", FaceSpec::RELEVANCE)?;
        // W103: the time family — the frame's edge (a session, the workday's arc) and a focus's do-not-disturb.
        let family = Family {
            session: ctx.ambient("session")?,
            day: ctx.ambient("day")?,
            quiet: ctx.quiet("focus")?,
        };
        let settings = ctx.settings().clone();
        let cfg = Cfg::read(&settings);
        let path = self.state_path.clone().unwrap_or_else(store::default_path);
        let texts = self
            .texts
            .clone()
            .unwrap_or_else(|| texts::Texts::from_env(texts::FILE));
        let loaded = store::load(&path);
        let shared = Arc::new(Shared::new(
            path,
            self.clock.clone(),
            texts,
            self.notifier.clone(),
            Some(face),
            Some(family),
            loaded,
        ));
        // The ends that passed while the daemon was down are reconciled now; the job announces them once it runs.
        shared.tick(&cfg);
        let initial = shared.document(&cfg);

        let s = shared.clone();
        ctx.service("timer", initial, move |publish, settings| {
            service::run(s.clone(), publish, settings)
        })?;

        macro_rules! act {
            ($id:literal, $label:literal, $f:path) => {{
                let s = shared.clone();
                let settings = settings.clone();
                ctx.action($id, $label, move |args| {
                    let r = $f(&s, &settings, &args);
                    async move { r }
                })?;
            }};
        }
        act!("timer.start", "mod-timer.action.start", actions::start);
        act!(
            "timer.pomodoro.start",
            "mod-timer.action.pomodoro",
            actions::pomodoro_start
        );
        act!("timer.focus", "mod-timer.action.focus", actions::focus);
        act!("timer.pause", "mod-timer.action.pause", actions::pause);
        act!("timer.resume", "mod-timer.action.resume", actions::resume);
        act!("timer.add", "mod-timer.action.add", actions::add);
        act!("timer.skip", "mod-timer.action.next", actions::skip);
        act!("timer.stop", "mod-timer.action.stop", actions::stop);
        act!(
            "timer.stop_all",
            "mod-timer.action.stop_all",
            actions::stop_all
        );

        let s = shared.clone();
        // No gate (row 500, done): the deadline lives while the mod is on, with no view open and no setting to switch it off.
        ctx.background("deadline", "mods.running.timer", "", move |job| {
            let s = s.clone();
            async move { job::run(s, job).await }
        })?;
        Ok(())
    }
}
