//! The timer mod as the daemon drives it (K73): the enable registers what the manifest lists, the actions run, the deadline
//! job ends timers with no view open, its notice buttons come back as signals, and a restart announces what passed.
//! Time is paused: the job's sleeps and the clock the mod reads advance together.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kurashi_mod_api::{
    ActionError, Ambient, AmbientLevel, AmbientRole, FaceUpdate, Hooks, Job, JobCtx, ModCtx,
    NativeMod, QuietHold, Registration, Settings, Values,
};
use kurashi_mod_timer::notify::Recorder as Server;
use kurashi_mod_timer::shared::Clock;
use kurashi_mod_timer::texts::Texts;
use kurashi_mod_timer::{TimerMod, store};
use serde_json::{Value, json};
use tokio::sync::watch;

/// Wall-clock milliseconds: a base, plus the paused tokio time, plus a skew the test adds while "the daemon is down".
#[derive(Clone)]
struct Wall {
    base: u64,
    start: tokio::time::Instant,
    skew: Arc<AtomicU64>,
}

impl Wall {
    fn new(base: u64) -> Self {
        Self {
            base,
            start: tokio::time::Instant::now(),
            skew: Arc::new(AtomicU64::new(0)),
        }
    }

    fn now(&self) -> u64 {
        self.base + self.skew.load(Ordering::SeqCst) + self.start.elapsed().as_millis() as u64
    }

    fn clock(&self) -> Clock {
        let me = self.clone();
        Arc::new(move || me.now())
    }

    fn down_for(&self, ms: u64) {
        self.skew.fetch_add(ms, Ordering::SeqCst);
    }
}

#[derive(Default)]
struct Faces {
    updates: Mutex<Vec<FaceUpdate>>,
    /// W103: the last ambient claim of each name, and the last hold of each name.
    ambient: Mutex<std::collections::BTreeMap<String, Option<Ambient>>>,
    quiet: Mutex<std::collections::BTreeMap<String, Option<QuietHold>>>,
}

impl Hooks for Faces {
    fn face(&self, _face: &str, update: FaceUpdate) {
        self.updates.lock().unwrap().push(update);
    }

    fn choices_changed(&self, _source: &str) {}

    fn ambient(&self, name: &str, claim: Option<Ambient>) {
        self.ambient.lock().unwrap().insert(name.into(), claim);
    }

    fn quiet(&self, name: &str, hold: Option<QuietHold>) {
        self.quiet.lock().unwrap().insert(name.into(), hold);
    }
}

impl Faces {
    fn claim(&self, name: &str) -> Option<Ambient> {
        self.ambient.lock().unwrap().get(name).cloned().flatten()
    }

    fn hold(&self, name: &str) -> Option<QuietHold> {
        self.quiet.lock().unwrap().get(name).cloned().flatten()
    }
}

/// One enable of the mod, as the daemon does it: the registrations, the job, and the settings feed (kept alive: its
/// sender ending is the mod's disable).
struct Enabled {
    regs: Vec<Registration>,
    job: Option<Job>,
    settings: Settings,
    _feed: watch::Sender<Values>,
    faces: Arc<Faces>,
}

impl Enabled {
    fn action(&self, id: &str, args: Value) -> Result<Option<Value>, ActionError> {
        let handler = Registration::action(&self.regs, id)
            .unwrap_or_else(|| panic!("action {id} is registered"));
        futures_block_on(handler(args))
    }

    /// The document as a view sees it now: the registered service runs (as it does while a view subscribes) and its
    /// last publish is read. The first publish comes at once; the test lets the service run before it reads.
    async fn document(&self) -> Value {
        let run = Registration::service(&self.regs, "timer").expect("the document is registered");
        let last = Arc::new(Mutex::new(Value::Null));
        let slot = last.clone();
        let publish: kurashi_mod_api::Publish = Arc::new(move |v| *slot.lock().unwrap() = v);
        let task = tokio::spawn(run(publish, self.settings.clone()));
        tokio::time::sleep(Duration::from_millis(1)).await;
        task.abort();
        let doc = last.lock().unwrap().clone();
        assert_ne!(doc, Value::Null, "the service published its document");
        doc
    }

    /// Starts the deadline job the way the daemon does: its own settings feed and a sink for "has work".
    fn start_job(&self, active: Arc<Mutex<Option<bool>>>) -> tokio::task::JoinHandle<()> {
        let job = self.job.as_ref().expect("the job is declared");
        let sink = Arc::new(move |on: bool| *active.lock().unwrap() = Some(on));
        let ctx = JobCtx::with_active(self.settings.clone(), sink);
        tokio::spawn((job.run)(ctx))
    }
}

fn futures_block_on<T>(fut: impl std::future::Future<Output = T>) -> T {
    // The actions do no I/O: a noop waker and one poll resolve them.
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};
    let mut fut = pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    match fut.as_mut().poll(&mut cx) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("an action that does no I/O is ready at once"),
    }
}

fn settings() -> Values {
    let mut v = Values::new();
    v.insert("presets".into(), json!("5,10,25"));
    v.insert("focus_minutes".into(), json!(25));
    v.insert("short_break_minutes".into(), json!(5));
    v.insert("long_break_minutes".into(), json!(15));
    v.insert("rounds".into(), json!(4));
    v.insert("auto_advance".into(), json!(true));
    v.insert("sound".into(), json!(true));
    v
}

fn enable(module: &TimerMod, values: Values) -> Enabled {
    let (feed, rx) = watch::channel(values);
    let settings = Settings::new(rx);
    let faces = Arc::new(Faces::default());
    let provides: Vec<String> = [
        "service:timer",
        "action:timer.*",
        "job:deadline",
        "island-face:timer",
        "ambient:session",
        "ambient:day",
        "quiet:focus",
    ]
    .map(String::from)
    .to_vec();
    let mut ctx = ModCtx::new(&provides, settings.clone(), faces.clone());
    module.enable(&mut ctx).expect("the mod enables");
    let jobs = ctx.take_jobs();
    let regs = ctx.finish().expect("nothing is left behind");
    Enabled {
        regs,
        job: jobs.into_iter().next(),
        settings,
        _feed: feed,
        faces,
    }
}

fn module(path: &std::path::Path, wall: &Wall, server: &Arc<Server>) -> TimerMod {
    TimerMod::with(
        path.to_path_buf(),
        wall.clock(),
        server.clone(),
        Texts::load(
            &kurashi_mod_timer::texts::i18n_root(),
            "en",
            kurashi_mod_timer::texts::FILE,
        ),
    )
}

const T0: u64 = 1_800_000_000_000;
const MIN: u64 = 60_000;

#[tokio::test(start_paused = true)]
async fn a_focus_holds_quiet_fills_the_edge_flashes_at_its_end_and_counts_in_the_stats() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("timer.json");
    let wall = Wall::new(T0);
    let server = Arc::new(Server::default());
    let e = enable(&module(&path, &wall, &server), settings());
    let active = Arc::new(Mutex::new(None));
    let _job = e.start_job(active.clone());

    e.action("timer.focus", json!({"minutes": 10, "label": "Report"}))
        .unwrap();
    let hold = e.faces.hold("focus").expect("a focus holds do-not-disturb");
    assert_eq!(hold.label, "Focus · Report");
    assert_eq!(hold.until_ms, Some(T0 + 10 * MIN));
    let edge = e.faces.claim("session").expect("the edge shows the focus");
    assert_eq!(edge.level, AmbientLevel::Session);
    assert_eq!(edge.role, AmbientRole::Accent);
    assert_eq!(
        (edge.start_ms, edge.end_ms),
        (Some(T0), Some(T0 + 10 * MIN))
    );
    assert_eq!(
        e.document().await["quiet"],
        true,
        "the panel says notifications are held"
    );

    tokio::time::sleep(Duration::from_secs(10 * 60 + 1)).await;
    assert!(
        e.faces.hold("focus").is_none(),
        "the end lets notifications through"
    );
    let end = e.faces.claim("session").expect("the end flashes the edge");
    assert_eq!(end.level, AmbientLevel::Alert);
    assert!(end.pulse);
    assert_eq!(server.shown()[0].body, "Focus done · 10 min");
    let doc = e.document().await;
    assert_eq!(
        doc["stats"]["today"]["sessions"], 1,
        "a focus that ran out counts"
    );
    assert_eq!(doc["stats"]["today"]["focus_ms"], 10 * MIN);
    assert_eq!(doc["stats"]["intents"][0]["label"], "Report");

    // The end face goes down: nothing runs, the edge is clear.
    tokio::time::sleep(Duration::from_secs(13)).await;
    assert!(
        e.faces.claim("session").is_none(),
        "nothing runs: the edge is clear"
    );

    // A pomodoro's break holds nothing; stop clears it all.
    let p = e
        .action("timer.pomodoro.start", json!({"label": "Report"}))
        .unwrap()
        .unwrap();
    assert!(e.faces.hold("focus").is_some());
    e.action("timer.skip", json!({"id": p["id"]})).unwrap();
    assert!(
        e.faces.hold("focus").is_none(),
        "a break lets notifications through"
    );
    assert_eq!(
        e.faces.claim("session").unwrap().role,
        AmbientRole::Tertiary
    );
    e.action("timer.stop", json!({"id": p["id"]})).unwrap();
    assert!(e.faces.claim("session").is_none());
}

#[tokio::test(start_paused = true)]
async fn the_ambient_setting_keeps_the_edge_clear_and_the_quiet_setting_the_notifications_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("timer.json");
    let wall = Wall::new(T0);
    let server = Arc::new(Server::default());
    let mut values = settings();
    values.insert("ambient".into(), json!(false));
    values.insert("focus_quiet".into(), json!(false));
    let e = enable(&module(&path, &wall, &server), values);
    e.action("timer.focus", json!({"minutes": 5})).unwrap();
    assert!(e.faces.claim("session").is_none());
    assert!(e.faces.hold("focus").is_none());
    assert_eq!(
        e.action("timer.focus", json!({"until_ms": T0 + 30_000})),
        Err(ActionError::Invalid("mod-timer.error.duration".into())),
        "a focus lasts a minute at least"
    );
}

#[tokio::test(start_paused = true)]
async fn a_countdown_ends_with_no_view_open_and_its_plus_one_button_runs_it_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("timer.json");
    let wall = Wall::new(T0);
    let server = Arc::new(Server::default());
    let e = enable(&module(&path, &wall, &server), settings());
    let active = Arc::new(Mutex::new(None));
    let _job = e.start_job(active.clone());

    let started = e
        .action("timer.start", json!({"seconds": 60, "label": "tea"}))
        .unwrap()
        .unwrap();
    assert_eq!(started["id"], 1);
    tokio::time::sleep(Duration::from_secs(59)).await;
    assert!(
        server.shown().is_empty(),
        "not yet: nothing announced before the end"
    );
    assert_eq!(
        *active.lock().unwrap(),
        Some(true),
        "the job has work while a timer runs"
    );
    assert!(
        e.faces
            .updates
            .lock()
            .unwrap()
            .contains(&FaceUpdate::Raise {
                relevance: 40,
                ttl: None
            }),
        "the live face is up while it runs"
    );

    tokio::time::sleep(Duration::from_secs(2)).await;
    let shown = server.shown();
    assert_eq!(shown.len(), 1, "one notice for the end, with no view open");
    assert_eq!(shown[0].summary, "tea");
    assert_eq!(shown[0].body, "Time is up");
    assert_eq!(
        shown[0].actions,
        vec![
            ("add".to_owned(), "+1 min".to_owned()),
            ("stop".to_owned(), "Stop".to_owned())
        ]
    );
    assert!(shown[0].sound, "the sound setting reaches the notice");
    assert!(
        e.faces
            .updates
            .lock()
            .unwrap()
            .contains(&FaceUpdate::Raise {
                relevance: 90,
                ttl: None
            }),
        "the end face is raised over the live one"
    );
    assert_eq!(
        *active.lock().unwrap(),
        Some(false),
        "nothing runs: the job has no work"
    );

    // The user presses "+1 min" on the notice: the same timer runs one more minute, and its end is announced again.
    server.press(1, "add");
    tokio::time::sleep(Duration::from_secs(61)).await;
    assert_eq!(
        server.shown().len(),
        2,
        "the second run ends and is announced"
    );
    assert_eq!(server.shown()[1].body, "Time is up");

    // The state on disk is what the daemon knows: the timer is ended, and nothing is pending.
    let saved = store::load(&path);
    assert_eq!(saved.timers.len(), 1);
    assert!(!saved.timers[0].pending_end);
}

#[tokio::test(start_paused = true)]
async fn a_pomodoro_moves_on_by_itself_and_says_so_when_the_break_starts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("timer.json");
    let wall = Wall::new(T0);
    let server = Arc::new(Server::default());
    let e = enable(&module(&path, &wall, &server), settings());
    let _job = e.start_job(Arc::new(Mutex::new(None)));

    e.action("timer.pomodoro.start", json!({})).unwrap();
    tokio::time::sleep(Duration::from_secs(25 * 60 + 1)).await;
    let shown = server.shown();
    assert_eq!(shown.len(), 1, "the focus ended: one notice");
    assert_eq!(shown[0].summary, "Pomodoro");
    assert_eq!(shown[0].body, "Short break · 5 min");
    let keys: Vec<&str> = shown[0].actions.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        keys,
        vec!["add", "stop", "skip"],
        "+1 min, Stop, Next phase"
    );

    let doc = e.document().await;
    assert_eq!(
        doc["timers"][0]["state"], "running",
        "the break runs on its own"
    );
    assert_eq!(doc["timers"][0]["phase"], "short_break");

    // Next phase skips the rest of the break: a focus round 2 starts now.
    let id = doc["timers"][0]["id"].as_u64().unwrap();
    server.press(1, "skip");
    tokio::time::sleep(Duration::from_millis(10)).await;
    let doc = e.document().await;
    assert_eq!(doc["timers"][0]["id"], id);
    assert_eq!(doc["timers"][0]["phase"], "focus");
    assert_eq!(doc["timers"][0]["round"], 2);
}

#[tokio::test(start_paused = true)]
async fn an_end_during_a_daemon_restart_is_announced_once_on_start_with_its_time() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("timer.json");
    let wall = Wall::new(T0);
    let server = Arc::new(Server::default());
    {
        let e = enable(&module(&path, &wall, &server), settings());
        e.action("timer.start", json!({"minutes": 3, "label": "tea"}))
            .unwrap();
    }
    // The daemon is down for ten minutes; the timer ran out meanwhile.
    wall.down_for(10 * MIN);
    let e = enable(&module(&path, &wall, &server), settings());
    let _job = e.start_job(Arc::new(Mutex::new(None)));
    tokio::time::sleep(Duration::from_millis(10)).await;
    let shown = server.shown();
    assert_eq!(
        shown.len(),
        1,
        "the end that passed while down is announced on start"
    );
    assert!(
        shown[0].body.starts_with("Ended at "),
        "a late end says when it ended: {}",
        shown[0].body
    );
    assert_eq!(shown[0].summary, "tea");

    // The next start finds nothing pending: no second notice for the same end.
    let e = enable(&module(&path, &wall, &server), settings());
    let _job = e.start_job(Arc::new(Mutex::new(None)));
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert_eq!(server.shown().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn an_idle_mod_has_no_deadline_and_a_stopped_timer_is_not_announced() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("timer.json");
    let wall = Wall::new(T0);
    let server = Arc::new(Server::default());
    let e = enable(&module(&path, &wall, &server), settings());
    let active = Arc::new(Mutex::new(None));
    let _job = e.start_job(active.clone());
    tokio::time::sleep(Duration::from_secs(3600)).await;
    assert!(
        server.shown().is_empty(),
        "idle: nothing ends, nothing is shown"
    );
    assert_eq!(
        *active.lock().unwrap(),
        Some(false),
        "idle: the job lists no running work"
    );

    e.action("timer.start", json!({"seconds": 90})).unwrap();
    e.action("timer.stop", json!({"id": 1})).unwrap();
    tokio::time::sleep(Duration::from_secs(120)).await;
    assert!(server.shown().is_empty(), "a stopped timer never ends");
}

#[tokio::test(start_paused = true)]
async fn a_running_timer_is_kept_across_an_enable_and_no_switch_is_offered() {
    // Row 500 (done): the deadline has no gate, so there is no setting that would stop timers from ending.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("timer.json");
    let wall = Wall::new(T0);
    let server = Arc::new(Server::default());
    let on = enable(&module(&path, &wall, &server), settings());
    on.action("timer.start", json!({"seconds": 30})).unwrap();
    let again = enable(&module(&path, &wall, &server), settings());
    let doc = again.document().await;
    assert_eq!(
        doc["timers"].as_array().unwrap().len(),
        1,
        "the state is kept"
    );
    assert!(
        doc.get("background").is_none(),
        "the document carries no switch"
    );
}

#[tokio::test(start_paused = true)]
async fn pause_and_resume_survive_a_restart_with_the_time_that_was_left() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("timer.json");
    let wall = Wall::new(T0);
    let server = Arc::new(Server::default());
    {
        let e = enable(&module(&path, &wall, &server), settings());
        e.action("timer.start", json!({"minutes": 10})).unwrap();
        tokio::time::sleep(Duration::from_secs(4 * 60)).await;
        e.action("timer.pause", json!({"id": 1})).unwrap();
    }
    wall.down_for(60 * MIN);
    let e = enable(&module(&path, &wall, &server), settings());
    let doc = e.document().await;
    assert_eq!(
        doc["timers"][0]["state"], "paused",
        "a paused timer does not run down while down"
    );
    assert_eq!(doc["timers"][0]["remaining_ms"], 6 * MIN);
    assert!(server.shown().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_notice_stays_actionable_after_its_toast_expires() {
    // The toast expires (NotificationClosed) while the centre still holds the notice: its +1 min button must still run the
    // timer, as the server answers the press from its history (sandbox test, washi light).
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("timer.json");
    let wall = Wall::new(T0);
    let server = Arc::new(Server::default());
    let e = enable(&module(&path, &wall, &server), settings());
    let _job = e.start_job(Arc::new(Mutex::new(None)));
    e.action("timer.start", json!({"seconds": 60, "label": "eggs"}))
        .unwrap();
    tokio::time::sleep(Duration::from_secs(61)).await;
    assert_eq!(server.shown().len(), 1, "the end is announced");

    server.close(1);
    tokio::time::sleep(Duration::from_secs(10)).await;
    server.press(1, "add");
    tokio::time::sleep(Duration::from_millis(10)).await;

    let saved = store::load(&path);
    assert!(
        matches!(
            saved.timers[0].status,
            kurashi_mod_timer::model::Status::Running { .. }
        ),
        "the +1 min button ran the timer again after its toast expired: {:?}",
        saved.timers[0].status
    );
}
