//! The mod's daemon side (K26, K28): three documents, the watch, the trouble face, the edge, the notification and the
//! actions.
//!
//! Ma (docs/ux/sysmon.md, "Fit"): `mod.sysmon` samples only while something subscribes to it (bar, panel, desk card,
//! tile), `mod.sysmon.procs` only while a list of apps shows, `mod.sysmon.trouble` (the face, a rule) every 10 s while
//! held, and the watch task only while the opt-in `watch` setting is on, every 10 s. Pause stops all of them, whether
//! the panel paused them or the `paused` setting does; the Lightweight mode stretches every interval. A stopped summary
//! clears a trouble that nothing else keeps alive, so the face never shows a value that is no longer measured.

use crate::apps::{self, Grouper};
use crate::doc::{self, Group, History, TroubleDoc};
use crate::host::{self, Host};
use crate::launch::{self, Launcher, Spawn};
use crate::names::{self, Apps};
use crate::procs::{self, Row};
use crate::roots::Roots;
use crate::sampler::{Memory, Sample, Sampler};
use crate::shell::{self, Me};
use crate::thermal;
use crate::trouble::{Kind, Limits, Readings, Transition, Trouble};
use kurashi_mod_api::{
    ActionError, Ambient, AmbientHandle, AmbientLevel, AmbientRole, Call, FaceHandle, FaceSpec,
    Follow, JobCtx, ModCtx, ModError, NativeMod, Publish, Settings,
};
use kurashi_mod_kit::notify::{Notice, Notifier, Signal};
use kurashi_mod_kit::texts::Texts;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
// tokio's Instant, so the sustain window and the rates follow the paused clock in tests.
use tokio::sync::watch;
use tokio::time::Instant;

/// Relevance of the trouble face (0..=100): above the clock and media faces, below a notification
/// the user asked for. Fixed: the arbiter orders faces, the trouble only needs to be shown.
const FACE_RELEVANCE: u8 = 70;
/// The first CPU percentage needs a second read; this is how long after the first one it comes.
const BASELINE: Duration = Duration::from_millis(250);
/// The watch samples this often while it is on (docs/ux/sysmon.md: "a slow 10 s sampler").
const WATCH_EVERY: Duration = Duration::from_secs(10);
/// The shortest interval while the Lightweight mode is on (W108's "slower polling of the services that poll").
const LIGHT_MIN: Duration = Duration::from_secs(5);
/// One notification per trouble, and not again for the same kind within this time (never a storm).
const NOTIFY_COOLDOWN: Duration = Duration::from_secs(600);
/// The catalogue of the daemon's own words (the notification).
pub const TEXTS: &str = "mod-sysmon.toml";
/// A control value (Tctl) runs above the die on some Ryzen parts, and its own limit is 95 °C: its levels
/// are never below these, whatever the settings say (I29). A level the user turned off (0) stays off.
const TCTL_ACTIVITY_FLOOR: f64 = 75.0;
const TCTL_CRITICAL_FLOOR: f64 = 95.0;

/// The settings in effect (`mods.sysmon.*`, the defaults of mod.toml). Clamped to the ranges the
/// manifest declares, so a value the config holds outside them still means something defined.
#[derive(Clone, Debug, PartialEq)]
pub struct Cfg {
    pub interval: Duration,
    /// The stats the bar shows, in its order.
    pub bar: Vec<&'static str>,
    /// How the bar draws its stats (W111): `rings` (a ring per stat, its figure beside), `sparks` (the last 30 samples
    /// beside the figure) or `text` (the figures alone).
    pub glance: &'static str,
    /// A sustained trouble marks the frame's edge (the `ambient:` point).
    pub ambient: bool,
    /// A sustained trouble posts one notification.
    pub notify: bool,
    pub sensor: String,
    pub watch: bool,
    pub sustain: Duration,
    pub limits: Limits,
    /// Sampling is paused by the setting (the panel's Pause cannot resume it).
    pub paused: bool,
    /// The terminal "Open in btop" starts: one of [`launch::TERMINALS`].
    pub terminal: String,
}

impl Cfg {
    pub fn of(s: &Settings) -> Self {
        let int = |key: &str, default: i64, lo: i64, hi: i64| {
            s.get(key)
                .and_then(|v| v.as_i64())
                .unwrap_or(default)
                .clamp(lo, hi)
        };
        let flag =
            |key: &str, default: bool| s.get(key).and_then(|v| v.as_bool()).unwrap_or(default);
        let limit = |stat: &str, activity: i64, critical: i64, max: i64| crate::trouble::Limit {
            activity: int(&format!("{stat}_activity"), activity, 0, max) as f64,
            critical: int(&format!("{stat}_critical"), critical, 0, max) as f64,
        };
        // The stats the bar shows (I26): a pick list, shown in the order the user picked, each once.
        const STATS: [&str; 4] = ["cpu", "mem", "temp", "load"];
        let shown = s
            .get("show")
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_else(|| vec![json!("cpu"), json!("mem")]);
        let mut bar: Vec<&'static str> = Vec::new();
        for stat in shown.iter().filter_map(Value::as_str) {
            if let Some(known) = STATS.into_iter().find(|s| *s == stat) {
                if !bar.contains(&known) {
                    bar.push(known);
                }
            }
        }
        let text = |key: &str, default: &str| {
            s.get(key)
                .and_then(|v| v.as_str().map(|t| t.trim().to_string()))
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| default.into())
        };
        let terminal = text("terminal", "foot");
        Self {
            interval: Duration::from_secs(int("interval", 2, 1, 60) as u64),
            bar,
            glance: match s.get("glance").as_ref().and_then(Value::as_str) {
                Some("sparks") => "sparks",
                Some("text") => "text",
                Some("rings") => "rings",
                // (before W111 the sparkline was a switch of its own)
                _ if flag("bar_spark", false) => "sparks",
                _ => "rings",
            },
            ambient: flag("ambient", true),
            notify: flag("notify", true),
            sensor: text("temp_sensor", "auto"),
            watch: flag("watch", false),
            sustain: Duration::from_secs(int("sustain", 30, 5, 600) as u64),
            limits: Limits {
                cpu: limit("cpu", 50, 90, 100),
                mem: limit("mem", 60, 90, 100),
                temp: limit("temp", 60, 85, 120),
            },
            paused: flag("paused", false),
            terminal,
        }
    }

    /// The thresholds a reading of `kind` is judged by (I29): the settings, with the control-value floors.
    pub fn limits_for(&self, kind: Option<thermal::Kind>) -> Limits {
        let mut l = self.limits;
        if kind == Some(thermal::Kind::Control) {
            if l.temp.activity > 0.0 {
                l.temp.activity = l.temp.activity.max(TCTL_ACTIVITY_FLOOR);
            }
            if l.temp.critical > 0.0 {
                l.temp.critical = l.temp.critical.max(TCTL_CRITICAL_FLOOR);
            }
        }
        l
    }
}

/// A signal the mod sends: End is SIGTERM (the program may save first), Force quit is SIGKILL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sig {
    Term,
    Kill,
}

impl Sig {
    pub fn name(self) -> &'static str {
        match self {
            Sig::Term => "TERM",
            Sig::Kill => "KILL",
        }
    }
}

/// Sends a signal to a process. The daemon uses [`Kernel`]; tests record instead, so they never signal
/// a real process.
pub trait Signaller: Send + Sync {
    fn send(&self, pid: i32, sig: Sig) -> std::io::Result<()>;
}

/// `kill(2)` through rustix.
pub struct Kernel;

impl Signaller for Kernel {
    fn send(&self, pid: i32, sig: Sig) -> std::io::Result<()> {
        let pid = rustix::process::Pid::from_raw(pid)
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
        let signal = match sig {
            Sig::Term => rustix::process::Signal::TERM,
            Sig::Kill => rustix::process::Signal::KILL,
        };
        Ok(rustix::process::kill_process(pid, signal)?)
    }
}

/// Replaces `/proc` and `/sys` with a fixture tree (I56). Nothing in the shell sets it; the states check does
/// (`mods/sysmon/test-states.sh`), and then nothing is signalled or started: see [`Recorded`].
pub const FIXTURE_ENV: &str = "KURASHI_SYSMON_ROOT";

pub struct Sysmon {
    roots: Roots,
    signaller: Arc<dyn Signaller>,
    launcher: Arc<dyn Launcher>,
    /// The daemon itself: never ended from the list, and the reason its session words (B24).
    me: Me,
    /// Where a sustained trouble is told (W111): the session bus's notification server; tests record.
    notifier: Arc<dyn Notifier>,
    /// The notification's words (the daemon's own catalogue); tests hand theirs in.
    texts: Option<Texts>,
}

impl Sysmon {
    /// The live system, signalled through kill(2), terminals started from PATH. `KURASHI_SYSMON_ROOT` (read here,
    /// once) names a fixture tree instead.
    pub fn new() -> Self {
        match std::env::var_os(FIXTURE_ENV).filter(|v| !v.is_empty()) {
            Some(root) => Self::fixture(Path::new(&root)),
            None => Self::with(Roots::system(), Arc::new(Kernel)),
        }
    }

    /// A fixture tree in place of `/proc` and `/sys`, owned by this user. Signals and terminal starts are recorded in
    /// the tree (`signals.log`, `launches.log`) and never made: a fixture pid may be a real process.
    pub fn fixture(root: &Path) -> Self {
        let roots = Roots::fixture(root, rustix::process::getuid().as_raw());
        let recorded = Arc::new(Recorded {
            dir: root.to_path_buf(),
        });
        Self::with_launcher(roots, recorded.clone(), recorded)
    }

    pub fn with(roots: Roots, signaller: Arc<dyn Signaller>) -> Self {
        Self::with_launcher(roots, signaller, Arc::new(Spawn))
    }

    /// The seams the tests replace: where the files are, how a signal is sent, how a terminal is started.
    pub fn with_launcher(
        roots: Roots,
        signaller: Arc<dyn Signaller>,
        launcher: Arc<dyn Launcher>,
    ) -> Self {
        Self {
            roots,
            signaller,
            launcher,
            me: Me::live(),
            notifier: default_notifier(),
            texts: None,
        }
    }

    /// The notification path and its words (tests: a [`kurashi_mod_kit::notify::Recorder`]).
    pub fn with_notifier(mut self, notifier: Arc<dyn Notifier>, texts: Texts) -> Self {
        self.notifier = notifier;
        self.texts = Some(texts);
        self
    }
}

/// The session bus's notification server; in the unit tests a recorder, so no test posts to the desktop it runs on.
#[cfg(not(test))]
fn default_notifier() -> Arc<dyn Notifier> {
    Arc::new(kurashi_mod_kit::notify::DbusNotifier::new(
        "utilities-system-monitor-symbolic",
    ))
}

#[cfg(test)]
fn default_notifier() -> Arc<dyn Notifier> {
    Arc::new(kurashi_mod_kit::notify::Recorder::default())
}

/// The fixture tree's signaller and launcher: what it is asked to do is written to a log in the tree, and nothing is
/// done. No PATH program is found, so "Open in btop" says btop is not installed rather than starting anything.
struct Recorded {
    dir: PathBuf,
}

impl Recorded {
    fn log(&self, file: &str, line: &str) -> std::io::Result<()> {
        use std::io::Write;
        let mut out = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join(file))?;
        writeln!(out, "{line}")
    }
}

impl Recorded {
    /// The pids listed in `refuse` (one per line) are refused the way the kernel refuses a process it will not signal
    /// (EPERM): the states check puts a fixture process there to show the row's refusal.
    fn refuses(&self, pid: i32) -> bool {
        std::fs::read_to_string(self.dir.join("refuse")).is_ok_and(|text| {
            text.lines()
                .any(|line| line.trim().parse::<i32>() == Ok(pid))
        })
    }
}

impl Signaller for Recorded {
    fn send(&self, pid: i32, sig: Sig) -> std::io::Result<()> {
        if self.refuses(pid) {
            self.log("signals.log", &format!("{pid} {} refused", sig.name()))?;
            return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        }
        self.log("signals.log", &format!("{pid} {}", sig.name()))
    }
}

impl Launcher for Recorded {
    fn on_path(&self, _program: &str) -> bool {
        false
    }

    fn spawn(&self, program: &str, args: &[&str]) -> std::io::Result<()> {
        self.log("launches.log", &format!("{program} {}", args.join(" ")))
    }
}

impl Default for Sysmon {
    fn default() -> Self {
        Self::new()
    }
}

/// What was last said about a trouble, outside the documents: the frame's edge and the notification.
#[derive(Default)]
struct Told {
    /// The label on the edge now ("" = no claim).
    edge: String,
    /// The notification posted for the trouble now, and the process its End button ends.
    notice: Option<(u32, String, String)>,
    /// When each kind was last notified: one notification per trouble, and none again within [`NOTIFY_COOLDOWN`].
    notified: HashMap<&'static str, Instant>,
}

/// What one enable shares between its documents, its actions and its jobs.
struct Shared {
    roots: Roots,
    /// Whether the figures are the host's or the hypervisor's (read once).
    host: Host,
    face: FaceHandle,
    /// The panel's own pause. The `paused` setting is the other way to pause (see [`paused_by`]).
    pause: watch::Sender<bool>,
    /// The process list's sort: true = by memory, false = by CPU.
    sort: watch::Sender<bool>,
    /// The End the launcher asked about (`> kill firefox`): the words typed, until the panel answers or cancels.
    ask: watch::Sender<Option<String>>,
    /// The watch task samples now (reported in `mod.sysmon`).
    watching: AtomicBool,
    trouble: Mutex<Trouble>,
    /// The daemon itself and its session: the shell's own processes are never ended from the list (B24).
    me: Me,
    /// The application names of the desktop entries, read on the first name that needs one (I61).
    apps: Apps,
    /// The app of every process seen (W111).
    grouper: Mutex<Grouper>,
    /// `mod.sysmon.trouble`'s content, from whichever sampler measured last.
    report: watch::Sender<Value>,
    ambient: AmbientHandle,
    told: Mutex<Told>,
    notifier: Arc<dyn Notifier>,
    texts: Texts,
    signaller: Arc<dyn Signaller>,
    panel: Call,
    /// Which card is open (`runtime.ui`): `mod.panel.open` toggles, so the panel is opened only when it is not.
    ui: Follow,
    ui_rx: Mutex<Option<watch::Receiver<Value>>>,
    /// The shell's settings (`lightweight.on`: the Lightweight mode stretches the interval).
    config: Follow,
    /// What the process scan costs (ms, a running average), while it runs.
    scan_ms: Mutex<Option<f64>>,
    /// Itself, for the notification's answer (it arrives after the call that posted it).
    this: Weak<Shared>,
}

/// The face is raised while any kind is sustained, and cleared when none is. Both calls happen under the
/// trouble lock, so two samplers (the summary and the watch) cannot reorder a raise and a clear.
impl Shared {
    fn feed(
        &self,
        now: Instant,
        readings: Readings,
        limits: &Limits,
        sustain: Duration,
    ) -> Transition {
        let mut trouble = self.trouble.lock().expect("trouble lock");
        let t = trouble.update(now, readings, limits, sustain);
        match t {
            Transition::Raised => self.face.raise(FACE_RELEVANCE),
            Transition::Cleared => self.face.clear(),
            Transition::Unchanged => {}
        }
        t
    }

    /// The shown trouble and how long it has lasted.
    fn active(&self, now: Instant) -> Option<(Kind, Duration)> {
        let trouble = self.trouble.lock().expect("trouble lock");
        Some((trouble.active()?, trouble.since(now)?))
    }

    /// Nothing measures now: a trouble that was shown goes, and the next one starts from zero.
    fn reset(&self) {
        let mut trouble = self.trouble.lock().expect("trouble lock");
        if trouble.active().is_some() {
            self.face.clear();
        }
        *trouble = Trouble::default();
        drop(trouble);
        self.tell(None, false, None);
        self.report.send_modify(|r| {
            if !r["trouble"].is_null() {
                r["trouble"] = Value::Null;
            }
        });
    }

    fn set_paused(&self, on: bool) {
        self.pause.send_replace(on);
        if on {
            self.reset();
        }
    }

    /// The Lightweight mode is in effect (W108's `lightweight.on`, read from the `config` document).
    fn light(&self, config: &watch::Receiver<Value>) -> bool {
        config.borrow()["values"]["lightweight.on"]["value"] == json!(true)
    }

    /// One sample judged: the trouble fed, its culprit named, `mod.sysmon.trouble` updated, the edge and the
    /// notification told. Every sampler (the summary, the watch, the trouble document) goes through here.
    fn measure(&self, now: Instant, s: &Sample, cfg: &Cfg, limits: &Limits) -> Option<TroubleDoc> {
        let transition = self.feed(now, readings_of(s), limits, cfg.sustain);
        let trouble = self.active(now).map(|(kind, since)| TroubleDoc {
            kind,
            since,
            culprit: s
                .procs
                .as_deref()
                .and_then(|rows| culprit(self, kind, rows)),
        });
        let watching = self.watching.load(Ordering::SeqCst);
        // A sampler's first read has no CPU share yet: the report keeps the last one rather than going blank (several
        // samplers feed it, and each starts with such a read).
        if !s.baseline || self.report.borrow()["available"] != json!(true) {
            self.report
                .send_replace(doc::report(s, trouble.as_ref(), false, watching));
        }
        self.tell(
            trouble.as_ref(),
            transition == Transition::Raised,
            Some(cfg),
        );
        trouble
    }

    /// The frame's edge and the notification (W111, docs/ux/sysmon.md "Every surface"): a sustained trouble marks the
    /// edge as a background condition (`sky`, the error role) with the culprit's name, and posts one notification with
    /// End and Show. A cleared trouble takes the mark away; the notification stays in the centre as a record.
    fn tell(&self, trouble: Option<&TroubleDoc>, raised: bool, cfg: Option<&Cfg>) {
        let mut told = self.told.lock().expect("told lock");
        let label = match (trouble, cfg) {
            (Some(t), Some(cfg)) if cfg.ambient => self.words(t, "sysmon.ambient.label"),
            _ => String::new(),
        };
        if label != told.edge {
            if label.is_empty() {
                self.ambient.clear();
            } else {
                self.ambient.show(
                    Ambient::new(AmbientLevel::Sky, AmbientRole::Error, label.clone())
                        .icon(icon_of(trouble.map_or(Kind::Cpu, |t| t.kind))),
                );
            }
            told.edge = label;
        }
        if trouble.is_none() {
            told.notice = None;
        }
        let (Some(t), Some(cfg), true) = (trouble, cfg, raised) else {
            return;
        };
        if !cfg.notify {
            return;
        }
        let now = Instant::now();
        let kind = t.kind.name();
        if told
            .notified
            .get(kind)
            .is_some_and(|at| now.duration_since(*at) < NOTIFY_COOLDOWN)
        {
            return;
        }
        told.notified.insert(kind, now);
        let target = t
            .culprit
            .as_ref()
            .filter(|c| c.end_reason.is_none())
            .map(|c| (c.app.clone(), c.program.clone()));
        let name = t.culprit.as_ref().map(|c| c.name.clone());
        let args: Vec<(&str, &str)> = vec![("name", name.as_deref().unwrap_or(""))];
        let mut actions = Vec::new();
        if target.is_some() {
            actions.push(("end".to_string(), self.texts.t("sysmon.notice.end", &args)));
        }
        actions.push(("show".to_string(), self.texts.t("sysmon.notice.show", &[])));
        let notice = Notice {
            app: self.texts.t("sysmon.notice.app", &[]),
            summary: self.words(t, "sysmon.notice.title"),
            body: if name.is_some() {
                self.words(t, "sysmon.notice.body")
            } else {
                self.texts.t("sysmon.notice.body_none", &[])
            },
            actions,
            sound: false,
        };
        drop(told);
        let notifier = self.notifier.clone();
        let shared = self.self_ref();
        tokio::spawn(async move {
            let id = notifier.show(notice).await;
            if let (Some(id), Some((app, program)), Some(shared)) = (id, target, shared.upgrade()) {
                shared.told.lock().expect("told lock").notice = Some((id, app, program));
            }
        });
    }

    /// The words of a trouble in the daemon's catalogue: `{kind}`, `{name}`, `{secs}`.
    fn words(&self, t: &TroubleDoc, key: &str) -> String {
        let kind = self
            .texts
            .t(&format!("sysmon.face.kind.{}", t.kind.name()), &[]);
        let name = t
            .culprit
            .as_ref()
            .map(|c| {
                if c.app_name.is_empty() || c.app_name == c.name {
                    c.name.clone()
                } else {
                    format!("{} ({})", c.name, c.app_name)
                }
            })
            .unwrap_or_default();
        let secs = t.since.as_secs().to_string();
        let text = self.texts.t(
            key,
            &[
                ("kind", kind.as_str()),
                ("name", name.as_str()),
                ("secs", secs.as_str()),
            ],
        );
        if name.is_empty() {
            // "CPU · " without a name reads as a cut line: the label ends at the kind.
            text.trim_end_matches([' ', '·']).to_string()
        } else {
            text
        }
    }

    /// Opens the panel unless it is the card open now (`mod.panel.open` toggles: `> top` twice must not close it).
    async fn show_panel(&self) -> Result<Option<Value>, ActionError> {
        let open = {
            let mut rx = self.ui_rx.lock().expect("ui lock");
            let rx = rx.get_or_insert_with(|| self.ui.watch());
            rx.borrow()["panel"] == json!("mod:sysmon:sysmon")
        };
        if open {
            return Ok(None);
        }
        self.panel
            .call(json!({"id": "sysmon", "panel": "sysmon"}))
            .await
    }

    fn self_ref(&self) -> Weak<Shared> {
        self.this.clone()
    }
}

/// The icon the edge's label carries for a kind.
fn icon_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Cpu => "memory",
        Kind::Mem => "memory_alt",
        Kind::Temp => "device_thermostat",
    }
}

/// Clears a trouble when the summary stops, unless the watch keeps measuring.
struct StopGuard(Arc<Shared>);

impl Drop for StopGuard {
    fn drop(&mut self) {
        if !self.0.watching.load(Ordering::SeqCst) {
            self.0.reset();
        }
    }
}

/// Why nothing is sampled now: the setting (only Settings resumes it) wins over the panel's Pause, so the
/// view can say which one to change. None while sampling is on.
fn paused_by(runtime: bool, cfg: &Cfg) -> Option<&'static str> {
    if cfg.paused {
        Some("settings")
    } else if runtime {
        Some("panel")
    } else {
        None
    }
}

/// A paused service's document: the last values marked stale and paused, or the empty document when
/// nothing was sampled yet, so the view says why there are no new figures.
fn stale_doc(shown: &mut Option<Value>, publish: &Publish, by: &str, empty: fn() -> Value) {
    let doc = shown.get_or_insert_with(empty);
    doc["paused"] = json!(true);
    doc["stale"] = json!(true);
    doc["paused_by"] = json!(by);
    publish(doc.clone());
}

fn readings_of(s: &Sample) -> Readings {
    Readings {
        cpu: s.cpu,
        mem: s.mem.as_ref().map(mem_pct),
        temp: s.temp.as_ref().map(|t| t.c),
    }
}

fn mem_pct(m: &Memory) -> f64 {
    100.0 * m.used as f64 / m.total as f64
}

/// Whether a level above normal is shown: then the process list is worth reading for a culprit.
fn is_hot(cfg: &Cfg, s: &Sample) -> bool {
    s.cpu.is_some_and(|c| cfg.limits.cpu.level(c) != "normal")
        || s.mem
            .as_ref()
            .is_some_and(|m| cfg.limits.mem.level(mem_pct(m)) != "normal")
}

/// The interval in effect: the setting, stretched to [`LIGHT_MIN`] while the Lightweight mode is on.
fn interval_of(cfg: &Cfg, light: bool) -> Duration {
    if light {
        cfg.interval.max(LIGHT_MIN)
    } else {
        cfg.interval
    }
}

/// A running average of what a step costs, in ms.
fn average(slot: &mut Option<f64>, ms: f64) {
    *slot = Some(match *slot {
        Some(v) => v * 0.8 + ms * 0.2,
        None => ms,
    });
}

/// The process the trouble names: the hottest by CPU or memory, with its app. None when the kind has no process
/// (temperature), or when no CPU delta exists yet.
fn culprit(shared: &Shared, kind: Kind, rows: &[Row]) -> Option<doc::Culprit> {
    if kind == Kind::Temp || rows.is_empty() {
        return None;
    }
    if kind == Kind::Cpu && rows.iter().all(|r| r.cpu.is_none()) {
        return None;
    }
    let by_mem = kind == Kind::Mem;
    let weight = |r: &Row| {
        if by_mem {
            r.mem_bytes as f64
        } else {
            r.cpu.unwrap_or(0.0)
        }
    };
    let keys = shared
        .grouper
        .lock()
        .expect("grouper lock")
        .keys(&shared.roots, rows);
    // The app that uses the most, then within it the program that does (six busy loops are one culprit, not six
    // processes of a sixth each), then that program's busiest process (its pid and start time, its name).
    let heaviest = |sums: HashMap<&str, f64>| {
        sums.into_iter()
            .max_by(|a, b| {
                a.1.partial_cmp(&b.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(b.0.cmp(a.0))
            })
            .map(|(k, _)| k.to_string())
    };
    let mut by_app: HashMap<&str, f64> = HashMap::new();
    for (r, k) in rows.iter().zip(&keys) {
        *by_app.entry(k.as_str()).or_default() += weight(r);
    }
    let key = heaviest(by_app)?;
    let in_app: Vec<&Row> = rows
        .iter()
        .zip(&keys)
        .filter(|(_, k)| **k == key)
        .map(|(r, _)| r)
        .collect();
    let mut by_prog: HashMap<&str, f64> = HashMap::new();
    for r in &in_app {
        *by_prog.entry(r.comm.as_str()).or_default() += weight(r);
    }
    let program = heaviest(by_prog)?;
    let mut members: Vec<Row> = in_app
        .iter()
        .filter(|r| r.comm == program)
        .map(|r| (*r).clone())
        .collect();
    for m in &mut members {
        checked(shared, m);
    }
    let end_reason = doc::group_refusal(&members, shared.roots.uid, shared.me);
    let mut row = members
        .iter()
        .min_by(|a, b| {
            weight(b)
                .partial_cmp(&weight(a))
                .unwrap_or(std::cmp::Ordering::Equal)
        })?
        .clone();
    annotate(shared, &mut row);
    let clean = names::clean_comm(&program).to_string();
    let app_name = apps::name_of(&shared.roots, &shared.apps, &key, &row.name);
    let cpu = members
        .iter()
        .any(|m| m.cpu.is_some())
        .then(|| members.iter().filter_map(|m| m.cpu).sum());
    Some(doc::Culprit {
        pid: row.pid,
        start: row.start,
        name: if members.len() == 1 { row.name } else { clean },
        cpu,
        mem_pct: members.iter().map(|m| m.mem_pct).sum(),
        app_id: apps::icon_id(&key).to_string(),
        app_n: in_app.len(),
        n: members.len(),
        program,
        app: key,
        app_name,
        end_reason,
    })
}

/// The row's name (I61): its program's, from the executable when that is readable.
fn named(shared: &Shared, row: &mut Row, exe: Option<&str>) {
    row.name = names::display(&shared.roots, &shared.apps, row.pid, &row.comm, exe);
}

/// What the list shows of a row beyond its figures: its name, its command line, its owner and whether it is the
/// shell's own process (B24). Only the rows shown are annotated: each costs a few reads.
fn annotate(shared: &Shared, row: &mut Row) {
    let exe = names::exe_base(&shared.roots, row.pid);
    named(shared, row, exe.as_deref());
    row.cmd = names::command_line(&shared.roots, row.pid);
    let uid = row.uid.or_else(|| procs::read_uid(&shared.roots, row.pid));
    row.uid = uid;
    row.shell = shell::of(
        &shared.roots,
        row.pid,
        &row.comm,
        exe.as_deref(),
        row.session,
        uid,
        shared.me,
    );
}

/// The owner and the shell check of a group's member that is not named (cheaper than [`annotate`]).
fn checked(shared: &Shared, row: &mut Row) {
    let uid = row.uid.or_else(|| procs::read_uid(&shared.roots, row.pid));
    row.uid = uid;
    if row.shell.is_none() {
        let exe = names::exe_base(&shared.roots, row.pid);
        row.shell = shell::of(
            &shared.roots,
            row.pid,
            &row.comm,
            exe.as_deref(),
            row.session,
            uid,
            shared.me,
        );
    }
}

/// `mod.sysmon`: samples while subscribed, feeds the trouble, publishes the summary.
async fn summary(shared: Arc<Shared>, publish: Publish, mut settings: Settings) {
    let _stop = StopGuard(shared.clone());
    let mut pause = shared.pause.subscribe();
    let config = shared.config.watch();
    let mut sampler = Sampler::new(shared.roots.clone(), "auto");
    let mut hist = History::default();
    let mut shown: Option<Value> = None;
    let mut hot = false;
    let mut cost: Option<f64> = None;
    loop {
        let cfg = Cfg::of(&settings);
        let runtime = *pause.borrow_and_update();
        if let Some(by) = paused_by(runtime, &cfg) {
            shared.reset();
            stale_doc(&mut shown, &publish, by, doc::loading);
            tokio::select! {
                changed = pause.changed() => {
                    if changed.is_err() {
                        return;
                    }
                }
                changed = settings.changed() => {
                    if !changed {
                        return;
                    }
                }
            }
            // A resumed sampler starts from a fresh baseline, not from the reads before the pause.
            sampler = Sampler::new(shared.roots.clone(), "auto");
            continue;
        }
        sampler.set_sensor(&cfg.sensor);
        let now = Instant::now();
        let trouble_now = shared.active(now);
        let took = std::time::Instant::now();
        let s = sampler.sample(now, hot || trouble_now.is_some());
        average(&mut cost, took.elapsed().as_secs_f64() * 1000.0);
        let limits = cfg.limits_for(s.temp.as_ref().map(|t| t.kind));
        let trouble = shared.measure(now, &s, &cfg, &limits);
        hot = is_hot(&cfg, &s);
        hist.push(
            s.cpu,
            s.mem.as_ref().map(mem_pct),
            s.temp.as_ref().map(|t| t.c),
        );
        let light = shared.light(&config);
        let mut eff = cfg.clone();
        eff.interval = interval_of(&cfg, light);
        let view = doc::View {
            cfg: &eff,
            limits,
            paused: false,
            watching: shared.watching.load(Ordering::SeqCst),
            trouble,
            host: shared.host,
            light,
            cost: (
                cost.unwrap_or(0.0),
                *shared.scan_ms.lock().expect("scan lock"),
            ),
        };
        let value = doc::summary(&s, &hist, &view);
        shown = Some(value.clone());
        publish(value);

        // The first CPU percentage waits for a second read; afterwards the interval in effect.
        let wait = if s.baseline && s.available {
            BASELINE
        } else {
            eff.interval
        };
        tokio::select! {
            _ = tokio::time::sleep(wait) => {}
            changed = pause.changed() => {
                if changed.is_err() {
                    return;
                }
            }
            changed = settings.changed() => {
                if !changed {
                    return;
                }
            }
        }
    }
}

/// The apps of a scan (W111): the processes summed by their group, the top [`apps::TOP`] by the sort, each with its
/// hottest processes named and End checked for every one of its processes.
fn groups_of(shared: &Shared, scan: &[Row], by_mem: bool, limit: usize) -> Vec<Group> {
    let keys = shared
        .grouper
        .lock()
        .expect("grouper lock")
        .keys(&shared.roots, scan);
    let mut by_key: HashMap<&str, Vec<&Row>> = HashMap::new();
    for (row, key) in scan.iter().zip(&keys) {
        by_key.entry(key.as_str()).or_default().push(row);
    }
    let mut groups: Vec<(&str, Vec<&Row>)> = by_key.into_iter().collect();
    let sum_cpu = |rows: &[&Row]| -> Option<f64> {
        rows.iter()
            .any(|r| r.cpu.is_some())
            .then(|| rows.iter().filter_map(|r| r.cpu).sum())
    };
    let key_of = |rows: &[&Row]| -> f64 {
        if by_mem {
            rows.iter().map(|r| r.mem_bytes as f64).sum()
        } else {
            sum_cpu(rows).unwrap_or(0.0)
        }
    };
    groups.sort_by(|a, b| {
        key_of(&b.1)
            .partial_cmp(&key_of(&a.1))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.0.cmp(b.0))
    });
    groups.truncate(limit);
    groups
        .into_iter()
        .map(|(key, rows)| {
            let mut members: Vec<Row> = rows.iter().map(|r| (*r).clone()).collect();
            members.sort_by(|a, b| {
                let k = |r: &Row| {
                    if by_mem {
                        r.mem_bytes as f64
                    } else {
                        r.cpu.unwrap_or(0.0)
                    }
                };
                k(b).partial_cmp(&k(a))
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(a.pid.cmp(&b.pid))
            });
            for m in &mut members {
                checked(shared, m);
            }
            let end_reason = doc::group_refusal(&members, shared.roots.uid, shared.me);
            members.truncate(apps::MEMBERS);
            for m in &mut members {
                annotate(shared, m);
                m.name = names::clean_comm(&m.comm).to_string();
            }
            let program = members
                .first()
                .map(|m| names::clean_comm(&m.comm).to_string())
                .unwrap_or_default();
            let display = members
                .first()
                .map(|m| {
                    let exe = names::exe_base(&shared.roots, m.pid);
                    names::display(&shared.roots, &shared.apps, m.pid, &m.comm, exe.as_deref())
                })
                .unwrap_or(program);
            let name = if key.starts_with("prog:") {
                display
            } else {
                apps::name_of(&shared.roots, &shared.apps, key, &display)
            };
            Group {
                key: key.to_string(),
                icon: apps::icon_id(key).to_string(),
                name,
                cpu: sum_cpu(&rows),
                mem_bytes: rows.iter().map(|r| r.mem_bytes).sum(),
                mem_pct: rows.iter().map(|r| r.mem_pct).sum(),
                n: rows.len(),
                end_reason,
                members,
            }
        })
        .collect()
}

/// The app the launcher's words name (`> kill fire`): a group whose name or id starts with them (any case), the
/// busiest first. `{query}` alone when none does.
fn asked(query: &str, groups: &[Group]) -> Value {
    let q = query.trim().to_lowercase();
    let hit = groups.iter().find(|g| {
        g.name.to_lowercase().starts_with(&q)
            || apps::icon_id(&g.key).to_lowercase().starts_with(&q)
    });
    match hit {
        Some(g) => json!({"query": query, "id": g.key, "name": g.name, "n": g.n,
            "can_end": g.end_reason.is_none(), "end_reason": g.end_reason}),
        None => json!({"query": query}),
    }
}

/// No app has that name: a program does (`> kill stress` while `stress` runs in a terminal's scope). The question names
/// the program and its app, and End ends only that program's processes (`program`), never the terminal around it.
fn asked_program(shared: &Shared, query: &str, scan: &[Row]) -> Value {
    let q = query.trim().to_lowercase();
    let keys = shared
        .grouper
        .lock()
        .expect("grouper lock")
        .keys(&shared.roots, scan);
    let mut hits: HashMap<(&str, &str), Vec<Row>> = HashMap::new();
    for (r, k) in scan.iter().zip(&keys) {
        if names::clean_comm(&r.comm).to_lowercase().starts_with(&q) {
            hits.entry((k.as_str(), r.comm.as_str()))
                .or_default()
                .push(r.clone());
        }
    }
    let Some(((key, comm), mut rows)) = hits
        .into_iter()
        .max_by(|a, b| a.1.len().cmp(&b.1.len()).then(b.0.cmp(&a.0)))
    else {
        return json!({"query": query});
    };
    for r in &mut rows {
        checked(shared, r);
    }
    let reason = doc::group_refusal(&rows, shared.roots.uid, shared.me);
    let app = apps::name_of(&shared.roots, &shared.apps, key, comm);
    json!({"query": query, "id": key, "program": comm, "name": names::clean_comm(comm), "app_name": app,
        "n": rows.len(), "can_end": reason.is_none(), "end_reason": reason})
}

fn publish_procs(shared: &Shared, publish: &Publish, scan: &[Row], by_mem: bool) -> Value {
    let mut rows = procs::top(&shared.roots, scan.to_vec(), by_mem);
    for row in &mut rows {
        annotate(shared, row);
    }
    let hottest = procs::hottest(scan, false).map(|r| {
        let mut row = r.clone();
        let exe = names::exe_base(&shared.roots, row.pid);
        named(shared, &mut row, exe.as_deref());
        row
    });
    let mut value = doc::procs(
        &rows,
        by_mem,
        scan.len(),
        false,
        shared.me,
        shared.roots.uid,
        hottest.as_ref(),
    );
    let groups = groups_of(shared, scan, by_mem, apps::TOP);
    // The launcher's words are matched against the apps shown, then against every app (an idle one is not listed).
    let ask = shared.ask.borrow().clone().map(|q| {
        let hit = asked(&q, &groups);
        if hit.get("id").is_some() {
            return hit;
        }
        let hit = asked(&q, &groups_of(shared, scan, by_mem, usize::MAX));
        if hit.get("id").is_some() {
            return hit;
        }
        asked_program(shared, &q, scan)
    });
    doc::with_groups(&mut value, &groups, shared.roots.uid, shared.me, ask);
    publish(value.clone());
    value
}

/// `mod.sysmon.procs`: the process scan while subscribed. A sort change re-orders the last scan at once.
async fn procs_service(shared: Arc<Shared>, publish: Publish, mut settings: Settings) {
    let mut pause = shared.pause.subscribe();
    let mut sort = shared.sort.subscribe();
    let mut ask = shared.ask.subscribe();
    let config = shared.config.watch();
    let mut sampler = Sampler::new(shared.roots.clone(), "auto");
    let mut scan: Vec<Row> = Vec::new();
    let mut shown: Option<Value> = None;
    struct ScanStop(Arc<Shared>);
    impl Drop for ScanStop {
        fn drop(&mut self) {
            *self.0.scan_ms.lock().expect("scan lock") = None;
        }
    }
    let _stop = ScanStop(shared.clone());
    loop {
        let cfg = Cfg::of(&settings);
        let runtime = *pause.borrow_and_update();
        if let Some(by) = paused_by(runtime, &cfg) {
            stale_doc(&mut shown, &publish, by, doc::loading_procs);
            tokio::select! {
                changed = pause.changed() => {
                    if changed.is_err() {
                        return;
                    }
                }
                changed = settings.changed() => {
                    if !changed {
                        return;
                    }
                }
            }
            sampler = Sampler::new(shared.roots.clone(), "auto");
            continue;
        }
        let took = std::time::Instant::now();
        let s = sampler.sample(Instant::now(), true);
        // The desktop entries are read again only here, so only while this list is subscribed (Ma).
        shared.apps.refresh(&shared.roots);
        if let Some(rows) = s.procs {
            scan = rows;
        }
        let by_mem = *sort.borrow_and_update();
        ask.borrow_and_update();
        shown = Some(publish_procs(&shared, &publish, &scan, by_mem));
        average(
            &mut shared.scan_ms.lock().expect("scan lock"),
            took.elapsed().as_secs_f64() * 1000.0,
        );
        let wait = if s.baseline && s.available {
            BASELINE
        } else {
            interval_of(&cfg, shared.light(&config))
        };
        let deadline = tokio::time::Instant::now() + wait;
        loop {
            tokio::select! {
                _ = tokio::time::sleep_until(deadline) => break,
                changed = pause.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    break;
                }
                changed = sort.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    let by_mem = *sort.borrow_and_update();
                    shown = Some(publish_procs(&shared, &publish, &scan, by_mem));
                }
                changed = ask.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    ask.borrow_and_update();
                    let by_mem = *sort.borrow();
                    shown = Some(publish_procs(&shared, &publish, &scan, by_mem));
                }
                changed = settings.changed() => {
                    if !changed {
                        return;
                    }
                    break;
                }
            }
        }
    }
}

/// `mod.sysmon.trouble` (W111): the watch's view for whoever holds it — the Island's face, a quick tile, a rule of the
/// automations mod — sampled every [`WATCH_EVERY`] (30 s under the Lightweight mode) while subscribed, and published
/// at once when another sampler (the summary's 2 s) sees the trouble change.
async fn trouble_service(shared: Arc<Shared>, publish: Publish, mut settings: Settings) {
    let mut pause = shared.pause.subscribe();
    let mut report = shared.report.subscribe();
    let config = shared.config.watch();
    let mut sampler = Sampler::new(shared.roots.clone(), "auto");
    let mut hot = false;
    loop {
        let cfg = Cfg::of(&settings);
        let runtime = *pause.borrow_and_update();
        if paused_by(runtime, &cfg).is_some() {
            shared.reset();
            let mut doc = report.borrow_and_update().clone();
            doc["paused"] = json!(true);
            doc["trouble"] = Value::Null;
            publish(doc);
            tokio::select! {
                changed = pause.changed() => {
                    if changed.is_err() {
                        return;
                    }
                }
                changed = settings.changed() => {
                    if !changed {
                        return;
                    }
                }
            }
            sampler = Sampler::new(shared.roots.clone(), "auto");
            continue;
        }
        sampler.set_sensor(&cfg.sensor);
        let now = Instant::now();
        let s = sampler.sample(now, hot || shared.active(now).is_some());
        let limits = cfg.limits_for(s.temp.as_ref().map(|t| t.kind));
        shared.measure(now, &s, &cfg, &limits);
        hot = is_hot(&cfg, &s);
        publish(report.borrow_and_update().clone());
        let every = if s.baseline && s.available {
            BASELINE
        } else if shared.light(&config) {
            WATCH_EVERY * 3
        } else {
            WATCH_EVERY
        };
        let deadline = tokio::time::Instant::now() + every;
        loop {
            tokio::select! {
                _ = tokio::time::sleep_until(deadline) => break,
                changed = report.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    publish(report.borrow_and_update().clone());
                }
                changed = pause.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    break;
                }
                changed = settings.changed() => {
                    if !changed {
                        return;
                    }
                    break;
                }
            }
        }
    }
}

/// The watch: the trouble is measured while the opt-in `watch` setting is on and sampling is not paused,
/// every [`WATCH_EVERY`] (30 s under the Lightweight mode), with nothing published. Off, it waits on the settings and
/// costs nothing. Its job has work only while it measures, so a paused watch is not reported as running (I48).
async fn watch(shared: Arc<Shared>, job: JobCtx) {
    let mut settings = job.settings().clone();
    let mut pause = shared.pause.subscribe();
    let config = shared.config.watch();
    let mut sampler = Sampler::new(shared.roots.clone(), "auto");
    let mut hot = false;
    loop {
        let cfg = Cfg::of(&settings);
        let runtime = *pause.borrow_and_update();
        let by = paused_by(runtime, &cfg);
        let on = cfg.watch && by.is_none();
        shared.watching.store(on, Ordering::SeqCst);
        job.set_active(on);
        if !on {
            // A paused watch drops its trouble too: a face is never raised by a value no longer measured.
            if by.is_some() {
                shared.reset();
            }
            tokio::select! {
                changed = settings.changed() => {
                    if !changed {
                        return;
                    }
                }
                _ = pause.changed() => {}
            }
            continue;
        }
        sampler.set_sensor(&cfg.sensor);
        let now = Instant::now();
        // The processes only while a level is up: then the trouble can name its culprit.
        let s = sampler.sample(now, hot || shared.active(now).is_some());
        let limits = cfg.limits_for(s.temp.as_ref().map(|t| t.kind));
        shared.measure(now, &s, &cfg, &limits);
        hot = is_hot(&cfg, &s);
        let every = if shared.light(&config) {
            WATCH_EVERY * 3
        } else {
            WATCH_EVERY
        };
        tokio::select! {
            _ = tokio::time::sleep(every) => {}
            _ = pause.changed() => {}
            changed = settings.changed() => {
                if !changed {
                    shared.watching.store(false, Ordering::SeqCst);
                    return;
                }
            }
        }
    }
}

/// The notification's buttons (W111): End sends SIGTERM to the process it named (the same checks as the list's End),
/// Show opens the panel. The job runs while `notify` is on; it only listens, so it is not reported as running.
async fn alerts(shared: Arc<Shared>, job: JobCtx) {
    let mut settings = job.settings().clone();
    let mut signals = shared.notifier.signals();
    job.set_active(false);
    loop {
        tokio::select! {
            signal = signals.recv() => {
                let Some(signal) = signal else {
                    // No server to listen to: wait for the settings to end the job.
                    while settings.changed().await {}
                    return;
                };
                let Signal::Invoked { id, key } = signal else {
                    continue;
                };
                let target = shared.told.lock().expect("told lock").notice.clone();
                match (key.as_str(), target) {
                    ("end", Some((nid, app, program))) if nid == id => {
                        let r = end_app(&shared, &json!({"app": app, "program": program}));
                        // (a refusal has no place to be shown: the processes are gone, or now include the shell's)
                        let _ = r;
                    }
                    ("show", _) | ("default", _) => {
                        let _ = shared.panel.call(json!({"id": "sysmon", "panel": "sysmon"})).await;
                    }
                    _ => {}
                }
            }
            changed = settings.changed() => {
                if !changed {
                    return;
                }
            }
        }
    }
}

fn pause_action(
    shared: &Shared,
    settings: &Settings,
    args: &Value,
) -> Result<Option<Value>, ActionError> {
    if Cfg::of(settings).paused {
        // The setting pauses, and only Settings resumes: the panel says so, and the daemon refuses.
        return Err(ActionError::Unavailable(
            "sysmon.error.paused_in_settings".into(),
        ));
    }
    let on = args
        .get("paused")
        .and_then(Value::as_bool)
        .unwrap_or_else(|| !*shared.pause.borrow());
    shared.set_paused(on);
    Ok(Some(json!({"paused": on})))
}

fn sort_action(shared: &Shared, args: &Value) -> Result<Option<Value>, ActionError> {
    let by_mem = match args.get("by").and_then(Value::as_str) {
        Some("mem") => true,
        Some("cpu") => false,
        _ => return Err(ActionError::Invalid("sysmon.error.invalid".into())),
    };
    shared.sort.send_replace(by_mem);
    Ok(Some(json!({"by": if by_mem { "mem" } else { "cpu" }})))
}

/// End or Force quit a whole app (W111): every process of its group in the last scan that is still the same process
/// (pid and start time). Refused whole when any of them is part of the shell or another user's (B24): an app is ended
/// as one, or not at all.
fn end_app(shared: &Shared, args: &Value) -> Result<Option<Value>, ActionError> {
    let key = args
        .get("app")
        .and_then(Value::as_str)
        .filter(|k| !k.is_empty())
        .ok_or_else(|| ActionError::Invalid("sysmon.error.no_app".into()))?;
    let sig = match args.get("signal").and_then(Value::as_str) {
        None | Some("term") => Sig::Term,
        Some("kill") => Sig::Kill,
        Some(_) => return Err(ActionError::Invalid("sysmon.error.invalid".into())),
    };
    // `program`: only the app's processes that run it (the trouble's culprit: "End stress-loop", six of them).
    let program = args
        .get("program")
        .and_then(Value::as_str)
        .filter(|p| !p.is_empty());
    let members = shared.grouper.lock().expect("grouper lock").members(key);
    let mut live = Vec::new();
    for (pid, start) in members {
        let Some(stat) = procs::read_stat(&shared.roots, pid) else {
            continue;
        };
        if stat.start != start || program.is_some_and(|p| p != stat.name) {
            continue;
        }
        if i64::from(pid) == i64::from(shared.me.pid) {
            return Err(ActionError::Unavailable("sysmon.error.shell".into()));
        }
        let uid = procs::read_uid(&shared.roots, pid);
        if uid != Some(shared.roots.uid) {
            return Err(ActionError::Unavailable("sysmon.error.not_yours".into()));
        }
        let exe = names::exe_base(&shared.roots, pid);
        if let Some(own) = shell::of(
            &shared.roots,
            pid,
            &stat.name,
            exe.as_deref(),
            stat.session,
            uid,
            shared.me,
        ) {
            return Err(ActionError::Unavailable(own.reason().into()));
        }
        live.push((pid, start));
    }
    if live.is_empty() {
        return Err(ActionError::Unavailable("sysmon.error.gone".into()));
    }
    let mut sent = 0;
    let mut refused = false;
    for (pid, _) in &live {
        match shared.signaller.send(*pid, sig) {
            Ok(()) => sent += 1,
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => refused = true,
            Err(_) => {}
        }
    }
    shared.ask.send_replace(None);
    if sent == 0 {
        return Err(ActionError::Unavailable(
            if refused {
                "sysmon.error.refused"
            } else {
                "sysmon.error.gone"
            }
            .into(),
        ));
    }
    Ok(Some(
        json!({"app": key, "ended": sent, "signal": sig.name()}),
    ))
}

impl NativeMod for Sysmon {
    fn id(&self) -> &'static str {
        "sysmon"
    }

    fn enable(&self, ctx: &mut ModCtx) -> Result<(), ModError> {
        let face = ctx.face("sysmon", FaceSpec::RELEVANCE)?;
        let ambient = ctx.ambient("trouble")?;
        let panel = ctx.calls("mod.panel.open")?;
        let config = ctx.follow("config")?;
        let ui = ctx.follow("runtime.ui")?;
        let writer = ctx.settings_writer();
        let shared = Arc::new_cyclic(|weak: &Weak<Shared>| Shared {
            this: weak.clone(),
            roots: self.roots.clone(),
            host: host::detect(&self.roots),
            face,
            pause: watch::channel(false).0,
            sort: watch::channel(false).0,
            ask: watch::channel(None).0,
            watching: AtomicBool::new(false),
            trouble: Mutex::default(),
            me: self.me,
            apps: Apps::new(&self.roots.lang),
            grouper: Mutex::default(),
            report: watch::channel(doc::loading_report()).0,
            ambient,
            told: Mutex::default(),
            notifier: self.notifier.clone(),
            texts: self.texts.clone().unwrap_or_else(|| Texts::from_env(TEXTS)),
            signaller: self.signaller.clone(),
            panel,
            config,
            ui,
            ui_rx: Mutex::new(None),
            scan_ms: Mutex::new(None),
        });
        let s = shared.clone();
        ctx.service("sysmon", doc::loading(), move |publish, settings| {
            summary(s.clone(), publish, settings)
        })?;
        let s = shared.clone();
        ctx.service(
            "sysmon.procs",
            doc::loading_procs(),
            move |publish, settings| procs_service(s.clone(), publish, settings),
        )?;
        let s = shared.clone();
        ctx.service(
            "sysmon.trouble",
            doc::loading_report(),
            move |publish, settings| trouble_service(s.clone(), publish, settings),
        )?;
        let s = shared.clone();
        let settings = ctx.settings().clone();
        ctx.action("sysmon.pause", "action.sysmon.pause", move |args| {
            let r = pause_action(&s, &settings, &args);
            async move { r }
        })?;
        let s = shared.clone();
        ctx.action("sysmon.sort", "action.sysmon.sort", move |args| {
            let r = sort_action(&s, &args);
            async move { r }
        })?;
        for (id, label, sig) in [
            (
                "sysmon.process.term",
                "action.sysmon.process.term",
                Sig::Term,
            ),
            (
                "sysmon.process.kill",
                "action.sysmon.process.kill",
                Sig::Kill,
            ),
        ] {
            let (roots, signaller, me) = (self.roots.clone(), self.signaller.clone(), self.me);
            ctx.action(id, label, move |args| {
                let r = end_process(&roots, signaller.as_ref(), &args, sig, me);
                async move { r }
            })?;
        }
        let s = shared.clone();
        ctx.action("sysmon.app.end", "action.sysmon.app.end", move |args| {
            let r = end_app(&s, &args);
            async move { r }
        })?;
        // `> kill firefox` (K154): never a signal from the launcher's line — the panel opens on the question, which names
        // the app, its processes and the signal, and the user answers there.
        let s = shared.clone();
        ctx.action("sysmon.app.ask", "action.sysmon.app.ask", move |args| {
            let query = args
                .get("app")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|q| !q.is_empty())
                .map(str::to_string);
            let open = query.is_some();
            s.ask.send_replace(query.clone());
            let s = s.clone();
            async move {
                // (the question waits in the document: a panel that cannot open now shows it when it opens)
                if open {
                    let _ = s.show_panel().await;
                }
                Ok(Some(json!({"asked": query})))
            }
        })?;
        // `> top`: the panel, sorted as asked.
        let s = shared.clone();
        ctx.action("sysmon.show", "action.sysmon.show", move |args| {
            let sort = match args.get("sort").and_then(Value::as_str) {
                Some("mem") => Ok(Some(true)),
                Some("cpu") => Ok(Some(false)),
                None => Ok(None),
                Some(_) => Err(ActionError::Invalid("sysmon.error.invalid".into())),
            };
            if let Ok(Some(by_mem)) = sort {
                s.sort.send_replace(by_mem);
            }
            let s = s.clone();
            async move {
                sort?;
                s.show_panel().await?;
                Ok(Some(json!({"shown": true})))
            }
        })?;
        // The trouble watch, switched from the quick tile, the module menu or a bind.
        let settings = ctx.settings().clone();
        ctx.action("sysmon.watch", "action.sysmon.watch", move |args| {
            let on = args
                .get("on")
                .and_then(Value::as_bool)
                .unwrap_or_else(|| !Cfg::of(&settings).watch);
            let writer = writer.clone();
            async move {
                writer
                    .set("watch", json!(on))
                    .await
                    .map_err(|_| ActionError::Internal("sysmon.error.failed".into()))?;
                Ok(Some(json!({"watch": on})))
            }
        })?;
        let launcher = self.launcher.clone();
        let settings = ctx.settings().clone();
        ctx.action(
            "sysmon.open_btop",
            "action.sysmon.open_btop",
            move |_args| {
                let r = open_btop(launcher.as_ref(), &Cfg::of(&settings).terminal);
                async move { r }
            },
        )?;
        // The watch samples while its setting is on (I23): the daemon runs it then, and cancels it on
        // disable. Pause stops it too, inside the task.
        let s = shared.clone();
        ctx.background("watch", "mods.running.watch", "watch", move |job| {
            let s = s.clone();
            async move { watch(s, job).await }
        })?;
        let s = shared.clone();
        ctx.background(
            "alerts",
            "mods.sysmon.running.alerts",
            "notify",
            move |job| {
                let s = s.clone();
                async move { alerts(s, job).await }
            },
        )?;
        Ok(())
    }
}
/// "Open in btop": the terminal from the setting, running btop. A terminal outside the list, or a program that
/// is not on PATH, is refused with its reason; nothing is started then.
pub(crate) fn open_btop(
    launcher: &dyn Launcher,
    terminal: &str,
) -> Result<Option<Value>, ActionError> {
    let Some((name, args)) = launch::TERMINALS.iter().find(|(name, _)| *name == terminal) else {
        return Err(ActionError::Invalid("sysmon.error.terminal".into()));
    };
    if !launcher.on_path("btop") {
        return Err(ActionError::Unavailable("sysmon.error.no_btop".into()));
    }
    if !launcher.on_path(name) {
        return Err(ActionError::Unavailable("sysmon.error.no_terminal".into()));
    }
    launcher
        .spawn(name, args)
        .map_err(|_| ActionError::Internal("sysmon.error.failed".into()))?;
    Ok(Some(json!({"terminal": name})))
}

/// End or Force quit. Refused unless the process is still the one the list showed (same pid and start
/// time, so a reused pid is never signalled), belongs to the daemon's user, is not pid 1, and is not part of the
/// shell: this daemon, another kurashid of the user, the frontend or the Settings window (B24, `shell`).
pub(crate) fn end_process(
    roots: &Roots,
    signaller: &dyn Signaller,
    args: &Value,
    sig: Sig,
    me: Me,
) -> Result<Option<Value>, ActionError> {
    let invalid = || ActionError::Invalid("sysmon.error.no_process".into());
    let pid = args
        .get("pid")
        .and_then(Value::as_i64)
        .and_then(|p| i32::try_from(p).ok())
        .ok_or_else(invalid)?;
    let start = args
        .get("start")
        .and_then(Value::as_u64)
        .ok_or_else(invalid)?;
    if pid <= 1 {
        return Err(ActionError::Unavailable("sysmon.error.protected".into()));
    }
    // The daemon is refused before anything is read about it: its own pid is never signalled.
    if i64::from(pid) == i64::from(me.pid) {
        return Err(ActionError::Unavailable("sysmon.error.shell".into()));
    }
    let stat = procs::read_stat(roots, pid)
        .ok_or_else(|| ActionError::Unavailable("sysmon.error.gone".into()))?;
    if stat.start != start {
        return Err(ActionError::Unavailable("sysmon.error.changed".into()));
    }
    let uid = procs::read_uid(roots, pid);
    if uid != Some(roots.uid) {
        return Err(ActionError::Unavailable("sysmon.error.not_yours".into()));
    }
    let exe = names::exe_base(roots, pid);
    if let Some(own) = shell::of(
        roots,
        pid,
        &stat.name,
        exe.as_deref(),
        stat.session,
        uid,
        me,
    ) {
        return Err(ActionError::Unavailable(own.reason().into()));
    }
    match signaller.send(pid, sig) {
        Ok(()) => Ok(Some(json!({"pid": pid, "signal": sig.name()}))),
        Err(e) => Err(match e.kind() {
            // The kernel's own refusal (EPERM), past the owner check above: the row says the system refused it.
            std::io::ErrorKind::PermissionDenied => {
                ActionError::Unavailable("sysmon.error.refused".into())
            }
            std::io::ErrorKind::NotFound => ActionError::Unavailable("sysmon.error.gone".into()),
            _ => ActionError::Internal("sysmon.error.failed".into()),
        }),
    }
}
