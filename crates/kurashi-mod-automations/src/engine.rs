//! The engine (docs/ux/automations.md "Runs, guards, undo"): it follows exactly the documents the rules read, judges
//! every rule when one of them changes or a clock fact's next moment comes, and runs a rule's steps on the edge — Do
//! when When becomes true, When it ends when it stops being true after a run. Around a run: Only if, Ask first (a
//! notification with Run and Not now), one run at a time per rule, the storm guard, the loop guard, the saved truth
//! across restarts, and the log.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use chrono::{DateTime, FixedOffset};
use kurashi_mod_api::{ActionError, BoxFuture, JobCtx, Reach, ReachClass, Reachable};
use kurashi_mod_kit::notify::{Notice, Notifier, Signal};
use kurashi_mod_kit::texts::Texts;
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;

use crate::fact::{self, Bindings, WORKSPACES};
use crate::model::{Place, Rule, Step, print_step};
use crate::settings::Cfg;
use crate::world::World;

/// The local time now (a test hands one that follows tokio's paused clock).
pub type Now = Arc<dyn Fn() -> DateTime<FixedOffset> + Send + Sync>;

/// A change within this long after a run (or during it) counts as the run's doing: the loop guard's window.
pub const SETTLE_MS: i64 = 2_000;
/// A document's change holds this long before it makes an edge (a flicker is none).
pub const DEBOUNCE_MS: i64 = 300;
/// A chain of runs started by each other's changes is cut at this depth.
pub const MAX_CHAIN: usize = 3;
/// The storm guard's window.
pub const STORM_WINDOW_MS: i64 = 60_000;
/// How long a launch waits for the app's window before it gives up placing it.
pub const LAUNCH_WAIT: Duration = Duration::from_secs(10);

pub const R_PAUSED: &str = "mod-automations.reason.paused";
pub const R_OFF: &str = "mod-automations.reason.off";
pub const R_PROBLEM: &str = "mod-automations.reason.problem";
pub const R_NO_ACTION: &str = "mod-automations.reason.no_action";
pub const R_NEVER: &str = "mod-automations.reason.never";
pub const R_UNKNOWN: &str = "mod-automations.reason.unknown";
pub const R_STORM: &str = "mod-automations.reason.storm";
pub const E_UNBOUND: &str = "mod-automations.error.unbound";
pub const E_NO_WINDOW: &str = "mod-automations.error.no_window";
pub const E_NO_WORKSPACE: &str = "mod-automations.error.no_workspace";

/// What the engine reaches: the mod's [`Reach`] in the daemon, fake documents and actions in the tests.
pub trait Reacher: Send + Sync + 'static {
    fn follow(&self, doc: &str) -> watch::Receiver<Value>;
    fn call(&self, action: &str, args: Value) -> BoxFuture<Result<Option<Value>, ActionError>>;
    fn catalogue(&self) -> Vec<Reachable>;
}

impl Reacher for Reach {
    fn follow(&self, doc: &str) -> watch::Receiver<Value> {
        Reach::follow(self, doc)
    }
    fn call(&self, action: &str, args: Value) -> BoxFuture<Result<Option<Value>, ActionError>> {
        let (r, a) = (self.clone(), action.to_string());
        Box::pin(async move { r.call(&a, args).await })
    }
    fn catalogue(&self) -> Vec<Reachable> {
        Reach::catalogue(self)
    }
}

fn error_key(e: ActionError) -> String {
    match e {
        ActionError::Invalid(m) | ActionError::Unavailable(m) | ActionError::Internal(m) => m,
    }
}

/// Which steps a run is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Do,
    End,
    Test,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Do => "do",
            Kind::End => "end",
            Kind::Test => "test",
        }
    }
}

/// What started a judgement.
#[derive(Debug, Clone, PartialEq)]
pub enum Cause {
    /// A document changed; `by` is the chain of runs whose doing it is (empty: the user's, or the world's).
    Change {
        doc: String,
        by: Vec<String>,
    },
    Clock,
    /// The first look after a start (the saved truth).
    Start,
    Test,
}

impl Cause {
    fn json(&self) -> Value {
        match self {
            Cause::Change { doc, by } if by.is_empty() => json!({"kind": "change", "doc": doc}),
            Cause::Change { doc, by } => json!({"kind": "change", "doc": doc, "by": by}),
            Cause::Clock => json!({"kind": "clock"}),
            Cause::Start => json!({"kind": "start"}),
            Cause::Test => json!({"kind": "test"}),
        }
    }

    fn chain(&self) -> &[String] {
        match self {
            Cause::Change { by, .. } => by,
            _ => &[],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Running { run: u64, step: usize },
    Asking { run: u64 },
}

/// A rule's life in the engine.
#[derive(Debug, Clone)]
pub struct Status {
    /// The last known answer of When (`None` until it was first known).
    pub truth: Option<bool>,
    /// The documents its When reads that are not there now (unknown).
    pub missing: Vec<String>,
    pub phase: Phase,
    /// Do ran since When last became true: When it ends has something to end.
    pub ran: bool,
    /// When ended while Do was running: When it ends follows Do.
    pub pending_end: bool,
    /// Held by the storm guard until the user resumes it.
    pub held: bool,
    pub fires: VecDeque<i64>,
    /// (the day, runs that day).
    pub today: (String, u32),
    pub last: Option<(i64, &'static str)>,
    pub settle_until: i64,
    pub started_ms: i64,
    /// The chain of the run going (or the last one, for its settle): the ids, this one last.
    pub chain: Vec<String>,
    /// The key its truth is saved under (id + When's text): a changed When starts afresh.
    pub key: String,
    /// An edge seen in a change, waiting for DEBOUNCE_MS before it counts.
    pub pending: Option<Pending>,
}

impl Status {
    fn new(key: String) -> Self {
        Status {
            truth: None,
            missing: Vec::new(),
            phase: Phase::Idle,
            ran: false,
            pending_end: false,
            held: false,
            fires: VecDeque::new(),
            today: (String::new(), 0),
            last: None,
            settle_until: 0,
            started_ms: 0,
            chain: Vec::new(),
            key,
            pending: None,
        }
    }
}

/// An edge a change showed, counted once it held until `due` (the cause is the one that showed it, for the loop guard).
#[derive(Debug, Clone)]
pub struct Pending {
    pub truth: bool,
    pub due: i64,
    pub cause: Cause,
}

/// A question to the user that waits for its answer.
pub struct Asking {
    pub rule: String,
    pub at_ms: i64,
    pub until_ms: i64,
    pub notice: Option<u32>,
    reply: Option<oneshot::Sender<bool>>,
}

/// The saved truth of a rule (`key` → it), kept across restarts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Saved {
    pub truth: bool,
    pub ran: bool,
}

#[derive(Default)]
pub struct State {
    pub cfg: Option<Cfg>,
    pub rules: Vec<Rule>,
    pub status: BTreeMap<String, Status>,
    pub log: VecDeque<Value>,
    pub saved: BTreeMap<String, Saved>,
    pub asking: BTreeMap<u64, Asking>,
    pub next_run: u64,
    pub catalogue: Vec<Reachable>,
    /// The documents followed now (for the panel: what the mod watches, Shōjiki).
    pub following: Vec<String>,
    /// The engine runs (the mod's job).
    pub live: bool,
    /// The rule `automations.open {rule | new}` asked the panel's editor for (`""`: a new one), and a counter so the
    /// same ask twice is seen, and when (a panel opened later does not take an old ask; Settings' Add and Edit, session 38).
    pub editor_ask: Option<(String, u64, i64)>,
}

/// What the actions and the forwarders tell the engine.
pub enum Cmd {
    Changed(String),
    Done(Box<Done>),
    Test(String),
    Wake,
}

pub struct Done {
    pub run: u64,
    pub rule: String,
    pub kind: Kind,
    pub outcome: &'static str,
    pub steps: Vec<Value>,
    pub cause: Value,
}

/// A run to start, decided under the lock and started after it.
struct Launch {
    run: u64,
    rule: Rule,
    kind: Kind,
    steps: Vec<Step>,
    bind: Bindings,
    ask: bool,
    cause: Value,
}

pub struct Shared {
    pub reach: Arc<dyn Reacher>,
    notifier: Arc<dyn Notifier>,
    pub now: Now,
    texts: Texts,
    store: Option<PathBuf>,
    st: Mutex<State>,
    version: watch::Sender<u64>,
    cmd: Mutex<Option<mpsc::UnboundedSender<Cmd>>>,
}

impl Shared {
    pub fn new(
        reach: Arc<dyn Reacher>,
        notifier: Arc<dyn Notifier>,
        now: Now,
        texts: Texts,
        store: Option<PathBuf>,
    ) -> Self {
        let mut st = State::default();
        if let Some(p) = &store {
            load(p, &mut st);
        }
        Shared {
            reach,
            notifier,
            now,
            texts,
            store,
            st: Mutex::new(st),
            version: watch::channel(0).0,
            cmd: Mutex::new(None),
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.st.lock().expect("automations state")
    }

    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.version.subscribe()
    }

    pub fn bump(&self) {
        self.version.send_modify(|v| *v += 1);
    }

    /// A daemon-side string (a preset's name as the rule's first name).
    pub fn text(&self, key: &str) -> String {
        self.texts.t(key, &[])
    }

    pub fn now_ms(&self) -> i64 {
        (self.now)().timestamp_millis()
    }

    /// Tells the engine; false while it does not run.
    pub fn tell(&self, c: Cmd) -> bool {
        self.cmd
            .lock()
            .expect("cmd")
            .as_ref()
            .is_some_and(|tx| tx.send(c).is_ok())
    }

    /// The user's answer to a question (the panel's buttons, or the notification's).
    pub fn answer(&self, run: u64, yes: bool) -> bool {
        let reply = self
            .lock()
            .asking
            .get_mut(&run)
            .and_then(|a| a.reply.take());
        reply.is_some_and(|r| r.send(yes).is_ok())
    }

    fn answer_notice(&self, id: u32, yes: bool) {
        let run = self
            .lock()
            .asking
            .iter()
            .find(|(_, a)| a.notice == Some(id))
            .map(|(r, _)| *r);
        if let Some(run) = run {
            self.answer(run, yes);
        }
    }

    /// A held rule runs again.
    pub fn resume(&self, rule: &str) -> bool {
        let mut st = self.lock();
        let Some(s) = st.status.get_mut(rule) else {
            return false;
        };
        let was = s.held;
        s.held = false;
        s.fires.clear();
        drop(st);
        self.bump();
        was
    }

    fn save(&self) {
        let Some(p) = &self.store else { return };
        let st = self.lock();
        let saved: serde_json::Map<String, Value> = st
            .saved
            .iter()
            .map(|(k, v)| (k.clone(), json!({"truth": v.truth, "ran": v.ran})))
            .collect();
        let body = json!({"saved": saved, "log": st.log});
        drop(st);
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, body.to_string()).is_ok() {
            let _ = std::fs::rename(&tmp, p);
        }
    }

    fn log(&self, st: &mut State, entry: Value) {
        let size = st.cfg.as_ref().map_or(100, |c| c.log_size);
        st.log.push_front(entry);
        while st.log.len() > size {
            st.log.pop_back();
        }
    }

    pub fn clear_log(&self) {
        self.lock().log.clear();
        self.save();
        self.bump();
    }
}

fn load(p: &std::path::Path, st: &mut State) {
    let Ok(text) = std::fs::read_to_string(p) else {
        return;
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return;
    };
    for (k, s) in v["saved"].as_object().into_iter().flatten() {
        st.saved.insert(
            k.clone(),
            Saved {
                truth: s["truth"] == true,
                ran: s["ran"] == true,
            },
        );
    }
    st.log = v["log"].as_array().cloned().unwrap_or_default().into();
}

/// Whether the rule asks before Do (its own switch, or an `ask`-class step), and why it is inert, if it is.
pub fn judge_steps(rule: &Rule, catalogue: &[Reachable]) -> (bool, Option<(&'static str, String)>) {
    if !rule.sound() {
        return (rule.ask, Some((R_PROBLEM, String::new())));
    }
    let mut forced = false;
    for step in rule.steps() {
        let action = match step {
            Step::Act { action, .. } => action.as_str(),
            Step::Launch { place, .. } => {
                if place.is_some() && !catalogue.iter().any(|a| a.id == "window.move") {
                    return (rule.ask, Some((R_NO_ACTION, "window.move".into())));
                }
                "launcher.launch"
            }
            Step::Wait { .. } => continue,
        };
        match catalogue.iter().find(|a| a.id == action) {
            None => return (rule.ask, Some((R_NO_ACTION, action.into()))),
            Some(a) if a.class == ReachClass::Never => {
                return (rule.ask, Some((R_NEVER, action.into())));
            }
            Some(a) if a.class == ReachClass::Ask => forced = true,
            Some(_) => {}
        }
    }
    (rule.ask || forced, None)
}

/// Whether one of `steps` is an `ask`-class action.
fn steps_ask(steps: &[Step], catalogue: &[Reachable]) -> bool {
    steps.iter().any(|s| match s {
        Step::Act { action, .. } => catalogue
            .iter()
            .any(|a| a.id == *action && a.class == ReachClass::Ask),
        _ => false,
    })
}

fn day_of(t: &DateTime<FixedOffset>) -> String {
    t.format("%Y-%m-%d").to_string()
}

/// The engine: the mod's job (it runs while the mod is on; with no rule, or paused, it follows nothing).
pub async fn run(s: Arc<Shared>, job: JobCtx) {
    let (tx, mut rx) = mpsc::unbounded_channel::<Cmd>();
    *s.cmd.lock().expect("cmd") = Some(tx.clone());
    s.lock().live = true;
    let mut settings = job.settings().clone();
    let mut signals = s.notifier.signals();
    let mut feeds: BTreeMap<String, (watch::Receiver<Value>, JoinHandle<()>)> = BTreeMap::new();
    let mut start = true;
    // The documents as the last judgement saw them: a judgement whose documents moved is a change (and the loop guard
    // blames the runs going or settling), whatever woke the engine — a run's change can be read before its message.
    let mut seen: BTreeMap<String, Value> = BTreeMap::new();
    loop {
        let cfg = Cfg::read(&settings);
        let rules = cfg.rules();
        let active: Vec<&Rule> = rules
            .iter()
            .filter(|r| r.enabled && !cfg.paused && r.sound())
            .collect();
        // Ma: exactly the documents the rules read; `mods` too while a rule calls an action (the catalogue follows
        // the mods switching on and off).
        let mut needs = BTreeSet::new();
        for r in &active {
            if let Some(w) = &r.when {
                fact::docs(w, &mut needs);
            }
            if let Some(o) = &r.only_if {
                fact::docs(o, &mut needs);
            }
            if r.steps()
                .any(|st| matches!(st, Step::Act { .. } | Step::Launch { .. }))
            {
                needs.insert("mods".into());
            }
        }
        feeds.retain(|doc, (_, h)| {
            let keep = needs.contains(doc);
            if !keep {
                h.abort();
            }
            keep
        });
        for doc in &needs {
            if feeds.contains_key(doc) {
                continue;
            }
            let rx = s.reach.follow(doc);
            let mut fwd = rx.clone();
            let (tx, name) = (tx.clone(), doc.clone());
            let h = tokio::spawn(async move {
                while fwd.changed().await.is_ok() {
                    if tx.send(Cmd::Changed(name.clone())).is_err() {
                        break;
                    }
                }
            });
            feeds.insert(doc.clone(), (rx, h));
        }
        let mut world = World::new((s.now)());
        for (doc, (rx, _)) in &feeds {
            world.docs.insert(doc.clone(), rx.borrow().clone());
        }
        // The cause names a document the facts read; `mods` (followed for the catalogue) only when nothing else moved.
        let moved = world
            .docs
            .iter()
            .filter(|(d, v)| seen.get(*d).is_some_and(|old| old != *v))
            .map(|(d, _)| d.clone())
            .min_by_key(|d| d == "mods");
        let cause = match (start, moved) {
            (true, _) => Cause::Start,
            (false, Some(doc)) => Cause::Change { doc, by: s.blame() },
            (false, None) => Cause::Clock,
        };
        start = false;
        seen = world.docs.clone();
        // The catalogue: the rules' and the presets' actions in words, and the inert reasons.
        let catalogue = s.reach.catalogue();
        job.set_active(!active.is_empty());
        let launches = s.judge(&cfg, rules.clone(), &world, catalogue, &cause);
        for l in launches {
            spawn_run(s.clone(), tx.clone(), l, cfg.ask_timeout_s);
        }
        s.save();
        s.bump();

        let next = active
            .iter()
            .filter_map(|r| r.when.as_ref().and_then(|w| fact::next_change(w, &world)))
            .min();
        // A pending edge wakes the engine when it is due.
        let due = s
            .lock()
            .status
            .values()
            .filter_map(|x| x.pending.as_ref().map(|p| p.due))
            .min();
        let now_ms = world.now.timestamp_millis();
        // Woken at the minute itself, plus a hair so the clock reads the new minute.
        let to_next = next.map(|n| (n - world.now).num_milliseconds().max(0) as u64 + 50);
        let to_due = due.map(|d| (d - now_ms).max(0) as u64 + 5);
        let sleep = Duration::from_millis(
            [to_next, to_due]
                .into_iter()
                .flatten()
                .min()
                .unwrap_or(24 * 3600 * 1000),
        );
        tokio::select! {
            changed = settings.changed() => {
                if !changed {
                    break;
                }
            }
            Some(sig) = signals.recv() => match sig {
                Signal::Invoked { id, key } => s.answer_notice(id, key == "run"),
                Signal::Closed { id } => s.answer_notice(id, false),
            },
            cmd = rx.recv() => match cmd {
                None => break,
                Some(Cmd::Changed(_) | Cmd::Wake) => {}
                Some(Cmd::Done(d)) => {
                    for l in s.done(*d) {
                        spawn_run(s.clone(), tx.clone(), l, cfg.ask_timeout_s);
                    }
                }
                Some(Cmd::Test(rule)) => {
                    if let Some(l) = s.test(&rule, &world) {
                        spawn_run(s.clone(), tx.clone(), l, cfg.ask_timeout_s);
                    }
                }
            },
            () = tokio::time::sleep(sleep) => {}
        }
    }
    for (_, (_, h)) in feeds {
        h.abort();
    }
    *s.cmd.lock().expect("cmd") = None;
    s.lock().live = false;
    s.bump();
}

impl Shared {
    /// The chain of the latest run whose doing a change now is (running, or within its settle).
    fn blame(&self) -> Vec<String> {
        let now = self.now_ms();
        let st = self.lock();
        st.status
            .values()
            .filter(|x| x.phase != Phase::Idle || x.settle_until >= now)
            .max_by_key(|x| (x.started_ms, x.chain.len()))
            .map(|x| x.chain.clone())
            .unwrap_or_default()
    }

    /// Judges every rule against the world; the runs to start.
    fn judge(
        &self,
        cfg: &Cfg,
        rules: Vec<Rule>,
        world: &World,
        catalogue: Vec<Reachable>,
        cause: &Cause,
    ) -> Vec<Launch> {
        let now = world.now.timestamp_millis();
        let mut st = self.lock();
        st.cfg = Some(cfg.clone());
        st.catalogue = catalogue;
        st.following = Vec::new();
        let ids: BTreeSet<String> = rules.iter().map(|r| r.id.clone()).collect();
        st.status.retain(|id, _| ids.contains(id));
        st.saved
            .retain(|k, _| ids.iter().any(|id| k.starts_with(&format!("{id}|"))));
        let mut out = Vec::new();
        for rule in &rules {
            let key = format!("{}|{}", rule.id, rule.text.when);
            if !rule.enabled || cfg.paused || !rule.sound() {
                // Off, paused or unreadable: it starts afresh when it comes back (no fire for what it missed).
                st.status.remove(&rule.id);
                st.saved.remove(&key);
                continue;
            }
            let Some(when) = &rule.when else { continue };
            if st.status.get(&rule.id).is_some_and(|x| x.key != key) {
                st.status.remove(&rule.id);
            }
            let fresh = !st.status.contains_key(&rule.id);
            let mut bind = Bindings::default();
            let t = fact::eval(when, world, &mut bind);
            let mut docs = BTreeSet::new();
            fact::docs(when, &mut docs);
            let missing: Vec<String> = docs
                .into_iter()
                .filter(|d| world.doc(d).is_none())
                .collect();
            let saved = st.saved.get(&key).copied();
            let status = st
                .status
                .entry(rule.id.clone())
                .or_insert_with(|| Status::new(key.clone()));
            status.missing = if t.is_none() { missing } else { Vec::new() };
            let Some(t) = t else { continue };
            let prev = status.truth;
            let mut cause = if fresh { Cause::Start } else { cause.clone() };
            // A change of a document holds for DEBOUNCE_MS before it counts: a window that is mapped, unmapped and
            // mapped again while it opens, a device that drops for a beat, is one edge or none (found in the sway
            // sandbox: foot's first frames). The clock and the first look count at once.
            if !fresh && prev.is_some_and(|p| p != t) {
                match status.pending.clone() {
                    Some(p) if p.truth == t && now >= p.due => {
                        cause = p.cause.clone();
                        status.pending = None;
                    }
                    Some(p) if p.truth == t => continue,
                    _ if matches!(cause, Cause::Change { .. }) => {
                        status.pending = Some(Pending {
                            truth: t,
                            due: now + DEBOUNCE_MS,
                            cause: cause.clone(),
                        });
                        continue;
                    }
                    _ => status.pending = None,
                }
            } else {
                status.pending = None;
            }
            status.truth = Some(t);
            let edge = match (fresh, prev, saved) {
                // The first look: the saved truth decides (what changed while the shell was not watching).
                (true, _, Some(sv)) => {
                    status.ran = sv.ran;
                    match (sv.truth, t) {
                        (false, true) => Some(true),
                        (true, false) if sv.ran => Some(false),
                        _ => None,
                    }
                }
                (true, _, None) => None,
                (false, Some(p), _) if p != t => Some(t),
                (false, None, _) => None,
                _ => None,
            };
            let ran = status.ran;
            st.saved.insert(key.clone(), Saved { truth: t, ran });
            match edge {
                Some(true) => {
                    if let Some(l) = self.fire(
                        &mut st,
                        rule,
                        Kind::Do,
                        bind,
                        &cause,
                        now,
                        &world.now,
                        world,
                    ) {
                        out.push(l);
                    }
                }
                Some(false) => {
                    let status = st.status.get_mut(&rule.id).expect("status");
                    if !status.ran {
                        continue;
                    }
                    if rule.otherwise.is_empty() {
                        // Nothing to end: the next time When comes is a fresh start.
                        status.ran = false;
                        continue;
                    }
                    if status.phase != Phase::Idle {
                        status.pending_end = true;
                        continue;
                    }
                    if let Some(l) = self.fire(
                        &mut st,
                        rule,
                        Kind::End,
                        bind,
                        &cause,
                        now,
                        &world.now,
                        world,
                    ) {
                        out.push(l);
                    }
                }
                None => {}
            }
        }
        st.rules = rules;
        let mut following: Vec<String> = Vec::new();
        for r in st
            .rules
            .iter()
            .filter(|r| r.enabled && !cfg.paused && r.sound())
        {
            let mut d = BTreeSet::new();
            if let Some(w) = &r.when {
                fact::docs(w, &mut d);
            }
            if let Some(o) = &r.only_if {
                fact::docs(o, &mut d);
            }
            for x in d {
                if !following.contains(&x) {
                    following.push(x);
                }
            }
        }
        following.sort();
        st.following = following;
        out
    }

    /// The guards, then a run; `None` (and a line in the log) when a guard stops it.
    #[allow(clippy::too_many_arguments)]
    fn fire(
        &self,
        st: &mut State,
        rule: &Rule,
        kind: Kind,
        bind: Bindings,
        cause: &Cause,
        now: i64,
        at: &DateTime<FixedOffset>,
        world: &World,
    ) -> Option<Launch> {
        let storm = st.cfg.as_ref().map_or(5, |c| c.storm);
        let (forced_ask, inert) = judge_steps(rule, &st.catalogue);
        let steps = match kind {
            Kind::Do | Kind::Test => rule.then.clone(),
            Kind::End => rule.otherwise.clone(),
        };
        let ask = match kind {
            Kind::Do => forced_ask,
            Kind::End | Kind::Test => steps_ask(&steps, &st.catalogue),
        };
        let mut entry = json!({
            "at_ms": now, "rule": rule.id, "name": rule.name, "kind": kind.name(), "cause": cause.json(),
        });
        let mut refuse = |st: &mut State, outcome: &'static str, detail: Option<String>| {
            entry["outcome"] = json!(outcome);
            if let Some(d) = detail {
                entry["detail"] = json!(d);
            }
            if let Some(s) = st.status.get_mut(&rule.id) {
                s.last = Some((now, outcome));
                if kind == Kind::Do && outcome != "busy" {
                    s.ran = false;
                }
            }
            self.log(st, entry.clone());
            None
        };
        if let Some((key, what)) = inert {
            return refuse(st, "inert", Some(format!("{key}:{what}")));
        }
        let status = st
            .status
            .get(&rule.id)
            .cloned()
            .unwrap_or_else(|| Status::new(String::new()));
        if status.held {
            return refuse(st, "held", None);
        }
        if status.phase != Phase::Idle {
            return refuse(st, "busy", None);
        }
        let chain = cause.chain();
        // A rule that set itself off loops; its own When it ends after its own Do does not (that is its end).
        let own = kind != Kind::End && chain.contains(&rule.id);
        if own || chain.len() >= MAX_CHAIN {
            return refuse(st, "loop", Some(chain.join(" → ")));
        }
        if kind == Kind::Do {
            if let Some(o) = &rule.only_if {
                let mut scratch = Bindings::default();
                match fact::eval(o, world, &mut scratch) {
                    Some(true) => {}
                    Some(false) => return refuse(st, "skipped", None),
                    None => return refuse(st, "skipped", Some(R_UNKNOWN.into())),
                }
            }
        }
        // The storm guard: a rule that ran `storm` times within the window is held until the user resumes it.
        if kind != Kind::Test {
            let s = st.status.get_mut(&rule.id).expect("status");
            while s.fires.front().is_some_and(|f| now - f > STORM_WINDOW_MS) {
                s.fires.pop_front();
            }
            if s.fires.len() >= storm {
                s.held = true;
                return refuse(st, "held", Some(R_STORM.into()));
            }
            s.fires.push_back(now);
        }
        let run = st.next_run + 1;
        st.next_run = run;
        let day = day_of(at);
        let s = st
            .status
            .entry(rule.id.clone())
            .or_insert_with(|| Status::new(String::new()));
        if s.today.0 != day {
            s.today = (day, 0);
        }
        s.today.1 += 1;
        s.phase = if ask {
            Phase::Asking { run }
        } else {
            Phase::Running { run, step: 0 }
        };
        s.started_ms = now;
        s.pending_end = false;
        let mut chain = chain.to_vec();
        chain.push(rule.id.clone());
        s.chain = chain;
        Some(Launch {
            run,
            rule: rule.clone(),
            kind,
            steps,
            bind,
            ask,
            cause: cause.json(),
        })
    }

    /// A run ended: the rule is free again, the log has it, and When it ends follows when When ended meanwhile.
    fn done(&self, d: Done) -> Vec<Launch> {
        let now = self.now_ms();
        let mut st = self.lock();
        let rule = st.rules.iter().find(|r| r.id == d.rule).cloned();
        let mut entry = json!({
            "at_ms": now, "rule": d.rule, "kind": d.kind.name(), "cause": d.cause, "outcome": d.outcome,
            "steps": d.steps,
        });
        if let Some(r) = &rule {
            entry["name"] = json!(r.name);
        }
        self.log(&mut st, entry);
        let mut out = Vec::new();
        let Some(s) = st.status.get_mut(&d.rule) else {
            return out;
        };
        s.phase = Phase::Idle;
        s.settle_until = now + SETTLE_MS;
        s.last = Some((now, d.outcome));
        let ran = matches!(d.outcome, "ran" | "failed");
        match d.kind {
            Kind::Do => s.ran = ran,
            Kind::End => s.ran = false,
            Kind::Test => {}
        }
        let end_now = d.kind == Kind::Do && s.pending_end && s.truth == Some(false) && s.ran;
        s.pending_end = false;
        let key = s.key.clone();
        let (truth, ran) = (s.truth, s.ran);
        if let Some(t) = truth {
            st.saved.insert(key, Saved { truth: t, ran });
        }
        if end_now && let Some(rule) = rule {
            let chain = st
                .status
                .get(&d.rule)
                .map(|x| x.chain.clone())
                .unwrap_or_default();
            let cause = Cause::Change {
                doc: String::new(),
                by: chain[..chain.len().saturating_sub(1)].to_vec(),
            };
            let world = World::new((self.now)());
            let at = world.now;
            if let Some(l) = self.fire(
                &mut st,
                &rule,
                Kind::End,
                Bindings::default(),
                &cause,
                now,
                &at,
                &world,
            ) {
                out.push(l);
            }
        }
        drop(st);
        self.save();
        self.bump();
        out
    }

    /// "Test it": Do now, whatever When and Only if say (an `ask`-class step still asks).
    fn test(&self, id: &str, world: &World) -> Option<Launch> {
        let now = world.now.timestamp_millis();
        let mut st = self.lock();
        let rule = st.rules.iter().find(|r| r.id == id).cloned()?;
        let mut bind = Bindings::default();
        if let Some(w) = &rule.when {
            fact::eval(w, world, &mut bind);
        }
        st.status
            .entry(rule.id.clone())
            .or_insert_with(|| Status::new(format!("{}|{}", rule.id, rule.text.when)));
        self.fire(
            &mut st,
            &rule,
            Kind::Test,
            bind,
            &Cause::Test,
            now,
            &world.now,
            world,
        )
    }

    fn set_step(&self, rule: &str, run: u64, step: usize) {
        if let Some(s) = self.lock().status.get_mut(rule) {
            s.phase = Phase::Running { run, step };
        }
        self.bump();
    }

    /// Asks the user; true for Run.
    async fn ask(&self, l: &Launch, timeout_s: u64) -> bool {
        let now = self.now_ms();
        let (tx, rx) = oneshot::channel();
        self.lock().asking.insert(
            l.run,
            Asking {
                rule: l.rule.id.clone(),
                at_ms: now,
                until_ms: now + timeout_s as i64 * 1000,
                notice: None,
                reply: Some(tx),
            },
        );
        self.bump();
        let name = if l.rule.name.is_empty() {
            l.rule.id.clone()
        } else {
            l.rule.name.clone()
        };
        let what = crate::model::print_steps(&l.steps);
        let notice = Notice {
            app: self.texts.t("mod-automations.name", &[]),
            summary: self
                .texts
                .t("mod-automations.ask.summary", &[("name", &name)]),
            body: self
                .texts
                .t("mod-automations.ask.body", &[("steps", &what)]),
            actions: vec![
                ("run".into(), self.texts.t("mod-automations.ask.run", &[])),
                ("skip".into(), self.texts.t("mod-automations.ask.skip", &[])),
            ],
            sound: false,
        };
        let id = self.notifier.show(notice).await;
        if let Some(a) = self.lock().asking.get_mut(&l.run) {
            a.notice = id;
        }
        let yes = tokio::select! {
            r = rx => r.unwrap_or(false),
            () = tokio::time::sleep(Duration::from_secs(timeout_s)) => false,
        };
        self.lock().asking.remove(&l.run);
        self.bump();
        yes
    }
}

/// `{window}` and the like, filled in from what the When matched.
pub fn fill(v: &Value, b: &Bindings) -> Result<Value, String> {
    Ok(match v {
        Value::String(s) => {
            if let Some(name) = s.strip_prefix('{').and_then(|x| x.strip_suffix('}'))
                && ["window", "app", "workspace", "output"].contains(&name)
            {
                return b.get(name).ok_or_else(|| E_UNBOUND.to_string());
            }
            let mut out = s.clone();
            for name in ["window", "app", "workspace", "output"] {
                let p = format!("{{{name}}}");
                if out.contains(&p) {
                    let v = b.get(name).ok_or_else(|| E_UNBOUND.to_string())?;
                    let text = v.as_str().map_or_else(|| v.to_string(), str::to_owned);
                    out = out.replace(&p, &text);
                }
            }
            Value::String(out)
        }
        Value::Array(a) => Value::Array(a.iter().map(|x| fill(x, b)).collect::<Result<_, _>>()?),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| fill(x, b).map(|x| (k.clone(), x)))
                .collect::<Result<_, _>>()?,
        ),
        other => other.clone(),
    })
}

fn spawn_run(s: Arc<Shared>, tx: mpsc::UnboundedSender<Cmd>, l: Launch, timeout_s: u64) {
    tokio::spawn(async move {
        let mut steps = Vec::new();
        let outcome = if l.ask && !s.ask(&l, timeout_s).await {
            "declined"
        } else {
            let mut outcome = if l.kind == Kind::End { "ended" } else { "ran" };
            for (i, step) in l.steps.iter().enumerate() {
                s.set_step(&l.rule.id, l.run, i);
                let r = run_step(&s, step, &l.bind).await;
                let mut row = json!({"text": print_step(step), "ok": r.is_ok()});
                if let Err(e) = &r {
                    row["error"] = json!(e);
                }
                steps.push(row);
                if r.is_err() {
                    outcome = "failed";
                    break;
                }
            }
            outcome
        };
        let _ = tx.send(Cmd::Done(Box::new(Done {
            run: l.run,
            rule: l.rule.id.clone(),
            kind: l.kind,
            outcome,
            steps,
            cause: l.cause,
        })));
    });
}

async fn run_step(s: &Shared, step: &Step, b: &Bindings) -> Result<(), String> {
    match step {
        Step::Wait { secs } => {
            tokio::time::sleep(Duration::from_secs(u64::from(*secs))).await;
            Ok(())
        }
        Step::Act { action, args } => {
            let args = fill(args, b)?;
            s.reach
                .call(action, args)
                .await
                .map(|_| ())
                .map_err(error_key)
        }
        Step::Launch { app, place } => launch(s, app, place.as_ref()).await,
    }
}

/// The app id a desktop entry's windows carry: its id without `.desktop`.
fn app_id_of(desktop: &str) -> String {
    desktop
        .strip_suffix(".desktop")
        .unwrap_or(desktop)
        .to_string()
}

fn windows_of(ws: &Value, app: &str) -> BTreeSet<u64> {
    ws["windows"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|w| {
            w["app_id"]
                .as_str()
                .is_some_and(|a| a.eq_ignore_ascii_case(app))
        })
        .filter_map(|w| w["id"].as_u64())
        .collect()
}

/// The workspace shown on `output`: the one its windows in `tasks` are on (the bar's list of the active workspace),
/// else its focused one, else its first empty one (niri keeps an empty one at the end).
pub fn shown_workspace(ws: &Value, output: &str) -> Option<u64> {
    let list = ws["outputs"][output].as_array()?;
    let via_tasks = ws["tasks"][output]
        .as_array()
        .and_then(|t| t.first())
        .and_then(|t| t["id"].as_u64())
        .and_then(|id| {
            ws["windows"]
                .as_array()?
                .iter()
                .find(|w| w["id"].as_u64() == Some(id))?["workspace"]
                .as_u64()
        });
    via_tasks
        .or_else(|| {
            list.iter()
                .find(|w| w["focused"] == true)
                .and_then(|w| w["id"].as_u64())
        })
        .or_else(|| {
            list.iter()
                .find(|w| w["occupied"] != true)
                .and_then(|w| w["id"].as_u64())
        })
}

async fn launch(s: &Shared, app: &str, place: Option<&Place>) -> Result<(), String> {
    let id = app_id_of(app);
    let mut ws = place.map(|_| s.reach.follow(WORKSPACES));
    let before = ws
        .as_ref()
        .map(|rx| windows_of(&rx.borrow(), &id))
        .unwrap_or_default();
    s.reach
        .call("launcher.launch", json!({ "id": app }))
        .await
        .map_err(error_key)?;
    let (Some(place), Some(rx)) = (place, ws.as_mut()) else {
        return Ok(());
    };
    let found = tokio::time::timeout(LAUNCH_WAIT, async {
        loop {
            if let Some(w) = windows_of(&rx.borrow_and_update(), &id)
                .difference(&before)
                .max()
            {
                return Some(*w);
            }
            if rx.changed().await.is_err() {
                return None;
            }
        }
    })
    .await
    .ok()
    .flatten()
    .ok_or_else(|| E_NO_WINDOW.to_string())?;
    let doc = rx.borrow().clone();
    let target = match place {
        Place::Output(o) => shown_workspace(&doc, o),
        Place::Workspace(n) => {
            let output = doc["windows"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|w| w["id"].as_u64() == Some(found))
                .and_then(|w| w["output"].as_str().map(str::to_owned));
            output.and_then(|o| {
                doc["outputs"][&o]
                    .as_array()?
                    .iter()
                    .find(|w| w["idx"].as_u64() == Some(u64::from(*n)))?["id"]
                    .as_u64()
            })
        }
    }
    .ok_or_else(|| E_NO_WORKSPACE.to_string())?;
    s.reach
        .call("window.move", json!({"id": found, "workspace": target}))
        .await
        .map(|_| ())
        .map_err(error_key)
}

/// Starts the engine's next judgement now (a rule saved, a held rule resumed).
pub fn wake(s: &Shared) {
    s.tell(Cmd::Wake);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fact::Bindings;

    #[test]
    fn placeholders_take_what_the_when_matched() {
        let b = Bindings {
            window: Some(42),
            app: Some("foot".into()),
            ..Bindings::default()
        };
        assert_eq!(
            fill(&json!({"id": "{window}", "label": "{app} on {window}"}), &b).unwrap(),
            json!({"id": 42, "label": "foot on 42"})
        );
        assert_eq!(fill(&json!({"o": "{output}"}), &b).unwrap_err(), E_UNBOUND);
        assert_eq!(
            fill(&json!({"x": "{nope}"}), &b).unwrap(),
            json!({"x": "{nope}"})
        );
    }

    #[test]
    fn the_shown_workspace_of_an_output() {
        let ws = json!({
            "outputs": {"DP-1": [{"id": 1, "idx": 1, "focused": true, "occupied": true}],
                        "HDMI-A-1": [{"id": 2, "idx": 1, "occupied": true}, {"id": 3, "idx": 2, "occupied": true},
                                     {"id": 4, "idx": 3, "occupied": false}]},
            "tasks": {"HDMI-A-1": [{"id": 8}]},
            "windows": [{"id": 8, "workspace": 3, "output": "HDMI-A-1"}]
        });
        assert_eq!(shown_workspace(&ws, "HDMI-A-1"), Some(3));
        assert_eq!(shown_workspace(&ws, "DP-1"), Some(1));
        let empty = json!({"outputs": {"X": [{"id": 9, "idx": 1, "occupied": true}, {"id": 10, "idx": 2, "occupied": false}]}});
        assert_eq!(shown_workspace(&empty, "X"), Some(10));
        assert_eq!(shown_workspace(&empty, "Y"), None);
    }
}
