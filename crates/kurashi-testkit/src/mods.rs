//! The native mods' behaviour tests (I626, I671; feature `mods`): a mod enabled the way the daemon enables it —
//! [`Enable`]: a `ModCtx` with the shipped manifest's provides, uses and capabilities, read by the daemon's own
//! validator — around a [`Shell`] that stands in for the daemon (the documents the mod follows, fed by the test; the
//! actions it calls and the settings it writes, recorded; its faces, slot reasons, ambient claims and quiet holds,
//! kept), and the [`Enabled`] mod reached as the daemon reaches it: its actions called, its documents read as a
//! subscriber sees them, its jobs started. [`fixture_shape`] holds a document to its golden fixture (rule 6).

use std::collections::BTreeMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kurashi_mod_api::{
    ActionError, ActionFn, Ambient, BoxFuture, ChoicesFn, FaceUpdate, Hooks, HostDecl, Job, JobCtx,
    LauncherRow, LocationFn, ModCtx, NativeMod, Publish, QuietHold, Registration, ServiceFn,
    Settings, SettingsError, Values,
};
use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::task::JoinHandle;

/// The checkout's root (the crates live two levels down).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Settings values from pairs.
pub fn values(pairs: &[(&str, Value)]) -> Values {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), v.clone()))
        .collect()
}

/// Lets the mod's jobs and services run until they wait: five seconds of tokio's time in quarter steps (a job may wait
/// some seconds for another mod's document to come; on a paused clock this costs nothing).
pub async fn settle() {
    for _ in 0..20 {
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

type Answer = Box<dyn Fn(&Shell, &Value) + Send + Sync>;

/// The daemon around a mod in its tests (a [`Hooks`]): see the module.
#[derive(Default)]
pub struct Shell {
    docs: Mutex<BTreeMap<String, watch::Sender<Value>>>,
    calls: Mutex<Vec<(String, Value)>>,
    answers: Mutex<BTreeMap<String, Answer>>,
    written: Mutex<Vec<(String, Value)>>,
    faces: Mutex<Vec<(String, FaceUpdate)>>,
    slots: Mutex<Vec<(String, Option<String>)>>,
    ambient: Mutex<Vec<(String, Option<Ambient>)>>,
    quiet: Mutex<Vec<(String, Option<QuietHold>)>>,
    places: Mutex<usize>,
}

impl Shell {
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    /// Document `doc`'s sender; one nobody set yet reads `{available: false}` (its mod is off).
    pub fn sender(&self, doc: &str) -> watch::Sender<Value> {
        self.docs
            .lock()
            .unwrap()
            .entry(doc.into())
            .or_insert_with(|| watch::channel(json!({"available": false})).0)
            .clone()
    }

    /// Document `doc` is now `data`.
    pub fn set(&self, doc: &str, data: Value) {
        self.sender(doc).send_replace(data);
    }

    pub fn get(&self, doc: &str) -> Value {
        self.sender(doc).borrow().clone()
    }

    /// How many feeds of `doc` are held now.
    pub fn followers(&self, doc: &str) -> usize {
        self.docs
            .lock()
            .unwrap()
            .get(doc)
            .map_or(0, watch::Sender::receiver_count)
    }

    /// A call of `action` runs `f` (which may set documents) before it answers.
    pub fn on(&self, action: &str, f: impl Fn(&Shell, &Value) + Send + Sync + 'static) {
        self.answers
            .lock()
            .unwrap()
            .insert(action.into(), Box::new(f));
    }

    /// The arguments of every call of `action`, oldest first.
    pub fn calls(&self, action: &str) -> Vec<Value> {
        let calls = self.calls.lock().unwrap();
        calls
            .iter()
            .filter(|(a, _)| a == action)
            .map(|(_, v)| v.clone())
            .collect()
    }

    /// Every value the mod wrote to its own setting `key`, oldest first.
    pub fn written(&self, key: &str) -> Vec<Value> {
        let written = self.written.lock().unwrap();
        written
            .iter()
            .filter(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .collect()
    }

    /// Every face update, oldest first.
    pub fn faces(&self) -> Vec<(String, FaceUpdate)> {
        self.faces.lock().unwrap().clone()
    }

    /// Whether the last face update raised a face.
    pub fn face_up(&self) -> bool {
        matches!(
            self.faces.lock().unwrap().last(),
            Some((_, FaceUpdate::Raise { .. }))
        )
    }

    /// Every slot reason asked, oldest first.
    pub fn slots(&self) -> Vec<(String, Option<String>)> {
        self.slots.lock().unwrap().clone()
    }

    /// Every ambient claim and its taking back (`None`), oldest first.
    pub fn ambients(&self) -> Vec<(String, Option<Ambient>)> {
        self.ambient.lock().unwrap().clone()
    }

    /// The ambient claim `name` holds now.
    pub fn claim(&self, name: &str) -> Option<Ambient> {
        last_of(&self.ambient, name)
    }

    /// The do-not-disturb hold `name` holds now.
    pub fn hold(&self, name: &str) -> Option<QuietHold> {
        last_of(&self.quiet, name)
    }

    /// How often the mod said a place it offers changed.
    pub fn places(&self) -> usize {
        *self.places.lock().unwrap()
    }
}

fn last_of<T: Clone>(log: &Mutex<Vec<(String, Option<T>)>>, name: &str) -> Option<T> {
    let log = log.lock().unwrap();
    log.iter()
        .rev()
        .find(|(n, _)| n == name)
        .and_then(|(_, v)| v.clone())
}

impl Hooks for Shell {
    fn face(&self, face: &str, update: FaceUpdate) {
        self.faces.lock().unwrap().push((face.into(), update));
    }
    fn choices_changed(&self, _source: &str) {}
    fn set_setting(&self, key: &str, value: Value) -> Result<(), SettingsError> {
        self.written.lock().unwrap().push((key.into(), value));
        Ok(())
    }
    fn slot_reason(&self, slot: &str, reason: Option<&str>) {
        self.slots
            .lock()
            .unwrap()
            .push((slot.into(), reason.map(str::to_owned)));
    }
    fn location_changed(&self, _name: &str) {
        *self.places.lock().unwrap() += 1;
    }
    fn ambient(&self, name: &str, claim: Option<Ambient>) {
        self.ambient.lock().unwrap().push((name.into(), claim));
    }
    fn quiet(&self, name: &str, hold: Option<QuietHold>) {
        self.quiet.lock().unwrap().push((name.into(), hold));
    }
    fn follow(&self, doc: &str) -> watch::Receiver<Value> {
        self.sender(doc).subscribe()
    }
    fn call(&self, action: &str, args: Value) -> BoxFuture<Result<Option<Value>, ActionError>> {
        self.calls
            .lock()
            .unwrap()
            .push((action.into(), args.clone()));
        if let Some(f) = self.answers.lock().unwrap().get(action) {
            f(self, &args);
        }
        Box::pin(async { Ok(None) })
    }
}

/// The shipped manifest of mod `id` (`mods/<id>/mod.toml`), as the daemon reads it.
pub fn manifest(id: &str) -> kurashi_mods::Manifest {
    let path = root().join("mods").join(id).join("mod.toml");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let daemon = semver::Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
    kurashi_mods::manifest::parse(id, &text, &daemon)
        .unwrap_or_else(|e| panic!("mods/{id}/mod.toml is valid: {e:?}"))
}

/// One enable of a mod, as the daemon does it (see the module). [`enable`] is the short form.
pub struct Enable {
    values: Values,
    shell: Arc<Shell>,
    start_jobs: bool,
}

impl Default for Enable {
    fn default() -> Self {
        Self::new()
    }
}

impl Enable {
    pub fn new() -> Self {
        Self {
            values: Values::new(),
            shell: Shell::new(),
            start_jobs: false,
        }
    }

    /// The mod's settings values at the enable.
    pub fn values(mut self, values: Values) -> Self {
        self.values = values;
        self
    }

    /// The shell the mod runs in (a test that sets documents before the enable).
    pub fn shell(mut self, shell: &Arc<Shell>) -> Self {
        self.shell = shell.clone();
        self
    }

    /// Starts every job the mod declares at once (otherwise [`Enabled::start_job`] starts one).
    pub fn start_jobs(mut self) -> Self {
        self.start_jobs = true;
        self
    }

    /// Enables `module`; a refused registration fails the test.
    pub fn run(self, module: &dyn NativeMod) -> Enabled {
        let m = manifest(module.id());
        let mut capabilities = m.capabilities.clone();
        capabilities.extend(m.hosts.iter().map(|h| format!("exec:{}", h.exec)));
        let (values, rx) = watch::channel(self.values);
        let settings = Settings::new(rx);
        let mut ctx = ModCtx::new(&m.ctx_provides(), settings.clone(), self.shell.clone())
            .with_uses(&m.contract.ctx_uses())
            .with_capabilities(&capabilities);
        module.enable(&mut ctx).expect("the mod enables");
        let jobs = ctx.take_jobs();
        let hosts = ctx.take_hosts();
        let regs = ctx
            .finish()
            .expect("every registration is declared in the manifest");
        let mut e = Enabled {
            regs,
            jobs,
            hosts,
            settings,
            values,
            shell: self.shell,
            tasks: Tasks::default(),
        };
        if self.start_jobs {
            for i in 0..e.jobs.len() {
                let task = e.start_job(i);
                e.tasks.0.push(task);
            }
        }
        e
    }
}

/// `module` enabled with `values` in a shell of its own.
pub fn enable(module: &dyn NativeMod, values: Values) -> Enabled {
    Enable::new().values(values).run(module)
}

/// A mod enabled: its registrations, its jobs (started or not), its settings feed (`values`: dropping it is the
/// disable) and the shell around it.
pub struct Enabled {
    pub regs: Vec<Registration>,
    pub jobs: Vec<Job>,
    pub hosts: Vec<HostDecl>,
    pub settings: Settings,
    pub values: watch::Sender<Values>,
    pub shell: Arc<Shell>,
    tasks: Tasks,
}

/// The jobs [`Enable::start_jobs`] started: they end with the [`Enabled`].
#[derive(Default)]
struct Tasks(Vec<JoinHandle<()>>);

impl Drop for Tasks {
    fn drop(&mut self) {
        for t in &self.0 {
            t.abort();
        }
    }
}

impl Enabled {
    /// The handler of action `id`.
    pub fn handler(&self, id: &str) -> ActionFn {
        Registration::action(&self.regs, id).unwrap_or_else(|| panic!("action {id} is registered"))
    }

    /// Calls action `id` with `args`, as the daemon does.
    pub async fn action(&self, id: &str, args: Value) -> Result<Option<Value>, ActionError> {
        self.handler(id)(args).await
    }

    /// The service of document `mod.<id>`.
    pub fn service(&self, id: &str) -> ServiceFn {
        Registration::service(&self.regs, id).unwrap_or_else(|| panic!("document {id} is served"))
    }

    /// The document `mod.<id>` before its service first published.
    pub fn initial(&self, id: &str) -> Value {
        self.regs
            .iter()
            .find_map(|r| match r {
                Registration::Service { id: i, initial, .. } if i == id => Some(initial.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("document {id} is served"))
    }

    /// A settings feed as the daemon gives a service or job at its start.
    pub fn feed(&self) -> Settings {
        Settings::new(self.values.subscribe())
    }

    /// The settings value `key` is now `value`.
    pub fn set(&self, key: &str, value: Value) {
        self.values.send_modify(|v| {
            v.insert(key.into(), value);
        });
    }

    /// A subscriber of document `mod.<id>`: its service runs (with [`Enabled::feed`]) while the subscriber is held.
    pub fn subscribe(&self, id: &str) -> Subscriber {
        self.subscribe_with(id, self.feed())
    }

    /// A subscriber of document `mod.<id>` whose service gets `settings`.
    pub fn subscribe_with(&self, id: &str, settings: Settings) -> Subscriber {
        let seen = Arc::new(watch::Sender::new(Vec::new()));
        let into = seen.clone();
        let publish: Publish = Arc::new(move |v| into.send_modify(|all| all.push(v)));
        Subscriber {
            task: tokio::spawn(self.service(id)(publish, settings)),
            seen,
        }
    }

    /// Document `mod.<id>` as a subscriber sees it after [`settle`]: its service runs, its last publish is read.
    pub async fn doc(&self, id: &str) -> Value {
        self.doc_after(id, settle()).await
    }

    /// Document `mod.<id>` as a subscriber sees it once `wait` is over.
    pub async fn doc_after(&self, id: &str, wait: impl Future<Output = ()>) -> Value {
        let sub = self.subscribe_with(id, self.settings.clone());
        wait.await;
        let doc = sub.last();
        assert_ne!(
            doc,
            Value::Null,
            "the service of {id} published its document"
        );
        doc
    }

    /// Starts job `i` the way the daemon does, with a sink for "has work" that does nothing.
    pub fn start_job(&self, i: usize) -> JoinHandle<()> {
        self.start_job_with(i, Arc::new(|_| {}))
    }

    /// Starts job `i` with `active` as its "has work" sink.
    pub fn start_job_with(&self, i: usize, active: kurashi_mod_api::ActiveFn) -> JoinHandle<()> {
        let ctx = JobCtx::with_active(self.feed(), active);
        tokio::spawn((self.jobs[i].run)(ctx))
    }

    /// The rows the mod's launcher provider answers `query` with.
    pub fn launcher(&self, query: &str) -> Vec<LauncherRow> {
        self.regs
            .iter()
            .find_map(|r| match r {
                Registration::Launcher { spec, .. } => Some((spec.query)(query)),
                _ => None,
            })
            .expect("a launcher provider is registered")
    }

    /// The function the daemon asks for the place the mod offers.
    pub fn location(&self) -> LocationFn {
        self.regs
            .iter()
            .find_map(|r| match r {
                Registration::Location { read, .. } => Some(read.clone()),
                _ => None,
            })
            .expect("a place is offered")
    }

    /// The options of the mod's choice source.
    pub fn choices(&self) -> ChoicesFn {
        self.regs
            .iter()
            .find_map(|r| match r {
                Registration::Choices { options, .. } => Some(options.clone()),
                _ => None,
            })
            .expect("a choice source is registered")
    }

    /// The ids of every action registered.
    pub fn actions(&self) -> Vec<String> {
        self.regs
            .iter()
            .filter_map(|r| match r {
                Registration::Action { id, .. } => Some(id.clone()),
                _ => None,
            })
            .collect()
    }
}

/// A subscriber of a mod's document ([`Enabled::subscribe`]): every publish, kept; the service ends when it is dropped.
pub struct Subscriber {
    seen: Arc<watch::Sender<Vec<Value>>>,
    task: JoinHandle<()>,
}

impl Drop for Subscriber {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Subscriber {
    /// The document as last published (`null` before the first publish).
    pub fn last(&self) -> Value {
        self.seen.borrow().last().cloned().unwrap_or(Value::Null)
    }

    /// Every publish, oldest first.
    pub fn all(&self) -> Vec<Value> {
        self.seen.borrow().clone()
    }

    /// How often the service published.
    pub fn count(&self) -> usize {
        self.seen.borrow().len()
    }

    /// Whether the service ends within `d`, without a panic (as it does when its settings feed ends: the mod is
    /// disabled).
    pub async fn ends_within(mut self, d: Duration) -> bool {
        matches!(tokio::time::timeout(d, &mut self.task).await, Ok(Ok(())))
    }

    /// Waits until the last published document satisfies `ok` (five seconds at most), and returns it.
    pub async fn until(&self, what: &str, ok: impl Fn(&Value) -> bool) -> Value {
        let mut rx = self.seen.subscribe();
        let found = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if let Some(v) = rx.borrow_and_update().last().filter(|v| ok(v)) {
                    return v.clone();
                }
                if rx.changed().await.is_err() {
                    std::future::pending::<()>().await;
                }
            }
        })
        .await;
        found.unwrap_or_else(|_| panic!("{what}: last document {:#}", self.last()))
    }
}

/// The key paths of `fixture` that `doc` lacks, at every level (an array: its first element against the document's
/// first), sorted.
pub fn lacks(fixture: &Value, doc: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let mut todo = vec![(String::new(), fixture, doc)];
    while let Some((at, f, d)) = todo.pop() {
        if let (Some(fo), Some(dobj)) = (f.as_object(), d.as_object()) {
            for (k, fv) in fo {
                let here = format!("{at}.{k}");
                match dobj.get(k) {
                    None => out.push(here),
                    Some(dv) => todo.push((here, fv, dv)),
                }
            }
        } else if let (Some(fa), Some(da)) = (f.as_array(), d.as_array())
            && let (Some(f0), Some(d0)) = (fa.first(), da.first())
        {
            todo.push((format!("{at}[0]"), f0, d0));
        }
    }
    out.sort();
    out
}

/// Rule 6: document `doc`'s `data` keeps the shape of its golden fixture `fixtures/ipc/server/<file>` — every key the
/// fixture has, the document has. A changed shape is a contract change: with `KURASHI_WRITE_FIXTURES` set the fixture
/// is written anew from `data` instead.
pub fn fixture_shape(file: &str, doc: &str, data: &Value) {
    let path = root().join("fixtures/ipc/server").join(file);
    if std::env::var_os("KURASHI_WRITE_FIXTURES").is_some() {
        let snap = json!({"t": "snap", "id": "s1", "doc": doc, "rev": 1, "data": data});
        std::fs::write(&path, serde_json::to_string(&snap).unwrap() + "\n").unwrap();
        return;
    }
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(fixture["doc"], doc, "{file} is the fixture of {doc}");
    let out = lacks(&fixture["data"], data);
    assert!(out.is_empty(), "{file}: the document lacks {out:?}");
}
