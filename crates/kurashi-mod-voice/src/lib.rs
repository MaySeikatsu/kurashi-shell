//! Voice, a native mod (W109; docs/ux/voice.md): talk to the desk. **Dictation** into any window or field (whisper.cpp
//! locally, typed by `wtype`, cleaned of fillers, styled per app, optionally rewritten by the AI mod), **commands** over
//! the shell's actions (a grammar in English and Japanese, the catalogue, the AI as a last resort; the reach of K175 with
//! the `ask` class confirmed), a **voice turn** with the AI and its answer read aloud (Piper), and a **recorder** of voice
//! memos with a private library. The microphone is open only while a turn listens or a recording runs, and every output
//! shows it (`surface:mic`).
//!
//! Linked into kurashid by `native::linked()`; the manifest and the QML live in `mods/voice/`. It registers what the
//! manifest's `provides` lists: the documents `mod.voice` and `mod.voice.recordings`, the actions `voice.*`, the island
//! face `voice` and the launcher provider `voice` (recordings by title and transcript).

pub mod actions;
pub mod audio;
pub mod clean;
pub mod doc;
pub mod engine;
pub mod intent;
pub mod io;
pub mod library;
pub mod models;
pub mod programs;
pub mod shell;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use kurashi_mod_api::{
    FaceSpec, LauncherRow, LauncherSpec, ModCtx, ModError, NativeMod, Publish, Settings,
};
use kurashi_mod_kit::texts::Texts;
use serde_json::Value;

pub use engine::{Clock, Deps, Shared};
pub use io::Machine;

/// The daemon-side strings (launcher rows, the share prompt).
pub const TEXTS: &str = "mod-voice.toml";

/// What the tests hand in instead of the machine and the shell.
pub struct Fakes {
    pub machine: Machine,
    pub shell: Arc<dyn shell::Shell>,
    pub data: PathBuf,
    pub clock: Clock,
    pub apps: engine::Apps,
    pub face: engine::Face,
}

#[derive(Clone)]
pub struct VoiceMod {
    fakes: Option<Arc<Fakes>>,
}

impl VoiceMod {
    pub fn new() -> Self {
        Self { fakes: None }
    }

    pub fn with(fakes: Fakes) -> Self {
        Self {
            fakes: Some(Arc::new(fakes)),
        }
    }
}

impl Default for VoiceMod {
    fn default() -> Self {
        Self::new()
    }
}

pub fn system_clock_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// The real machine: the child programs of `programs.rs`.
pub fn real_machine(cloud: Arc<Mutex<programs::CloudCfg>>) -> Machine {
    Machine {
        mic: Arc::new(programs::PwRecord),
        whisper: Arc::new(programs::WhisperCli),
        cloud: Arc::new(programs::CloudStt {
            secrets: Arc::new(kurashi_mod_kit::secret::SecretTool::default()),
            env: kurashi_mod_kit::secret::system_env(),
            settings: cloud,
        }),
        typist: Arc::new(programs::Wtype),
        speakers: Arc::new(programs::PwCat),
        synth: Arc::new(programs::Piper),
        fetch: Arc::new(programs::Download),
        programs: Arc::new(programs::OnPath),
    }
}

/// The apps the launcher shows: the best match for the words said.
fn find_app(words: &str) -> Option<(String, String)> {
    use kurashi_launcher::{Frecency, Index, IndexConfig, Kind};
    let index = Index::build(&IndexConfig::from_env());
    index
        .query(words.trim(), 5, &Frecency::memory(), 0)
        .into_iter()
        .find(|r| r.kind == Kind::App)
        .map(|r| (r.id, r.name))
}

/// The labels of the shell's actions in the session language: every catalogue of `i18n/<locale>` (and English),
/// read once, for the catalogue's step and the AI's list.
fn labels() -> engine::Label {
    let root = kurashi_mod_kit::texts::i18n_root();
    let locale = kurashi_mod_kit::texts::locale_from_env();
    let mut files: Vec<String> = Vec::new();
    for dir in [root.join("en"), root.join(&locale)] {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                if let Some(n) = e.file_name().to_str()
                    && n.ends_with(".toml")
                    && !files.iter().any(|f| f == n)
                {
                    files.push(n.to_string());
                }
            }
        }
    }
    let catalogues: Vec<Texts> = files
        .iter()
        .map(|f| Texts::load(&root, &locale, f))
        .collect();
    Arc::new(move |key: &str| {
        for t in &catalogues {
            let s = t.t(key, &[]);
            if s != key {
                return s;
            }
        }
        String::new()
    })
}

/// `mod.voice`: published on a change of the state, a setting or the microphone (the sound server's document is read
/// for as long as a view is up).
async fn run_voice(s: Arc<Shared>, label: engine::Label, publish: Publish, mut settings: Settings) {
    let mut st = s.state.subscribe();
    let mut audio = s.d.shell.follow("svc.audio");
    let mut last = Value::Null;
    loop {
        let d = {
            let state = st.borrow_and_update();
            doc::voice(&state, &s.cfg(), &audio.borrow_and_update(), label.as_ref())
        };
        if d != last {
            publish(d.clone());
            last = d;
        }
        tokio::select! {
            r = st.changed() => if r.is_err() { return },
            alive = settings.changed() => { if !alive { return } s.refresh_setup(); }
            () = changed(&mut audio) => {}
        }
    }
}

/// The next change of a feed; a feed that ended waits for ever.
async fn changed(rx: &mut tokio::sync::watch::Receiver<Value>) {
    if rx.changed().await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// `mod.voice.recordings`: published when the library, the recording or the player changes (not on the level).
async fn run_recordings(s: Arc<Shared>, publish: Publish, mut settings: Settings) {
    let mut st = s.state.subscribe();
    let mut last = Value::Null;
    loop {
        let d = {
            let state = st.borrow_and_update().clone();
            doc::recordings(&s, &state, &s.cfg())
        };
        if d != last {
            publish(d.clone());
            last = d;
        }
        tokio::select! {
            r = st.changed() => if r.is_err() { return },
            alive = settings.changed() => if !alive { return },
        }
    }
}

impl NativeMod for VoiceMod {
    fn id(&self) -> &'static str {
        "voice"
    }

    fn enable(&self, ctx: &mut ModCtx) -> Result<(), ModError> {
        // K175: commands reach the actions the user names; the reach is the capability's.
        let reach = ctx.reach()?;
        let mut follows = BTreeMap::new();
        // Named one by one: `kurashi mod check` counts the literals against the manifest's `uses`.
        follows.insert("svc.audio".to_string(), ctx.follow("svc.audio")?);
        follows.insert("svc.workspaces".to_string(), ctx.follow("svc.workspaces")?);
        follows.insert("mod.ai".to_string(), ctx.follow("mod.ai")?);
        follows.insert("runtime.ui".to_string(), ctx.follow("runtime.ui")?);
        let mut calls = BTreeMap::new();
        calls.insert("ai.ask".to_string(), ctx.calls("ai.ask")?);
        calls.insert("ai.complete".to_string(), ctx.calls("ai.complete")?);
        calls.insert("launcher.open".to_string(), ctx.calls("launcher.open")?);
        calls.insert("launcher.launch".to_string(), ctx.calls("launcher.launch")?);
        calls.insert("terminal.run".to_string(), ctx.calls("terminal.run")?);
        calls.insert("sound.cue".to_string(), ctx.calls("sound.cue")?);
        calls.insert("mod.panel.open".to_string(), ctx.calls("mod.panel.open")?);
        let face = ctx.face("voice", FaceSpec::RELEVANCE)?;
        let cloud = Arc::new(Mutex::new(programs::CloudCfg::default()));
        let label = labels();
        let deps = match &self.fakes {
            Some(f) => Deps {
                machine: f.machine.clone(),
                shell: f.shell.clone(),
                settings: ctx.settings().clone(),
                data: f.data.clone(),
                cache: f.data.join("cache"),
                face: f.face.clone(),
                clock: f.clock.clone(),
                apps: f.apps.clone(),
                label: label.clone(),
                cloud,
            },
            None => {
                let face_h = face.clone();
                Deps {
                    machine: real_machine(cloud.clone()),
                    shell: Arc::new(shell::CtxShell {
                        follows,
                        calls,
                        reach,
                    }),
                    settings: ctx.settings().clone(),
                    data: kurashi_mod_kit::history::data_dir("voice"),
                    cache: std::env::var_os("XDG_CACHE_HOME")
                        .filter(|v| !v.is_empty())
                        .map(PathBuf::from)
                        .unwrap_or_else(|| {
                            PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                                .join(".cache")
                        })
                        .join("kurashi")
                        .join("voice"),
                    face: Arc::new(move |r| {
                        if r == 0 {
                            face_h.clear()
                        } else {
                            face_h.raise(r)
                        }
                    }),
                    clock: Arc::new(system_clock_ms),
                    apps: Arc::new(find_app),
                    label: label.clone(),
                    cloud,
                }
            }
        };
        let shared = Shared::new(deps);
        let texts = Texts::from_env(TEXTS);
        let (s, l) = (shared.clone(), label.clone());
        ctx.service(
            "voice",
            serde_json::json!({"available": true, "phase": "idle", "loading": true}),
            move |p, st| run_voice(s.clone(), l.clone(), p, st),
        )?;
        let s = shared.clone();
        ctx.service(
            "voice.recordings",
            serde_json::json!({"available": true, "list": [], "loading": true}),
            move |p, st| run_recordings(s.clone(), p, st),
        )?;
        actions::register(ctx, &shared, texts.clone())?;
        let (s, settings) = (shared.clone(), ctx.settings().clone());
        let prefix_settings = settings.clone();
        ctx.launcher(
            "voice",
            LauncherSpec {
                prefix: Arc::new(move || {
                    prefix_settings
                        .text("launcher_prefix")
                        .filter(|p| !p.trim().is_empty())
                }),
                query: Arc::new(move |q| launcher_rows(&s, &texts, q)),
            },
        )?;
        Ok(())
    }
}

/// The recordings whose title or transcript has the words typed (two letters at least), newest first.
fn launcher_rows(s: &Shared, texts: &Texts, q: &str) -> Vec<LauncherRow> {
    let q = q.trim().to_lowercase();
    if q.chars().count() < 2 {
        return Vec::new();
    }
    s.library()
        .into_iter()
        .filter(|r| r.title.to_lowercase().contains(&q) || r.transcript.to_lowercase().contains(&q))
        .take(6)
        .map(|r| {
            let when = chrono::DateTime::from_timestamp_millis(r.created_ms)
                .map(|t| {
                    t.with_timezone(&chrono::Local)
                        .format("%Y-%m-%d %H:%M")
                        .to_string()
                })
                .unwrap_or_default();
            let name = if r.title.is_empty() {
                texts.t("mod-voice.launcher.memo", &[("when", &when)])
            } else {
                r.title.clone()
            };
            let secs = r.duration_ms / 1000;
            LauncherRow {
                key: format!("rec:{}", r.id),
                name,
                sub: format!("{when} · {}:{:02}", secs / 60, secs % 60),
                icon: "graphic_eq".into(),
                action: "voice.play".into(),
                args: serde_json::json!({"id": r.id}),
            }
        })
        .collect()
}
