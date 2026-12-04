//! The API a first-party native mod codes against (K26, docs/MODS.md "Native mods"). A mod crate
//! depends on this crate and never on the daemon. `NativeMod::enable` declares what the mod
//! registers through a [`ModCtx`]; the daemon applies those registrations only after `enable`
//! returned `Ok`, so a refused enable registers nothing. Settings arrive through [`Settings`]
//! (`mods.<id>.<key>`, K22). Faces and choice sources (K28) work the same way: a handle the mod
//! keeps raises or clears through [`Hooks`], and the daemon ignores it once the enable is over.
//! Background jobs (I23) are not registrations: [`ModCtx::background`] declares one, and the daemon
//! takes it with [`ModCtx::take_jobs`] and runs it while the mod is on and its setting wants it.
//! Host processes (K38, MODS.md "Host processes") are declared with [`ModCtx::host`]: the daemon starts
//! and supervises the program, and the mod starts and stops it through a [`HostHandle`]. A mod writes its
//! own settings through a [`SettingsWriter`] (K38: the web dock's view toggle).

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use tokio::sync::watch;

/// A mod's settings in effect, keyed by the setting's own key (without `mods.<id>.`).
pub type Values = BTreeMap<String, Value>;

/// What a service or an action returns; the daemon polls it on its runtime.
pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send + 'static>>;

/// Publishes the state of a mod's document. A publish after the service stopped is dropped.
pub type Publish = Arc<dyn Fn(Value) + Send + Sync>;

/// A service body. It runs while its document has a subscriber (rule 5) and publishes the state;
/// it ends when it has nothing more to do, and the daemon stops it on the last unsubscribe.
pub type ServiceFn = Arc<dyn Fn(Publish, Settings) -> BoxFuture<()> + Send + Sync>;

/// An action handler, invoked by id like every action (ARCHITECTURE §6).
pub type ActionFn =
    Arc<dyn Fn(Value) -> BoxFuture<Result<Option<Value>, ActionError>> + Send + Sync>;

/// A choice source's function: the options it offers now (K28 (3), I9). The daemon calls it on
/// enable and after [`ChoicesHandle::choices_changed`]; it must not call that itself.
pub type ChoicesFn = Arc<dyn Fn() -> Vec<Choice> + Send + Sync>;

/// A background job's body. The daemon starts it again each time its setting turns the job on, so
/// it is a `Fn` and not an `FnOnce`.
pub type JobFn = Arc<dyn Fn(JobCtx) -> BoxFuture<()> + Send + Sync>;

/// Where a job's [`JobCtx::set_active`] goes: the daemon's end of it, made for one run of the job (I48).
pub type ActiveFn = Arc<dyn Fn(bool) + Send + Sync>;

/// A program a native mod runs next to the daemon (K38, MODS.md "Host processes"). `binary` is a file name
/// looked up in the daemon's `PATH` and must be declared as `exec:<binary>`. `args` and the values of `env`
/// may name `{mod_dir}`, `{data_dir}`, `{cache_dir}` and `{state_dir}`; the daemon expands them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HostSpec {
    pub binary: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
}

/// What a host process is doing (MODS.md "Host processes"). The reasons of `Missing` and `Failed` are i18n keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostState {
    /// Not running: never started, stopped, or its mod is off.
    Off,
    /// Running, and no scoped connection has said hello with its token yet.
    Starting,
    /// Running and connected with its scope.
    Ready,
    /// It stopped twice within ten minutes; `detail` names the exit status and the log file.
    Failed { reason: String, detail: String },
    /// Its program is not on `PATH`.
    Missing,
}

impl HostState {
    /// The state's name in documents: `off`, `starting`, `ready`, `failed` or `missing`.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Starting => "starting",
            Self::Ready => "ready",
            Self::Failed { .. } => "failed",
            Self::Missing => "missing",
        }
    }

    /// The i18n key that says why the host is in this state, for the states that have one.
    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::Failed { reason, .. } => Some(reason),
            Self::Missing => Some("mods.host.missing"),
            _ => None,
        }
    }

    /// The detail of a `Failed` state (its exit status and log file), if there is one.
    pub fn detail(&self) -> Option<&str> {
        match self {
            Self::Failed { detail, .. } => Some(detail),
            _ => None,
        }
    }

    /// Whether a process of the host runs now (starting or ready).
    pub fn is_running(&self) -> bool {
        matches!(self, Self::Starting | Self::Ready)
    }
}

/// Starts and stops one host process of a mod, and reads its state. Cheap to clone. Calls after the mod is
/// off do nothing; the state reads `Off` then.
#[derive(Clone)]
pub struct HostHandle {
    hooks: Arc<dyn Hooks>,
    name: String,
    state: Arc<watch::Sender<HostState>>,
}

impl HostHandle {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Starts the process unless it runs (idempotent). A `Missing` or `Failed` host is tried again.
    pub fn start(&self) {
        self.hooks.host_start(&self.name);
    }

    /// Stops the process: SIGTERM to its group, SIGKILL after 3 s; the state is `Off` at once.
    pub fn stop(&self) {
        self.hooks.host_stop(&self.name);
    }

    /// The host's state, from now on.
    pub fn state(&self) -> watch::Receiver<HostState> {
        self.state.subscribe()
    }
}

/// Why a setting write was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingsError {
    /// The key is not a setting of this mod in its manifest.
    #[error("{0} is not a setting of this mod")]
    Unknown(String),
    /// The config refused the write (forced, or an invalid value); the config's error code.
    #[error("{0}")]
    Rejected(String),
    /// No config store is running, or the mod is off.
    #[error("the settings are not available")]
    Unavailable,
}

impl SettingsError {
    /// The i18n key (or the config's own key) that says why the write was refused.
    pub fn i18n_key(&self) -> &str {
        match self {
            Self::Unknown(_) => "mods.error.not_declared",
            Self::Rejected(key) => key,
            Self::Unavailable => "mods.error.setting_unavailable",
        }
    }
}

/// Writes the mod's own settings (`mods.<id>.<key>`) in the user layer, one undoable transaction each
/// (K38, MODS.md "Host processes"). Cheap to clone.
#[derive(Clone)]
pub struct SettingsWriter {
    hooks: Arc<dyn Hooks>,
}

impl SettingsWriter {
    pub async fn set(&self, key: &str, value: Value) -> Result<(), SettingsError> {
        self.hooks.set_setting(key, value)
    }
}

/// A first-party mod linked into the daemon. `id` is the `mod.toml` id and directory name.
pub trait NativeMod: Send + Sync + 'static {
    fn id(&self) -> &'static str;
    /// Declares what the mod registers. Called on every enable; nothing it registers outlives the
    /// disable. An `Err`, or a registration the manifest does not declare, enables nothing.
    fn enable(&self, ctx: &mut ModCtx) -> Result<(), ModError>;
}

/// Why an enable was refused. The i18n key (`mods.error.*`) is what Settings shows.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ModError {
    /// The manifest's `provides` does not list this registration (`service:<id>`, `action:<id>`,
    /// `island-face:<name>`, `choices:<source>`).
    #[error("{0} is not declared in provides")]
    NotDeclared(String),
    /// The id is already registered: twice in one enable, or held by the daemon or another mod.
    #[error("{0} is already registered")]
    Duplicate(String),
    /// A host process runs a program the manifest does not declare as `exec:<binary>` (K38).
    #[error("{0} is not declared in capabilities")]
    NotGranted(String),
    /// The mod failed for its own reason.
    #[error("{0}")]
    Failed(String),
    /// The manifest declares daemon code (a service, action, island face, choice source, job or host) and
    /// this build links no code for the mod. Set by the daemon, not by the mod (B15).
    #[error("the mod's daemon code is not linked into this build")]
    NotBuilt,
    /// The manifest's `uses` does not list this document or action (`doc:<name>`, `action:<id>`; K154 step 5).
    #[error("{0} is not declared in uses")]
    NotUsed(String),
    /// A use the manifest requires (no `?`) is not there: the other mod is off, the action is not registered. Set by
    /// the daemon; the mod stays switched on and inert, and comes alive when the use appears (W91).
    #[error("{0}")]
    MissingUse(String),
}

impl ModError {
    pub fn i18n_key(&self) -> &'static str {
        match self {
            Self::NotDeclared(_) | Self::NotGranted(_) => "mods.error.not_declared",
            Self::Duplicate(_) => "mods.error.duplicate",
            Self::Failed(_) => "mods.error.enable_failed",
            Self::NotBuilt => "mods.error.not_built",
            Self::NotUsed(_) => "mods.error.not_used",
            Self::MissingUse(_) => "mods.uses.missing",
        }
    }
}

/// Action failures, the kinds an action may answer with (PROTOCOL §7).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ActionError {
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Unavailable(String),
    #[error("{0}")]
    Internal(String),
}

/// One option of a choice source (K28 (3), I9). `value` is what a setting stores; `label` is an
/// i18n key or plain text. An option that cannot work now is shown but not selectable: `enabled`
/// is false and `reason` is an i18n key that says why (a backend that is not installed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub value: String,
    pub label: String,
    pub enabled: bool,
    pub reason: Option<String>,
}

impl Choice {
    /// An option that can work now.
    pub fn new(value: &str, label: &str) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            enabled: true,
            reason: None,
        }
    }

    /// The same option, not selectable now; `reason` is an i18n key.
    pub fn unavailable(mut self, reason: &str) -> Self {
        self.enabled = false;
        self.reason = Some(reason.into());
        self
    }
}

/// How a mod's island face is shown (K24, K28 (2)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaceSpec {
    /// Shown for `ttl_s` seconds after each raise, then the arbiter falls back, as an OSD does.
    /// Otherwise the face is shown while its relevance is above zero.
    pub transient: bool,
    /// The transient's lifetime in seconds. Ignored for a relevance face.
    pub ttl_s: u32,
}

impl FaceSpec {
    /// A face shown while its relevance is above zero (most mods' faces).
    pub const RELEVANCE: FaceSpec = FaceSpec {
        transient: false,
        ttl_s: 0,
    };
}

/// What a face handle asks of the daemon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceUpdate {
    /// Relevance `0..=100` (0 = nothing to show). `ttl` makes the signal a transient that runs out.
    Raise {
        relevance: u8,
        ttl: Option<Duration>,
    },
    /// Takes back the face's relevance and any running transient.
    Clear,
}

/// The daemon's end of the handles a mod keeps ([`FaceHandle`], [`ChoicesHandle`]). The daemon
/// implements it once per enable and ignores calls after that enable is over; a mod never does.
pub trait Hooks: Send + Sync {
    /// Face `face` (declared by the mod) is raised or cleared.
    fn face(&self, face: &str, update: FaceUpdate);
    /// Choice source `source` offers different options now: ask its function again.
    fn choices_changed(&self, source: &str);
    /// Host process `host` of the mod is to start (idempotent; K38). Nothing when the mod is off.
    fn host_start(&self, _host: &str) {}
    /// Host process `host` of the mod is to stop (K38). Nothing when the mod is off.
    fn host_stop(&self, _host: &str) {}
    /// The mod's own setting `key` (without `mods.<id>.`) takes `value` in the user layer (K38). The daemon
    /// refuses keys the manifest does not declare; a `Hooks` without a config behind it refuses everything.
    fn set_setting(&self, _key: &str, _value: Value) -> Result<(), SettingsError> {
        Err(SettingsError::Unavailable)
    }
    /// The mod's contribution to slot `slot` needs setup (`reason`, an i18n key) or not (`None`) (K28, row 72).
    fn slot_reason(&self, _slot: &str, _reason: Option<&str>) {}
    /// W92: the place a mod's `location:<name>` reads changed; the daemon asks its function again.
    fn location_changed(&self, _name: &str) {}
    /// W103: the mod's ambient claim `name` (`ambient:<name>`) is now `claim`, or taken back (`None`). The daemon
    /// arbitrates the claims of every mod and publishes the winner in `svc.ambient`.
    fn ambient(&self, _name: &str, _claim: Option<Ambient>) {}
    /// W103: the mod's do-not-disturb hold `name` (`quiet:<name>`) is now `hold`, or released (`None`). The
    /// notification server keeps do-not-disturb on while a hold that is not waived lasts.
    fn quiet(&self, _name: &str, _hold: Option<QuietHold>) {}
    /// A read-only feed of document `doc` (K154 step 5, W91): its data now, then every change. The daemon counts the
    /// receiver as a subscriber of the document until it and its clones are dropped (the document's service runs for
    /// it, Ma). A document that is not there answers [`unavailable`]. A `Hooks` without a hub answers that always.
    fn follow(&self, _doc: &str) -> watch::Receiver<Value> {
        unavailable_feed()
    }
    /// Invokes action `action` with `args` (K154 step 5, W91). A `Hooks` without a registry answers `Unavailable`.
    fn call(&self, _action: &str, _args: Value) -> BoxFuture<Result<Option<Value>, ActionError>> {
        Box::pin(async { Err(ActionError::Unavailable(USE_UNAVAILABLE.into())) })
    }
    /// K175: a feed of any document, for a mod that holds `automate` (the daemon answers [`unavailable`] for any other).
    fn reach_follow(&self, _doc: &str) -> watch::Receiver<Value> {
        unavailable_feed()
    }
    /// K175: invokes any registered action outside the `never` class, for a mod that holds `automate`.
    fn reach_call(
        &self,
        _action: &str,
        _args: Value,
    ) -> BoxFuture<Result<Option<Value>, ActionError>> {
        Box::pin(async { Err(ActionError::Unavailable(USE_UNAVAILABLE.into())) })
    }
    /// K175: every registered action with its class, for a mod that holds `automate`.
    fn reach_catalogue(&self) -> Vec<Reachable> {
        Vec::new()
    }
}

/// The capability a mod declares to be handed a [`Reach`] (K175).
pub const AUTOMATE: &str = "automate";
/// The answer to a call of a `never`-class action through a [`Reach`] (an i18n key).
pub const REACH_NEVER: &str = "mods.reach.never";

/// What a mod with `automate` may do with an action (K175; the daemon's policy, `kurashi_mods::reach_class`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReachClass {
    Free,
    /// The mod asks the user before every call.
    Ask,
    /// Refused by the daemon ([`REACH_NEVER`]).
    Never,
}

impl ReachClass {
    pub fn name(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Ask => "ask",
            Self::Never => "never",
        }
    }
}

/// An action as the catalogue of a [`Reach`] lists it (K175).
#[derive(Debug, Clone, PartialEq)]
pub struct Reachable {
    pub id: String,
    /// i18n key.
    pub label: String,
    /// The display form of its arguments (`{on?, until?}`); empty for none or not described.
    pub args: String,
    /// The declared arguments (`[{name, type, default?, optional?, range?, choices?}]`), where a mod declares them.
    pub schema: Option<Value>,
    /// The mod it belongs to; `None` for the shell's own.
    pub module: Option<String>,
    pub class: ReachClass,
}

/// What a mod that holds the capability `automate` reaches (K175, MODS.md "Reach"): the documents and actions the
/// user's own rules name, which no manifest can list. From [`ModCtx::reach`]. Cheap to clone.
#[derive(Clone)]
pub struct Reach {
    hooks: Arc<dyn Hooks>,
}

impl Reach {
    /// Any document's data now and every change after it; held, it counts as a subscriber (as [`Follow::watch`]).
    pub fn follow(&self, doc: &str) -> watch::Receiver<Value> {
        self.hooks.reach_follow(doc)
    }

    /// Invokes `action` (its declared arguments checked as always). A `never` action answers `Invalid` with
    /// [`REACH_NEVER`]; one that is not registered `Unavailable` with [`USE_UNAVAILABLE`]. An `ask` action is the mod's
    /// to confirm with the user first.
    pub async fn call(&self, action: &str, args: Value) -> Result<Option<Value>, ActionError> {
        self.hooks.reach_call(action, args).await
    }

    /// Every action registered now, with its class.
    pub fn catalogue(&self) -> Vec<Reachable> {
        self.hooks.reach_catalogue()
    }
}

impl std::fmt::Debug for Reach {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reach").finish()
    }
}

/// What a feed carries while its document is not there (the other mod is off): `{"available": false}`.
pub fn unavailable() -> Value {
    serde_json::json!({ "available": false })
}

/// The reason (an i18n key) of a call whose action is not there.
pub const USE_UNAVAILABLE: &str = "mods.uses.unavailable";

/// A feed that says [`unavailable`] and never changes (its `changed()` ends at once: nothing will ever be sent).
pub fn unavailable_feed() -> watch::Receiver<Value> {
    watch::channel(unavailable()).1
}

/// A document the mod may read (K154 step 5, W91), from [`ModCtx::follow`]. Cheap to clone; it holds nothing. The
/// reading starts with [`Follow::watch`], inside the mod's service or job, and ends when that receiver is dropped — so
/// the document's own service runs only while the mod's does (Ma).
#[derive(Clone)]
pub struct Follow {
    doc: String,
    optional: bool,
    hooks: Arc<dyn Hooks>,
}

impl Follow {
    pub fn doc(&self) -> &str {
        &self.doc
    }

    /// Whether the manifest marks the use optional (`doc:<name>?`): then it may answer [`unavailable`].
    pub fn optional(&self) -> bool {
        self.optional
    }

    /// The document's data now and every change after it. Held: the daemon counts a subscriber.
    pub fn watch(&self) -> watch::Receiver<Value> {
        self.hooks.follow(&self.doc)
    }
}

impl std::fmt::Debug for Follow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Follow")
            .field("doc", &self.doc)
            .field("optional", &self.optional)
            .finish()
    }
}

/// An action the mod may call (K154 step 5, W91), from [`ModCtx::calls`]. Cheap to clone.
#[derive(Clone)]
pub struct Call {
    action: String,
    optional: bool,
    hooks: Arc<dyn Hooks>,
}

impl Call {
    pub fn action(&self) -> &str {
        &self.action
    }

    /// Whether the manifest marks the use optional (`action:<id>?`): then a call may answer `Unavailable`.
    pub fn optional(&self) -> bool {
        self.optional
    }

    /// Invokes the action; its answer, or its failure (`Unavailable` with [`USE_UNAVAILABLE`] when it is not there).
    pub async fn call(&self, args: Value) -> Result<Option<Value>, ActionError> {
        self.hooks.call(&self.action, args).await
    }
}

impl std::fmt::Debug for Call {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Call")
            .field("action", &self.action)
            .field("optional", &self.optional)
            .finish()
    }
}

/// The mod's contribution to one core view slot (K28, row 72). A contribution that needs setup before it has
/// content — weather without a saved place — stays in the view and shows its call to action: `set_reason` puts
/// the reason (an i18n key) into `runtime.slots`, `None` takes it back. Cheap to clone.
#[derive(Clone)]
pub struct SlotHandle {
    hooks: Arc<dyn Hooks>,
    slot: String,
}

impl SlotHandle {
    pub fn set_reason(&self, reason: Option<&str>) {
        self.hooks.slot_reason(&self.slot, reason);
    }
}

/// A place on earth a mod knows (W92): what the shell's `svc.location` carries when no place is set by hand.
#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    pub lat: f64,
    pub lon: f64,
    /// As the mod would show it ("Kyoto"); may be empty.
    pub name: String,
}

/// What the daemon calls for a mod's place: now, after each change of the mod's settings, and when the handle says so.
pub type LocationFn = Arc<dyn Fn() -> Option<Location> + Send + Sync>;

/// K167: what a saved profile carries of a mod's own state (`profile:<name>`), beside its settings: the pictures the
/// wallpaper shows. `None` = nothing to keep now. Called when a profile is saved; it must not block.
pub type CaptureFn = Arc<dyn Fn() -> Option<Value> + Send + Sync>;

/// K167: hands a loaded profile's state back to the mod (`profile:<name>`). `Err` is an i18n key: why it was not
/// restored (a picture that is not on this machine). Called after the load, or at the enable the load brought; it must
/// not block.
pub type RestoreFn = Arc<dyn Fn(Value) -> Result<(), String> + Send + Sync>;

/// Tells the daemon that the place a mod's `location:<name>` reads changed. Cheap to clone.
#[derive(Clone)]
pub struct LocationHandle {
    hooks: Arc<dyn Hooks>,
    name: String,
}

impl LocationHandle {
    pub fn changed(&self) {
        self.hooks.location_changed(&self.name);
    }
}

/// W103 (docs/ux/time-and-weather.md "Ambient time"): how much an ambient claim matters. The daemon shows one claim at a
/// time: the highest level, then the newest. A mod picks the level that says what the claim is, never a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AmbientLevel {
    /// A background condition: the sky, the workday's arc.
    Sky,
    /// From the user's schedule: an event soon or now.
    Schedule,
    /// A session the user started: a focus, a timer.
    Session,
    /// Something ended or needs the user now. Short: it must carry `until_ms`, and the daemon cuts it to
    /// [`AMBIENT_ALERT_MAX_MS`] from its raise.
    Alert,
}

impl AmbientLevel {
    pub fn key(self) -> &'static str {
        match self {
            Self::Sky => "sky",
            Self::Schedule => "schedule",
            Self::Session => "session",
            Self::Alert => "alert",
        }
    }
}

/// The colour role an ambient claim is drawn in: a theme token, never a colour (rule 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmbientRole {
    Accent,
    Secondary,
    Tertiary,
    Warning,
    Error,
}

impl AmbientRole {
    pub fn key(self) -> &'static str {
        match self {
            Self::Accent => "accent",
            Self::Secondary => "secondary",
            Self::Tertiary => "tertiary",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

/// The longest an [`AmbientLevel::Alert`] claim stays, from its raise (ms).
pub const AMBIENT_ALERT_MAX_MS: u64 = 60_000;

/// W103: what a mod asks the shell's frame and bars to show (`ambient:<name>`, [`ModCtx::ambient`]). Times are Unix
/// milliseconds. With `start_ms` and `end_ms` the edge fills with the share of the span that has passed (the views
/// interpolate); with `value` it holds that share (0..1); with neither it is a mark (the whole edge, faint).
#[derive(Debug, Clone, PartialEq)]
pub struct Ambient {
    pub level: AmbientLevel,
    pub role: AmbientRole,
    /// What the edge shows, in the user's language ("Focus · Write the report"). Required: the shell names it.
    pub label: String,
    /// A Material Symbols name for the line that names it; may be empty.
    pub icon: String,
    pub start_ms: Option<u64>,
    pub end_ms: Option<u64>,
    pub value: Option<f64>,
    /// Flash it (an alert); a steady highlight under reduced motion.
    pub pulse: bool,
    /// The claim ends by itself then.
    pub until_ms: Option<u64>,
}

impl Ambient {
    /// A claim without a span or a value (a mark); set the fields that apply.
    pub fn new(level: AmbientLevel, role: AmbientRole, label: impl Into<String>) -> Self {
        Self {
            level,
            role,
            label: label.into(),
            icon: String::new(),
            start_ms: None,
            end_ms: None,
            value: None,
            pulse: false,
            until_ms: None,
        }
    }

    pub fn icon(mut self, icon: &str) -> Self {
        self.icon = icon.into();
        self
    }

    /// The edge fills from `start_ms` to `end_ms` (at least a millisecond apart).
    pub fn span(mut self, start_ms: u64, end_ms: u64) -> Self {
        self.start_ms = Some(start_ms);
        self.end_ms = Some(end_ms.max(start_ms + 1));
        self
    }

    pub fn value(mut self, share: f64) -> Self {
        self.value = Some(share.clamp(0.0, 1.0));
        self
    }

    pub fn pulse(mut self) -> Self {
        self.pulse = true;
        self
    }

    pub fn until(mut self, until_ms: u64) -> Self {
        self.until_ms = Some(until_ms);
        self
    }
}

/// W103: a do-not-disturb hold a mod asks for (`quiet:<name>`, [`ModCtx::quiet`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuietHold {
    /// Why, in the user's language ("Focus · Write the report"): the Focus tile and page name it.
    pub label: String,
    /// When the hold ends by itself (Unix ms); `None` = until released.
    pub until_ms: Option<u64>,
}

/// Shows and clears one ambient claim of a mod (W103). Cheap to clone; a claim while the mod is off does nothing,
/// and the mod's claims go when it is switched off.
#[derive(Clone)]
pub struct AmbientHandle {
    hooks: Arc<dyn Hooks>,
    name: String,
}

impl AmbientHandle {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The claim is now `claim` (it replaces the one before).
    pub fn show(&self, claim: Ambient) {
        self.hooks.ambient(&self.name, Some(claim));
    }

    pub fn clear(&self) {
        self.hooks.ambient(&self.name, None);
    }
}

/// Holds and releases one do-not-disturb hold of a mod (W103). Cheap to clone; released when the mod goes off.
#[derive(Clone)]
pub struct QuietHandle {
    hooks: Arc<dyn Hooks>,
    name: String,
}

impl QuietHandle {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Holds do-not-disturb for `label` until `until_ms` (Unix ms) or until released.
    pub fn hold(&self, label: impl Into<String>, until_ms: Option<u64>) {
        self.hooks.quiet(
            &self.name,
            Some(QuietHold {
                label: label.into(),
                until_ms,
            }),
        );
    }

    pub fn release(&self) {
        self.hooks.quiet(&self.name, None);
    }
}

/// Raises and clears one island face of a mod (K24). Cheap to clone, so an action or a service can
/// own a copy. A raise while the mod is off does nothing.
#[derive(Clone)]
pub struct FaceHandle {
    hooks: Arc<dyn Hooks>,
    name: String,
    spec: FaceSpec,
}

impl FaceHandle {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Shows the face at `relevance` (0..=100). A transient face runs its TTL from this call.
    pub fn raise(&self, relevance: u8) {
        let ttl = self
            .spec
            .transient
            .then(|| Duration::from_secs(u64::from(self.spec.ttl_s)));
        self.hooks
            .face(&self.name, FaceUpdate::Raise { relevance, ttl });
    }

    /// Takes the face's signals back; the arbiter shows what else is due.
    pub fn clear(&self) {
        self.hooks.face(&self.name, FaceUpdate::Clear);
    }
}

/// Tells the daemon that a choice source's options changed (K28 (3)).
#[derive(Clone)]
pub struct ChoicesHandle {
    hooks: Arc<dyn Hooks>,
    source: String,
}

impl ChoicesHandle {
    /// The daemon asks the source's function again and republishes the settings that name it.
    pub fn choices_changed(&self) {
        self.hooks.choices_changed(&self.source);
    }
}

/// A launcher result a mod offers (K150): launching it invokes the mod's own action `action` with `args`.
#[derive(Debug, Clone, PartialEq)]
pub struct LauncherRow {
    /// Stable within one query (the launcher keeps the selection across replies by it).
    pub key: String,
    /// What the row says, translated by the mod (the session language is in its settings feed or the i18n
    /// document it reads).
    pub name: String,
    /// The second line (an address, a path), may be empty.
    pub sub: String,
    /// An icon name (Kurashi Symbols / Material Symbols ligature) or an image URL; empty for none.
    pub icon: String,
    /// One of the mod's own actions (`<id>.<verb>`); a row naming another is dropped by the daemon.
    pub action: String,
    pub args: Value,
}

/// A mod's launcher provider (K150, manifest `launcher:<name>`). With a prefix (`prefix()` returns the characters
/// the user set, e.g. `/`), a query that starts with it is the provider's alone (`query` gets the rest); without one
/// (`None`), its rows join the ordinary results after the apps. The daemon refuses a prefix the launcher's own
/// modes hold (`kurashi_launcher::BUILTIN_PREFIXES`) or another provider took first (the provider is then inert,
/// and says so in `runtime.launcher`).
#[derive(Clone)]
pub struct LauncherSpec {
    pub prefix: LauncherPrefixFn,
    pub query: LauncherQueryFn,
}

/// The prefix a launcher provider holds now (K150): `None` for none.
pub type LauncherPrefixFn = Arc<dyn Fn() -> Option<String> + Send + Sync>;
/// A launcher provider's rows for the text after its prefix (K150).
pub type LauncherQueryFn = Arc<dyn Fn(&str) -> Vec<LauncherRow> + Send + Sync>;

/// What `enable` registers, applied by the daemon once `enable` returned `Ok`.
pub enum Registration {
    /// Document `mod.<id>`, backed by a service that runs while it has a subscriber.
    Service {
        id: String,
        initial: Value,
        run: ServiceFn,
    },
    /// Action `<id>`; `label` is an i18n key.
    Action {
        id: String,
        label: String,
        handler: ActionFn,
    },
    /// Island face `name`: registered with the arbiter; its signals come through the handle.
    Face { name: String },
    /// Choice source `source`, offered to the settings that name it.
    Choices { source: String, options: ChoicesFn },
    /// Launcher provider `name` (K150).
    Launcher { name: String, spec: LauncherSpec },
    /// W92: a place for the shell's `svc.location` (`location:<name>`).
    Location { name: String, read: LocationFn },
    /// K167: state a saved profile carries (`profile:<name>`).
    Profile {
        name: String,
        capture: CaptureFn,
        restore: RestoreFn,
    },
}

impl Registration {
    /// The handler `regs` registered for action `id` (a mod's behaviour tests call it as the daemon would).
    pub fn action(regs: &[Registration], id: &str) -> Option<ActionFn> {
        regs.iter().find_map(|r| match r {
            Registration::Action { id: i, handler, .. } if i == id => Some(handler.clone()),
            _ => None,
        })
    }

    /// The service `regs` registered for document `id` (without its `mod.` prefix).
    pub fn service(regs: &[Registration], id: &str) -> Option<ServiceFn> {
        regs.iter().find_map(|r| match r {
            Registration::Service { id: i, run, .. } if i == id => Some(run.clone()),
            _ => None,
        })
    }
}

/// A host process a mod declared (K38): taken with [`ModCtx::take_hosts`], like a background job. The daemon runs
/// `spec` when the mod starts it, and writes the state to `state`, which the mod's handle reads.
pub struct HostDecl {
    pub name: String,
    pub spec: HostSpec,
    pub state: Arc<watch::Sender<HostState>>,
}

/// What a background job gets when the daemon starts it: its settings, live like a service's, and the
/// way to say whether it has work now ([`JobCtx::set_active`]).
pub struct JobCtx {
    settings: Settings,
    active: ActiveFn,
}

impl JobCtx {
    /// For the daemon: the job's settings feed, and the sink `set_active` reaches for this run.
    pub fn with_active(settings: Settings, active: ActiveFn) -> Self {
        Self { settings, active }
    }

    /// A job context with no daemon behind it, for a test that drives a job body: `set_active` does nothing.
    pub fn new(settings: Settings) -> Self {
        Self::with_active(settings, Arc::new(|_| {}))
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Says whether the job has work now (I48). A job with nothing to do (a paused watch) keeps running and
    /// its body stays alive, but its `reason` leaves the mod's `running_reasons` until it has work again, so
    /// Settings never says "running" about a job that does nothing. A job starts out with work.
    pub fn set_active(&self, active: bool) {
        (self.active)(active);
    }
}

/// A background job a mod declared (`job:<name>`, I23). The daemon takes it with
/// [`ModCtx::take_jobs`] and runs it while the mod is enabled and the bool setting `wanted_by` is
/// true; it is cancelled when either stops. An empty `wanted_by` has no gate: the job runs while the
/// mod is on (row 500, K73). While it runs and has work ([`JobCtx::set_active`]), `reason` (an i18n
/// key) is in the `mods` document's `running_reasons` (Settings: "Running now").
pub struct Job {
    pub name: String,
    pub reason: String,
    pub wanted_by: String,
    pub run: JobFn,
}

/// The settings the configuration forces (I91, CONTRACT-CHANGE 374): each key with the source that forces it
/// (`nix`, `managed`, …). A key absent here is not forced.
pub type Forced = BTreeMap<String, String>;

/// The settings of a mod that is enabled. Reads never block. `changed` resolves on the next change of any
/// setting or of a forced source, and is `false` once the mod is disabled.
#[derive(Clone)]
pub struct Settings {
    rx: watch::Receiver<Values>,
    /// `None` when the daemon sends no provenance: nothing is forced.
    forced: Option<watch::Receiver<Forced>>,
}

impl Settings {
    /// For the daemon (and tests): the receiving end of the mod's settings feed, with no provenance feed.
    pub fn new(rx: watch::Receiver<Values>) -> Self {
        Self { rx, forced: None }
    }

    /// For the daemon: the settings feed and its provenance feed, which says which settings are forced and by what.
    pub fn with_forced(rx: watch::Receiver<Values>, forced: watch::Receiver<Forced>) -> Self {
        Self {
            rx,
            forced: Some(forced),
        }
    }

    pub fn get(&self, key: &str) -> Option<Value> {
        self.rx.borrow().get(key).cloned()
    }

    /// A switch, or `default` when unset or not a bool.
    pub fn flag(&self, key: &str, default: bool) -> bool {
        self.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
    }

    /// A whole number inside `range`, or `default` when unset or outside it (Settings refuses such a value, so only a
    /// hand-edited file gets one here).
    pub fn int(&self, key: &str, default: u64, range: std::ops::RangeInclusive<u64>) -> u64 {
        self.get(key)
            .and_then(|v| v.as_u64())
            .filter(|n| range.contains(n))
            .unwrap_or(default)
    }

    /// A text setting, `None` when unset or not a string.
    pub fn text(&self, key: &str) -> Option<String> {
        self.get(key).and_then(|v| v.as_str().map(String::from))
    }

    /// The source that forces `key`, or `None` when the configuration does not force it. Read from the feed now;
    /// `changed` wakes the mod when it moves. (Row 374 wrote `Option<&str>`: a borrow cannot outlive the feed's guard.)
    pub fn forced_by(&self, key: &str) -> Option<String> {
        self.forced.as_ref()?.borrow().get(key).cloned()
    }

    pub async fn changed(&mut self) -> bool {
        let Self { rx, forced } = self;
        loop {
            let Some(f) = forced.as_mut() else {
                return rx.changed().await.is_ok();
            };
            tokio::select! {
                r = rx.changed() => return r.is_ok(),
                r = f.changed() => {
                    if r.is_ok() {
                        return true;
                    }
                    // The daemon dropped the provenance feed while the values live: wait on the values alone.
                    *forced = None;
                }
            }
        }
    }
}

/// K59: what the host does to a picture before a wallpaper mod shows it (the material texture baked in, when the user
/// chose the wallpaper as a texture scope). The mod shows the returned file and keeps its own path everywhere else.
pub trait PictureFilter: Send + Sync {
    /// The file to show for `picture` on an output of `size` device pixels at `scale`: the picture itself when nothing
    /// applies. Blocking (it may decode and encode): call it from a blocking thread.
    fn filter(&self, picture: &std::path::Path, size: (u32, u32), scale: f32)
    -> std::path::PathBuf;
    /// Changes whenever the filter would give other files (a texture, its light, the scope): show the pictures again.
    fn changes(&self) -> watch::Receiver<u64>;
}

/// The registrations of one enable. Each call checks the manifest's `provides` (the list the daemon
/// passes in, e.g. `action:hello.*`); a call that fails is remembered, and `finish` fails with it
/// even when the mod ignored the error.
pub struct ModCtx {
    provides: Vec<String>,
    /// What the mod may read and call beyond its own: the manifest's `uses` and the base set, as `doc:<name>` and
    /// `action:<id>` (a trailing `?` marks an optional one).
    uses: Vec<String>,
    capabilities: Vec<String>,
    settings: Settings,
    hooks: Arc<dyn Hooks>,
    regs: Vec<Registration>,
    jobs: Vec<Job>,
    hosts: Vec<HostDecl>,
    seen: BTreeSet<String>,
    refused: Vec<ModError>,
    picture_filter: Option<Arc<dyn PictureFilter>>,
}

impl ModCtx {
    /// For the daemon: `provides` as the manifest lists them, `settings` as in effect now, and the
    /// `hooks` the handles of this enable call.
    pub fn new(provides: &[String], settings: Settings, hooks: Arc<dyn Hooks>) -> Self {
        Self {
            provides: provides.to_vec(),
            uses: Vec::new(),
            capabilities: Vec::new(),
            settings,
            hooks,
            regs: Vec::new(),
            jobs: Vec::new(),
            hosts: Vec::new(),
            seen: BTreeSet::new(),
            refused: Vec::new(),
            picture_filter: None,
        }
    }

    /// The host's picture filter (K59), handed to every mod; only a wallpaper mod has a use for it.
    pub fn with_picture_filter(mut self, filter: Option<Arc<dyn PictureFilter>>) -> Self {
        self.picture_filter = filter;
        self
    }

    pub fn picture_filter(&self) -> Option<Arc<dyn PictureFilter>> {
        self.picture_filter.clone()
    }

    /// The manifest's `uses` (`doc:<name>`, `action:<id>`, a trailing `?` for an optional one) and the base set every
    /// mod has: what [`ModCtx::follow`] and [`ModCtx::calls`] answer for (K154 step 5, W91).
    pub fn with_uses(mut self, uses: &[String]) -> Self {
        self.uses = uses.to_vec();
        self
    }

    /// Document `doc`, to read from the mod's own service or job. Refused (and the enable with it) unless the
    /// manifest names it in `uses` or it belongs to the base set.
    pub fn follow(&mut self, doc: &str) -> Result<Follow, ModError> {
        let optional = self.used("doc", doc)?;
        Ok(Follow {
            doc: doc.into(),
            optional,
            hooks: self.hooks.clone(),
        })
    }

    /// Action `action`, to call from the mod's own code. Refused (and the enable with it) unless the manifest names
    /// it in `uses` or it belongs to the base set.
    pub fn calls(&mut self, action: &str) -> Result<Call, ModError> {
        let optional = self.used("action", action)?;
        Ok(Call {
            action: action.into(),
            optional,
            hooks: self.hooks.clone(),
        })
    }

    /// Whether `uses` names `kind:name`, and as optional; an entry that is not there refuses the enable.
    fn used(&mut self, kind: &str, name: &str) -> Result<bool, ModError> {
        let key = format!("{kind}:{name}");
        let found = self.uses.iter().find_map(|u| {
            let (body, optional) = match u.strip_suffix('?') {
                Some(b) => (b, true),
                None => (u.as_str(), false),
            };
            (body == key).then_some(optional)
        });
        match found {
            Some(optional) => Ok(optional),
            None => Err(self.refuse(ModError::NotUsed(key))),
        }
    }

    /// K175: the reach of a mod that declares the capability `automate`; refused (and the enable with it) otherwise.
    pub fn reach(&mut self) -> Result<Reach, ModError> {
        if !self.capabilities.iter().any(|c| c == AUTOMATE) {
            return Err(self.refuse(ModError::NotGranted(AUTOMATE.into())));
        }
        Ok(Reach {
            hooks: self.hooks.clone(),
        })
    }

    /// The manifest's capabilities, which a host process checks its `exec:<binary>` against (K38).
    pub fn with_capabilities(mut self, capabilities: &[String]) -> Self {
        self.capabilities = capabilities.to_vec();
        self
    }

    /// Host process `name` (declared as `host:<name>`, K38, MODS.md "Host processes"): the program `spec`
    /// names, which must be declared as `exec:<binary>`. The daemon registers it when the enable succeeds;
    /// nothing runs until the mod calls [`HostHandle::start`].
    pub fn host(&mut self, name: &str, spec: HostSpec) -> Result<HostHandle, ModError> {
        self.claim("host", name)?;
        let granted = format!("exec:{}", spec.binary);
        let is_file_name = !spec.binary.is_empty() && !spec.binary.contains('/');
        if !is_file_name || !self.capabilities.contains(&granted) {
            return Err(self.refuse(ModError::NotGranted(granted)));
        }
        let state = Arc::new(watch::channel(HostState::Off).0);
        self.hosts.push(HostDecl {
            name: name.into(),
            spec,
            state: state.clone(),
        });
        Ok(HostHandle {
            hooks: self.hooks.clone(),
            name: name.into(),
            state,
        })
    }

    /// The host processes of this enable, for the daemon to run. Taken before [`ModCtx::finish`]: a host left
    /// behind would never run, so `finish` refuses it (as it does a job).
    pub fn take_hosts(&mut self) -> Vec<HostDecl> {
        std::mem::take(&mut self.hosts)
    }

    /// Writes this mod's settings (K38). Each write is one undoable transaction of the user layer.
    pub fn settings_writer(&self) -> SettingsWriter {
        SettingsWriter {
            hooks: self.hooks.clone(),
        }
    }

    /// Background job `name` (I23, `job:<name>`): runs while the mod is enabled and its bool setting
    /// `wanted_by` is true, and is cancelled when either stops. An empty `wanted_by` has no gate: the
    /// job runs while the mod is on, and no setting of the mod is needed (row 500, K73: a deadline that
    /// must live with no view open). It shows in the `mods` document as `reason` (an i18n key) while it
    /// runs, so a poll the user can see is never unreported.
    pub fn background<F, Fut>(
        &mut self,
        name: &str,
        reason: &str,
        wanted_by: &str,
        run: F,
    ) -> Result<(), ModError>
    where
        F: Fn(JobCtx) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.claim("job", name)?;
        let run: JobFn = Arc::new(move |ctx| Box::pin(run(ctx)));
        self.jobs.push(Job {
            name: name.into(),
            reason: reason.into(),
            wanted_by: wanted_by.into(),
            run,
        });
        Ok(())
    }

    /// The background jobs of this enable, for the daemon to run. Taken before [`ModCtx::finish`]:
    /// a job that is left behind would never run, so `finish` refuses it.
    pub fn take_jobs(&mut self) -> Vec<Job> {
        std::mem::take(&mut self.jobs)
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Document `mod.<id>` with its initial state, and the service that keeps it current.
    pub fn service<F, Fut>(&mut self, id: &str, initial: Value, run: F) -> Result<(), ModError>
    where
        F: Fn(Publish, Settings) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.claim("service", id)?;
        let run: ServiceFn = Arc::new(move |publish, settings| Box::pin(run(publish, settings)));
        self.regs.push(Registration::Service {
            id: id.into(),
            initial,
            run,
        });
        Ok(())
    }

    /// Action `id`; `label` is its i18n key.
    pub fn action<F, Fut>(&mut self, id: &str, label: &str, handler: F) -> Result<(), ModError>
    where
        F: Fn(Value) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Option<Value>, ActionError>> + Send + 'static,
    {
        self.claim("action", id)?;
        let handler: ActionFn = Arc::new(move |args| Box::pin(handler(args)));
        self.regs.push(Registration::Action {
            id: id.into(),
            label: label.into(),
            handler,
        });
        Ok(())
    }

    /// Island face `name` (declared as `island-face:<name>`, K28 (2)). The daemon registers it with
    /// the core arbiter when the enable succeeds and takes it off on disable. The mod's components
    /// are `qml/Face.qml` (compact) and `qml/FaceExpanded.qml` (expanded).
    pub fn face(&mut self, name: &str, spec: FaceSpec) -> Result<FaceHandle, ModError> {
        self.claim("island-face", name)?;
        self.regs.push(Registration::Face { name: name.into() });
        Ok(FaceHandle {
            hooks: self.hooks.clone(),
            name: name.into(),
            spec,
        })
    }

    /// Choice source `source` (declared as `choices:<source>`, K28 (3)). A setting with
    /// `choices_from = "<source>"` offers what `options` returns while the mod is enabled. Its
    /// values are inert (`settings.choice.unavailable`) once the mod is off.
    pub fn choices<F>(&mut self, source: &str, options: F) -> Result<ChoicesHandle, ModError>
    where
        F: Fn() -> Vec<Choice> + Send + Sync + 'static,
    {
        self.claim("choices", source)?;
        self.regs.push(Registration::Choices {
            source: source.into(),
            options: Arc::new(options),
        });
        Ok(ChoicesHandle {
            hooks: self.hooks.clone(),
            source: source.into(),
        })
    }

    /// A place the mod knows (declared as `location:<name>`, W92): the shell's `svc.location` carries what `read`
    /// returns while the mod is enabled and no place is set by hand (`location.manual`). `read` is called at enable,
    /// after each change of the mod's settings and after [`LocationHandle::changed`]; it must not block.
    pub fn location<F>(&mut self, name: &str, read: F) -> Result<LocationHandle, ModError>
    where
        F: Fn() -> Option<Location> + Send + Sync + 'static,
    {
        self.claim("location", name)?;
        self.regs.push(Registration::Location {
            name: name.into(),
            read: Arc::new(read),
        });
        Ok(LocationHandle {
            hooks: self.hooks.clone(),
            name: name.into(),
        })
    }

    /// State of the mod's own that a saved profile carries (declared as `profile:<name>`, K167): `capture` answers it
    /// when a profile is saved, `restore` gets it back when that profile is loaded (at once while the mod is on, else at
    /// the enable the load brings). Neither may block.
    pub fn profile<C, R>(&mut self, name: &str, capture: C, restore: R) -> Result<(), ModError>
    where
        C: Fn() -> Option<Value> + Send + Sync + 'static,
        R: Fn(Value) -> Result<(), String> + Send + Sync + 'static,
    {
        self.claim("profile", name)?;
        self.regs.push(Registration::Profile {
            name: name.into(),
            capture: Arc::new(capture),
            restore: Arc::new(restore),
        });
        Ok(())
    }

    /// Launcher provider `name` (declared as `launcher:<name>`, K150): see [`LauncherSpec`].
    pub fn launcher(&mut self, name: &str, spec: LauncherSpec) -> Result<(), ModError> {
        self.claim("launcher", name)?;
        self.regs.push(Registration::Launcher {
            name: name.into(),
            spec,
        });
        Ok(())
    }

    /// A handle on the mod's contribution to slot `name` (manifest `slot:<name>`; K28, row 72).
    pub fn slot(&mut self, name: &str) -> Result<SlotHandle, ModError> {
        self.claim("slot", name)?;
        Ok(SlotHandle {
            hooks: self.hooks.clone(),
            slot: name.into(),
        })
    }

    /// W103: ambient claim `name` (declared as `ambient:<name>`): what the shell's frame and bars show of the mod
    /// (docs/ux/time-and-weather.md). The daemon shows one claim of all mods at a time.
    pub fn ambient(&mut self, name: &str) -> Result<AmbientHandle, ModError> {
        self.claim("ambient", name)?;
        Ok(AmbientHandle {
            hooks: self.hooks.clone(),
            name: name.into(),
        })
    }

    /// W103: do-not-disturb hold `name` (declared as `quiet:<name>`): notifications wait while it is held.
    pub fn quiet(&mut self, name: &str) -> Result<QuietHandle, ModError> {
        self.claim("quiet", name)?;
        Ok(QuietHandle {
            hooks: self.hooks.clone(),
            name: name.into(),
        })
    }

    /// The registrations for the daemon to apply, or the first refused one. Jobs not taken with
    /// [`ModCtx::take_jobs`] refuse the enable: they would never run.
    pub fn finish(self) -> Result<Vec<Registration>, ModError> {
        if let Some(e) = self.refused.into_iter().next() {
            return Err(e);
        }
        if !self.jobs.is_empty() {
            return Err(ModError::Failed(
                "background jobs are taken with take_jobs before finish".into(),
            ));
        }
        if !self.hosts.is_empty() {
            return Err(ModError::Failed(
                "host processes are taken with take_hosts before finish".into(),
            ));
        }
        Ok(self.regs)
    }

    fn claim(&mut self, kind: &str, id: &str) -> Result<(), ModError> {
        let key = format!("{kind}:{id}");
        if !self.declares(kind, id) {
            return Err(self.refuse(ModError::NotDeclared(key)));
        }
        if !self.seen.insert(key.clone()) {
            return Err(self.refuse(ModError::Duplicate(key)));
        }
        Ok(())
    }

    fn refuse(&mut self, e: ModError) -> ModError {
        self.refused.push(e.clone());
        e
    }

    /// `kind:id` is declared exactly, or by a `kind:<prefix>.*` glob that covers `id`.
    fn declares(&self, kind: &str, id: &str) -> bool {
        self.provides.iter().any(|p| {
            let Some(pid) = p.strip_prefix(kind).and_then(|rest| rest.strip_prefix(':')) else {
                return false;
            };
            match pid.strip_suffix(".*") {
                Some(prefix) => id
                    .strip_prefix(prefix)
                    .is_some_and(|rest| rest.starts_with('.')),
                None => pid == id,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::Mutex;

    /// Records what the handles tell the daemon.
    #[derive(Default)]
    struct Record {
        calls: Mutex<Vec<String>>,
    }

    impl Hooks for Record {
        fn face(&self, face: &str, update: FaceUpdate) {
            self.calls
                .lock()
                .unwrap()
                .push(format!("face {face} {update:?}"));
        }

        fn choices_changed(&self, source: &str) {
            self.calls.lock().unwrap().push(format!("choices {source}"));
        }

        fn slot_reason(&self, slot: &str, reason: Option<&str>) {
            self.calls
                .lock()
                .unwrap()
                .push(format!("slot {slot} {reason:?}"));
        }

        fn ambient(&self, name: &str, claim: Option<Ambient>) {
            self.calls
                .lock()
                .unwrap()
                .push(format!("ambient {name} {claim:?}"));
        }

        fn quiet(&self, name: &str, hold: Option<QuietHold>) {
            self.calls
                .lock()
                .unwrap()
                .push(format!("quiet {name} {hold:?}"));
        }
    }

    fn ctx(provides: &[&str]) -> ModCtx {
        let provides: Vec<String> = provides.iter().map(|p| p.to_string()).collect();
        let (_, rx) = watch::channel(Values::new());
        ModCtx::new(&provides, Settings::new(rx), Arc::new(Record::default()))
    }

    /// A daemon's end for `follow` and `call`: one document it has, one action it answers.
    struct Uses {
        media: watch::Sender<Value>,
    }

    impl Hooks for Uses {
        fn face(&self, _: &str, _: FaceUpdate) {}
        fn choices_changed(&self, _: &str) {}
        fn follow(&self, doc: &str) -> watch::Receiver<Value> {
            if doc == "svc.media" {
                self.media.subscribe()
            } else {
                unavailable_feed()
            }
        }
        fn call(&self, action: &str, args: Value) -> BoxFuture<Result<Option<Value>, ActionError>> {
            let known = action == "terminal.run";
            Box::pin(async move {
                if known {
                    Ok(Some(args))
                } else {
                    Err(ActionError::Unavailable(USE_UNAVAILABLE.into()))
                }
            })
        }
    }

    fn uses_ctx(uses: &[&str]) -> (ModCtx, watch::Sender<Value>) {
        let (media, _) = watch::channel(json!({"available": true, "title": "a"}));
        let (_, rx) = watch::channel(Values::new());
        let uses: Vec<String> = uses.iter().map(|u| u.to_string()).collect();
        let hooks = Arc::new(Uses {
            media: media.clone(),
        });
        (
            ModCtx::new(&[], Settings::new(rx), hooks).with_uses(&uses),
            media,
        )
    }

    /// K154 step 5 (W91): a mod reads and calls what its manifest names in `uses`, and nothing else.
    #[test]
    fn an_undeclared_follow_or_call_refuses_the_enable() {
        let (mut c, _) = uses_ctx(&["doc:svc.media"]);
        assert_eq!(
            c.follow("svc.audio").unwrap_err(),
            ModError::NotUsed("doc:svc.audio".into())
        );
        assert_eq!(
            c.calls("terminal.run").unwrap_err(),
            ModError::NotUsed("action:terminal.run".into())
        );
        assert_eq!(
            ModError::NotUsed(String::new()).i18n_key(),
            "mods.error.not_used"
        );
        // The enable does not go through with a refused use.
        assert!(c.finish().is_err());
    }

    #[tokio::test]
    async fn a_declared_document_is_followed_and_a_declared_action_called() {
        let (mut c, media) =
            uses_ctx(&["doc:svc.media", "action:terminal.run?", "doc:mod.terminal?"]);
        let follow = c.follow("svc.media").unwrap();
        assert!(!follow.optional());
        let mut rx = follow.watch();
        assert_eq!(rx.borrow()["title"], "a");
        media
            .send(json!({"available": true, "title": "b"}))
            .unwrap();
        rx.changed().await.unwrap();
        assert_eq!(rx.borrow()["title"], "b");

        let run = c.calls("terminal.run").unwrap();
        assert!(run.optional());
        assert_eq!(
            run.call(json!({"cmd": "ls"})).await,
            Ok(Some(json!({"cmd": "ls"})))
        );

        // An optional use that is not there: the feed says so, and it is the mod's to handle.
        let term = c.follow("mod.terminal").unwrap();
        assert!(term.optional());
        assert_eq!(*term.watch().borrow(), unavailable());
        assert!(c.finish().is_ok());
    }

    /// K175: the reach is the capability's, and without a daemon behind it it reaches nothing.
    #[tokio::test]
    async fn a_reach_needs_the_automate_capability() {
        let (mut c, _) = uses_ctx(&[]);
        assert_eq!(
            c.reach().unwrap_err(),
            ModError::NotGranted(AUTOMATE.into())
        );
        assert!(c.finish().is_err());

        let (c, _) = uses_ctx(&[]);
        let mut c = c.with_capabilities(&[AUTOMATE.to_string()]);
        let reach = c.reach().unwrap();
        assert_eq!(*reach.follow("svc.media").borrow(), unavailable());
        assert!(reach.catalogue().is_empty());
        assert_eq!(
            reach.call("notify.dnd", json!({})).await,
            Err(ActionError::Unavailable(USE_UNAVAILABLE.into()))
        );
        assert_eq!(ReachClass::Ask.name(), "ask");
        assert!(c.finish().is_ok());
    }

    #[tokio::test]
    async fn hooks_without_a_daemon_answer_unavailable() {
        let (_, rx) = watch::channel(Values::new());
        let uses = vec![
            "doc:svc.media".to_string(),
            "action:notify.send".to_string(),
        ];
        let mut c =
            ModCtx::new(&[], Settings::new(rx), Arc::new(Record::default())).with_uses(&uses);
        assert_eq!(
            *c.follow("svc.media").unwrap().watch().borrow(),
            unavailable()
        );
        assert_eq!(
            c.calls("notify.send").unwrap().call(json!({})).await,
            Err(ActionError::Unavailable(USE_UNAVAILABLE.into()))
        );
    }

    #[test]
    fn actions_match_declared_ids_and_globs_only() {
        let mut c = ctx(&["action:hello.*", "action:quit"]);
        assert!(c.action("hello.ping", "l", noop_action).is_ok());
        assert!(c.action("quit", "l", noop_action).is_ok());
        assert_eq!(
            c.action("hello", "l", noop_action),
            Err(ModError::NotDeclared("action:hello".into()))
        );
        assert_eq!(
            c.action("hellox.ping", "l", noop_action),
            Err(ModError::NotDeclared("action:hellox.ping".into()))
        );
        assert_eq!(
            c.service("hello", Value::Null, |_, _| async {}),
            Err(ModError::NotDeclared("service:hello".into()))
        );
    }

    #[test]
    fn a_duplicate_or_ignored_refusal_fails_the_whole_enable() {
        let mut c = ctx(&["action:hello.*"]);
        c.action("hello.a", "l", noop_action).unwrap();
        assert_eq!(
            c.action("hello.a", "l", noop_action),
            Err(ModError::Duplicate("action:hello.a".into()))
        );
        // The mod ignores the error: finish still refuses.
        let _ = c.action("other.x", "l", noop_action);
        assert_eq!(
            c.finish().map(|_| ()),
            Err(ModError::Duplicate("action:hello.a".into()))
        );
        let mut c = ctx(&["action:hello.*"]);
        let _ = c.action("other.x", "l", noop_action);
        assert_eq!(
            c.finish().map(|_| ()),
            Err(ModError::NotDeclared("action:other.x".into()))
        );
    }

    #[test]
    fn faces_and_choice_sources_need_their_provide() {
        let spec = FaceSpec {
            transient: false,
            ttl_s: 0,
        };
        let mut c = ctx(&["island-face:weather", "choices:weather.units"]);
        assert!(c.face("weather", spec).is_ok());
        assert!(c.choices("weather.units", Vec::new).is_ok());
        assert_eq!(
            c.face("clock", spec).err(),
            Some(ModError::NotDeclared("island-face:clock".into()))
        );
        assert_eq!(
            c.choices("weather.other", Vec::new).err(),
            Some(ModError::NotDeclared("choices:weather.other".into()))
        );
        assert_eq!(
            c.face("weather", spec).err(),
            Some(ModError::Duplicate("island-face:weather".into()))
        );
        assert!(c.finish().is_err(), "a refused face fails the enable");
    }

    #[test]
    fn handles_raise_clear_and_ask_for_a_ttl_only_when_transient() {
        let rec = Arc::new(Record::default());
        let provides = ["island-face:a".to_string(), "island-face:b".to_string()];
        let (_, rx) = watch::channel(Values::new());
        let mut c = ModCtx::new(&provides, Settings::new(rx), rec.clone());
        let relevance = c
            .face(
                "a",
                FaceSpec {
                    transient: false,
                    ttl_s: 9,
                },
            )
            .unwrap();
        let osd = c
            .face(
                "b",
                FaceSpec {
                    transient: true,
                    ttl_s: 3,
                },
            )
            .unwrap();
        relevance.raise(40);
        relevance.clear();
        osd.raise(0);
        assert_eq!(
            rec.calls.lock().unwrap().as_slice(),
            [
                "face a Raise { relevance: 40, ttl: None }",
                "face a Clear",
                "face b Raise { relevance: 0, ttl: Some(3s) }",
            ]
        );
    }

    #[test]
    fn a_background_job_is_declared_taken_and_never_left_behind() {
        let mut c = ctx(&["job:tick"]);
        c.background("tick", "mods.running.tick", "on", |_| async {})
            .unwrap();
        assert!(
            matches!(c.finish(), Err(ModError::Failed(_))),
            "a job the daemon does not take refuses the enable"
        );

        let mut c = ctx(&["job:tick"]);
        assert_eq!(
            c.background("tock", "mods.running.tock", "on", |_| async {}),
            Err(ModError::NotDeclared("job:tock".into()))
        );
        assert!(matches!(c.finish(), Err(ModError::NotDeclared(_))));

        let mut c = ctx(&["job:tick"]);
        c.background("tick", "mods.running.tick", "on", |_| async {})
            .unwrap();
        assert_eq!(
            c.background("tick", "mods.running.tick", "on", |_| async {}),
            Err(ModError::Duplicate("job:tick".into()))
        );

        let mut c = ctx(&["job:tick"]);
        c.background("tick", "mods.running.tick", "on", |_| async {})
            .unwrap();
        let jobs = c.take_jobs();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].name, "tick");
        assert_eq!(jobs[0].wanted_by, "on");
        assert!(c.finish().unwrap().is_empty());
    }

    #[test]
    fn a_job_with_an_empty_wanted_by_has_no_gate() {
        let mut c = ctx(&["job:tick"]);
        c.background("tick", "mods.running.tick", "", |_| async {})
            .unwrap();
        let jobs = c.take_jobs();
        assert_eq!(jobs.len(), 1, "taken like a gated job");
        assert_eq!(jobs[0].wanted_by, "", "no setting gates it");
        assert!(c.finish().unwrap().is_empty());
    }

    #[test]
    fn set_active_reaches_the_sink_of_its_run() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        let (_, rx) = watch::channel(Values::new());
        let ctx = JobCtx::with_active(
            Settings::new(rx),
            Arc::new(move |active| sink.lock().unwrap().push(active)),
        );
        ctx.set_active(false);
        ctx.set_active(true);
        assert_eq!(*seen.lock().unwrap(), [false, true]);
        // A context with no daemon behind it takes the call and does nothing with it.
        let (_, rx) = watch::channel(Values::new());
        JobCtx::new(Settings::new(rx)).set_active(false);
    }

    #[test]
    fn choices_and_their_changes_reach_the_hooks() {
        let rec = Arc::new(Record::default());
        let provides = ["choices:demo.pick".to_string()];
        let (_, rx) = watch::channel(Values::new());
        let mut c = ModCtx::new(&provides, Settings::new(rx), rec.clone());
        let handle = c
            .choices("demo.pick", || {
                vec![
                    Choice::new("a", "A"),
                    Choice::new("b", "B").unavailable("demo.missing"),
                ]
            })
            .unwrap();
        handle.choices_changed();
        assert_eq!(rec.calls.lock().unwrap().as_slice(), ["choices demo.pick"]);
        let regs = c.finish().unwrap();
        let [Registration::Choices { options, .. }] = regs.as_slice() else {
            panic!("one choice source is registered");
        };
        let offered = options();
        assert!(offered[0].enabled);
        assert_eq!(offered[1].reason.as_deref(), Some("demo.missing"));
        assert!(!offered[1].enabled);
    }

    /// Row 72: a declared slot gives a handle whose reasons reach the hooks; an undeclared one is refused.
    #[test]
    fn a_slot_handle_reports_its_reason() {
        let rec = Arc::new(Record::default());
        let provides = ["slot:clock.expanded.aside".to_string()];
        let (_, rx) = watch::channel(Values::new());
        let mut c = ModCtx::new(&provides, Settings::new(rx), rec.clone());
        let slot = c.slot("clock.expanded.aside").unwrap();
        slot.set_reason(Some("demo.no_place"));
        slot.set_reason(None);
        assert_eq!(
            rec.calls.lock().unwrap().as_slice(),
            [
                "slot clock.expanded.aside Some(\"demo.no_place\")",
                "slot clock.expanded.aside None"
            ]
        );
        assert!(c.slot("quick.tiles").is_err(), "not declared");
    }

    #[test]
    fn ambient_and_quiet_handles_need_their_provide_and_reach_the_hooks() {
        let rec = Arc::new(Record::default());
        let provides = ["ambient:focus".to_string(), "quiet:focus".to_string()];
        let (_, rx) = watch::channel(Values::new());
        let mut c = ModCtx::new(&provides, Settings::new(rx), rec.clone());
        let amb = c.ambient("focus").unwrap();
        let quiet = c.quiet("focus").unwrap();
        amb.show(
            Ambient::new(AmbientLevel::Session, AmbientRole::Accent, "Focus")
                .span(10, 5)
                .icon("timer"),
        );
        amb.clear();
        quiet.hold("Focus", Some(99));
        quiet.release();
        let calls = rec.calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 4, "{calls:?}");
        assert!(
            calls[0].contains("end_ms: Some(11)"),
            "a span is at least a ms long: {}",
            calls[0]
        );
        assert_eq!(calls[1], "ambient focus None");
        assert!(calls[2].starts_with("quiet focus Some"));
        assert_eq!(calls[3], "quiet focus None");
        assert!(c.ambient("other").is_err(), "not declared");
        assert!(c.quiet("focus").is_err(), "once each");
        assert!(AmbientLevel::Alert > AmbientLevel::Session);
        assert!(AmbientLevel::Schedule > AmbientLevel::Sky);
    }

    /// Records what a host handle and a settings writer ask of the daemon.
    #[derive(Default)]
    struct HostRecord {
        calls: Mutex<Vec<String>>,
    }

    impl Hooks for HostRecord {
        fn face(&self, _: &str, _: FaceUpdate) {}

        fn choices_changed(&self, _: &str) {}

        fn host_start(&self, host: &str) {
            self.calls.lock().unwrap().push(format!("start {host}"));
        }

        fn host_stop(&self, host: &str) {
            self.calls.lock().unwrap().push(format!("stop {host}"));
        }

        fn set_setting(&self, key: &str, value: Value) -> Result<(), SettingsError> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("set {key} {value}"));
            Ok(())
        }
    }

    fn host_spec(binary: &str) -> HostSpec {
        HostSpec {
            binary: binary.into(),
            args: vec!["-p".into(), "{mod_dir}/host.qml".into()],
            env: BTreeMap::new(),
        }
    }

    #[test]
    fn a_host_needs_its_provide_and_its_exec_capability() {
        let (_, rx) = watch::channel(Values::new());
        let provides = ["host:web".to_string()];
        let caps = ["exec:qs-webengine".to_string()];
        let mut c = ModCtx::new(
            &provides,
            Settings::new(rx),
            Arc::new(HostRecord::default()),
        )
        .with_capabilities(&caps);
        assert!(c.host("web", host_spec("qs-webengine")).is_ok());
        assert_eq!(
            c.host("web", host_spec("qs-webengine")).err(),
            Some(ModError::Duplicate("host:web".into()))
        );
        assert_eq!(
            c.host("other", host_spec("qs-webengine")).err(),
            Some(ModError::NotDeclared("host:other".into()))
        );
        assert!(c.finish().is_err(), "a refused host fails the enable");

        // Declared, but the program is not granted by a capability: refused, and so is a path.
        for (binary, refused) in [
            ("xdg-open", "exec:xdg-open"),
            ("/usr/bin/qs-webengine", "exec:/usr/bin/qs-webengine"),
        ] {
            let (_, rx) = watch::channel(Values::new());
            let mut c = ModCtx::new(
                &provides,
                Settings::new(rx),
                Arc::new(HostRecord::default()),
            )
            .with_capabilities(&caps);
            assert_eq!(
                c.host("web", host_spec(binary)).err(),
                Some(ModError::NotGranted(refused.into()))
            );
        }
    }

    #[test]
    fn host_handles_reach_the_hooks_and_the_state_follows_the_daemon() {
        let rec = Arc::new(HostRecord::default());
        let provides = ["host:web".to_string()];
        let caps = ["exec:qs-webengine".to_string()];
        let (_, rx) = watch::channel(Values::new());
        let mut c = ModCtx::new(&provides, Settings::new(rx), rec.clone()).with_capabilities(&caps);
        let handle = c.host("web", host_spec("qs-webengine")).unwrap();
        assert_eq!(handle.name(), "web");
        assert_eq!(*handle.state().borrow(), HostState::Off);
        handle.start();
        handle.stop();

        let decls = c.take_hosts();
        let [decl] = decls.as_slice() else {
            panic!("one host is declared");
        };
        assert_eq!(decl.spec.args[1], "{mod_dir}/host.qml");
        assert!(
            c.finish().is_ok(),
            "a taken host does not refuse the enable"
        );
        // The daemon's end: the state it writes is what the handle's receiver sees.
        decl.state.send_replace(HostState::Ready);
        assert_eq!(*handle.state().borrow(), HostState::Ready);
        assert!(HostState::Ready.is_running());
        assert_eq!(HostState::Missing.reason(), Some("mods.host.missing"));
        assert_eq!(HostState::Ready.name(), "ready");

        assert_eq!(
            rec.calls.lock().unwrap().as_slice(),
            ["start web", "stop web"]
        );
    }

    #[tokio::test]
    async fn the_settings_writer_hands_the_key_to_the_hooks() {
        let rec = Arc::new(HostRecord::default());
        let (_, rx) = watch::channel(Values::new());
        let c = ModCtx::new(&[], Settings::new(rx), rec.clone());
        c.settings_writer()
            .set("view", json!("mobile"))
            .await
            .unwrap();
        assert_eq!(
            rec.calls.lock().unwrap().as_slice(),
            ["set view \"mobile\""]
        );

        // A `Hooks` with no config behind it refuses the write.
        let (_, rx) = watch::channel(Values::new());
        let silent = ModCtx::new(&[], Settings::new(rx), Arc::new(Record::default()));
        assert_eq!(
            silent.settings_writer().set("view", json!("mobile")).await,
            Err(SettingsError::Unavailable)
        );
        assert_eq!(
            SettingsError::Unknown("x".into()).i18n_key(),
            "mods.error.not_declared"
        );
    }

    #[test]
    fn nothing_is_forced_without_a_provenance_feed() {
        let (_, rx) = watch::channel(Values::new());
        assert_eq!(Settings::new(rx).forced_by("pinned"), None);
    }

    /// `changed` with a deadline: `Some(true)` on a change, `None` when nothing came within 5 s.
    async fn wait(s: &mut Settings) -> Option<bool> {
        tokio::time::timeout(Duration::from_secs(5), s.changed())
            .await
            .ok()
    }

    #[tokio::test]
    async fn forced_by_reads_the_feed_and_changed_wakes_on_provenance_too() {
        let (values, rx) = watch::channel(Values::new());
        let (forced, frx) = watch::channel(Forced::new());
        let mut settings = Settings::with_forced(rx, frx);
        assert_eq!(settings.forced_by("pinned"), None);

        // A forced source alone (the values unchanged) wakes `changed`, and the answer is the current one.
        forced
            .send(Forced::from([("pinned".to_string(), "nix".to_string())]))
            .unwrap();
        assert_eq!(wait(&mut settings).await, Some(true));
        assert_eq!(settings.forced_by("pinned").as_deref(), Some("nix"));
        assert_eq!(settings.forced_by("pins"), None);

        // A value change still wakes it.
        values
            .send(Values::from([("pinned".to_string(), json!(true))]))
            .unwrap();
        assert_eq!(wait(&mut settings).await, Some(true));
        assert_eq!(settings.get("pinned"), Some(json!(true)));

        // The provenance feed ends while the values live: nothing is forced any more, and `changed` waits for
        // the values rather than returning at once on the closed feed.
        drop(forced);
        assert!(
            tokio::time::timeout(Duration::from_millis(50), settings.changed())
                .await
                .is_err()
        );
        assert_eq!(settings.forced_by("pinned"), None);
        values
            .send(Values::from([("pinned".to_string(), json!(false))]))
            .unwrap();
        assert_eq!(wait(&mut settings).await, Some(true));

        // The mod is disabled: the values feed ends too, and `changed` says so.
        drop(values);
        assert!(!settings.changed().await);
    }

    async fn noop_action(_: Value) -> Result<Option<Value>, ActionError> {
        Ok(None)
    }
}
