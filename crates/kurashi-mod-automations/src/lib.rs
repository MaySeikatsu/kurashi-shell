//! Automations, a native mod (W105; docs/ux/automations.md): "if this then that" over the shell's own documents and
//! actions. A rule is When (a state of the desk that becomes true) · Only if · Do · When it ends · Ask first; its parts
//! are text forms in the config (`mods.automations.rules`, records), parsed in `model`, judged in `fact` against the
//! documents the rules read (`world`, `clock`), and run by the `engine` through the mod's [`Reach`] (K174: the
//! capability `automate` the user grants; the daemon refuses the `never` class and names the `ask` class).
//!
//! Linked into kurashid by `native::linked()`; the manifest and the QML live in `mods/automations/`. It registers what
//! the manifest's `provides` lists: the documents `mod.automations` and `mod.automations.editor`, the actions
//! `automations.*` and the job `engine` (it runs while the mod is on, and follows nothing while there is no rule).

pub mod actions;
pub mod clock;
pub mod doc;
pub mod engine;
pub mod fact;
pub mod model;
pub mod parts;
pub mod presets;
pub mod settings;
pub mod world;

use std::path::PathBuf;
use std::sync::Arc;

use chrono::Local;
use kurashi_mod_api::{ModCtx, ModError, NativeMod, Publish, Reach, Settings};
use kurashi_mod_kit::notify::{DbusNotifier, Notifier};
use kurashi_mod_kit::texts::Texts;
use serde_json::Value;

pub use engine::{Now, Reacher, Shared};

/// The daemon-side strings (the question's notification, a preset's first name).
pub const TEXTS: &str = "mod-automations.toml";

#[derive(Clone)]
pub struct AutomationsMod {
    reach: Option<Arc<dyn Reacher>>,
    notifier: Arc<dyn Notifier>,
    now: Now,
    store: Option<PathBuf>,
    texts: Option<Texts>,
    apps: Arc<dyn Fn() -> Vec<Value> + Send + Sync>,
}

pub fn system_now() -> Now {
    Arc::new(|| Local::now().fixed_offset())
}

impl AutomationsMod {
    pub fn new() -> Self {
        Self {
            reach: None,
            notifier: Arc::new(DbusNotifier::new("kurashi-automations")),
            now: system_now(),
            store: None,
            texts: None,
            apps: Arc::new(desktop_apps),
        }
    }

    /// For the tests: what the engine reaches, the notification server, a clock and a state file of their own.
    pub fn with(
        reach: Arc<dyn Reacher>,
        notifier: Arc<dyn Notifier>,
        now: Now,
        store: PathBuf,
    ) -> Self {
        Self {
            reach: Some(reach),
            notifier,
            now,
            store: Some(store),
            texts: Some(Texts::default()),
            apps: Arc::new(Vec::new),
        }
    }
}

impl Default for AutomationsMod {
    fn default() -> Self {
        Self::new()
    }
}

fn store_file() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")
        });
    base.join("kurashi").join("automations.json")
}

/// The apps the launcher would show, for "Open an app" (`{id, name, icon?}`, by name).
fn desktop_apps() -> Vec<Value> {
    use kurashi_launcher::{Frecency, Index, IndexConfig, Kind};
    let index = Index::build(&IndexConfig::from_env());
    let mut rows: Vec<Value> = index
        .query("", 2000, &Frecency::memory(), 0)
        .into_iter()
        .filter(|r| r.kind == Kind::App)
        .map(|r| {
            let mut v = serde_json::json!({"id": r.id, "name": r.name});
            if let Some(i) = r.icon {
                v["icon"] = i.into();
            }
            v
        })
        .collect();
    rows.sort_by(|a, b| {
        a["name"]
            .as_str()
            .unwrap_or_default()
            .to_lowercase()
            .cmp(&b["name"].as_str().unwrap_or_default().to_lowercase())
    });
    rows
}

/// What a service published last: a document goes out only when it differs (no patch for nothing).
#[derive(Default)]
struct Sent(Option<Value>);

impl Sent {
    fn offer(&mut self, publish: &Publish, doc: Value) {
        if self.0.as_ref() != Some(&doc) {
            publish(doc.clone());
            self.0 = Some(doc);
        }
    }
}

/// `mod.automations`: published on every change of the engine's state.
async fn run_doc(s: Arc<Shared>, publish: Publish, mut settings: Settings) {
    let mut version = s.subscribe();
    let mut sent = Sent::default();
    loop {
        sent.offer(&publish, doc::document(&s));
        tokio::select! {
            changed = version.changed() => if changed.is_err() { return },
            changed = settings.changed() => if !changed { return },
        }
    }
}

/// `mod.automations.editor`: only while the editor is open. It reads the picks' documents for as long (Ma).
async fn run_editor(
    s: Arc<Shared>,
    apps: Arc<dyn Fn() -> Vec<Value> + Send + Sync>,
    publish: Publish,
    mut settings: Settings,
) {
    let mut ws = s.reach.follow(fact::WORKSPACES);
    let mut bt = s.reach.follow("svc.bluetooth");
    let mut net = s.reach.follow("svc.network");
    let mut mods = s.reach.follow("mods");
    let mut version = s.subscribe();
    let launch = tokio::task::spawn_blocking(move || apps())
        .await
        .unwrap_or_default();
    let mut sent = Sent::default();
    loop {
        let docs = doc::EditorDocs {
            workspaces: ws.borrow_and_update().clone(),
            bluetooth: bt.borrow_and_update().clone(),
            network: net.borrow_and_update().clone(),
        };
        mods.borrow_and_update();
        sent.offer(&publish, doc::editor(&s, &docs, &launch));
        tokio::select! {
            () = changed(&mut ws) => {}
            () = changed(&mut bt) => {}
            () = changed(&mut net) => {}
            () = changed(&mut mods) => {}
            changed = version.changed() => if changed.is_err() { return },
            changed = settings.changed() => if !changed { return },
        }
    }
}

/// The next change of a feed; a feed that ended (nothing will be sent) waits for ever.
async fn changed(rx: &mut tokio::sync::watch::Receiver<Value>) {
    if rx.changed().await.is_err() {
        std::future::pending::<()>().await;
    }
}

impl NativeMod for AutomationsMod {
    fn id(&self) -> &'static str {
        "automations"
    }

    fn enable(&self, ctx: &mut ModCtx) -> Result<(), ModError> {
        // K174: the reach is the capability's; a test hands its own.
        let reach: Arc<dyn Reacher> = match &self.reach {
            Some(r) => {
                ctx.reach()?;
                r.clone()
            }
            None => {
                let r: Reach = ctx.reach()?;
                Arc::new(r)
            }
        };
        let shared = Arc::new(Shared::new(
            reach,
            self.notifier.clone(),
            self.now.clone(),
            self.texts.clone().unwrap_or_else(|| Texts::from_env(TEXTS)),
            Some(self.store.clone().unwrap_or_else(store_file)),
        ));
        let initial = doc::document(&shared);
        let s = shared.clone();
        ctx.service("automations", initial, move |publish, settings| {
            run_doc(s.clone(), publish, settings)
        })?;
        let (s, apps) = (shared.clone(), self.apps.clone());
        ctx.service(
            "automations.editor",
            serde_json::json!({"available": false, "reason": "mod-automations-ui.loading"}),
            move |publish, settings| run_editor(s.clone(), apps.clone(), publish, settings),
        )?;
        let uses = actions::Uses {
            writer: ctx.settings_writer(),
            panel: ctx.calls("mod.panel.open")?,
        };
        actions::register(ctx, &shared, Arc::new(uses))?;
        let s = shared.clone();
        ctx.background(
            "engine",
            "mods.running.automations.engine",
            "",
            move |job| {
                let s = s.clone();
                async move { engine::run(s, job).await }
            },
        )?;
        Ok(())
    }
}
