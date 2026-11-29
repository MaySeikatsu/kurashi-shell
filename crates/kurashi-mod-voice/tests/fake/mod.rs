//! The machine and the shell as the voice engine sees them in the tests: a microphone that plays a WAV the test made
//! (never the real one), a recognizer that answers what the test says, a typist, speakers and a synthesizer that keep
//! what they got, downloads that write a file, the programs the test says are installed, and a shell whose documents,
//! catalogue and answers the test sets. Every call is recorded.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kurashi_mod_api::{ActionError, BoxFuture, ReachClass, Reachable, Settings, Values};
use kurashi_mod_voice::audio::{self, LEVEL_SAMPLES};
use kurashi_mod_voice::engine::{Deps, Shared};
use kurashi_mod_voice::io::{
    Abort, Capture, Delivery, Fail, Fetch, Machine, Mic, Playback, Programs, Recognizer, Speakers,
    SttRequest, Synth, Typist,
};
use kurashi_mod_voice::programs::CloudCfg;
use kurashi_mod_voice::shell::Shell;
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot, watch};

/// Speech-loud tone for `ms`, then silence for `quiet_ms` (what a person saying a few words sounds like to the level).
pub fn utterance(ms: u64, quiet_ms: u64) -> Vec<i16> {
    let mut pcm: Vec<i16> = (0..audio::samples_of(ms))
        .map(|i| {
            let t = i as f32 / audio::RATE as f32;
            (9000.0 * (t * 220.0 * std::f32::consts::TAU).sin()) as i16
        })
        .collect();
    pcm.extend(std::iter::repeat_n(0i16, audio::samples_of(quiet_ms)));
    pcm
}

/// Plays `pcm` as a microphone would, a block per 1/15 s; then stays open (silence) until dropped.
#[derive(Default)]
pub struct FakeMic {
    pub pcm: Mutex<Vec<i16>>,
    pub opens: AtomicUsize,
    pub live: Arc<AtomicBool>,
    pub broken: AtomicBool,
}

struct Live(Arc<AtomicBool>);
impl Drop for Live {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl Mic for FakeMic {
    fn open(&self) -> Result<Capture, Fail> {
        if self.broken.load(Ordering::SeqCst) {
            return Err(Fail::new("mod-voice.error.no_program", "pw-record"));
        }
        self.opens.fetch_add(1, Ordering::SeqCst);
        self.live.store(true, Ordering::SeqCst);
        let pcm = self.pcm.lock().unwrap().clone();
        let (tx, rx) = mpsc::channel(8);
        let live = Live(self.live.clone());
        let task = tokio::spawn(async move {
            let _live = live;
            for block in pcm.chunks(LEVEL_SAMPLES) {
                tokio::time::sleep(Duration::from_millis(66)).await;
                if tx.send(block.to_vec()).await.is_err() {
                    return;
                }
            }
            loop {
                tokio::time::sleep(Duration::from_millis(66)).await;
                if tx.send(vec![0; LEVEL_SAMPLES]).await.is_err() {
                    return;
                }
            }
        });
        Ok(Capture {
            blocks: rx,
            guard: Box::new(Abort(task)),
        })
    }
}

#[derive(Default)]
pub struct FakeStt {
    pub text: Mutex<String>,
    pub fail: Mutex<Option<Fail>>,
    pub requests: Mutex<Vec<(SttRequest, usize)>>,
}

impl Recognizer for FakeStt {
    fn transcribe(&self, req: SttRequest) -> BoxFuture<Result<String, Fail>> {
        let samples = audio::read_wav_file(&req.wav).map_or(0, |p| p.len());
        self.requests.lock().unwrap().push((req, samples));
        let r = match self.fail.lock().unwrap().clone() {
            Some(f) => Err(f),
            None => Ok(self.text.lock().unwrap().clone()),
        };
        Box::pin(async move {
            tokio::time::sleep(Duration::from_millis(200)).await;
            r
        })
    }
}

#[derive(Default)]
pub struct FakeTypist {
    pub got: Mutex<Vec<(Delivery, String)>>,
    pub refuse_typing: AtomicBool,
}

impl Typist for FakeTypist {
    fn deliver(&self, how: Delivery, text: String) -> BoxFuture<Result<(), Fail>> {
        let r = if how == Delivery::Type && self.refuse_typing.load(Ordering::SeqCst) {
            Err(Fail::new(
                "mod-voice.error.typing",
                "wtype: Compositor does not support the virtual keyboard protocol",
            ))
        } else {
            self.got.lock().unwrap().push((how, text));
            Ok(())
        };
        Box::pin(async move { r })
    }
}

#[derive(Default)]
pub struct FakeSpeakers {
    pub samples: Arc<AtomicUsize>,
    pub opens: AtomicUsize,
}

impl Speakers for FakeSpeakers {
    fn open(&self, rate: u32) -> Result<Playback, Fail> {
        let _ = rate;
        self.opens.fetch_add(1, Ordering::SeqCst);
        let (tx, mut rx) = mpsc::channel::<Vec<i16>>(2);
        let (done_tx, done) = oneshot::channel();
        let count = self.samples.clone();
        let task = tokio::spawn(async move {
            // Real time: 0.1 s of audio takes 0.1 s.
            while let Some(b) = rx.recv().await {
                tokio::time::sleep(Duration::from_millis(audio::ms_of(b.len()))).await;
                count.fetch_add(b.len(), Ordering::SeqCst);
            }
            let _ = done_tx.send(());
        });
        Ok(Playback {
            tx,
            done,
            guard: Box::new(Abort(task)),
        })
    }
}

#[derive(Default)]
pub struct FakeSynth {
    pub said: Mutex<Vec<String>>,
}

impl Synth for FakeSynth {
    fn speak(&self, text: String, voice: PathBuf) -> Result<(u32, Capture), Fail> {
        if !voice.is_file() {
            return Err(Fail::new("mod-voice.error.no_voice", ""));
        }
        self.said.lock().unwrap().push(text);
        let (tx, rx) = mpsc::channel(8);
        let task = tokio::spawn(async move {
            for b in utterance(500, 0).chunks(LEVEL_SAMPLES) {
                if tx.send(b.to_vec()).await.is_err() {
                    return;
                }
            }
        });
        Ok((
            16_000,
            Capture {
                blocks: rx,
                guard: Box::new(Abort(task)),
            },
        ))
    }
}

#[derive(Default)]
pub struct FakeFetch {
    pub urls: Mutex<Vec<String>>,
    pub fail: AtomicBool,
}

impl Fetch for FakeFetch {
    fn fetch(
        &self,
        url: String,
        dest: PathBuf,
        progress: watch::Sender<(u64, u64)>,
    ) -> BoxFuture<Result<(), Fail>> {
        self.urls.lock().unwrap().push(url);
        let fail = self.fail.load(Ordering::SeqCst);
        Box::pin(async move {
            for i in 1..=4u64 {
                tokio::time::sleep(Duration::from_millis(100)).await;
                let _ = progress.send((i * 25, 100));
                if fail && i == 2 {
                    return Err(Fail::new(
                        "mod-voice.error.offline",
                        "the network went away",
                    ));
                }
            }
            std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
            std::fs::write(&dest, b"model").unwrap();
            Ok(())
        })
    }
}

pub struct FakePrograms(pub Mutex<BTreeSet<String>>);

impl FakePrograms {
    pub fn all() -> Self {
        Self(Mutex::new(
            [
                "pw-record",
                "pw-cat",
                "whisper-cli",
                "wtype",
                "wl-copy",
                "piper",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
        ))
    }
}

impl Programs for FakePrograms {
    fn has(&self, name: &str) -> bool {
        self.0.lock().unwrap().contains(name)
    }
}

type Handler = Box<dyn Fn(&Value) -> Result<Option<Value>, ActionError> + Send + Sync>;

/// The shell: documents the test sets, the catalogue (id → class, schema), handlers, every call recorded.
#[derive(Default)]
pub struct FakeShell {
    docs: Mutex<BTreeMap<String, watch::Sender<Value>>>,
    pub calls: Mutex<Vec<(String, Value)>>,
    handlers: Mutex<BTreeMap<String, Handler>>,
    pub catalogue: Mutex<Vec<Reachable>>,
}

impl FakeShell {
    pub fn set(&self, doc: &str, v: Value) {
        self.sender(doc).send_replace(v);
    }
    fn sender(&self, doc: &str) -> watch::Sender<Value> {
        self.docs
            .lock()
            .unwrap()
            .entry(doc.into())
            .or_insert_with(|| watch::channel(json!({"available": false})).0)
            .clone()
    }
    pub fn followers(&self, doc: &str) -> usize {
        self.docs
            .lock()
            .unwrap()
            .get(doc)
            .map_or(0, |d| d.receiver_count())
    }
    /// An action the shell has now, with its class and label; `f` answers it.
    pub fn has(
        &self,
        id: &str,
        class: ReachClass,
        label: &str,
        f: impl Fn(&Value) -> Result<Option<Value>, ActionError> + Send + Sync + 'static,
    ) {
        self.catalogue.lock().unwrap().push(Reachable {
            id: id.into(),
            label: label.into(),
            args: String::new(),
            schema: None,
            module: None,
            class,
        });
        self.handlers.lock().unwrap().insert(id.into(), Box::new(f));
    }
    pub fn ok(&self, id: &str, class: ReachClass) {
        self.has(id, class, &format!("action.{id}"), |_| Ok(None));
    }
    pub fn called(&self, id: &str) -> Vec<Value> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(a, _)| a == id)
            .map(|(_, v)| v.clone())
            .collect()
    }
}

impl Shell for FakeShell {
    fn follow(&self, doc: &str) -> watch::Receiver<Value> {
        self.sender(doc).subscribe()
    }
    fn call(&self, action: &str, args: Value) -> BoxFuture<Result<Option<Value>, ActionError>> {
        self.calls
            .lock()
            .unwrap()
            .push((action.into(), args.clone()));
        let r = match self.handlers.lock().unwrap().get(action) {
            Some(h) => h(&args),
            None => Err(ActionError::Unavailable("mods.uses.unavailable".into())),
        };
        Box::pin(async move { r })
    }
    fn catalogue(&self) -> Vec<Reachable> {
        self.catalogue.lock().unwrap().clone()
    }
}

pub struct Rig {
    pub dir: tempfile::TempDir,
    pub mic: Arc<FakeMic>,
    pub stt: Arc<FakeStt>,
    pub typist: Arc<FakeTypist>,
    pub speakers: Arc<FakeSpeakers>,
    pub synth: Arc<FakeSynth>,
    pub fetch: Arc<FakeFetch>,
    pub programs: Arc<FakePrograms>,
    pub shell: Arc<FakeShell>,
    pub settings: watch::Sender<Values>,
    pub faces: Arc<Mutex<Vec<u8>>>,
    pub s: Arc<Shared>,
}

impl Rig {
    /// A rig with every program, the model `base` on disk, the timer's action and `settings` over the defaults.
    pub fn new(settings: Value) -> Self {
        Self::with(settings, true)
    }

    pub fn with(settings: Value, model: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        if model {
            std::fs::create_dir_all(data.join("models")).unwrap();
            std::fs::write(data.join("models/ggml-base.bin"), b"m").unwrap();
        }
        let mut values = Values::new();
        values.insert("cues".into(), json!(false));
        if let Value::Object(o) = settings {
            for (k, v) in o {
                values.insert(k, v);
            }
        }
        let (settings_tx, settings_rx) = watch::channel(values);
        let mic = Arc::new(FakeMic::default());
        let stt = Arc::new(FakeStt::default());
        let typist = Arc::new(FakeTypist::default());
        let speakers = Arc::new(FakeSpeakers::default());
        let synth = Arc::new(FakeSynth::default());
        let fetch = Arc::new(FakeFetch::default());
        let programs = Arc::new(FakePrograms::all());
        let shell = Arc::new(FakeShell::default());
        shell.ok("timer.start", ReachClass::Free);
        shell.ok("launcher.open", ReachClass::Free);
        shell.ok("launcher.launch", ReachClass::Free);
        shell.ok("mod.panel.open", ReachClass::Free);
        let faces = Arc::new(Mutex::new(Vec::new()));
        let f = faces.clone();
        let machine = Machine {
            mic: mic.clone(),
            whisper: stt.clone(),
            cloud: stt.clone(),
            typist: typist.clone(),
            speakers: speakers.clone(),
            synth: synth.clone(),
            fetch: fetch.clone(),
            programs: programs.clone(),
        };
        let s = Shared::new(Deps {
            machine,
            shell: shell.clone(),
            settings: Settings::new(settings_rx),
            data: data.clone(),
            cache: dir.path().join("cache"),
            face: Arc::new(move |r| f.lock().unwrap().push(r)),
            // The daemon's clock moves with tokio's paused one.
            clock: {
                let start = tokio::time::Instant::now();
                Arc::new(move || 1_764_400_000_000 + start.elapsed().as_millis() as i64)
            },
            apps: Arc::new(|w: &str| {
                (w == "firefox").then(|| ("firefox.desktop".to_string(), "Firefox".to_string()))
            }),
            label: Arc::new(|k: &str| match k {
                "action.notify.dismiss" => "Dismiss notifications".into(),
                "action.session.lock" => "Lock".into(),
                _ => String::new(),
            }),
            cloud: Arc::new(Mutex::new(CloudCfg::default())),
        });
        Self {
            dir,
            mic,
            stt,
            typist,
            speakers,
            synth,
            fetch,
            programs,
            shell,
            settings: settings_tx,
            faces,
            s,
        }
    }

    pub fn says(&self, text: &str) {
        *self.stt.text.lock().unwrap() = text.into();
        *self.mic.pcm.lock().unwrap() = utterance(1200, 0);
    }

    pub fn phase(&self) -> &'static str {
        self.s.state.borrow().phase.id()
    }

    pub fn outcome(&self) -> (String, String) {
        let s = self.s.state.borrow();
        s.outcome
            .as_ref()
            .map_or((String::new(), String::new()), |o| {
                (o.kind.into(), o.say.key.clone())
            })
    }

    /// Lets the engine run until `f` holds (tokio's paused clock moves on by itself while every task waits).
    pub async fn until(&self, what: &str, f: impl Fn(&Rig) -> bool) {
        for _ in 0..2000 {
            if f(self) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!(
            "never: {what} (phase {}, outcome {:?})",
            self.phase(),
            self.s.state.borrow().outcome
        );
    }

    pub fn set(&self, key: &str, v: Value) {
        self.settings.send_modify(|s| {
            s.insert(key.into(), v);
        });
    }
}
