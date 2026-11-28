//! Anki, a native mod (W101; docs/ux/anki.md). The day's cards reviewed from the bar, the sidebar, a card of its own or
//! the Island — the question, Space, the answer, 1–4 with Anki's own intervals — into the user's real collection, which
//! syncs to AnkiWeb; ruby, cloze and the note type's formatting drawn by the shell (`render`). Around it: the decks and
//! their counts, the streak, Browse and edit, Add, the launcher. It talks to AnkiConnect inside Anki (`connect`), and
//! starts Anki when it is allowed to (`launch`).
//!
//! Linked into kurashid by `native::linked()`; the manifest and the QML live in `mods/anki/`. It registers what the
//! manifest's `provides` lists: the documents `mod.anki` and `mod.anki.review`, the actions `anki.*`, the job `keeper`
//! (closes an Anki the mod started, after a while unused), the island face and the launcher provider.

pub mod actions;
pub mod connect;
pub mod doc;
pub mod launch;
pub mod render;
pub mod review;
pub mod settings;
pub mod shared;
pub mod streak;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use kurashi_mod_api::{
    FaceSpec, JobCtx, LauncherSpec, ModCtx, ModError, NativeMod, Publish, Settings,
};
use kurashi_mod_kit::http::{Http, Ureq};
use kurashi_mod_kit::secret::{SecretTool, Secrets};
use kurashi_mod_kit::texts::Texts;
use serde_json::Value;

pub use settings::{Cfg, Start};
pub use shared::{By, Now, Shared};

/// The daemon-side strings (launcher rows).
pub const TEXTS: &str = "mod-anki.toml";

#[derive(Clone)]
pub struct AnkiMod {
    http: Arc<dyn Http>,
    launch: Arc<dyn launch::Launch>,
    secrets: Arc<dyn Secrets>,
    now: Now,
    cache: Option<PathBuf>,
    texts: Option<Texts>,
}

impl AnkiMod {
    pub fn new() -> Self {
        Self {
            http: Arc::new(Ureq::named("kurashi-mod-anki")),
            launch: Arc::new(launch::System::default()),
            secrets: Arc::new(SecretTool::default()),
            now: shared::system_now(),
            cache: None,
            texts: None,
        }
    }

    /// For the tests: AnkiConnect's transport, the launcher, the keyring, a clock and the cache file of their own.
    pub fn with(
        http: Arc<dyn Http>,
        launch: Arc<dyn launch::Launch>,
        secrets: Arc<dyn Secrets>,
        now: Now,
        cache: PathBuf,
    ) -> Self {
        Self {
            http,
            launch,
            secrets,
            now,
            cache: Some(cache),
            texts: Some(Texts::default()),
        }
    }
}

impl Default for AnkiMod {
    fn default() -> Self {
        Self::new()
    }
}

fn cache_file() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")
        });
    base.join("kurashi").join("anki.json")
}

/// Publishes `doc` when it differs from the last one published.
fn publish_new(publish: &Publish, last: &mut Value, doc: Value) {
    if *last != doc {
        *last = doc;
        publish(last.clone());
    }
}

/// `mod.anki`: Anki read on the first subscriber, after every change and every `refresh` minutes while a view watches.
async fn run_doc(s: Arc<Shared>, publish: Publish, mut settings: Settings) {
    let mut version = s.subscribe();
    let mut last = Value::Null;
    s.load_key().await;
    let mut cfg = Cfg::read(&settings);
    s.refresh(&cfg).await;
    loop {
        publish_new(&publish, &mut last, s.document(&cfg));
        let wait = Duration::from_secs(cfg.refresh_min * 60);
        tokio::select! {
            changed = version.changed() => if changed.is_err() { return },
            changed = settings.changed() => {
                if !changed { return }
                let was = cfg.clone();
                cfg = Cfg::read(&settings);
                if cfg.url != was.url || cfg.deck != was.deck {
                    s.refresh(&cfg).await;
                }
            }
            () = tokio::time::sleep(wait) => s.refresh(&cfg).await,
        }
    }
}

/// `mod.anki.review`: published on every change of the session.
async fn run_review(s: Arc<Shared>, publish: Publish, mut settings: Settings) {
    let mut version = s.subscribe_review();
    let mut last = Value::Null;
    loop {
        let cfg = Cfg::read(&settings);
        publish_new(&publish, &mut last, s.review_document(&cfg));
        tokio::select! {
            changed = version.changed() => if changed.is_err() { return },
            changed = settings.changed() => if !changed { return },
        }
    }
}

/// The keeper: an Anki the mod started is closed (synced first) `close_after` minutes after its last use, no review
/// open. With nothing to close it has no work (I48) and waits for a change.
pub async fn keeper(s: Arc<Shared>, job: JobCtx) {
    let mut version = s.subscribe();
    let mut settings = job.settings().clone();
    loop {
        let cfg = Cfg::read(&settings);
        let deadline = {
            let st = s.lock();
            (st.anki.by == Some(By::Shell)
                && st.anki.state == "ready"
                && cfg.close_after_min > 0
                && st.session.as_ref().is_none_or(|x| x.finished))
            .then(|| st.last_use_ms + cfg.close_after_min as i64 * 60_000)
        };
        job.set_active(deadline.is_some());
        let sleep = match deadline {
            Some(d) => Duration::from_millis((d - (s.now)()).max(0) as u64),
            None => Duration::from_secs(24 * 3600),
        };
        tokio::select! {
            changed = version.changed() => if changed.is_err() { return },
            changed = settings.changed() => if !changed { return },
            () = tokio::time::sleep(sleep) => {
                if deadline.is_some_and(|d| (s.now)() >= d) {
                    let _ = s.close_own(&cfg).await;
                }
            }
        }
    }
}

impl NativeMod for AnkiMod {
    fn id(&self) -> &'static str {
        "anki"
    }

    fn enable(&self, ctx: &mut ModCtx) -> Result<(), ModError> {
        let face = ctx.face("anki", FaceSpec::RELEVANCE)?;
        let cfg = Cfg::read(ctx.settings());
        let shared = Arc::new(Shared::new(
            connect::Conn::new(self.http.clone(), &cfg.url),
            self.launch.clone(),
            self.secrets.clone(),
            self.texts.clone().unwrap_or_else(|| Texts::from_env(TEXTS)),
            self.now.clone(),
            Some(face),
            Some(self.cache.clone().unwrap_or_else(cache_file)),
        ));
        let s = shared.clone();
        let handle = ctx.choices("anki.decks", move || s.deck_choices())?;
        let _ = shared.choices.set(handle);
        let initial = shared.document(&cfg);
        let initial_review = shared.review_document(&cfg);

        let s = shared.clone();
        ctx.service("anki", initial, move |publish, settings| {
            run_doc(s.clone(), publish, settings)
        })?;
        let s = shared.clone();
        ctx.service("anki.review", initial_review, move |publish, settings| {
            run_review(s.clone(), publish, settings)
        })?;

        let uses = actions::Uses {
            panel: ctx.calls("mod.panel.open")?,
            ui: ctx.follow("runtime.ui")?,
            writer: ctx.settings_writer(),
        };
        actions::register(ctx, &shared, Arc::new(uses))?;

        let s = shared.clone();
        ctx.background("keeper", "mods.running.anki.keeper", "", move |job| {
            let s = s.clone();
            async move { keeper(s, job).await }
        })?;

        let s = shared.clone();
        let settings = ctx.settings().clone();
        let prefix_settings = settings.clone();
        ctx.launcher(
            "anki",
            LauncherSpec {
                prefix: Arc::new(move || {
                    Some(Cfg::read(&prefix_settings).prefix).filter(|p| !p.is_empty())
                }),
                query: Arc::new(move |q| {
                    let with_prefix = !Cfg::read(&settings).prefix.is_empty();
                    s.launcher_rows(q, with_prefix)
                }),
            },
        )?;
        Ok(())
    }
}
