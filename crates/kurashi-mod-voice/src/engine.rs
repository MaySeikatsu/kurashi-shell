//! The voice mod's engine (docs/ux/voice.md "The model"): one turn at a time — listen, transcribe, then dictate,
//! command or ask — the recorder, the player, the speaker and the downloads. The state lives in one watch; the
//! documents are drawn from it (`doc.rs`). Nothing runs while nobody talks: every task here is started by an action and
//! ends with what it was started for (Ma), and the microphone's child program dies with the task that holds it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Local;
use kurashi_mod_api::{ActionError, ReachClass, Settings};
use kurashi_mod_kit::secret::KeySource;
use serde_json::{Value, json};
use tokio::sync::{Notify, watch};

use crate::audio::{self, Silence};
use crate::clean::{self, Snippet, Style};
use crate::intent::{self, Intent, Say};
use crate::io::{Abort, Delivery, Fail, Machine, SttRequest};
use crate::library::{Library, Recording};
use crate::models;
use crate::programs::CloudCfg;
use crate::shell::{Shell, class_of};

/// What a turn does with the words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Dictate,
    Command,
    Ask,
}

impl Mode {
    pub fn from_id(s: &str) -> Option<Self> {
        match s {
            "dictate" => Some(Self::Dictate),
            "command" => Some(Self::Command),
            "ask" => Some(Self::Ask),
            _ => None,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Dictate => "dictate",
            Self::Command => "command",
            Self::Ask => "ask",
        }
    }
}

/// Where dictation goes: the focused window (by the delivery setting), or a named place of the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Target {
    #[default]
    Window,
    Clipboard,
    Launcher,
    Terminal,
    Ai,
}

impl Target {
    pub fn from_id(s: &str) -> Option<Self> {
        match s {
            "window" | "auto" => Some(Self::Window),
            "clipboard" => Some(Self::Clipboard),
            "launcher" => Some(Self::Launcher),
            "terminal" => Some(Self::Terminal),
            "ai" => Some(Self::Ai),
            _ => None,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Window => "window",
            Self::Clipboard => "clipboard",
            Self::Launcher => "launcher",
            Self::Terminal => "terminal",
            Self::Ai => "ai",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Idle,
    Listening,
    Transcribing,
    /// The AI's cleanup pass.
    Cleaning,
    /// Understanding a command with the AI, or waiting for its answer in a voice turn.
    Thinking,
    Asking,
    Done,
    Failed,
}

impl Phase {
    pub fn id(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Listening => "listening",
            Self::Transcribing => "transcribing",
            Self::Cleaning => "cleaning",
            Self::Thinking => "thinking",
            Self::Asking => "asking",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }
    fn busy(self) -> bool {
        matches!(
            self,
            Self::Listening | Self::Transcribing | Self::Cleaning | Self::Thinking
        )
    }
}

/// How a turn ended, for the face and the history.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Outcome {
    /// `typed` · `pasted` · `copied` · `sent` (launcher, terminal) · `ran` · `asked` (the AI) · `nothing` · `unknown`
    /// · `cancelled` · `unavailable` · `failed`.
    pub kind: &'static str,
    /// What was typed, run or asked.
    pub text: String,
    /// The result line: `mod-voice.did.<key>` and its fields.
    pub say: Say,
    pub action: String,
    /// Why not (an i18n key), for `unavailable` and `failed`.
    pub reason: String,
    pub detail: String,
    /// The local text was used because the AI's pass failed or was off.
    pub fallback: bool,
}

/// A command waiting for the user's yes (the `ask` class, or a guess of the AI's).
#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    pub id: u64,
    pub action: String,
    pub args: Value,
    pub say: Say,
    /// `risky` (the daemon's ask class) · `guess` (the AI's reading) · `line` (a shell line for the terminal) · `confirm`.
    pub why: &'static str,
    pub since_ms: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    pub id: u64,
    pub at_ms: i64,
    pub mode: Mode,
    pub heard: String,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MicState {
    pub live: bool,
    /// `listen` · `record`.
    pub use_: &'static str,
    pub since_ms: i64,
    pub level: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecNow {
    pub id: String,
    pub started_ms: i64,
    /// What was recorded before the last pause.
    pub before_ms: u64,
    /// Running since; `None` while paused.
    pub since_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayNow {
    pub id: String,
    pub offset_ms: u64,
    pub since_ms: Option<i64>,
    pub duration_ms: u64,
}

/// What the machine has, read when it may have changed (enable, a setting, a download, a turn), not per publish.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Setup {
    pub whisper: bool,
    pub model: String,
    pub model_path: PathBuf,
    pub model_have: bool,
    pub cloud: bool,
    pub cloud_host: String,
    pub recorder: bool,
    pub player: bool,
    pub typing: bool,
    pub clipboard: bool,
    pub piper: bool,
    pub voice: String,
    pub voice_have: bool,
    pub models_have: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct State {
    pub phase: Phase,
    pub mode: Mode,
    pub target: Target,
    pub mic: MicState,
    pub heard: String,
    pub outcome: Option<Outcome>,
    pub pending: Option<Pending>,
    pub history: VecDeque<Turn>,
    pub turn: u64,
    pub app: String,
    pub style: &'static str,
    pub speaking: bool,
    pub speak_level: f32,
    pub fetching: BTreeMap<String, (u64, u64)>,
    pub fetch_error: Option<(String, Fail)>,
    pub recording: Option<RecNow>,
    pub playing: Option<PlayNow>,
    pub transcribing: BTreeSet<String>,
    /// Bumped on every change of the library (its own document follows it).
    pub library: u64,
    pub setup: Setup,
    /// The panel's tab `voice.open {tab}` asked for, and a counter so the same tab asked again is seen.
    pub tab: String,
    pub tab_n: u64,
}

/// The settings a turn reads (mods/voice/mod.toml).
#[derive(Debug, Clone)]
pub struct Cfg {
    pub language: String,
    pub model: String,
    pub model_file: String,
    pub recognizer: String,
    pub cloud_url: String,
    pub cloud_model: String,
    pub cloud_key: KeySource,
    pub deliver: String,
    pub cleanup: String,
    pub style: Style,
    pub apps: Vec<(String, String, String)>,
    pub vocabulary: Vec<String>,
    pub snippets: Vec<Snippet>,
    pub auto_stop_ms: u64,
    pub max_ms: u64,
    pub speak_replies: bool,
    pub voice: String,
    pub commands_ai: bool,
    pub confirm_all: bool,
    pub history: usize,
    pub keep_days: u64,
    pub auto_transcribe: bool,
    pub ai_timeout: Duration,
    pub cues: bool,
}

fn text(s: &Settings, key: &str, default: &str) -> String {
    s.text(key)
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| default.into())
}

impl Cfg {
    pub fn from(s: &Settings) -> Self {
        let list = |key: &str| -> Vec<Value> {
            s.get(key)
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
        };
        Self {
            language: text(s, "language", "auto"),
            model: text(s, "model", "base"),
            model_file: s.text("model_file").unwrap_or_default(),
            recognizer: text(s, "recognizer", "local"),
            cloud_url: text(s, "cloud_url", "https://api.openai.com/v1"),
            cloud_model: text(s, "cloud_model", "whisper-1"),
            cloud_key: KeySource::new(
                &s.text("cloud_key_env")
                    .unwrap_or_else(|| "OPENAI_API_KEY".into()),
                &s.text("cloud_key_secret").unwrap_or_default(),
            ),
            deliver: text(s, "deliver", "type"),
            cleanup: text(s, "cleanup", "local"),
            style: Style::from_id(&text(s, "style", "plain")),
            apps: list("apps")
                .iter()
                .filter_map(|r| {
                    Some((
                        r["app"].as_str()?.to_lowercase(),
                        r["style"].as_str().unwrap_or("auto").to_string(),
                        r["deliver"].as_str().unwrap_or("default").to_string(),
                    ))
                })
                .collect(),
            vocabulary: list("vocabulary")
                .iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect(),
            snippets: list("snippets")
                .iter()
                .filter_map(|r| {
                    Some(Snippet {
                        say: r["say"].as_str()?.to_string(),
                        text: r["text"].as_str()?.to_string(),
                    })
                })
                .collect(),
            auto_stop_ms: s.int("auto_stop", 2, 0..=10) * 1000,
            max_ms: s.int("max_seconds", 120, 10..=900) * 1000,
            speak_replies: s.flag("speak_replies", false),
            voice: text(s, "voice", "en_US-lessac-medium"),
            commands_ai: s.flag("commands_ai", true),
            confirm_all: s.flag("confirm_all", false),
            history: s.int("history", 20, 0..=200) as usize,
            keep_days: s.int("keep_days", 0, 0..=3650),
            auto_transcribe: s.flag("auto_transcribe", false),
            ai_timeout: Duration::from_secs(s.int("ai_timeout", 8, 2..=60)),
            cues: s.flag("cues", true),
        }
    }

    /// The style and the delivery for `app` (the `apps` records first, then the app's kind, then the settings).
    pub fn for_app(&self, app: &str) -> (Style, Delivery) {
        let a = app.to_lowercase();
        let rule = self
            .apps
            .iter()
            .find(|(id, _, _)| !id.is_empty() && a.contains(id.as_str()));
        let style = match rule.map(|r| r.1.as_str()) {
            Some(s) if s != "auto" => Style::from_id(s),
            _ => clean::style_for_app(&a).unwrap_or(self.style),
        };
        let terminal = clean::style_for_app(&a) == Some(Style::Code);
        let how = match rule
            .map(|r| r.2.as_str())
            .filter(|d| *d != "default")
            .unwrap_or(&self.deliver)
        {
            "paste" => Delivery::Paste { terminal },
            "clipboard" => Delivery::Copy,
            _ => Delivery::Type,
        };
        (style, how)
    }
}

/// Finds an app by the words said ("firefox", "the terminal") → its launcher id and name.
pub type Apps = Arc<dyn Fn(&str) -> Option<(String, String)> + Send + Sync>;
/// A face's relevance (0 clears it).
pub type Face = Arc<dyn Fn(u8) + Send + Sync>;
/// Unix milliseconds.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;
/// An action's label in the session language (the catalogue's step).
pub type Label = Arc<dyn Fn(&str) -> String + Send + Sync>;

/// The live recording's file and waveform, kept across a pause.
struct RecWork {
    writer: audio::WavWriter,
    raw: Vec<f32>,
    acc: Vec<i16>,
}

struct Turnwork {
    stop: Arc<Notify>,
    _task: Abort,
}

#[derive(Default)]
struct Tasks {
    turn: Option<Turnwork>,
    settle: Option<Abort>,
    speaker: Option<Abort>,
    recorder: Option<Abort>,
    player: Option<Abort>,
    pending_timeout: Option<Abort>,
    fetches: BTreeMap<String, Abort>,
    transcripts: BTreeMap<String, Abort>,
    ai: Option<Abort>,
}

pub struct Deps {
    pub machine: Machine,
    pub shell: Arc<dyn Shell>,
    pub settings: Settings,
    pub data: PathBuf,
    pub cache: PathBuf,
    pub face: Face,
    pub clock: Clock,
    pub apps: Apps,
    pub label: Label,
    pub cloud: Arc<Mutex<CloudCfg>>,
}

/// Per enable; dropped with the mod's registrations, which ends every task (each is an [`Abort`]).
pub struct Shared {
    pub d: Deps,
    pub state: watch::Sender<State>,
    lib: Mutex<Library>,
    rec: Mutex<Option<RecWork>>,
    tasks: Mutex<Tasks>,
    weak: Mutex<std::sync::Weak<Shared>>,
}

/// How long a question waits for the user's answer.
pub const ASK_TIMEOUT: Duration = Duration::from_secs(30);
/// How long the result of a turn stays on the face.
pub const SETTLE: Duration = Duration::from_secs(4);
/// A turn shorter than this heard nothing.
const MIN_TURN_MS: u64 = 300;

fn err(key: &str) -> ActionError {
    ActionError::Invalid(key.into())
}
fn unavailable(key: &str) -> ActionError {
    ActionError::Unavailable(key.into())
}

impl Shared {
    pub fn new(d: Deps) -> Arc<Self> {
        let lib = Library::open(d.data.join("recordings"));
        let s = Arc::new(Self {
            d,
            state: watch::channel(State::default()).0,
            lib: Mutex::new(lib),
            rec: Mutex::new(None),
            tasks: Mutex::new(Tasks::default()),
            weak: Mutex::new(std::sync::Weak::new()),
        });
        *s.weak.lock().unwrap() = Arc::downgrade(&s);
        let cfg = s.cfg();
        let now = (s.d.clock)();
        s.lib.lock().unwrap().retain(cfg.keep_days, now);
        s.refresh_setup();
        s
    }

    fn me(&self) -> Option<Arc<Shared>> {
        self.weak.lock().unwrap().upgrade()
    }

    pub fn cfg(&self) -> Cfg {
        Cfg::from(&self.d.settings)
    }

    pub fn now(&self) -> i64 {
        (self.d.clock)()
    }

    pub fn library(&self) -> Vec<Recording> {
        self.lib.lock().unwrap().list.clone()
    }

    pub fn library_dir(&self) -> PathBuf {
        self.lib.lock().unwrap().dir().to_path_buf()
    }

    /// What the machine has, read again (a setting, a download, a turn may have changed it).
    pub fn refresh_setup(&self) {
        let cfg = self.cfg();
        let p = &self.d.machine.programs;
        let model_path = models::model_path(&self.d.data, &cfg.model, &cfg.model_file);
        let voice = models::voice_path(&self.d.data, &cfg.voice);
        let cloud = cfg.recognizer == "cloud";
        let host = cfg
            .cloud_url
            .split("://")
            .nth(1)
            .unwrap_or(&cfg.cloud_url)
            .split('/')
            .next()
            .unwrap_or_default()
            .to_string();
        let setup = Setup {
            whisper: p.has("whisper-cli"),
            model: cfg.model.clone(),
            model_have: model_path.is_file(),
            model_path,
            cloud,
            cloud_host: host,
            recorder: p.has("pw-record"),
            player: p.has("pw-cat"),
            typing: p.has("wtype"),
            clipboard: p.has("wl-copy"),
            piper: p.has("piper"),
            voice: cfg.voice.clone(),
            voice_have: voice.is_file(),
            models_have: models::MODELS
                .iter()
                .filter(|m| models::model_file(&self.d.data, m.id).is_file())
                .map(|m| m.id.to_string())
                .collect(),
        };
        *self.d.cloud.lock().unwrap() = CloudCfg {
            url: cfg.cloud_url.clone(),
            model: cfg.cloud_model.clone(),
            key: (!cfg.cloud_key.is_none()).then(|| cfg.cloud_key.clone()),
        };
        self.state.send_if_modified(|s| {
            if s.setup == setup {
                return false;
            }
            s.setup = setup;
            true
        });
    }

    /// Why a turn cannot start now, or `None`.
    fn not_ready(&self, st: &State) -> Option<&'static str> {
        let su = &st.setup;
        if !su.recorder {
            return Some("mod-voice.error.no_recorder");
        }
        if su.cloud {
            return None;
        }
        if !su.whisper {
            return Some("mod-voice.error.no_whisper");
        }
        if !su.model_have {
            return Some("mod-voice.error.no_model");
        }
        None
    }

    fn microphone_off(&self) -> Option<&'static str> {
        let audio = self.d.shell.follow("svc.audio").borrow().clone();
        if audio["available"] != true {
            return None;
        }
        match audio.get("source") {
            None if audio["sources"].as_array().is_some_and(|a| a.is_empty()) => {
                Some("mod-voice.error.no_microphone")
            }
            Some(src) if src["muted"] == true => Some("mod-voice.error.muted"),
            _ => None,
        }
    }

    fn focused_app(&self) -> String {
        let ws = self.d.shell.follow("svc.workspaces").borrow().clone();
        ws["windows"]
            .as_array()
            .and_then(|w| w.iter().find(|x| x["focused"] == true))
            .and_then(|w| w["app_id"].as_str())
            .unwrap_or_default()
            .to_string()
    }

    fn cue(&self, name: &str) {
        if !self.cfg().cues {
            return;
        }
        let shell = self.d.shell.clone();
        let name = name.to_string();
        tokio::spawn(async move {
            let _ = shell.call("sound.cue", json!({"name": name})).await;
        });
    }

    // ---- A turn

    /// `voice.listen {mode?, target?}`: starts a turn; while one is listening, ends it (a toggle, for a key on niri,
    /// which has no release).
    pub fn listen(&self, mode: Mode, target: Target) -> Result<Option<Value>, ActionError> {
        let phase = self.state.borrow().phase;
        if phase == Phase::Listening {
            self.stop();
            return Ok(Some(json!({"listening": false})));
        }
        if phase.busy() {
            return Err(unavailable("mod-voice.error.busy"));
        }
        self.refresh_setup();
        if self.state.borrow().mic.live {
            return Err(unavailable("mod-voice.error.recording"));
        }
        if let Some(why) = self.not_ready(&self.state.borrow()) {
            return Err(unavailable(why));
        }
        if let Some(why) = self.microphone_off() {
            return Err(unavailable(why));
        }
        self.hush();
        let capture = self
            .d
            .machine
            .mic
            .open()
            .map_err(|f| unavailable(f.reason))?;
        let app = self.focused_app();
        let cfg = self.cfg();
        let (style, _) = cfg.for_app(&app);
        let now = self.now();
        let turn = self.state.borrow().turn + 1;
        self.state.send_modify(|s| {
            s.phase = Phase::Listening;
            // A question waiting survives a command turn (its answer may be what is said now).
            if mode != Mode::Command {
                s.pending = None;
            }
            s.mode = mode;
            s.target = target;
            s.turn = turn;
            s.heard.clear();
            s.outcome = None;
            s.app = app;
            s.style = style.id();
            s.mic = MicState {
                live: true,
                use_: "listen",
                since_ms: now,
                level: 0.0,
            };
        });
        (self.d.face)(95);
        self.cue("open");
        let stop = Arc::new(Notify::new());
        let me = self
            .me()
            .ok_or_else(|| unavailable("mod-voice.error.busy"))?;
        let st = stop.clone();
        let task = tokio::spawn(async move { me.run_turn(capture, st, cfg).await });
        let mut t = self.tasks.lock().unwrap();
        t.settle = None;
        t.turn = Some(Turnwork {
            stop,
            _task: Abort(task),
        });
        Ok(Some(json!({"listening": true, "turn": turn})))
    }

    /// `voice.stop {}`: the turn stops listening and goes on with what it heard.
    pub fn stop(&self) {
        if let Some(t) = self.tasks.lock().unwrap().turn.as_ref() {
            t.stop.notify_one();
        }
    }

    /// `voice.cancel {}`: the turn ends now, nothing is done with it; a question waiting is answered No.
    pub fn cancel(&self) {
        let had = {
            let mut t = self.tasks.lock().unwrap();
            t.pending_timeout = None;
            t.turn.take().is_some() | t.ai.take().is_some()
        };
        let pending = self.state.borrow().pending.is_some();
        self.state.send_modify(|s| {
            s.mic.live = s.recording.as_ref().is_some_and(|r| r.since_ms.is_some());
            if !s.mic.live {
                s.mic.level = 0.0;
            }
            s.pending = None;
            if had || pending || s.phase.busy() || s.phase == Phase::Asking {
                s.phase = Phase::Idle;
                s.outcome = None;
            }
        });
        self.update_face();
    }

    async fn run_turn(
        self: Arc<Self>,
        mut capture: crate::io::Capture,
        stop: Arc<Notify>,
        cfg: Cfg,
    ) {
        let mut pcm: Vec<i16> = Vec::new();
        let mut silence = Silence::default();
        loop {
            tokio::select! {
                biased;
                () = stop.notified() => break,
                block = capture.blocks.recv() => {
                    let Some(block) = block else { break };
                    let level = audio::level(&block);
                    let ms = audio::ms_of(block.len());
                    pcm.extend_from_slice(&block);
                    self.state.send_modify(|s| s.mic.level = level);
                    if silence.block(level, ms, cfg.auto_stop_ms) || audio::ms_of(pcm.len()) >= cfg.max_ms {
                        break;
                    }
                }
            }
        }
        // The microphone closes here: the child program dies with the capture.
        drop(capture);
        self.state.send_modify(|s| {
            s.mic = MicState::default();
            s.phase = Phase::Transcribing;
        });
        self.cue("close");
        (self.d.face)(90);
        let (mode, target, app) = {
            let s = self.state.borrow();
            (s.mode, s.target, s.app.clone())
        };
        if audio::ms_of(pcm.len()) < MIN_TURN_MS {
            return self.finish(Outcome {
                kind: "nothing",
                say: Say {
                    key: "nothing".into(),
                    fields: vec![],
                },
                ..Outcome::default()
            });
        }
        let heard = match self.recognize(&pcm, &cfg).await {
            Ok(t) => t,
            Err(f) => return self.fail(f),
        };
        if heard.trim().is_empty() {
            return self.finish(Outcome {
                kind: "nothing",
                say: Say {
                    key: "nothing".into(),
                    fields: vec![],
                },
                ..Outcome::default()
            });
        }
        self.state.send_modify(|s| s.heard = heard.clone());
        let outcome = match mode {
            Mode::Dictate => self.dictate(&heard, target, &app, &cfg).await,
            Mode::Command => self.command(&heard, &app, &cfg).await,
            Mode::Ask => self.ask_ai(&heard, &cfg).await,
        };
        if let Some(o) = outcome {
            self.finish(o);
        }
    }

    /// The turn's audio as text: a private WAV in the cache, the recognizer, the WAV gone.
    async fn recognize(&self, pcm: &[i16], cfg: &Cfg) -> Result<String, Fail> {
        kurashi_mod_kit::history::make_private_dir(&self.d.cache)
            .map_err(|e| Fail::new("mod-voice.error.disk", e.to_string()))?;
        let wav = self
            .d
            .cache
            .join(format!("turn-{}.wav", self.state.borrow().turn));
        kurashi_mod_kit::history::write_private(&wav, &audio::wav(pcm))
            .map_err(|e| Fail::new("mod-voice.error.disk", e.to_string()))?;
        let r = self.transcribe_file(&wav, cfg).await;
        let _ = std::fs::remove_file(&wav);
        r
    }

    async fn transcribe_file(&self, wav: &Path, cfg: &Cfg) -> Result<String, Fail> {
        let req = SttRequest {
            wav: wav.to_path_buf(),
            language: cfg.language.clone(),
            prompt: cfg.vocabulary.join(", "),
            model: models::model_path(&self.d.data, &cfg.model, &cfg.model_file),
        };
        if cfg.recognizer == "cloud" {
            self.d.machine.cloud.transcribe(req).await
        } else {
            self.d.machine.whisper.transcribe(req).await
        }
    }

    async fn dictate(&self, heard: &str, target: Target, app: &str, cfg: &Cfg) -> Option<Outcome> {
        let (style, how) = cfg.for_app(app);
        let local = if cfg.cleanup == "off" {
            heard.trim().to_string()
        } else {
            clean::local(heard, style, &cfg.snippets)
        };
        let mut text = local.clone();
        let mut fallback = false;
        if cfg.cleanup == "ai" {
            self.state.send_modify(|s| s.phase = Phase::Cleaning);
            match self
                .ai_complete(&local, &clean::ai_system(style), cfg.ai_timeout)
                .await
            {
                Some(t) if !t.trim().is_empty() => text = t.trim().to_string(),
                _ => fallback = true,
            }
        }
        if text.is_empty() {
            return Some(Outcome {
                kind: "nothing",
                say: Say {
                    key: "nothing".into(),
                    fields: vec![],
                },
                ..Outcome::default()
            });
        }
        let words = text.split_whitespace().count().max(1).to_string();
        let base = Outcome {
            text: text.clone(),
            fallback,
            ..Outcome::default()
        };
        match target {
            Target::Window | Target::Clipboard => {
                let how = if target == Target::Clipboard {
                    Delivery::Copy
                } else {
                    how
                };
                let first = self.d.machine.typist.deliver(how, text.clone()).await;
                let (kind, key, failed) = match (&first, how) {
                    (Ok(()), Delivery::Type) => ("typed", "typed", None),
                    (Ok(()), Delivery::Paste { .. }) => ("pasted", "pasted", None),
                    (Ok(()), Delivery::Copy) => ("copied", "copied", None),
                    (Err(f), _) => ("copied", "copied_instead", Some(f.clone())),
                };
                if let Some(f) = failed {
                    // Typing refused (no wtype, a compositor without the virtual keyboard): the clipboard has it.
                    if self
                        .d
                        .machine
                        .typist
                        .deliver(Delivery::Copy, text.clone())
                        .await
                        .is_err()
                    {
                        return Some(Outcome {
                            kind: "failed",
                            reason: f.reason.into(),
                            detail: f.detail,
                            ..base
                        });
                    }
                    return Some(Outcome {
                        kind,
                        say: Say {
                            key: key.into(),
                            fields: vec![("words".into(), words)],
                        },
                        reason: f.reason.into(),
                        detail: f.detail,
                        ..base
                    });
                }
                let mut say = Say {
                    key: key.into(),
                    fields: vec![("words".into(), words)],
                };
                if !app.is_empty() && kind != "copied" {
                    say.key = format!("{key}_into");
                    say.fields.push(("app".into(), app.to_string()));
                }
                Some(Outcome { kind, say, ..base })
            }
            Target::Launcher => match self
                .d
                .shell
                .call("launcher.open", json!({"query": text}))
                .await
            {
                Ok(_) => Some(Outcome {
                    kind: "sent",
                    say: Say {
                        key: "to_launcher".into(),
                        fields: vec![],
                    },
                    action: "launcher.open".into(),
                    ..base
                }),
                Err(e) => Some(failed_call(base, "launcher.open", &e)),
            },
            Target::Terminal => {
                // A shell line is never run unread: the user says yes to it first.
                let raw = clean::local(heard, Style::Code, &cfg.snippets);
                self.propose(
                    "terminal.run",
                    json!({"text": raw, "show": true}),
                    Say {
                        key: "terminal".into(),
                        fields: vec![("text".into(), raw.clone())],
                    },
                    "line",
                );
                None
            }
            Target::Ai => self.ask_ai(&text, cfg).await,
        }
    }

    async fn command(&self, heard: &str, app: &str, cfg: &Cfg) -> Option<Outcome> {
        let today = Local::now().date_naive();
        let intent = intent::parse(heard, today);
        // A question waiting: this turn may be its answer.
        if self.state.borrow().pending.is_some() {
            match intent {
                Some(Intent::Yes) => {
                    self.answer(true);
                    return None;
                }
                Some(Intent::No) => {
                    self.answer(false);
                    return None;
                }
                _ => {
                    self.tasks.lock().unwrap().pending_timeout = None;
                    self.state.send_modify(|s| s.pending = None);
                }
            }
        }
        let base = Outcome {
            text: heard.to_string(),
            ..Outcome::default()
        };
        match intent {
            Some(Intent::Run { action, args, say }) => {
                self.run_action(&action, args, say, cfg.confirm_all, base)
                    .await
            }
            Some(Intent::App(name)) => {
                let apps = self.d.apps.clone();
                let n = name.clone();
                let found = tokio::task::spawn_blocking(move || apps(&n))
                    .await
                    .ok()
                    .flatten();
                match found {
                    Some((id, label)) => {
                        let say = Say {
                            key: "opened".into(),
                            fields: vec![("app".into(), label)],
                        };
                        self.run_action(
                            "launcher.launch",
                            json!({"id": id}),
                            say,
                            cfg.confirm_all,
                            base,
                        )
                        .await
                    }
                    None => Some(Outcome {
                        kind: "unknown",
                        say: Say {
                            key: "no_app".into(),
                            fields: vec![("app".into(), name)],
                        },
                        ..base
                    }),
                }
            }
            Some(Intent::Dictate(t)) => self.dictate(&t, Target::Window, app, cfg).await,
            Some(Intent::Ask(q)) => self.ask_ai(&q, cfg).await,
            Some(Intent::Calendar {
                title,
                start,
                all_day,
            }) => {
                let mut args = json!({"title": title, "all_day": all_day});
                let mut fields = vec![("title".to_string(), title.clone())];
                if let Some(t) = start {
                    args["start"] = json!(t.format("%Y-%m-%dT%H:%M").to_string());
                    fields.push((
                        "when".into(),
                        t.format(if all_day {
                            "%Y-%m-%d"
                        } else {
                            "%Y-%m-%d %H:%M"
                        })
                        .to_string(),
                    ));
                }
                let catalogue = self.d.shell.catalogue();
                if class_of(&catalogue, "calendar.add").is_none() {
                    return Some(Outcome {
                        kind: "unavailable",
                        say: Say {
                            key: "no_calendar".into(),
                            fields,
                        },
                        action: "calendar.add".into(),
                        reason: "mod-voice.error.no_calendar".into(),
                        ..base
                    });
                }
                self.run_action(
                    "calendar.add",
                    args,
                    Say {
                        key: "calendar".into(),
                        fields,
                    },
                    true,
                    base,
                )
                .await
            }
            Some(Intent::Yes | Intent::No) => Some(Outcome {
                kind: "nothing",
                say: Say {
                    key: "nothing_to_answer".into(),
                    fields: vec![],
                },
                ..base
            }),
            Some(Intent::CloseWindow) => {
                let ws = self.d.shell.follow("svc.workspaces").borrow().clone();
                let win = ws["windows"]
                    .as_array()
                    .and_then(|w| w.iter().find(|x| x["focused"] == true))
                    .cloned();
                match win.and_then(|w| {
                    w["id"]
                        .as_u64()
                        .map(|id| (id, w["app_id"].as_str().unwrap_or_default().to_string()))
                }) {
                    Some((id, app)) => {
                        let say = Say {
                            key: "close_window".into(),
                            fields: vec![("app".into(), app)],
                        };
                        self.run_action(
                            "window.close",
                            json!({"id": id}),
                            say,
                            cfg.confirm_all,
                            base,
                        )
                        .await
                    }
                    None => Some(Outcome {
                        kind: "unknown",
                        say: Say {
                            key: "no_window".into(),
                            fields: vec![],
                        },
                        ..base
                    }),
                }
            }
            Some(Intent::Hush) => {
                self.hush();
                Some(Outcome {
                    kind: "ran",
                    say: Say {
                        key: "hushed".into(),
                        fields: vec![],
                    },
                    ..base
                })
            }
            Some(Intent::Record) => match self.record_start() {
                Ok(_) => Some(Outcome {
                    kind: "ran",
                    say: Say {
                        key: "recording".into(),
                        fields: vec![],
                    },
                    ..base
                }),
                Err(e) => Some(failed_call(base, "voice.record", &e)),
            },
            Some(Intent::RecordStop) => {
                let _ = self.record_stop();
                Some(Outcome {
                    kind: "ran",
                    say: Say {
                        key: "recorded".into(),
                        fields: vec![],
                    },
                    ..base
                })
            }
            None => self.unknown_command(heard, cfg, base).await,
        }
    }

    /// The catalogue's step, then the AI's (docs/ux/voice.md "Understanding a command" 2 and 3).
    async fn unknown_command(&self, heard: &str, cfg: &Cfg, base: Outcome) -> Option<Outcome> {
        let catalogue = self.d.shell.catalogue();
        let rows: Vec<(String, String)> = catalogue
            .iter()
            .filter(|r| r.class != ReachClass::Never && no_required_args(r.schema.as_ref()))
            .map(|r| (r.id.clone(), (self.d.label)(&r.label)))
            .collect();
        if let Some(id) = intent::from_catalogue(heard, &rows) {
            let label = rows
                .iter()
                .find(|(i, _)| i == id)
                .map(|(_, l)| l.clone())
                .unwrap_or_default();
            let say = Say {
                key: "ran_action".into(),
                fields: vec![("action".into(), label)],
            };
            return self
                .run_action(id, json!({}), say, cfg.confirm_all, base)
                .await;
        }
        if cfg.commands_ai && class_of_use(&self.d.shell, "ai.complete") {
            self.state.send_modify(|s| s.phase = Phase::Thinking);
            (self.d.face)(90);
            let list: Vec<String> = catalogue
                .iter()
                .filter(|r| {
                    r.class != ReachClass::Never
                        && !r.id.starts_with("voice.")
                        && !r.id.contains(".host.")
                })
                .take(400)
                .map(|r| {
                    let args = if r.args.is_empty() {
                        String::new()
                    } else {
                        format!(" {}", r.args)
                    };
                    format!("{}{} — {}", r.id, args, (self.d.label)(&r.label))
                })
                .collect();
            let system = format!(
                "You map a spoken request to one action of a desktop shell. Actions (id, arguments, what it does):\n{}\n\
                 Reply with JSON only: {{\"action\": \"<id>\", \"args\": {{…}}}} for the one action that does what was \
                 asked, or {{\"action\": null}} when none does. Never invent an id.",
                list.join("\n")
            );
            if let Some(answer) = self.ai_complete(heard, &system, cfg.ai_timeout * 2).await
                && let Some((id, args)) = parse_guess(&answer)
                && class_of(&catalogue, &id).is_some_and(|c| c != ReachClass::Never)
            {
                let label = catalogue
                    .iter()
                    .find(|r| r.id == id)
                    .map(|r| (self.d.label)(&r.label))
                    .unwrap_or_default();
                let say = Say {
                    key: "ran_action".into(),
                    fields: vec![("action".into(), label)],
                };
                self.propose(&id, args, say, "guess");
                return None;
            }
        }
        Some(Outcome {
            kind: "unknown",
            say: Say {
                key: "unknown".into(),
                fields: vec![],
            },
            ..base
        })
    }

    async fn run_action(
        &self,
        action: &str,
        args: Value,
        say: Say,
        confirm: bool,
        base: Outcome,
    ) -> Option<Outcome> {
        let catalogue = self.d.shell.catalogue();
        let class = class_of(&catalogue, action);
        match class {
            None => Some(Outcome {
                kind: "unavailable",
                say: Say {
                    key: "unavailable".into(),
                    fields: vec![(
                        "module".into(),
                        action.split('.').next().unwrap_or(action).into(),
                    )],
                },
                action: action.into(),
                reason: "mod-voice.error.action_missing".into(),
                ..base
            }),
            Some(ReachClass::Never) => Some(Outcome {
                kind: "failed",
                action: action.into(),
                reason: "mods.reach.never".into(),
                ..base
            }),
            Some(ReachClass::Ask) => {
                self.propose(action, args, say, "risky");
                None
            }
            Some(ReachClass::Free) if confirm => {
                self.propose(action, args, say, "confirm");
                None
            }
            Some(ReachClass::Free) => Some(self.call_now(action, args, say, base).await),
        }
    }

    async fn call_now(&self, action: &str, args: Value, say: Say, base: Outcome) -> Outcome {
        match self.d.shell.call(action, args).await {
            Ok(_) => Outcome {
                kind: "ran",
                say,
                action: action.into(),
                ..base
            },
            Err(e) => failed_call(base, action, &e),
        }
    }

    /// A command waits for the user's yes: the face asks; `voice.confirm`, Enter/Esc or a spoken yes/no answers.
    fn propose(&self, action: &str, args: Value, say: Say, why: &'static str) {
        let id = self.state.borrow().turn;
        let now = self.now();
        self.state.send_modify(|s| {
            s.phase = Phase::Asking;
            s.pending = Some(Pending {
                id,
                action: action.into(),
                args,
                say,
                why,
                since_ms: now,
            });
        });
        (self.d.face)(96);
        let Some(me) = self.me() else { return };
        let task = tokio::spawn(async move {
            tokio::time::sleep(ASK_TIMEOUT).await;
            if me
                .state
                .borrow()
                .pending
                .as_ref()
                .is_some_and(|p| p.id == id)
            {
                me.answer(false);
            }
        });
        self.tasks.lock().unwrap().pending_timeout = Some(Abort(task));
    }

    /// `voice.confirm {yes}`: the question waiting is answered.
    pub fn answer(&self, yes: bool) -> bool {
        let Some(p) = self.state.borrow().pending.clone() else {
            return false;
        };
        self.tasks.lock().unwrap().pending_timeout = None;
        self.state.send_modify(|s| s.pending = None);
        let base = Outcome {
            text: self.state.borrow().heard.clone(),
            ..Outcome::default()
        };
        if !yes {
            self.finish(Outcome {
                kind: "cancelled",
                say: Say {
                    key: "cancelled".into(),
                    fields: vec![],
                },
                action: p.action,
                ..base
            });
            return true;
        }
        let Some(me) = self.me() else { return true };
        let task = tokio::spawn(async move {
            let o = me.call_now(&p.action, p.args, p.say, base).await;
            me.finish(o);
        });
        // The call runs on its own; it is short (an action), so it is not tracked.
        drop(task);
        true
    }

    /// A voice turn with the AI: the question in its chat, the chat opened; the answer read aloud if wanted.
    async fn ask_ai(&self, text: &str, cfg: &Cfg) -> Option<Outcome> {
        let base = Outcome {
            text: text.to_string(),
            ..Outcome::default()
        };
        if let Err(e) = self.d.shell.call("ai.ask", json!({"text": text})).await {
            let mut o = failed_call(base, "ai.ask", &e);
            if matches!(e, ActionError::Unavailable(_)) {
                o.kind = "unavailable";
                o.say = Say {
                    key: "no_ai".into(),
                    fields: vec![],
                };
            }
            return Some(o);
        }
        let _ = self
            .d
            .shell
            .call("mod.panel.open", json!({"id": "ai", "panel": "ai"}))
            .await;
        if cfg.speak_replies
            && let Some(me) = self.me()
        {
            let task = tokio::spawn(async move { me.speak_reply().await });
            self.tasks.lock().unwrap().ai = Some(Abort(task));
        }
        Some(Outcome {
            kind: "asked",
            say: Say {
                key: "asked".into(),
                fields: vec![],
            },
            action: "ai.ask".into(),
            ..base
        })
    }

    /// Follows `mod.ai` until the answer is whole (only for this, Ma), then speaks its text.
    async fn speak_reply(self: Arc<Self>) {
        let mut rx = self.d.shell.follow("mod.ai");
        let mut seen_busy = false;
        let deadline = tokio::time::sleep(Duration::from_secs(300));
        tokio::pin!(deadline);
        loop {
            let busy = rx.borrow_and_update()["busy"] == true;
            seen_busy |= busy;
            if seen_busy && !busy {
                break;
            }
            tokio::select! {
                () = &mut deadline => return,
                r = rx.changed() => if r.is_err() { return },
            }
        }
        let doc = rx.borrow().clone();
        let last = doc["current"]["messages"]
            .as_array()
            .and_then(|m| m.iter().rev().find(|m| m["role"] == "assistant"))
            .cloned()
            .unwrap_or_default();
        let text: Vec<String> = last["blocks"]
            .as_array()
            .map(|b| {
                b.iter()
                    .filter(|b| b["kind"] == "text")
                    .filter_map(|b| b["text"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        let say = clean::for_speech(&text.join(" "), 1200);
        if !say.is_empty() {
            let _ = self.speak(say);
        }
    }

    /// `ai.complete` with a timeout; `None` when the AI is off, slow or fails.
    async fn ai_complete(&self, prompt: &str, system: &str, timeout: Duration) -> Option<String> {
        let call = self
            .d
            .shell
            .call("ai.complete", json!({"prompt": prompt, "system": system}));
        match tokio::time::timeout(timeout, call).await {
            Ok(Ok(Some(v))) => v["text"].as_str().map(String::from),
            _ => None,
        }
    }

    fn fail(&self, f: Fail) {
        self.finish(Outcome {
            kind: "failed",
            reason: f.reason.into(),
            detail: f.detail,
            ..Outcome::default()
        });
    }

    /// The turn's end: its outcome on the face for a while, in the history, then idle.
    fn finish(&self, o: Outcome) {
        let cfg = self.cfg();
        let failed = matches!(o.kind, "failed" | "unavailable");
        if failed {
            self.cue("error");
        }
        self.state.send_modify(|s| {
            s.phase = if failed { Phase::Failed } else { Phase::Done };
            let turn = Turn {
                id: s.turn,
                at_ms: (self.d.clock)(),
                mode: s.mode,
                heard: s.heard.clone(),
                outcome: o.clone(),
            };
            if cfg.history > 0 && o.kind != "nothing" {
                s.history.push_front(turn);
                s.history.truncate(cfg.history);
            }
            s.outcome = Some(o);
        });
        (self.d.face)(80);
        let Some(me) = self.me() else { return };
        let turn = self.state.borrow().turn;
        let task = tokio::spawn(async move {
            tokio::time::sleep(if failed { SETTLE * 2 } else { SETTLE }).await;
            me.state.send_if_modified(|s| {
                if s.turn != turn || !matches!(s.phase, Phase::Done | Phase::Failed) {
                    return false;
                }
                s.phase = Phase::Idle;
                true
            });
            me.update_face();
        });
        let mut t = self.tasks.lock().unwrap();
        t.turn = None;
        t.settle = Some(Abort(task));
    }

    /// The face's relevance from the state now.
    pub fn update_face(&self) {
        let s = self.state.borrow();
        let r = match s.phase {
            Phase::Asking => 96,
            Phase::Listening => 95,
            Phase::Transcribing | Phase::Cleaning | Phase::Thinking => 90,
            Phase::Done | Phase::Failed => 80,
            Phase::Idle if s.recording.is_some() => 60,
            Phase::Idle if s.speaking => 50,
            Phase::Idle => 0,
        };
        drop(s);
        (self.d.face)(r);
    }

    // ---- Speech

    /// `voice.speak {text}`: Piper into the speakers; a new one stops the one before.
    pub fn speak(&self, text: String) -> Result<Option<Value>, ActionError> {
        let text = text.trim().to_string();
        if text.is_empty() {
            return Err(err("mod-voice.error.args"));
        }
        let cfg = self.cfg();
        let voice = models::voice_path(&self.d.data, &cfg.voice);
        self.hush();
        let (rate, cap) = self
            .d
            .machine
            .synth
            .speak(text, voice)
            .map_err(|f| unavailable(f.reason))?;
        let out = self
            .d
            .machine
            .speakers
            .open(rate)
            .map_err(|f| unavailable(f.reason))?;
        let me = self
            .me()
            .ok_or_else(|| unavailable("mod-voice.error.busy"))?;
        self.state.send_modify(|s| {
            s.speaking = true;
            s.speak_level = 0.0;
        });
        self.update_face();
        let task = tokio::spawn(async move {
            // The whole capture moves in: its guard holds Piper.
            let mut cap = cap;
            let crate::io::Playback { tx, done, guard } = out;
            while let Some(block) = cap.blocks.recv().await {
                let level = audio::level(&block);
                me.state.send_modify(|s| s.speak_level = level);
                if tx.send(block).await.is_err() {
                    break;
                }
            }
            drop(tx);
            let _ = done.await;
            drop(guard);
            me.state.send_modify(|s| {
                s.speaking = false;
                s.speak_level = 0.0;
            });
            me.update_face();
        });
        self.tasks.lock().unwrap().speaker = Some(Abort(task));
        Ok(None)
    }

    /// `voice.hush {}`: speaking stops now.
    pub fn hush(&self) {
        let had = self.tasks.lock().unwrap().speaker.take().is_some();
        if had || self.state.borrow().speaking {
            self.state.send_modify(|s| {
                s.speaking = false;
                s.speak_level = 0.0;
            });
            self.update_face();
        }
    }

    // ---- The recorder

    /// `voice.record {}`: starts a recording (or resumes a paused one); while one runs, stops it.
    pub fn record(&self) -> Result<Option<Value>, ActionError> {
        let running = self
            .state
            .borrow()
            .recording
            .as_ref()
            .map(|r| r.since_ms.is_some());
        match running {
            Some(true) => return self.record_stop(),
            Some(false) => return self.record_resume(),
            None => {}
        }
        self.record_start()
    }

    pub fn record_start(&self) -> Result<Option<Value>, ActionError> {
        if self.state.borrow().recording.is_some() {
            return Err(unavailable("mod-voice.error.recording"));
        }
        if self.state.borrow().phase == Phase::Listening {
            return Err(unavailable("mod-voice.error.busy"));
        }
        self.refresh_setup();
        if !self.state.borrow().setup.recorder {
            return Err(unavailable("mod-voice.error.no_recorder"));
        }
        if let Some(why) = self.microphone_off() {
            return Err(unavailable(why));
        }
        let now = self.now();
        let (id, path) = {
            let lib = self.lib.lock().unwrap();
            lib.ensure_dir()
                .map_err(|_| unavailable("mod-voice.error.disk"))?;
            let id = lib.new_id(now);
            let p = lib.wav(&id);
            (id, p)
        };
        let writer =
            audio::WavWriter::create(&path).map_err(|_| unavailable("mod-voice.error.disk"))?;
        *self.rec.lock().unwrap() = Some(RecWork {
            writer,
            raw: Vec::new(),
            acc: Vec::new(),
        });
        self.state.send_modify(|s| {
            s.recording = Some(RecNow {
                id: id.clone(),
                started_ms: now,
                before_ms: 0,
                since_ms: None,
            });
        });
        if let Err(e) = self.record_resume() {
            *self.rec.lock().unwrap() = None;
            let _ = std::fs::remove_file(&path);
            self.state.send_modify(|s| s.recording = None);
            return Err(e);
        }
        Ok(Some(json!({"id": id})))
    }

    /// The microphone opened again for the paused recording.
    pub fn record_resume(&self) -> Result<Option<Value>, ActionError> {
        if !self
            .state
            .borrow()
            .recording
            .as_ref()
            .is_some_and(|r| r.since_ms.is_none())
        {
            return Err(err("mod-voice.error.not_recording"));
        }
        let capture = self
            .d
            .machine
            .mic
            .open()
            .map_err(|f| unavailable(f.reason))?;
        let now = self.now();
        self.state.send_modify(|s| {
            if let Some(r) = s.recording.as_mut() {
                r.since_ms = Some(now);
            }
            s.mic = MicState {
                live: true,
                use_: "record",
                since_ms: now,
                level: 0.0,
            };
        });
        self.update_face();
        let me = self
            .me()
            .ok_or_else(|| unavailable("mod-voice.error.busy"))?;
        let task = tokio::spawn(async move {
            // The whole capture moves in (not only its channel): its guard holds the microphone's program.
            let mut capture = capture;
            while let Some(block) = capture.blocks.recv().await {
                let level = audio::level(&block);
                {
                    let mut g = me.rec.lock().unwrap();
                    let Some(w) = g.as_mut() else { break };
                    if w.writer.write(&block).is_err() {
                        break;
                    }
                    w.acc.extend_from_slice(&block);
                    while w.acc.len() >= audio::PEAK_SAMPLES {
                        let rest = w.acc.split_off(audio::PEAK_SAMPLES);
                        let p = audio::peak(&w.acc);
                        w.raw.push(p);
                        w.acc = rest;
                    }
                }
                me.state.send_modify(|s| s.mic.level = level);
            }
            // The program ended on its own (the device went away): the recording is kept as it is.
            if me
                .state
                .borrow()
                .recording
                .as_ref()
                .is_some_and(|r| r.since_ms.is_some())
            {
                let _ = me.record_stop();
            }
        });
        self.tasks.lock().unwrap().recorder = Some(Abort(task));
        Ok(None)
    }

    /// `voice.record.pause {}`: the microphone closes; the recording waits.
    pub fn record_pause(&self) -> Result<Option<Value>, ActionError> {
        let now = self.now();
        let running = self
            .state
            .borrow()
            .recording
            .as_ref()
            .and_then(|r| r.since_ms);
        let Some(since) = running else {
            return Err(err("mod-voice.error.not_recording"));
        };
        self.tasks.lock().unwrap().recorder = None;
        self.state.send_modify(|s| {
            if let Some(r) = s.recording.as_mut() {
                r.before_ms += u64::try_from(now - since).unwrap_or(0);
                r.since_ms = None;
            }
            s.mic = MicState::default();
        });
        self.update_face();
        Ok(None)
    }

    /// `voice.record.stop {}`: the recording is finished and joins the library.
    pub fn record_stop(&self) -> Result<Option<Value>, ActionError> {
        let Some(now_rec) = self.state.borrow().recording.clone() else {
            return Err(err("mod-voice.error.not_recording"));
        };
        self.tasks.lock().unwrap().recorder = None;
        let work = self.rec.lock().unwrap().take();
        self.state.send_modify(|s| {
            s.recording = None;
            if s.mic.use_ == "record" {
                s.mic = MicState::default();
            }
        });
        let Some(mut work) = work else {
            self.update_face();
            return Ok(None);
        };
        if !work.acc.is_empty() {
            work.raw.push(audio::peak(&work.acc));
        }
        let samples = work.writer.samples();
        let _ = work.writer.finish();
        let lib_path = self.lib.lock().unwrap().wav(&now_rec.id);
        if audio::ms_of(samples) < 300 {
            // Nothing worth keeping (a double press).
            let _ = std::fs::remove_file(&lib_path);
            self.update_face();
            return Ok(Some(json!({"kept": false})));
        }
        let rec = Recording {
            id: now_rec.id.clone(),
            title: String::new(),
            created_ms: now_rec.started_ms,
            duration_ms: audio::ms_of(samples),
            peaks: audio::bars(&work.raw, audio::PEAKS),
            transcript: String::new(),
            bytes: 0,
        };
        let cfg = self.cfg();
        {
            let mut lib = self.lib.lock().unwrap();
            let _ = lib.add(rec);
            lib.retain(cfg.keep_days, self.now());
        }
        self.state.send_modify(|s| s.library += 1);
        self.update_face();
        if cfg.auto_transcribe {
            let _ = self.transcribe(&now_rec.id);
        }
        Ok(Some(json!({"id": now_rec.id, "kept": true})))
    }

    // ---- The library

    fn known(&self, id: &str) -> Result<Recording, ActionError> {
        self.lib
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .ok_or_else(|| err("mod-voice.error.unknown_recording"))
    }

    pub fn rename(&self, id: &str, title: &str) -> Result<Option<Value>, ActionError> {
        self.known(id)?;
        self.lib
            .lock()
            .unwrap()
            .rename(id, title)
            .ok_or_else(|| unavailable("mod-voice.error.disk"))?;
        self.state.send_modify(|s| s.library += 1);
        Ok(None)
    }

    pub fn delete(&self, id: &str) -> Result<Option<Value>, ActionError> {
        self.known(id)?;
        if self
            .state
            .borrow()
            .playing
            .as_ref()
            .is_some_and(|p| p.id == id)
        {
            self.stop_playing();
        }
        self.lib.lock().unwrap().delete(id);
        self.state.send_modify(|s| s.library += 1);
        Ok(None)
    }

    pub fn trim(&self, id: &str, start_ms: u64, end_ms: u64) -> Result<Option<Value>, ActionError> {
        self.known(id)?;
        if self
            .state
            .borrow()
            .playing
            .as_ref()
            .is_some_and(|p| p.id == id)
        {
            self.stop_playing();
        }
        let r = self
            .lib
            .lock()
            .unwrap()
            .trim(id, start_ms, end_ms)
            .map_err(err)?;
        self.state.send_modify(|s| s.library += 1);
        Ok(Some(json!({"duration_ms": r.duration_ms})))
    }

    /// `voice.transcribe {id}`: the recording's words, by the same recognizer; kept in its sidecar.
    pub fn transcribe(&self, id: &str) -> Result<Option<Value>, ActionError> {
        self.known(id)?;
        self.refresh_setup();
        if let Some(why) = self
            .not_ready(&self.state.borrow())
            .filter(|w| *w != "mod-voice.error.no_recorder")
        {
            return Err(unavailable(why));
        }
        if self.state.borrow().transcribing.contains(id) {
            return Ok(None);
        }
        let me = self
            .me()
            .ok_or_else(|| unavailable("mod-voice.error.busy"))?;
        let wav = self.lib.lock().unwrap().wav(id);
        let (cfg, key) = (self.cfg(), id.to_string());
        self.state.send_modify(|s| {
            s.transcribing.insert(key.clone());
        });
        let task = tokio::spawn(async move {
            let r = me.transcribe_file(&wav, &cfg).await;
            let text = match r {
                Ok(t) if !t.is_empty() => t,
                Ok(_) => String::new(),
                Err(f) => {
                    tracing::warn!(reason = f.reason, "voice: a recording's transcript failed");
                    String::new()
                }
            };
            me.lib.lock().unwrap().set_transcript(&key, &text);
            me.state.send_modify(|s| {
                s.transcribing.remove(&key);
                s.library += 1;
            });
            me.tasks.lock().unwrap().transcripts.remove(&key);
        });
        self.tasks
            .lock()
            .unwrap()
            .transcripts
            .insert(id.to_string(), Abort(task));
        Ok(None)
    }

    pub async fn copy_text(&self, id: &str) -> Result<Option<Value>, ActionError> {
        let r = self.known(id)?;
        if r.transcript.is_empty() {
            return Err(err("mod-voice.error.no_transcript"));
        }
        self.d
            .machine
            .typist
            .deliver(Delivery::Copy, r.transcript)
            .await
            .map_err(|f| unavailable(f.reason))?;
        Ok(None)
    }

    /// `voice.share {id}`: the transcript to the AI, as a question about the memo.
    pub async fn share(&self, id: &str, prompt: &str) -> Result<Option<Value>, ActionError> {
        let r = self.known(id)?;
        if r.transcript.is_empty() {
            return Err(err("mod-voice.error.no_transcript"));
        }
        let text = format!("{prompt}\n\n{}", r.transcript);
        self.d.shell.call("ai.ask", json!({"text": text})).await?;
        let _ = self
            .d
            .shell
            .call("mod.panel.open", json!({"id": "ai", "panel": "ai"}))
            .await;
        Ok(None)
    }

    // ---- The player

    /// `voice.play {id, from_ms?}`: plays a recording from a point (a click on its waveform); the one before stops.
    pub fn play(&self, id: &str, from_ms: Option<u64>) -> Result<Option<Value>, ActionError> {
        let r = self.known(id)?;
        let paused_at = self
            .state
            .borrow()
            .playing
            .as_ref()
            .filter(|p| p.id == id && p.since_ms.is_none())
            .map(|p| p.offset_ms);
        let from = from_ms
            .or(paused_at)
            .unwrap_or(0)
            .min(r.duration_ms.saturating_sub(1));
        self.stop_playing();
        let wav = self.lib.lock().unwrap().wav(id);
        let pcm = audio::read_wav_file(&wav)
            .ok_or_else(|| unavailable("mod-voice.error.recording_gone"))?;
        let out = self
            .d
            .machine
            .speakers
            .open(audio::RATE)
            .map_err(|f| unavailable(f.reason))?;
        let now = self.now();
        let duration = audio::ms_of(pcm.len());
        self.state.send_modify(|s| {
            s.playing = Some(PlayNow {
                id: id.into(),
                offset_ms: from,
                since_ms: Some(now),
                duration_ms: duration,
            });
        });
        let me = self
            .me()
            .ok_or_else(|| unavailable("mod-voice.error.busy"))?;
        let key = id.to_string();
        let task = tokio::spawn(async move {
            let crate::io::Playback { tx, done, guard } = out;
            let start = audio::samples_of(from).min(pcm.len());
            for block in pcm[start..].chunks(audio::PEAK_SAMPLES) {
                if tx.send(block.to_vec()).await.is_err() {
                    break;
                }
            }
            drop(tx);
            let _ = done.await;
            drop(guard);
            me.state.send_if_modified(|s| {
                if s.playing
                    .as_ref()
                    .is_some_and(|p| p.id == key && p.since_ms.is_some())
                {
                    s.playing = None;
                    return true;
                }
                false
            });
        });
        self.tasks.lock().unwrap().player = Some(Abort(task));
        Ok(None)
    }

    /// `voice.pause {}`: playing stops where it is (Play goes on from there).
    pub fn pause_playing(&self) -> Result<Option<Value>, ActionError> {
        let now = self.now();
        let Some(p) = self.state.borrow().playing.clone() else {
            return Ok(None);
        };
        self.tasks.lock().unwrap().player = None;
        if let Some(since) = p.since_ms {
            let at = (p.offset_ms + u64::try_from(now - since).unwrap_or(0)).min(p.duration_ms);
            self.state.send_modify(|s| {
                s.playing = Some(PlayNow {
                    offset_ms: at,
                    since_ms: None,
                    ..p.clone()
                })
            });
        }
        Ok(None)
    }

    pub fn stop_playing(&self) {
        self.tasks.lock().unwrap().player = None;
        self.state.send_if_modified(|s| s.playing.take().is_some());
    }

    // ---- Downloads

    /// `voice.fetch {kind: model|voice, name}`: the user said yes to the download the views showed with its size.
    pub fn fetch(&self, kind: &str, name: &str) -> Result<Option<Value>, ActionError> {
        let (key, jobs): (String, Vec<(String, PathBuf)>) = match kind {
            "model" => {
                models::model(name).ok_or_else(|| err("mod-voice.error.unknown_model"))?;
                (
                    format!("model:{name}"),
                    vec![(
                        models::model_url(name),
                        models::model_file(&self.d.data, name),
                    )],
                )
            }
            "voice" => {
                let [onnx, json] =
                    models::voice_urls(name).ok_or_else(|| err("mod-voice.error.unknown_voice"))?;
                let path = models::voice_path(&self.d.data, name);
                let mut cfg_path = path.as_os_str().to_owned();
                cfg_path.push(".json");
                (
                    format!("voice:{name}"),
                    vec![(json, PathBuf::from(cfg_path)), (onnx, path)],
                )
            }
            _ => return Err(err("mod-voice.error.args")),
        };
        if self.tasks.lock().unwrap().fetches.contains_key(&key) {
            return Ok(None);
        }
        let me = self
            .me()
            .ok_or_else(|| unavailable("mod-voice.error.busy"))?;
        let k = key.clone();
        self.state.send_modify(|s| {
            s.fetching.insert(k.clone(), (0, 0));
            if s.fetch_error.as_ref().is_some_and(|(e, _)| *e == k) {
                s.fetch_error = None;
            }
        });
        let task = tokio::spawn(async move {
            let mut result = Ok(());
            for (url, dest) in jobs {
                let (tx, mut rx) = watch::channel((0u64, 0u64));
                let fetch = me.d.machine.fetch.fetch(url, dest, tx);
                tokio::pin!(fetch);
                let r = loop {
                    tokio::select! {
                        r = &mut fetch => break r,
                        c = rx.changed() => {
                            if c.is_err() { continue; }
                            let p = *rx.borrow_and_update();
                            // A percent at a time: the document is not a byte counter.
                            me.state.send_if_modified(|s| {
                                let e = s.fetching.entry(k.clone()).or_default();
                                                                if crate::doc::pct(*e) == crate::doc::pct(p) && e.1 == p.1 { return false; }
                                *e = p;
                                true
                            });
                        }
                    }
                };
                if r.is_err() {
                    result = r;
                    break;
                }
            }
            me.state.send_modify(|s| {
                s.fetching.remove(&k);
                if let Err(f) = result {
                    s.fetch_error = Some((k.clone(), f));
                }
            });
            me.tasks.lock().unwrap().fetches.remove(&k);
            me.refresh_setup();
        });
        self.tasks.lock().unwrap().fetches.insert(key, Abort(task));
        Ok(None)
    }

    /// `voice.fetch.cancel {kind, name}`: the download stops; its part stays for a resume.
    pub fn fetch_cancel(&self, kind: &str, name: &str) {
        let key = format!("{kind}:{name}");
        self.tasks.lock().unwrap().fetches.remove(&key);
        self.state.send_modify(|s| {
            s.fetching.remove(&key);
        });
    }

    /// `voice.forget {kind: model, name}`: a downloaded model is removed from the disk.
    pub fn forget(&self, kind: &str, name: &str) -> Result<Option<Value>, ActionError> {
        if kind != "model" || models::model(name).is_none() {
            return Err(err("mod-voice.error.unknown_model"));
        }
        let p = models::model_file(&self.d.data, name);
        let _ = std::fs::remove_file(&p);
        let mut part = p.into_os_string();
        part.push(".part");
        let _ = std::fs::remove_file(PathBuf::from(part));
        self.refresh_setup();
        Ok(None)
    }

    /// `voice.repeat {}`: the last dictated text typed again (Wispr's "paste last transcript").
    pub async fn repeat(&self, id: Option<u64>) -> Result<Option<Value>, ActionError> {
        let text = {
            let s = self.state.borrow();
            s.history
                .iter()
                .find(|t| id.is_none_or(|i| t.id == i) && !t.outcome.text.is_empty())
                .map(|t| t.outcome.text.clone())
        };
        let text = text.ok_or_else(|| err("mod-voice.error.nothing"))?;
        let (_, how) = self.cfg().for_app(&self.focused_app());
        self.d
            .machine
            .typist
            .deliver(how, text)
            .await
            .map_err(|f| unavailable(f.reason))?;
        Ok(None)
    }

    /// `voice.copy {turn?}`: a turn's text on the clipboard.
    pub async fn copy(&self, id: Option<u64>) -> Result<Option<Value>, ActionError> {
        let text = {
            let s = self.state.borrow();
            s.history
                .iter()
                .find(|t| id.is_none_or(|i| t.id == i))
                .map(|t| {
                    if t.outcome.text.is_empty() {
                        t.heard.clone()
                    } else {
                        t.outcome.text.clone()
                    }
                })
        };
        let text = text
            .filter(|t| !t.is_empty())
            .ok_or_else(|| err("mod-voice.error.nothing"))?;
        self.d
            .machine
            .typist
            .deliver(Delivery::Copy, text)
            .await
            .map_err(|f| unavailable(f.reason))?;
        Ok(None)
    }

    /// `voice.say {text}`: a command from typed words (the launcher's `> say …`): the grammar without the microphone.
    pub async fn say(&self, text: &str) -> Result<Option<Value>, ActionError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(err("mod-voice.error.args"));
        }
        if self.state.borrow().phase.busy() {
            return Err(unavailable("mod-voice.error.busy"));
        }
        let turn = self.state.borrow().turn + 1;
        let app = self.focused_app();
        self.state.send_modify(|s| {
            s.turn = turn;
            s.mode = Mode::Command;
            s.heard = text.to_string();
            s.outcome = None;
            s.phase = Phase::Thinking;
        });
        let cfg = self.cfg();
        if let Some(o) = self.command(text, &app, &cfg).await {
            let kind = o.kind;
            self.finish(o);
            return Ok(Some(json!({"outcome": kind})));
        }
        Ok(Some(json!({"outcome": self.state.borrow().phase.id()})))
    }
}

fn failed_call(base: Outcome, action: &str, e: &ActionError) -> Outcome {
    let (kind, reason) = match e {
        ActionError::Unavailable(r) => ("unavailable", r.clone()),
        ActionError::Invalid(r) | ActionError::Internal(r) => ("failed", r.clone()),
    };
    Outcome {
        kind,
        say: Say {
            key: "failed".into(),
            fields: vec![("action".into(), action.into())],
        },
        action: action.into(),
        reason,
        ..base
    }
}

/// Whether the action takes no argument it requires (the catalogue's step runs it bare).
fn no_required_args(schema: Option<&Value>) -> bool {
    schema.and_then(Value::as_array).is_none_or(|a| {
        a.iter()
            .all(|x| x["optional"] == true || x.get("default").is_some_and(|d| !d.is_null()))
    })
}

/// Whether `action` is registered now (a use the manifest names may be off).
fn class_of_use(shell: &Arc<dyn Shell>, action: &str) -> bool {
    class_of(&shell.catalogue(), action).is_some()
}

/// The AI's answer to the command prompt: `{"action": "<id>", "args": {…}}`, also inside a code block or prose.
pub fn parse_guess(answer: &str) -> Option<(String, Value)> {
    let start = answer.find('{')?;
    let end = answer.rfind('}')?;
    let v: Value = serde_json::from_str(answer.get(start..=end)?).ok()?;
    let id = v["action"].as_str()?.trim().to_string();
    if id.is_empty() || id.contains(char::is_whitespace) {
        return None;
    }
    let args = match &v["args"] {
        Value::Object(_) => v["args"].clone(),
        _ => json!({}),
    };
    Some((id, args))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_are_read_from_prose_and_code() {
        assert_eq!(
            parse_guess("```json\n{\"action\": \"timer.start\", \"args\": {\"minutes\": 3}}\n```"),
            Some(("timer.start".into(), json!({"minutes": 3})))
        );
        assert_eq!(parse_guess("{\"action\": null}"), None);
        assert_eq!(
            parse_guess("I think {\"action\": \"idle.lock_now\"}"),
            Some(("idle.lock_now".into(), json!({})))
        );
        assert_eq!(parse_guess("nope"), None);
    }

    #[test]
    fn schemas_without_required_args() {
        assert!(no_required_args(None));
        assert!(no_required_args(Some(
            &json!([{"name": "on", "optional": true}])
        )));
        assert!(!no_required_args(Some(&json!([{"name": "rule"}]))));
    }
}
