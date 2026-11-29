//! Native mods (K26), daemon side. A mod linked into kurashid implements `NativeMod`. While its
//! manifest is `enabled` (K25), `enable` runs once and the registrations it made are remembered per
//! mod: disabling drops exactly those (documents get a final `{available:false}` snapshot first,
//! actions go, faces leave the arbiter, the settings feed ends), so nothing of a mod runs while it is
//! off. K28 adds what a mod contributes to the core views: `runtime.slots`, island faces and choice
//! sources. K38 adds host processes (`hosts`): a mod's own program, started and supervised here.

pub mod hosts;
pub mod program;
pub mod served;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

use hosts::{HostCore, HostParams};
use kurashi_ipc::ApplyOp;
use kurashi_island::{Face, FaceSignal, Source, Transient};
use kurashi_mod_api::{
    ActiveFn, Choice, ChoicesFn, FaceUpdate, Forced, Hooks, JobCtx, JobFn, ModCtx, ModError,
    NativeMod, Publish, Registration, ServiceFn, Settings, SettingsError, Values,
};
use kurashi_mods::contract::{BASE_ACTIONS, BASE_DOCS};
use kurashi_mods::{
    Manifest, ModEntry, ModState, Provide, Registry, SettingType, SettingValue, Tier, UseKind,
};
use serde_json::{Map, Value, json};
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::actions::{ActionError, ActionRegistry};
use crate::config::{CORE_SOURCES, ConfigStore, Offer};
use crate::hub::{Hub, Provider};
use crate::island::IslandHost;

/// The first-party native mods linked into this daemon (K26). The test mod `hello` is linked by the
/// tests, and by the `test-mods` feature for the live mods test (W14): its manifest is test data.
pub fn linked() -> Vec<Box<dyn NativeMod>> {
    let mods = vec![
        Box::new(kurashi_mod_weather::WeatherMod::new()) as Box<dyn NativeMod>,
        Box::new(kurashi_mod_sysmon::Sysmon::new()),
        Box::new(kurashi_mod_wallpaper::Wallpaper::new()),
        Box::new(kurashi_mod_webdock::Webdock::new()),
        Box::new(kurashi_mod_tasks::TasksMod::new()),
        Box::new(kurashi_mod_lyrics::LyricsMod::new()),
        Box::new(kurashi_mod_calendar::CalendarMod::new()),
        Box::new(kurashi_mod_ai::AiMod::new()),
        Box::new(kurashi_mod_timer::TimerMod::new()),
        Box::new(kurashi_mod_handwriting::HandwritingMod::new()),
        Box::new(kurashi_mod_terminal::TerminalMod::new()),
        Box::new(kurashi_mod_sessions::SessionsMod::new()),
        Box::new(kurashi_mod_health::HealthMod::new()),
        Box::new(kurashi_mod_anki::AnkiMod::new()),
        Box::new(kurashi_mod_screentime::ScreentimeMod::new()),
        Box::new(kurashi_mod_automations::AutomationsMod::new()),
        Box::new(kurashi_mod_voice::VoiceMod::new()),
    ];
    #[cfg(feature = "test-mods")]
    let mods = mods
        .into_iter()
        .chain([Box::new(kurashi_mod_hello::Hello) as Box<dyn NativeMod>])
        .collect();
    mods
}

/// `runtime.slots` (K28): the contributions of enabled mods to the core views' slots.
pub const SLOTS_DOC: &str = "runtime.slots";

/// `running_reasons` of a mod whose document has a subscriber (K25 "Running now").
const RUNNING_SUBSCRIBED: &str = "mods.running.subscribed";
/// `running_reasons` of a mod whose host process runs (K38, K33: starting or ready).
const RUNNING_HOST: &str = "mods.running.host";

/// Why each mod runs now (K25, I23): a document with a subscriber, a background job that is started and
/// has work (I48), a host process that runs (K38). The services and jobs keep it current; the `mods`
/// document reads it as `running_reasons`.
#[derive(Default)]
pub struct Running {
    docs: Mutex<BTreeSet<(String, String)>>,
    /// (mod, job) -> the run that runs now.
    jobs: Mutex<BTreeMap<(String, String), RunningJob>>,
    /// (mod, host) of the hosts that are starting or ready.
    hosts: Mutex<BTreeSet<(String, String)>>,
}

/// A started job, as [`Running`] keeps it. A later run replaces it, and an end of an earlier run leaves it
/// alone (`end_job` checks the run), so the runs of one job can race without losing a live one.
struct RunningJob {
    run: u64,
    reason: String,
    /// False while the job says it has nothing to do (`JobCtx::set_active(false)`, I48): it runs on, but
    /// its reason is not listed.
    active: bool,
}

impl Running {
    fn set_doc(&self, mod_id: &str, doc: &str, on: bool) {
        let key = (mod_id.to_string(), doc.to_string());
        let mut docs = self.docs.lock().expect("running lock");
        if on {
            docs.insert(key);
        } else {
            docs.remove(&key);
        }
    }

    /// Run `run` of a job starts: its reason is listed until the run ends or says it has nothing to do.
    fn start_job(&self, mod_id: &str, job: &str, run: u64, reason: &str) {
        let key = (mod_id.to_string(), job.to_string());
        let entry = RunningJob {
            run,
            reason: reason.to_string(),
            active: true,
        };
        self.jobs.lock().expect("running lock").insert(key, entry);
    }

    /// Run `run` of a job ends: it is no longer listed. An entry of a later run is left alone.
    fn end_job(&self, mod_id: &str, job: &str, run: u64) {
        let key = (mod_id.to_string(), job.to_string());
        let mut jobs = self.jobs.lock().expect("running lock");
        if jobs.get(&key).is_some_and(|j| j.run == run) {
            jobs.remove(&key);
        }
    }

    /// Run `run` of a job says whether it has work (I48). True when that changed what the mod reports.
    fn set_job_active(&self, mod_id: &str, job: &str, run: u64, active: bool) -> bool {
        let mut jobs = self.jobs.lock().expect("running lock");
        match jobs.get_mut(&(mod_id.to_string(), job.to_string())) {
            Some(j) if j.run == run && j.active != active => {
                j.active = active;
                true
            }
            _ => false,
        }
    }

    /// A host of the mod starts or stops running (`active`). True when that changed the set.
    fn set_host(&self, mod_id: &str, host: &str, active: bool) -> bool {
        let key = (mod_id.to_string(), host.to_string());
        let mut hosts = self.hosts.lock().expect("running lock");
        if active {
            hosts.insert(key)
        } else {
            hosts.remove(&key)
        }
    }

    /// The reasons the mod runs now: its subscribers first, then a host that runs, then its jobs that have
    /// work, by name, each once.
    pub fn reasons(&self, mod_id: &str) -> Vec<String> {
        let mut out = Vec::new();
        let subscribed = self
            .docs
            .lock()
            .expect("running lock")
            .iter()
            .any(|(m, _)| m == mod_id);
        if subscribed {
            out.push(RUNNING_SUBSCRIBED.to_string());
        }
        let hosted = self
            .hosts
            .lock()
            .expect("running lock")
            .iter()
            .any(|(m, _)| m == mod_id);
        if hosted {
            out.push(RUNNING_HOST.to_string());
        }
        for ((m, _), job) in self.jobs.lock().expect("running lock").iter() {
            if m == mod_id && job.active && !out.contains(&job.reason) {
                out.push(job.reason.clone());
            }
        }
        out
    }
}

/// A native mod's document as a hub provider: its service runs from the first subscriber to the last
/// (rule 5). It is a plain task, not a `ServiceProvider`: a native service has no bus to connect to.
struct Service {
    mod_id: String,
    doc: String,
    run: ServiceFn,
    settings: Arc<Feed>,
    running: Arc<Running>,
    hub: Weak<Hub>,
    /// Set while the service runs. The publish handle drops its updates otherwise.
    live: Arc<AtomicBool>,
    /// The mod's primary document (its first service): `ready` in `runtime.slots` follows it.
    ready: Option<Arc<AtomicBool>>,
    task: Mutex<Option<JoinHandle<()>>>,
}

impl Service {
    /// Called after the subscription changed, under the hub's `docs` lock by `update`: the flag is
    /// read there, so the last of two racing updates always carries the current value.
    fn publish_running(&self, hub: &Hub) {
        let _ = hub.update("mods", None, |d| {
            set_running(d, &self.mod_id, self.running.reasons(&self.mod_id));
        });
    }
}

/// Whether a job's gate lets it run under `values`: an empty `wanted_by` has no gate, so the job runs
/// while its mod is on (row 500, K73); a named gate is a bool setting that must be true.
fn gate_open(wanted_by: &str, values: &Values) -> bool {
    wanted_by.is_empty() || values.get(wanted_by).and_then(Value::as_bool) == Some(true)
}

/// Whether a job's `wanted_by` names a gate its mod can have: none (empty, row 500), or one of the mod's
/// bool settings (`bool_keys`, I23).
fn gate_is_a_bool_setting<'a>(bool_keys: impl Iterator<Item = &'a str>, wanted_by: &str) -> bool {
    wanted_by.is_empty() || bool_keys.into_iter().any(|key| key == wanted_by)
}

/// A background job of a mod (I23, `ModCtx::background`). It runs on the daemon's runtime while the
/// mod is on and its `wanted_by` setting is true (or at once, with no `wanted_by`): `feed` starts and
/// stops it as the setting changes, `deactivate` cancels it. A job that ends by itself stops running
/// and says so in the document.
struct BackgroundJob {
    mod_id: String,
    name: String,
    reason: String,
    wanted_by: String,
    body: JobFn,
    settings: Arc<Feed>,
    running: Arc<Running>,
    hub: Weak<Hub>,
    runtime: Handle,
    run: Mutex<JobRun>,
}

/// One job's run: its task, and how many runs there were, so a run that ends late never clears
/// the state of a later one.
#[derive(Default)]
struct JobRun {
    starts: u64,
    task: Option<JoinHandle<()>>,
}

/// Reports the end of one run of a job when it is dropped: the body returned, panicked, or was
/// cancelled with its task.
struct RunEnd {
    job: Arc<BackgroundJob>,
    start: u64,
}

impl Drop for RunEnd {
    fn drop(&mut self) {
        self.job.ended(self.start);
    }
}

impl BackgroundJob {
    /// Whether the setting in effect wants the job running (no gate: always).
    fn wants(&self, values: &Values) -> bool {
        gate_open(&self.wanted_by, values)
    }

    /// Starts the job unless it runs. Its reason joins `running_reasons` until it stops, or until the run
    /// says it has nothing to do (I48).
    fn start(self: &Arc<Self>) {
        let mut run = self.run.lock().expect("job lock");
        if run.task.is_some() {
            return;
        }
        run.starts += 1;
        let start = run.starts;
        self.running
            .start_job(&self.mod_id, &self.name, start, &self.reason);
        let ctx = JobCtx::with_active(self.settings.settings(), self.active_sink(start));
        let body = (self.body)(ctx);
        let end = RunEnd {
            job: self.clone(),
            start,
        };
        run.task = Some(self.runtime.spawn(async move {
            let _end = end;
            body.await;
        }));
    }

    /// Cancels the job if it runs. The task leaves the lock first: dropping a cancelled run reports
    /// its end, and that takes the lock.
    fn stop(&self) {
        let (task, start) = {
            let mut run = self.run.lock().expect("job lock");
            (run.task.take(), run.starts)
        };
        if let Some(task) = task {
            task.abort();
            self.running.end_job(&self.mod_id, &self.name, start);
        }
    }

    /// The run `start` ended: its body returned, panicked, or was cancelled. A run that a stop or a
    /// later start has already superseded changes nothing.
    fn ended(&self, start: u64) {
        let mut run = self.run.lock().expect("job lock");
        if run.starts != start || run.task.take().is_none() {
            return;
        }
        drop(run);
        self.running.end_job(&self.mod_id, &self.name, start);
        if let Some(hub) = self.hub.upgrade() {
            let _ = hub.update("mods", None, |d| {
                set_running(d, &self.mod_id, self.running.reasons(&self.mod_id));
            });
        }
    }

    /// What `JobCtx::set_active` of run `start` reaches (I48): that run's entry in [`Running`], and the
    /// `mods` document when it changed. It takes no run lock: a body may call it before `start` returns,
    /// while `start` still holds that lock. It keeps no reference to the job, so it does not keep it alive.
    fn active_sink(&self, start: u64) -> ActiveFn {
        let (running, hub) = (self.running.clone(), self.hub.clone());
        let (mod_id, job) = (self.mod_id.clone(), self.name.clone());
        Arc::new(move |active| {
            if running.set_job_active(&mod_id, &job, start, active)
                && let Some(hub) = hub.upgrade()
            {
                let _ = hub.update("mods", None, |d| {
                    set_running(d, &mod_id, running.reasons(&mod_id));
                });
            }
        })
    }
}

fn set_running(doc: &mut Value, mod_id: &str, reasons: Vec<String>) {
    if let Some(entries) = doc["mods"].as_array_mut() {
        for entry in entries.iter_mut() {
            if entry["id"] == mod_id {
                entry["running"] = json!(!reasons.is_empty());
                entry["running_reasons"] = json!(reasons);
            }
        }
    }
}

impl Provider for Service {
    fn start(&self, hub: Arc<Hub>) {
        self.live.store(true, Ordering::SeqCst);
        let publish: Publish = {
            let (live, doc, hub) = (self.live.clone(), self.doc.clone(), hub.clone());
            let (mod_id, ready) = (self.mod_id.clone(), self.ready.clone());
            Arc::new(move |state| {
                if !live.load(Ordering::SeqCst) {
                    return;
                }
                let available = is_available(&state);
                let _ = hub.set(&doc, state, None);
                if let Some(flag) = &ready {
                    flag.store(available, Ordering::SeqCst);
                    let _ = hub.update(SLOTS_DOC, None, |d| set_ready(d, &mod_id, available));
                }
            })
        };
        let settings = self.settings.settings();
        let task = tokio::spawn((self.run)(publish, settings));
        if let Some(old) = self.task.lock().expect("task lock").replace(task) {
            old.abort();
        }
        self.running.set_doc(&self.mod_id, &self.doc, true);
        self.publish_running(&hub);
    }

    fn stop(&self) {
        self.live.store(false, Ordering::SeqCst);
        if let Some(task) = self.task.lock().expect("task lock").take() {
            task.abort();
        }
        self.running.set_doc(&self.mod_id, &self.doc, false);
        if let Some(hub) = self.hub.upgrade() {
            self.publish_running(&hub);
        }
    }
}

/// A document is available when its state says so: the `available` flag every document a mod
/// serves carries. A primary document without it is not ready (Shōjiki).
fn is_available(state: &Value) -> bool {
    state["available"] == true
}

/// Sets `ready` on the entries of `runtime.slots` that belong to `mod_id`.
fn set_ready(doc: &mut Value, mod_id: &str, ready: bool) {
    for list in doc.as_object_mut().into_iter().flat_map(|o| o.values_mut()) {
        for entry in list.as_array_mut().into_iter().flatten() {
            if entry["mod"] == mod_id {
                entry["ready"] = json!(ready);
            }
        }
    }
}

/// Sets or removes `reason` on `mod_id`'s entry in slot `slot` of `runtime.slots` (row 72).
fn set_reason(doc: &mut Value, slot: &str, mod_id: &str, reason: Option<&str>) {
    for entry in doc[slot].as_array_mut().into_iter().flatten() {
        if entry["mod"] == mod_id {
            match reason {
                Some(r) => entry["reason"] = json!(r),
                None => {
                    if let Some(o) = entry.as_object_mut() {
                        o.remove("reason");
                    }
                }
            }
        }
    }
}

/// What a mod's face and choice handles reach (K28). One per enable: `live` goes false on disable,
/// so a handle the mod kept does nothing afterwards, and the mod's offers leave with the enable.
struct Link {
    island: Option<Arc<IslandHost>>,
    /// Weak: the store's listener is what reconciles the mods, so the store must not own the mods.
    config: Option<Weak<ConfigStore>>,
    /// The mod, and the keys of its own settings: a `SettingsWriter` writes only these (K38).
    mod_id: String,
    keys: BTreeSet<String>,
    /// For `runtime.slots` reasons (row 72), and the documents the mod follows (W91).
    hub: Weak<Hub>,
    /// The actions the mod calls (W91: `ModCtx::calls`).
    actions: ActionRegistry,
    /// Where a feed's forwarder runs.
    runtime: Option<Handle>,
    /// K175: the manifest declares `automate`, so the mod's `Reach` reaches what the user's rules name.
    automate: bool,
    /// Slot contributions that need setup, with their reason (row 72). A lock of their own, never held while the
    /// hub is touched: `slots()` reads it under the slots document's lock, and `state` is held across hub calls
    /// (a choice source's change), so sharing `state` here deadlocked (found by the live all-mods test).
    slot_reasons: Mutex<BTreeMap<String, String>>,
    state: Mutex<LinkState>,
}

#[derive(Default)]
struct LinkState {
    live: bool,
    /// Each choice source of this enable, with the function that offers its options.
    choices: BTreeMap<String, ChoicesFn>,
    /// The options each of those sources offers now.
    offers: BTreeMap<String, Vec<Offer>>,
    /// The host processes of this enable (K38), by name.
    hosts: BTreeMap<String, Arc<HostCore>>,
    /// W92: the functions that read the mod's places (`location:<name>`), by name.
    locations: BTreeMap<String, kurashi_mod_api::LocationFn>,
}

impl Hooks for Link {
    fn face(&self, face: &str, update: FaceUpdate) {
        let state = self.state.lock().expect("link lock");
        if !state.live {
            return;
        }
        let Some(island) = &self.island else {
            return;
        };
        match update {
            FaceUpdate::Raise { relevance, ttl } => island.signal(FaceSignal {
                face: face.into(),
                relevance,
                condition: true,
                // A transient keeps the arbiter's TTL rules; it never displaces a manual choice.
                transient: ttl.map(|ttl| Transient {
                    kind: face.into(),
                    ttl_ms: u64::try_from(ttl.as_millis()).unwrap_or(u64::MAX),
                    may_interrupt: false,
                }),
            }),
            FaceUpdate::Clear => island.clear_face(face),
        }
    }

    fn choices_changed(&self, source: &str) {
        let offer_fn = {
            let state = self.state.lock().expect("link lock");
            match state.choices.get(source) {
                Some(f) if state.live => f.clone(),
                _ => return,
            }
        };
        // The mod's function runs without the lock; a disable that came in meanwhile is checked below.
        let offers = offers_of(offer_fn());
        let mut state = self.state.lock().expect("link lock");
        if !state.live {
            return;
        }
        state.offers.insert(source.into(), offers.clone());
        if let Some(store) = self.config.as_ref().and_then(Weak::upgrade) {
            store.set_mod_source(source, offers);
        }
    }

    fn location_changed(&self, name: &str) {
        self.sync_location(name);
    }

    /// W103: the claim goes to the hub's board, which shows one of all mods' claims in `svc.ambient`.
    fn ambient(&self, name: &str, claim: Option<kurashi_mod_api::Ambient>) {
        if !self.state.lock().expect("link lock").live {
            return;
        }
        if let Some(hub) = self.hub.upgrade() {
            hub.ambient.set(&hub, &self.mod_id, name, claim);
        }
    }

    /// W103: the hold goes to the hub's holds, which the notification server follows.
    fn quiet(&self, name: &str, hold: Option<kurashi_mod_api::QuietHold>) {
        if !self.state.lock().expect("link lock").live {
            return;
        }
        if let Some(hub) = self.hub.upgrade() {
            hub.quiet.set(&self.mod_id, name, hold);
        }
    }

    fn slot_reason(&self, slot: &str, reason: Option<&str>) {
        if !self.state.lock().expect("link lock").live {
            return;
        }
        {
            let mut reasons = self.slot_reasons.lock().expect("slot reasons lock");
            match reason {
                Some(r) => reasons.insert(slot.into(), r.into()),
                None => reasons.remove(slot),
            };
        }
        if let Some(hub) = self.hub.upgrade() {
            let _ = hub.update(SLOTS_DOC, None, |d| {
                set_reason(d, slot, &self.mod_id, reason)
            });
        }
    }

    fn host_start(&self, host: &str) {
        if let Some(core) = self.host(host) {
            core.start();
        }
    }

    fn host_stop(&self, host: &str) {
        if let Some(core) = self.host(host) {
            core.stop();
        }
    }

    /// `mods.<id>.<key>` in the user layer, through the config's own apply path (K38): one undoable transaction.
    fn follow(&self, doc: &str) -> watch::Receiver<Value> {
        match (self.hub.upgrade(), &self.runtime) {
            (Some(hub), Some(rt)) if self.state.lock().expect("link").live => {
                crate::follow::feed(hub, rt, doc)
            }
            _ => kurashi_mod_api::unavailable_feed(),
        }
    }

    fn call(
        &self,
        action: &str,
        args: Value,
    ) -> kurashi_mod_api::BoxFuture<Result<Option<Value>, kurashi_mod_api::ActionError>> {
        use kurashi_mod_api::ActionError as E;
        let (actions, action) = (self.actions.clone(), action.to_string());
        let live = self.state.lock().expect("link").live;
        Box::pin(async move {
            if !live {
                return Err(E::Unavailable(kurashi_mod_api::USE_UNAVAILABLE.into()));
            }
            actions.invoke(&action, args).await.map_err(|e| match e {
                // Not registered: its mod is off.
                ActionError::Unknown(_) => E::Unavailable(kurashi_mod_api::USE_UNAVAILABLE.into()),
                ActionError::Invalid(m) => E::Invalid(m),
                ActionError::Unavailable(m) => E::Unavailable(m),
                ActionError::Internal(m) => E::Internal(m),
            })
        })
    }

    /// K175: any document, for a mod with `automate` (the same feed as `follow`).
    fn reach_follow(&self, doc: &str) -> watch::Receiver<Value> {
        if !self.automate {
            return kurashi_mod_api::unavailable_feed();
        }
        self.follow(doc)
    }

    /// K175: any registered action outside the `never` class (`kurashi_mods::reach_class`), for a mod with `automate`.
    fn reach_call(
        &self,
        action: &str,
        args: Value,
    ) -> kurashi_mod_api::BoxFuture<Result<Option<Value>, kurashi_mod_api::ActionError>> {
        use kurashi_mod_api::ActionError as E;
        if !self.automate {
            return Box::pin(async {
                Err(E::Unavailable(kurashi_mod_api::USE_UNAVAILABLE.into()))
            });
        }
        if kurashi_mods::reach_class(action) == kurashi_mods::ReachClass::Never {
            tracing::warn!(mod_id = %self.mod_id, action, "a reach call of a never-class action is refused");
            return Box::pin(async { Err(E::Invalid(kurashi_mod_api::REACH_NEVER.into())) });
        }
        self.call(action, args)
    }

    /// K175: the action registry as the mod's editor offers it, each action with its class.
    fn reach_catalogue(&self) -> Vec<kurashi_mod_api::Reachable> {
        if !self.automate || !self.state.lock().expect("link").live {
            return Vec::new();
        }
        let mut list = self.actions.list();
        list.sort_by(|a, b| a.id.cmp(&b.id));
        list.into_iter()
            .map(|m| kurashi_mod_api::Reachable {
                class: match kurashi_mods::reach_class(&m.id) {
                    kurashi_mods::ReachClass::Free => kurashi_mod_api::ReachClass::Free,
                    kurashi_mods::ReachClass::Ask => kurashi_mod_api::ReachClass::Ask,
                    kurashi_mods::ReachClass::Never => kurashi_mod_api::ReachClass::Never,
                },
                schema: m
                    .decl
                    .as_ref()
                    .and_then(|d| d.args.as_ref())
                    .map(|a| json!(a)),
                id: m.id,
                label: m.label,
                args: m.args,
                module: m.module,
            })
            .collect()
    }

    fn set_setting(&self, key: &str, value: Value) -> Result<(), SettingsError> {
        if !self.state.lock().expect("link lock").live {
            return Err(SettingsError::Unavailable);
        }
        if !self.keys.contains(key) {
            return Err(SettingsError::Unknown(key.into()));
        }
        let store = self
            .config
            .as_ref()
            .and_then(Weak::upgrade)
            .ok_or(SettingsError::Unavailable)?;
        let op = ApplyOp::Set {
            set: format!("mods.{}.{key}", self.mod_id),
            value,
            output: None,
        };
        // The lock is not held: the apply reaches the mods' own listeners (`feed`) synchronously.
        store.apply(&[op]).map(|_| ()).map_err(|errors| {
            let code = errors
                .into_iter()
                .next()
                .map(|e| e.code)
                .unwrap_or_default();
            SettingsError::Rejected(code)
        })
    }
}

impl Link {
    /// W92: asks the mod for its place `name` and hands it to `svc.location` (the store's feed). The mod's function
    /// runs without the link's lock.
    fn sync_location(&self, name: &str) {
        let read = {
            let state = self.state.lock().expect("link lock");
            match state.locations.get(name) {
                Some(f) if state.live => f.clone(),
                _ => return,
            }
        };
        let place = read();
        if !self.state.lock().expect("link lock").live {
            return;
        }
        if let Some(store) = self.config.as_ref().and_then(Weak::upgrade) {
            store.set_place_feed(&format!("{}:{name}", self.mod_id), place);
        }
    }

    /// Every place of the mod, again: its settings changed.
    fn sync_locations(&self) {
        let names: Vec<String> = {
            let state = self.state.lock().expect("link lock");
            state.locations.keys().cloned().collect()
        };
        for name in names {
            self.sync_location(&name);
        }
    }

    /// The host `name` of this enable, while the enable is live: a handle the mod kept after a disable does nothing.
    fn host(&self, name: &str) -> Option<Arc<HostCore>> {
        let state = self.state.lock().expect("link lock");
        if !state.live {
            return None;
        }
        state.hosts.get(name).cloned()
    }
}

/// What a choice function offers, as the config store keeps it.
fn offers_of(options: Vec<Choice>) -> Vec<Offer> {
    options
        .into_iter()
        .map(|c| Offer {
            value: c.value,
            label: c.label,
            enabled: c.enabled,
            reason: c.reason,
            group: None,
        })
        .collect()
}

/// What one enable of a mod registered, so the disable can take exactly that back.
struct Ledger {
    documents: Vec<String>,
    actions: Vec<String>,
    faces: Vec<String>,
    /// The background jobs; `feed` starts and stops them, `deactivate` cancels them.
    jobs: Vec<Arc<BackgroundJob>>,
    /// The host processes (K38); `deactivate` stops them.
    hosts: Vec<Arc<HostCore>>,
    /// The settings feed; the services hold receivers of it.
    settings: Arc<Feed>,
    /// (key, config key, default) of each setting the manifest declares.
    keys: Vec<(String, String, SettingValue)>,
    link: Arc<Link>,
    /// `ready` of the primary document; true for a mod that serves none.
    ready: Arc<AtomicBool>,
}

/// The daemon's native mods: the linked ones, which of them are active, and the reasons of refused
/// enables. Driven by `sync` (after every registry change) and `feed` (after every config change).
pub struct Native {
    hub: Arc<Hub>,
    actions: ActionRegistry,
    /// The island the mods' faces join (K28).
    island: Option<Arc<IslandHost>>,
    config: Option<Weak<ConfigStore>>,
    linked: BTreeMap<String, Arc<dyn NativeMod>>,
    active: BTreeMap<String, Ledger>,
    /// Why the last enable was refused. The mod is off; `document` shows the reason.
    refused: BTreeMap<String, ModError>,
    running: Arc<Running>,
    /// Where background jobs run. Enable may run off the runtime (a config reload), so it is taken
    /// here; without one a job cannot run and its mod's enable is refused.
    runtime: Option<Handle>,
}

impl Native {
    pub fn new(
        hub: Arc<Hub>,
        actions: ActionRegistry,
        linked: Vec<Box<dyn NativeMod>>,
        island: Option<Arc<IslandHost>>,
        config: Option<Weak<ConfigStore>>,
    ) -> Self {
        Self {
            hub,
            actions,
            island,
            config,
            linked: linked
                .into_iter()
                .map(|m| (m.id().to_string(), Arc::from(m)))
                .collect(),
            active: BTreeMap::new(),
            refused: BTreeMap::new(),
            running: Arc::default(),
            runtime: Handle::try_current().ok(),
        }
    }

    /// Makes the native mods match the registry: an enabled mod is activated, one that is not
    /// enabled is deactivated. A refused enable leaves the mod disabled in the registry, and so does
    /// an enabled mod whose daemon code is not linked (B15): switched on, it would do nothing.
    pub fn sync(&mut self, reg: &mut Registry, store: Option<&ConfigStore>) {
        // W91: a mod that waits for another mod's document or action comes alive in a later pass, once that mod is.
        while self.sync_pass(reg, store) {}
    }

    /// One pass over the registry; true when a mod was activated in it (another pass may find its uses there now).
    fn sync_pass(&mut self, reg: &mut Registry, store: Option<&ConfigStore>) -> bool {
        let mut activated = false;
        let ids: Vec<String> = reg.iter().map(|e| e.id.clone()).collect();
        for id in ids {
            let on = reg.get(&id).is_some_and(|e| e.state == ModState::Enabled);
            let active = self.active.contains_key(&id);
            if active && !on {
                self.deactivate(&id);
            }
            if !on {
                self.refused.remove(&id);
                continue;
            }
            if active {
                continue;
            }
            let manifest = reg.get(&id).and_then(|e| e.manifest.as_ref());
            let has_program = manifest.is_some_and(|m| !m.hosts.is_empty());
            let module: Arc<dyn NativeMod> = match self.linked.get(&id).cloned() {
                // K155 (W93): one or the other — a crate would register what the program serves.
                Some(_) if has_program => {
                    self.refused.insert(
                        id.clone(),
                        ModError::Failed("mods.error.host_and_native".into()),
                    );
                    let _ = reg.disable(&id);
                    continue;
                }
                Some(module) => module,
                // K155 (W93): a mod whose code is its own program needs no crate.
                None if has_program => match manifest {
                    Some(m) => Arc::new(program::ProgramMod::new(m)),
                    None => continue,
                },
                None => {
                    // I592: a mod of views alone is held to its required uses too — it stays switched on and says
                    // what it waits for (K158), where it used to say nothing; the next sync looks again.
                    let missing = manifest.and_then(|m| self.missing_use(&m.contract));
                    if manifest.is_some_and(needs_daemon_code) {
                        self.refused.insert(id.clone(), ModError::NotBuilt);
                        let _ = reg.disable(&id);
                    } else if let Some(missing) = missing {
                        self.refused
                            .insert(id.clone(), ModError::MissingUse(missing));
                    } else {
                        self.refused.remove(&id);
                    }
                    continue;
                }
            };
            match self.activate(module.as_ref(), reg, store) {
                Ok(()) => {
                    self.refused.remove(&id);
                    activated = true;
                }
                // Switched on and inert, with the reason; the next sync tries again (W91, Shōjiki).
                Err(e @ ModError::MissingUse(_)) => {
                    self.refused.insert(id.clone(), e);
                }
                Err(e) => {
                    self.refused.insert(id.clone(), e);
                    let _ = reg.disable(&id);
                }
            }
        }
        activated
    }

    /// The first use the contract requires (no `?`, no glob) that is not there: `doc:<name>` or `action:<id>`.
    fn missing_use(&self, contract: &kurashi_mods::Contract) -> Option<String> {
        contract.uses.iter().find_map(|u| {
            if u.optional || u.id.contains('*') {
                return None;
            }
            match u.kind {
                UseKind::Doc if self.hub.snapshot(&u.id).is_err() => Some(format!("doc:{}", u.id)),
                UseKind::Action if !self.actions.contains(&u.id) => {
                    Some(format!("action:{}", u.id))
                }
                _ => None,
            }
        })
    }

    /// Runs `enable` and applies what it registered. Registrations are applied only after it
    /// succeeded, so a refused enable leaves nothing behind.
    fn activate(
        &mut self,
        module: &dyn NativeMod,
        reg: &Registry,
        store: Option<&ConfigStore>,
    ) -> Result<(), ModError> {
        let manifest = reg
            .get(module.id())
            .and_then(|e| e.manifest.as_ref())
            .ok_or_else(|| ModError::Failed("no manifest".into()))?;
        let keys: Vec<(String, String, SettingValue)> = manifest
            .settings
            .iter()
            .map(|s| {
                (
                    s.key.clone(),
                    manifest.config_key(&s.key),
                    s.default.clone(),
                )
            })
            .collect();
        let values: Values = keys
            .iter()
            .map(|(key, config_key, default)| {
                (key.clone(), setting_value(store, config_key, default))
            })
            .collect();
        let settings = Arc::new(Feed {
            values: watch::channel(values).0,
            forced: watch::channel(forced_of(store, &keys)).0,
        });
        let mut provides: Vec<String> = manifest.provides.iter().map(ToString::to_string).collect();
        let mut capabilities = manifest.capabilities.clone();
        // K155 (W93): `[[host]]` declares the program: it stands for `host:<name>` (and the job that keeps a program
        // started with the mod running), and a file in the mod's own `bin/` needs no `exec:` capability.
        let bin_dir = reg
            .get(module.id())
            .map(|e| e.dir.join("bin"))
            .unwrap_or_default();
        for h in &manifest.hosts {
            provides.push(format!("host:{}", h.name));
            if h.start == kurashi_mods::HostStart::Enabled {
                provides.push(format!("job:host-{}", h.name));
            }
            if hosts::is_executable(&bin_dir.join(&h.exec)) {
                capabilities.push(format!("exec:{}", h.exec));
            }
        }
        let link = Arc::new(Link {
            island: self.island.clone(),
            config: self.config.clone(),
            mod_id: module.id().to_string(),
            keys: manifest.settings.iter().map(|s| s.key.clone()).collect(),
            hub: Arc::downgrade(&self.hub),
            actions: self.actions.clone(),
            runtime: self.runtime.clone(),
            automate: capabilities
                .iter()
                .any(|c| c == kurashi_mods::contract::AUTOMATE),
            slot_reasons: Mutex::default(),
            state: Mutex::default(),
        });
        // W91: a use the manifest requires and that is not there keeps the mod inert, with its name as the reason.
        if let Some(missing) = self.missing_use(&manifest.contract) {
            return Err(ModError::MissingUse(missing));
        }
        let uses: Vec<String> = manifest
            .contract
            .uses
            .iter()
            .filter_map(|u| {
                let kind = match u.kind {
                    UseKind::Doc => "doc",
                    UseKind::Action => "action",
                    UseKind::Intent => return None,
                };
                Some(format!(
                    "{kind}:{}{}",
                    u.id,
                    if u.optional { "?" } else { "" }
                ))
            })
            .chain(BASE_DOCS.iter().map(|d| format!("doc:{d}")))
            .chain(BASE_ACTIONS.iter().map(|a| format!("action:{a}")))
            .collect();
        let mut ctx = ModCtx::new(&provides, settings.settings(), link.clone())
            .with_uses(&uses)
            .with_capabilities(&capabilities)
            .with_picture_filter(Some(crate::texture::picture_filter()));
        module.enable(&mut ctx)?;
        let declared_jobs = ctx.take_jobs();
        let declared_hosts = ctx.take_hosts();
        let registrations = ctx.finish()?;
        let mod_dir = reg
            .get(module.id())
            .map(|e| e.dir.clone())
            .unwrap_or_default();
        // A job waits for a bool setting of its own mod (I23), or for none (row 500); without a runtime it could never run.
        for job in &declared_jobs {
            let gate_ok = gate_is_a_bool_setting(
                manifest
                    .settings
                    .iter()
                    .filter(|s| s.ty == SettingType::Bool)
                    .map(|s| s.key.as_str()),
                &job.wanted_by,
            );
            if !gate_ok {
                return Err(ModError::Failed(format!(
                    "job {} waits for {}, which is not a bool setting",
                    job.name, job.wanted_by
                )));
            }
        }
        if (!declared_jobs.is_empty() || !declared_hosts.is_empty()) && self.runtime.is_none() {
            return Err(ModError::Failed("the daemon runtime is not running".into()));
        }
        // Nothing may take an id the daemon or another mod holds: disabling would remove it again.
        // A core choice source keeps its own options (config.rs `CORE_SOURCES`).
        for r in &registrations {
            let (taken, id) = match r {
                Registration::Service { id, .. } => (
                    self.hub.snapshot(&format!("mod.{id}")).is_ok(),
                    format!("service:{id}"),
                ),
                Registration::Action { id, .. } => {
                    (self.actions.contains(id), format!("action:{id}"))
                }
                Registration::Face { name } => (
                    self.island.as_ref().is_some_and(|i| i.has_face(name)),
                    format!("island-face:{name}"),
                ),
                Registration::Choices { source, .. } => (
                    CORE_SOURCES.contains(&source.as_str()),
                    format!("choices:{source}"),
                ),
                // K150: a provider's name is the mod's own (`<mod>:<name>`); its prefix is judged at query time.
                Registration::Launcher { name, .. } => (false, format!("launcher:{name}")),
                // W92: several mods may know a place; the first in order is the one in effect.
                Registration::Location { name, .. } => (false, format!("location:{name}")),
                // K167: a mod's state is keyed by its own id; two mods never share one.
                Registration::Profile { name, .. } => (false, format!("profile:{name}")),
            };
            if taken {
                return Err(ModError::Duplicate(id));
            }
        }
        if self.island.is_none()
            && registrations
                .iter()
                .any(|r| matches!(r, Registration::Face { .. }))
        {
            return Err(ModError::Failed("island-face needs an island".into()));
        }

        // Live from here, before the first registration is applied: a face or choice the enable
        // offers is in effect from its registration on.
        link.state.lock().expect("link lock").live = true;
        let ready = Arc::new(AtomicBool::new(true));
        let jobs: Vec<Arc<BackgroundJob>> = declared_jobs
            .into_iter()
            .map(|job| {
                Arc::new(BackgroundJob {
                    mod_id: module.id().to_string(),
                    name: job.name,
                    reason: job.reason,
                    wanted_by: job.wanted_by,
                    body: job.run,
                    settings: settings.clone(),
                    running: self.running.clone(),
                    hub: Arc::downgrade(&self.hub),
                    runtime: self
                        .runtime
                        .clone()
                        .expect("checked above: jobs need a runtime"),
                    run: Mutex::default(),
                })
            })
            .collect();
        let mut ledger = Ledger {
            documents: Vec::new(),
            actions: Vec::new(),
            faces: Vec::new(),
            jobs,
            hosts: Vec::new(),
            settings: settings.clone(),
            keys,
            link: link.clone(),
            ready: ready.clone(),
        };
        let mut primary = true;
        for registration in registrations {
            match registration {
                Registration::Service { id, initial, run } => {
                    let doc = format!("mod.{id}");
                    let flag = primary.then(|| ready.clone());
                    primary = false;
                    if let Some(flag) = &flag {
                        flag.store(is_available(&initial), Ordering::SeqCst);
                    }
                    let service = Service {
                        mod_id: module.id().to_string(),
                        doc: doc.clone(),
                        run,
                        settings: settings.clone(),
                        running: self.running.clone(),
                        hub: Arc::downgrade(&self.hub),
                        live: Arc::default(),
                        ready: flag,
                        task: Mutex::default(),
                    };
                    self.hub.register(&doc, initial, Some(Arc::new(service)));
                    ledger.documents.push(doc);
                }
                Registration::Action { id, label, handler } => {
                    self.actions.register(&id, &label, move |args| {
                        let handler = handler.clone();
                        async move { handler(args).await.map_err(action_error) }
                    });
                    // K154: the manifest's declaration types the arguments and makes it a command; an action
                    // without one still works and is named, so the manifest can catch up (roll-out step 2).
                    match manifest.contract.action(&id) {
                        Some(decl) => {
                            self.actions.declare(&id, decl, module.id());
                        }
                        None => tracing::warn!(
                            "mod {}: action {id} is registered and not declared ([[action]] in its mod.toml, K154)",
                            module.id()
                        ),
                    }
                    ledger.actions.push(id);
                }
                Registration::Face { name } => {
                    if let Some(island) = &self.island {
                        island.register_face(Face {
                            id: name.clone(),
                            source: Source::Mod(module.id().to_string()),
                            default_priority: 0,
                        });
                    }
                    ledger.faces.push(name);
                }
                Registration::Choices { source, options } => {
                    let offers = offers_of(options());
                    let mut state = link.state.lock().expect("link lock");
                    state.choices.insert(source.clone(), options);
                    state.offers.insert(source, offers);
                }
                Registration::Launcher { name, spec } => {
                    self.hub.launcher_mods.insert(module.id(), &name, spec);
                    publish_launcher(&self.hub);
                }
                Registration::Location { name, read } => {
                    link.state
                        .lock()
                        .expect("link lock")
                        .locations
                        .insert(name.clone(), read);
                    link.sync_location(&name);
                }
                Registration::Profile {
                    name,
                    capture,
                    restore,
                } => {
                    if let Some(store) = self.config.as_ref().and_then(Weak::upgrade) {
                        store.set_keeper(&format!("{}:{name}", module.id()), capture, restore);
                    }
                }
            }
        }
        // K38: the mod's host processes, made once its registrations are in effect. A host belongs to its mod
        // alone; its name is unique within the enable (`ModCtx::claim`).
        let host_contract = Arc::new(manifest.contract.clone());
        for decl in declared_hosts {
            let core = HostCore::new(HostParams {
                contract: host_contract.clone(),
                mod_id: module.id().to_string(),
                name: decl.name.clone(),
                spec: decl.spec,
                mod_dir: mod_dir.clone(),
                state: decl.state,
                running: self.running.clone(),
                hub: Arc::downgrade(&self.hub),
                runtime: self
                    .runtime
                    .clone()
                    .expect("checked above: hosts need a runtime"),
            });
            link.state
                .lock()
                .expect("link lock")
                .hosts
                .insert(decl.name, core.clone());
            ledger.hosts.push(core);
        }
        // A job whose setting wants it runs from the enable on (I23).
        for job in &ledger.jobs {
            let wanted = job.wants(&settings.values.borrow());
            if wanted {
                job.start();
            }
        }
        self.active.insert(module.id().to_string(), ledger);
        Ok(())
    }

    /// Drops everything the mod's enable registered. Documents answer `unknown_doc` afterwards.
    fn deactivate(&mut self, id: &str) {
        let Some(ledger) = self.active.remove(id) else {
            return;
        };
        // K155 (W93): a host program of this mod serves nothing from now on.
        served::of(id).provides(Default::default(), Default::default());
        // The mod's handles stop reaching the island and the config before anything is taken back.
        ledger.link.state.lock().expect("link lock").live = false;
        // W92: its places leave `svc.location` with it.
        if let Some(store) = ledger.link.config.as_ref().and_then(Weak::upgrade) {
            store.drop_place_feeds(id);
            // K167: a mod that is off keeps no state a profile could save.
            store.drop_keepers(id);
        }
        for job in &ledger.jobs {
            job.stop();
        }
        // W103: its ambient claims and do-not-disturb holds go with it.
        self.hub.ambient.drop_mod(&self.hub, id);
        self.hub.quiet.drop_mod(id);
        // K38: a disabled mod's host processes end with it (MODS.md "Host processes").
        for host in &ledger.hosts {
            host.stop();
        }
        for doc in ledger.documents {
            self.hub.unregister(&doc, json!({"available": false}));
        }
        for action in ledger.actions {
            self.actions.unregister(&action);
        }
        if let Some(island) = &self.island {
            for face in &ledger.faces {
                island.unregister_face(face);
            }
        }
        // K150: its launcher providers go with it.
        self.hub.launcher_mods.remove_mod(id);
        publish_launcher(&self.hub);
        // Dropping the ledger ends the settings feed: the services were stopped by `unregister`.
    }

    /// Pushes the settings in effect to the enabled mods, after every config change. A mod's
    /// service is woken only when one of its values changed. A background job starts or stops as
    /// its setting now wants it (I23).
    pub fn feed(&self, store: &ConfigStore) {
        // K150: a provider's prefix may be one of its settings: the document follows them.
        publish_launcher(&self.hub);
        for ledger in self.active.values() {
            let values: Values = ledger
                .keys
                .iter()
                .map(|(key, config_key, default)| {
                    (key.clone(), setting_value(Some(store), config_key, default))
                })
                .collect();
            let forced = forced_of(Some(store), &ledger.keys);
            // The provenance first: a mod woken by the values reads the forced state that goes with them.
            ledger.settings.forced.send_if_modified(|current| {
                if *current == forced {
                    false
                } else {
                    *current = forced;
                    true
                }
            });
            ledger.settings.values.send_if_modified(|current| {
                if *current == values {
                    false
                } else {
                    *current = values;
                    true
                }
            });
            // W92: a place may be one of the mod's settings (the weather's `place`).
            ledger.link.sync_locations();
            // After the send: a job started now reads the settings in effect.
            for job in &ledger.jobs {
                let wanted = job.wants(&ledger.settings.values.borrow());
                if wanted {
                    job.start();
                } else {
                    job.stop();
                }
            }
        }
    }

    /// The options of every choice source (K28 (3)), for the config store: each source a manifest
    /// declares, or a setting names with `choices_from`, is known. A source of an enabled mod offers
    /// what its function returned last; every other one offers nothing, so its values are inert.
    pub fn source_offers(&self, reg: &Registry) -> BTreeMap<String, Vec<Offer>> {
        let mut out: BTreeMap<String, Vec<Offer>> = BTreeMap::new();
        for e in reg.iter() {
            let Some(m) = &e.manifest else {
                continue;
            };
            let declared = m.provides.iter().filter_map(|p| match p {
                Provide::Choices(source) => Some(source.as_str()),
                _ => None,
            });
            let named = m.settings.iter().filter_map(|s| s.choices_from.as_deref());
            for source in declared.chain(named) {
                if !CORE_SOURCES.contains(&source) {
                    out.entry(source.to_string()).or_default();
                }
            }
        }
        for ledger in self.active.values() {
            let state = ledger.link.state.lock().expect("link lock");
            for (source, offers) in &state.offers {
                out.insert(source.clone(), offers.clone());
            }
        }
        out
    }

    /// `runtime.slots` (K28, PROTOCOL §5): each contribution of an enabled mod whose slot file
    /// exists, by slot and in mod id order. `ready` is the mod's primary document's `available`;
    /// `reason` is there while the mod says the contribution needs setup (row 72).
    /// Called under the slots document's lock, so it reads nothing from the hub.
    pub fn slots(&self, reg: &Registry) -> Value {
        let mut out: Map<String, Value> = Map::new();
        for e in reg.iter() {
            let (Some(m), Some(ledger)) = (&e.manifest, self.active.get(&e.id)) else {
                continue;
            };
            let ready = ledger.ready.load(Ordering::SeqCst);
            for p in &m.provides {
                let Provide::Slot(name) = p else {
                    continue;
                };
                let file = e.dir.join("qml").join("slots").join(format!("{name}.qml"));
                if !file.is_file() {
                    continue;
                }
                let mut entry = json!({"mod": e.id, "qml": file_url(&file), "ready": ready});
                let reason = ledger
                    .link
                    .slot_reasons
                    .lock()
                    .expect("slot reasons lock")
                    .get(name)
                    .cloned();
                if let Some(reason) = reason {
                    entry["reason"] = json!(reason);
                }
                let list = out.entry(name.clone()).or_insert_with(|| json!([]));
                if let Some(items) = list.as_array_mut() {
                    items.push(entry);
                }
            }
        }
        Value::Object(out)
    }

    /// The `mods` document (K25, K26, I23, I48, PROTOCOL §5): the registry's entries, `running_reasons`
    /// from the subscriptions and the jobs that have work, `qml` for enabled native mods whose component
    /// files exist, and the reason of a refused enable in `errors`. Called under the hub's lock (`update`), so it reads the
    /// subscriptions as they are at the write.
    pub fn document(&self, reg: &mut Registry) -> Value {
        let ids: Vec<String> = reg.iter().map(|e| e.id.clone()).collect();
        for id in &ids {
            reg.set_running_reasons(id, self.running.reasons(id));
        }
        let mut doc = reg.doc();
        if let Some(entries) = doc["mods"].as_array_mut() {
            for entry in entries.iter_mut() {
                let Some(id) = entry["id"].as_str().map(str::to_owned) else {
                    continue;
                };
                if let Some(e) = self.refused.get(&id) {
                    entry["errors"] = json!([{
                        "key": e.i18n_key(),
                        "path": "enable",
                        "detail": e.to_string(),
                    }]);
                }
                if let Some(qml) = reg.get(&id).and_then(qml_of) {
                    entry["qml"] = qml;
                }
            }
        }
        doc
    }
}

impl Native {
    /// W94 (`mod.rescan`): the active mods whose folder is gone from `reg` are switched off before they leave the list.
    pub fn drop_missing(&mut self, reg: &Registry) {
        let gone: Vec<String> = self
            .active
            .keys()
            .filter(|id| reg.get(id).is_none())
            .cloned()
            .collect();
        for id in gone {
            self.deactivate(&id);
        }
    }

    /// Whether this build can run a mod (B15, I281): one whose manifest declares daemon code needs its `NativeMod`
    /// linked. A mod without it is not offered at all — no list entry, no settings page, no switch that cannot work.
    pub fn can_run(&self, e: &ModEntry) -> bool {
        self.linked.contains_key(&e.id)
            || !e
                .manifest
                .as_ref()
                .is_some_and(|m| needs_daemon_code(m) && m.hosts.is_empty())
    }
}

/// Whether a manifest declares something only linked daemon code can serve: a service, an action, an
/// island face, a choice source, a background job or a host process (B15, K38). Frontend-only provides (widgets, panels,
/// slots, palettes…) need no code and stay enable-able.
fn needs_daemon_code(m: &Manifest) -> bool {
    m.provides.iter().any(|p| {
        matches!(
            p,
            Provide::Service(_)
                | Provide::Action(_)
                | Provide::IslandFace(_)
                | Provide::Choices(_)
                | Provide::Job(_)
                | Provide::Host(_)
        )
    })
}

/// `setting_value`: the value in effect for a `mods.<id>.<key>`, or the manifest default when the
/// config store does not know it (no store, or before the mod's keys were added to it).
/// The settings feed of an enabled mod: the values in effect and which of them a layer forces (row 374,
/// `Settings::forced_by`). Services, jobs and host processes hold receivers of both.
struct Feed {
    values: watch::Sender<Values>,
    forced: watch::Sender<Forced>,
}

impl Feed {
    fn settings(&self) -> Settings {
        Settings::with_forced(self.values.subscribe(), self.forced.subscribe())
    }
}

/// The mod's own keys a layer forces (`forced_by` of each `mods.<id>.<key>`), by the manifest's key.
fn forced_of(store: Option<&ConfigStore>, keys: &[(String, String, SettingValue)]) -> Forced {
    keys.iter()
        .filter_map(|(key, config_key, _)| {
            let by = store?.get(config_key, None)?.forced_by?;
            Some((key.clone(), by))
        })
        .collect()
}

fn setting_value(store: Option<&ConfigStore>, config_key: &str, default: &SettingValue) -> Value {
    store.and_then(|s| s.get(config_key, None)).map_or_else(
        || serde_json::to_value(default).unwrap_or(Value::Null),
        |p| p.value,
    )
}

/// `qml` of an enabled native mod (K26, K28): the file URL of each component its manifest provides
/// (`widget:x` → `qml/Widget.qml`, `panel:x` → `qml/Panel.qml`, `peek:x` → `qml/Peek.qml` (K35),
/// `island-face:x` → `qml/Face.qml`,
/// `island-face:x:expanded` → `qml/FaceExpanded.qml`, `slot:x` → `qml/slots/x.qml`, `surface:x` →
/// `qml/surfaces/x.qml` (K38, row 88), `desk:x` → `qml/desk/x.qml` (K46, row 120)), listed only
/// where the file exists: a URL to nothing is not in effect (Shōjiki).
fn qml_of(e: &ModEntry) -> Option<Value> {
    let m = e
        .manifest
        .as_ref()
        .filter(|m| m.tier == Tier::Native && e.state == ModState::Enabled)?;
    let dir = e.dir.join("qml");
    let mut qml = Map::new();
    for p in &m.provides {
        let files = match p {
            Provide::Widget(_) => vec![(p.to_string(), dir.join("Widget.qml"))],
            Provide::Panel(_) => vec![(p.to_string(), dir.join("Panel.qml"))],
            Provide::Peek(_) => vec![(p.to_string(), dir.join("Peek.qml"))],
            Provide::IslandFace(_) => vec![
                (p.to_string(), dir.join("Face.qml")),
                (format!("{p}:expanded"), dir.join("FaceExpanded.qml")),
            ],
            Provide::Slot(name) => {
                vec![(p.to_string(), dir.join("slots").join(format!("{name}.qml")))]
            }
            Provide::Surface(name) => {
                vec![(
                    p.to_string(),
                    dir.join("surfaces").join(format!("{name}.qml")),
                )]
            }
            Provide::Desk(name) => {
                vec![(p.to_string(), dir.join("desk").join(format!("{name}.qml")))]
            }
            _ => continue,
        };
        for (key, file) in files {
            if file.is_file() {
                qml.insert(key, json!(file_url(&file)));
            }
        }
    }
    (!qml.is_empty()).then_some(Value::Object(qml))
}

/// `file://` URL of an absolute path, percent-encoded outside the unreserved characters.
fn file_url(path: &Path) -> String {
    let mut url = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                url.push(char::from(b));
            }
            _ => url.push_str(&format!("%{b:02X}")),
        }
    }
    url
}

fn action_error(e: kurashi_mod_api::ActionError) -> ActionError {
    use kurashi_mod_api::ActionError as M;
    match e {
        M::Invalid(m) => ActionError::Invalid(m),
        M::Unavailable(m) => ActionError::Unavailable(m),
        M::Internal(m) => ActionError::Internal(m),
    }
}

/// K150: `runtime.launcher` — the launcher's own prefixes and the mods' providers with theirs (in effect or refused,
/// with the reason). Registered by the launcher's wiring; nothing while it is not (protocol tests).
pub fn publish_launcher(hub: &Hub) {
    let doc = hub.launcher_mods.document();
    let _ = hub.update(crate::launcher_mods::DOC, None, |d| *d = doc);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Row 374: the feed names each setting a layer forces, by the manifest's key, and a mod's `Settings` reads it.
    #[test]
    fn the_feed_carries_which_settings_a_layer_forces() {
        let dir = std::env::temp_dir().join(format!("kurashid-feed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::write(
            dir.join("config").join("managed.toml"),
            "[notifications]\ndnd = true\n[_managed]\nenforce = true\n",
        )
        .unwrap();
        let store = ConfigStore::open(
            Hub::new(),
            kurashi_schema::v1::registry(),
            kurashi_config::Paths::rooted(&dir),
            kurashi_config::Options::default(),
        );
        // Any config key stands in for a mod's own: the lookup is the store's provenance either way.
        let keys = vec![
            (
                "held".to_string(),
                "notifications.dnd".to_string(),
                SettingValue::Bool(false),
            ),
            (
                "free".to_string(),
                "notifications.server".to_string(),
                SettingValue::Bool(true),
            ),
        ];
        let forced = forced_of(Some(&store), &keys);
        assert_eq!(forced.get("held").map(String::as_str), Some("nix"));
        assert!(!forced.contains_key("free"));
        assert!(forced_of(None, &keys).is_empty());

        let feed = Feed {
            values: watch::channel(Values::new()).0,
            forced: watch::channel(forced).0,
        };
        assert_eq!(feed.settings().forced_by("held").as_deref(), Some("nix"));
        assert_eq!(feed.settings().forced_by("free"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Row 72: a reason lands on the mod's entry in that slot only, and `None` takes it back.
    #[test]
    fn a_slot_reason_marks_only_its_mod_and_slot() {
        let mut doc = json!({
            "clock.expanded.aside": [{"mod": "weather", "ready": true}, {"mod": "other", "ready": true}],
            "quick.tiles": [{"mod": "weather", "ready": true}],
        });
        set_reason(
            &mut doc,
            "clock.expanded.aside",
            "weather",
            Some("mod-weather.no_location"),
        );
        assert_eq!(
            doc["clock.expanded.aside"][0]["reason"],
            "mod-weather.no_location"
        );
        assert!(doc["clock.expanded.aside"][1].get("reason").is_none());
        assert!(doc["quick.tiles"][0].get("reason").is_none());
        set_reason(&mut doc, "clock.expanded.aside", "weather", None);
        assert!(doc["clock.expanded.aside"][0].get("reason").is_none());
    }

    /// Row 500 (K73): a job with an empty `wanted_by` has no gate and runs with no setting at all; a named gate
    /// is a bool setting of the mod, and runs only while it is true.
    #[test]
    fn a_job_with_no_gate_runs_without_a_setting_and_a_named_gate_must_be_a_bool() {
        let mut values = Values::new();
        assert!(
            gate_open("", &values),
            "no gate: the job runs with no setting at all"
        );
        values.insert("watch".into(), json!(false));
        assert!(
            gate_open("", &values),
            "no gate: a setting does not stop it either"
        );
        assert!(
            !gate_open("watch", &values),
            "a named gate that is off stops the job"
        );
        values.insert("watch".into(), json!(true));
        assert!(gate_open("watch", &values));

        let bools = ["watch"];
        assert!(
            gate_is_a_bool_setting(bools.iter().copied(), ""),
            "no gate is always allowed"
        );
        assert!(gate_is_a_bool_setting(bools.iter().copied(), "watch"));
        assert!(
            !gate_is_a_bool_setting(bools.iter().copied(), "missing"),
            "a gate the mod does not declare refuses the enable"
        );
        assert!(
            !gate_is_a_bool_setting(std::iter::empty(), "watch"),
            "a gate that is not a bool setting refuses the enable"
        );
    }
}
