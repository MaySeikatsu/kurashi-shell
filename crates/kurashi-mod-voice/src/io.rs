//! The mod's edges to the machine, behind traits so the behaviour tests run on WAV data and fakes (never the real
//! microphone): the microphone, the recognizer, typing, the speakers, speech synthesis, downloads and the programs on
//! `PATH`. The real ones are child programs started for one turn and ended with it (`programs.rs`, the K-draft in
//! docs/ux/voice.md).

use std::path::PathBuf;

use kurashi_mod_api::BoxFuture;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;

/// Why something failed: an i18n key the views show, and a detail for the curious (a program's last line).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fail {
    pub reason: &'static str,
    pub detail: String,
}

impl Fail {
    pub fn new(reason: &'static str, detail: impl Into<String>) -> Self {
        Self {
            reason,
            detail: detail.into(),
        }
    }
}

/// Aborts its task when dropped: the task owns the child program (`kill_on_drop`), so the program ends with it.
pub struct Abort(pub JoinHandle<()>);

impl Drop for Abort {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// A live input: blocks of 16 kHz mono PCM as they come; dropping it ends the program, so the microphone is closed for
/// certain. The channel ends when the program does.
pub struct Capture {
    pub blocks: mpsc::Receiver<Vec<i16>>,
    pub guard: Box<dyn Send + Sync>,
}

pub trait Mic: Send + Sync + 'static {
    /// The microphone, open now; `name` is how the sound server lists the stream.
    fn open(&self) -> Result<Capture, Fail>;
}

/// One recognition: a WAV, the language (`auto` or a code), the words to spell right, the model file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SttRequest {
    pub wav: PathBuf,
    pub language: String,
    pub prompt: String,
    pub model: PathBuf,
}

pub trait Recognizer: Send + Sync + 'static {
    fn transcribe(&self, req: SttRequest) -> BoxFuture<Result<String, Fail>>;
}

/// How dictated text reaches the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// Typed by the virtual keyboard (`wtype`).
    Type,
    /// On the clipboard, then Ctrl+V (Ctrl+Shift+V in a terminal).
    Paste { terminal: bool },
    /// On the clipboard only.
    Copy,
}

impl Delivery {
    pub fn id(self) -> &'static str {
        match self {
            Self::Type => "type",
            Self::Paste { .. } => "paste",
            Self::Copy => "clipboard",
        }
    }
}

pub trait Typist: Send + Sync + 'static {
    fn deliver(&self, how: Delivery, text: String) -> BoxFuture<Result<(), Fail>>;
}

/// A playback stream: send blocks; dropping `tx` lets it play out, and `done` fires at its end. Dropping `guard` stops
/// it at once.
pub struct Playback {
    pub tx: mpsc::Sender<Vec<i16>>,
    pub done: oneshot::Receiver<()>,
    pub guard: Box<dyn Send + Sync>,
}

pub trait Speakers: Send + Sync + 'static {
    fn open(&self, rate: u32) -> Result<Playback, Fail>;
}

/// Speech from text: the voice's rate and its blocks as they are made.
pub trait Synth: Send + Sync + 'static {
    fn speak(&self, text: String, voice: PathBuf) -> Result<(u32, Capture), Fail>;
}

/// A download to `dest` (resumed from `dest.part`), `progress` = (bytes, total).
/// A download's progress: bytes got and the whole.
pub type Progress = watch::Sender<(u64, u64)>;

pub trait Fetch: Send + Sync + 'static {
    fn fetch(&self, url: String, dest: PathBuf, progress: Progress) -> BoxFuture<Result<(), Fail>>;
}

/// Whether a program is on the daemon's `PATH`.
pub trait Programs: Send + Sync + 'static {
    fn has(&self, name: &str) -> bool;
}

/// Everything the engine reaches outside the shell.
#[derive(Clone)]
pub struct Machine {
    pub mic: std::sync::Arc<dyn Mic>,
    pub whisper: std::sync::Arc<dyn Recognizer>,
    pub cloud: std::sync::Arc<dyn Recognizer>,
    pub typist: std::sync::Arc<dyn Typist>,
    pub speakers: std::sync::Arc<dyn Speakers>,
    pub synth: std::sync::Arc<dyn Synth>,
    pub fetch: std::sync::Arc<dyn Fetch>,
    pub programs: std::sync::Arc<dyn Programs>,
}
