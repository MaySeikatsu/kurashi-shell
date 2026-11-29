//! The mod through the registrations the daemon applies (K26): nothing samples without a subscriber, the
//! watch fires every 10 s and only while on, the face is raised and cleared with the trouble, pause stops
//! everything, and the process actions refuse what they must. Time is tokio's paused clock; the signaller
//! records instead of signalling, so no real process is touched.

use crate::procs::Row;
use crate::roots::Roots;
use crate::shell::Me;
use crate::sysmon::{Cfg, Sig, Signaller, Sysmon, end_process};
use kurashi_mod_api::{
    ActionError, ActionFn, FaceUpdate, Hooks, JobCtx, ModCtx, NativeMod, Publish, Registration,
    ServiceFn, Settings, Values,
};
use serde_json::{Value, json};
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::Instant;

/// What the manifest of `mods/sysmon` provides.
const PROVIDES: [&str; 10] = [
    "service:sysmon",
    "service:sysmon.procs",
    "service:sysmon.trouble",
    "ambient:trouble",
    "job:alerts",
    "widget:sysmon",
    "panel:sysmon",
    "island-face:sysmon",
    "action:sysmon.*",
    "job:watch",
];

#[derive(Default)]
struct Rec {
    calls: Mutex<Vec<String>>,
    ambient: Mutex<Vec<String>>,
}

impl Rec {
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn ambient_calls(&self) -> Vec<String> {
        self.ambient.lock().unwrap().clone()
    }
}

impl Hooks for Rec {
    fn face(&self, face: &str, update: FaceUpdate) {
        let what = match update {
            FaceUpdate::Raise { relevance, .. } => format!("raise {relevance}"),
            FaceUpdate::Clear => "clear".to_string(),
        };
        self.calls.lock().unwrap().push(format!("{face} {what}"));
    }

    fn choices_changed(&self, _source: &str) {}

    fn ambient(&self, name: &str, claim: Option<kurashi_mod_api::Ambient>) {
        let what = match claim {
            Some(c) => format!("{name} {} {} {}", c.level.key(), c.role.key(), c.label),
            None => format!("{name} clear"),
        };
        self.ambient.lock().unwrap().push(what);
    }
}

/// One enable of the mod: its registrations, the settings feed and what its documents published.
struct Enabled {
    summary: ServiceFn,
    procs: ServiceFn,
    actions: Vec<(String, ActionFn)>,
    settings: watch::Sender<Values>,
    rec: Arc<Rec>,
    summary_docs: Arc<Mutex<Vec<Value>>>,
    procs_docs: Arc<Mutex<Vec<Value>>>,
}

/// Calls one of the mod's actions the way the hub does.
async fn act(e: &Enabled, id: &str, args: Value) -> Result<Option<Value>, ActionError> {
    let handler: &ActionFn = &e.actions.iter().find(|(a, _)| a == id).unwrap().1;
    (handler.as_ref())(args).await
}

fn enable(sys: &Sysmon, values: Values) -> Enabled {
    let (settings, rx) = watch::channel(values);
    let rec = Arc::new(Rec::default());
    let provides: Vec<String> = PROVIDES.iter().map(|p| p.to_string()).collect();
    let uses = [
        "doc:config".to_string(),
        "doc:runtime.ui".to_string(),
        "action:mod.panel.open".to_string(),
    ];
    let mut ctx = ModCtx::new(&provides, Settings::new(rx.clone()), rec.clone()).with_uses(&uses);
    sys.enable(&mut ctx).unwrap();
    // The daemon starts the watch job while its setting wants it. The harness starts it on every
    // enable instead: the watch idles while `watch` is off, and the watch tests check that it does.
    for job in ctx.take_jobs() {
        tokio::spawn((job.run)(JobCtx::new(Settings::new(rx.clone()))));
    }
    let mut summary = None;
    let mut procs = None;
    let mut actions = Vec::new();
    for r in ctx.finish().unwrap() {
        match r {
            Registration::Service { id, run, .. } if id == "sysmon" => summary = Some(run),
            Registration::Service { id, run, .. } if id == "sysmon.procs" => procs = Some(run),
            Registration::Action { id, handler, .. } => actions.push((id, handler)),
            _ => {}
        }
    }
    Enabled {
        summary: summary.expect("summary service"),
        procs: procs.expect("procs service"),
        actions,
        settings,
        rec,
        summary_docs: Arc::default(),
        procs_docs: Arc::default(),
    }
}

/// Runs a service the way the hub does while it has a subscriber; aborting it is the last unsubscribe.
fn subscribe(
    run: &ServiceFn,
    docs: &Arc<Mutex<Vec<Value>>>,
    settings: &watch::Sender<Values>,
) -> JoinHandle<()> {
    let docs = docs.clone();
    let publish: Publish = Arc::new(move |v| docs.lock().unwrap().push(v));
    tokio::spawn(run(publish, Settings::new(settings.subscribe())))
}

fn values(pairs: &[(&str, Value)]) -> Values {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A fixture machine: `/proc` with the files the summary reads, uid 1000 for the daemon.
struct Machine {
    _dir: tempfile::TempDir,
    roots: Roots,
}

fn machine() -> Machine {
    let dir = tempfile::tempdir().unwrap();
    let proc = dir.path().join("proc");
    write(
        &proc.join("stat"),
        "cpu 0 0 0 0 0 0 0 0\ncpu0 0 0 0 0 0 0 0 0\n",
    );
    write(
        &proc.join("meminfo"),
        "MemTotal: 1000 kB\nMemAvailable: 400 kB\n",
    );
    write(&proc.join("loadavg"), "0.10 0.20 0.30 1/100 42\n");
    let roots = Roots::new(proc.clone(), dir.path().join("sys"), 1000).traced();
    Machine { _dir: dir, roots }
}

/// Writes one process: `/proc/<pid>/stat` with the given start time, and `status` with the owner.
fn process(roots: &Roots, pid: i32, start: u64, uid: u32) {
    let dir = roots.proc.join(pid.to_string());
    let stat = format!(
        "{pid} (proc{pid}) S 1 {pid} {pid} 0 -1 4194560 0 0 0 0 10 5 0 0 20 0 1 0 {start} 1000 50\n"
    );
    write(&dir.join("stat"), &stat);
    write(
        &dir.join("status"),
        &format!("Name:\tx\nUid:\t{uid}\t{uid}\t{uid}\t{uid}\n"),
    );
}

/// How many times `/proc/stat` was read.
fn stat_reads(roots: &Roots) -> usize {
    roots
        .trace()
        .iter()
        .filter(|p| **p == roots.proc.join("stat"))
        .count()
}

/// Rewrites the CPU counters as the paused clock advances: 100 % busy for `load_until` seconds, then idle.
fn load_writer(roots: Roots, start: Instant, load_until: u64) -> JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            let t = start.elapsed().as_secs();
            let (busy, idle) = if t < load_until {
                (100 * t, 0)
            } else {
                (100 * load_until, 100 * (t - load_until))
            };
            write(
                &roots.proc.join("stat"),
                &format!("cpu {busy} 0 0 {idle} 0 0 0 0\ncpu0 {busy} 0 0 {idle} 0 0 0 0\n"),
            );
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    })
}

#[test]
fn settings_default_to_the_manifest_and_clamp_out_of_range_values() {
    let (_, rx) = watch::channel(Values::new());
    let d = Cfg::of(&Settings::new(rx));
    assert_eq!(d.interval, Duration::from_secs(2));
    assert_eq!(d.bar, vec!["cpu", "mem"]);
    assert_eq!(d.sensor, "auto");
    assert!(!d.watch);
    assert_eq!(d.sustain, Duration::from_secs(30));
    assert_eq!(d.limits.cpu.critical, 90.0);
    assert_eq!(d.limits.temp.critical, 85.0);

    let (_, rx) = watch::channel(values(&[
        ("interval", json!(500)),
        ("show", json!(["cpu", "mem", "temp"])),
        ("temp_sensor", json!("  ")),
        ("cpu_critical", json!(-4)),
        ("sustain", json!(1)),
    ]));
    let c = Cfg::of(&Settings::new(rx));
    assert_eq!(c.interval, Duration::from_secs(60));
    assert_eq!(c.bar, vec!["cpu", "mem", "temp"]);
    assert_eq!(c.sensor, "auto", "a blank sensor name is auto");
    assert_eq!(
        c.limits.cpu.critical, 0.0,
        "0 disables, negatives clamp to it"
    );
    assert_eq!(c.sustain, Duration::from_secs(5));
}

#[tokio::test(start_paused = true)]
async fn nothing_is_read_until_a_view_subscribes_and_nothing_after_the_last_unsubscribe() {
    let m = machine();
    let sys = Sysmon::with(m.roots.clone(), Arc::new(Sent::default()));
    let e = enable(&sys, Values::new());
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert_eq!(stat_reads(&m.roots), 0, "enabling alone samples nothing");

    let task = subscribe(&e.summary, &e.summary_docs, &e.settings);
    tokio::time::sleep(Duration::from_secs(10)).await;
    let reads = stat_reads(&m.roots);
    // Baseline at 0 s, the first percentage at 0.25 s, then every 2 s.
    assert!((5..=7).contains(&reads), "{reads}");
    let docs = e.summary_docs.lock().unwrap().len();
    assert!(docs >= 5, "{docs}");

    task.abort();
    tokio::task::yield_now().await;
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert_eq!(
        stat_reads(&m.roots),
        reads,
        "no sampling after the last unsubscribe"
    );
    assert_eq!(e.summary_docs.lock().unwrap().len(), docs);
}

#[tokio::test(start_paused = true)]
async fn the_summary_document_carries_cpu_from_the_second_read_and_the_bar_setting() {
    let m = machine();
    let sys = Sysmon::with(m.roots.clone(), Arc::new(Sent::default()));
    let e = enable(&sys, Values::new());
    let writer = load_writer(m.roots.clone(), Instant::now(), 1000);
    let task = subscribe(&e.summary, &e.summary_docs, &e.settings);
    tokio::time::sleep(Duration::from_secs(4)).await;
    task.abort();
    writer.abort();
    let docs = e.summary_docs.lock().unwrap();
    let first = &docs[0];
    assert_eq!(first["available"], json!(true));
    assert!(
        first["cpu"].get("pct").is_none(),
        "no percentage on the first read"
    );
    let later = docs.last().unwrap();
    assert_eq!(later["cpu"]["pct"], json!(100.0));
    assert_eq!(later["cpu"]["level"], json!("critical"));
    assert_eq!(later["mem"]["pct"], json!(60.0));
    assert_eq!(later["bar"], json!(["cpu", "mem"]));
    assert!(later.get("temp").is_none(), "no sensor is omitted, never 0");
    assert_eq!(later["gpus"], json!([]));
    assert!(later.get("trouble").is_none(), "nothing sustained yet");
}

#[tokio::test(start_paused = true)]
async fn pause_stops_sampling_and_resume_starts_a_fresh_baseline() {
    let m = machine();
    let sys = Sysmon::with(m.roots.clone(), Arc::new(Sent::default()));
    let e = enable(&sys, Values::new());
    let task = subscribe(&e.summary, &e.summary_docs, &e.settings);
    tokio::time::sleep(Duration::from_secs(3)).await;
    let paused = act(&e, "sysmon.pause", json!({"paused": true})).await;
    assert_eq!(paused, Ok(Some(json!({"paused": true}))));
    tokio::task::yield_now().await;
    let reads = stat_reads(&m.roots);
    tokio::time::sleep(Duration::from_secs(30)).await;
    assert_eq!(stat_reads(&m.roots), reads, "paused: no read");
    let last = e.summary_docs.lock().unwrap().last().cloned().unwrap();
    assert_eq!(last["paused"], json!(true));
    assert_eq!(last["stale"], json!(true));

    act(&e, "sysmon.pause", json!({"paused": false}))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(stat_reads(&m.roots) > reads, "resumed: reads again");
    task.abort();
}

#[tokio::test(start_paused = true)]
async fn the_watch_raises_the_face_after_sustained_load_and_clears_it_after_recovery() {
    let m = machine();
    let sys = Sysmon::with(m.roots.clone(), Arc::new(Sent::default()));
    let e = enable(&sys, values(&[("watch", json!(true))]));
    let writer = load_writer(m.roots.clone(), Instant::now(), 60);
    // Load from 0 to 60 s, idle after: raised at 40 s (30 s over 90 %), cleared at 80 s (10 s under 85 %).
    tokio::time::sleep(Duration::from_secs(90)).await;
    writer.abort();
    assert_eq!(e.rec.calls(), vec!["sysmon raise 70", "sysmon clear"]);
    assert!(
        e.summary_docs.lock().unwrap().is_empty(),
        "the watch publishes nothing"
    );
}

/// W111: a sustained trouble marks the frame's edge while it lasts and posts one notification, not one per trouble
/// within ten minutes (never a storm); `ambient` and `notify` off say nothing.
#[tokio::test(start_paused = true)]
async fn a_trouble_marks_the_edge_while_it_lasts_and_notifies_once() {
    let m = machine();
    let notices = Arc::new(kurashi_mod_kit::notify::Recorder::default());
    let sys = Sysmon::with(m.roots.clone(), Arc::new(Sent::default()))
        .with_notifier(notices.clone(), kurashi_mod_kit::texts::Texts::default());
    let e = enable(&sys, values(&[("watch", json!(true))]));
    let writer = load_writer(m.roots.clone(), Instant::now(), 60);
    tokio::time::sleep(Duration::from_secs(90)).await;
    writer.abort();
    let edge = e.rec.ambient_calls();
    assert_eq!(edge.len(), 2, "{edge:?}");
    assert!(edge[0].starts_with("trouble sky error "), "{edge:?}");
    assert_eq!(edge[1], "trouble clear");
    assert_eq!(notices.shown().len(), 1);
    // A second trouble two minutes later: the edge again, no second notification.
    let writer = load_writer(m.roots.clone(), Instant::now(), 60);
    tokio::time::sleep(Duration::from_secs(90)).await;
    writer.abort();
    assert_eq!(e.rec.ambient_calls().len(), 4);
    assert_eq!(notices.shown().len(), 1, "one notification, not a storm");
    let doc = e.rec.calls();
    assert_eq!(
        doc.iter()
            .filter(|c| c.as_str() == "sysmon raise 70")
            .count(),
        2
    );
}

#[tokio::test(start_paused = true)]
async fn with_ambient_and_notify_off_a_trouble_is_the_face_alone() {
    let m = machine();
    let notices = Arc::new(kurashi_mod_kit::notify::Recorder::default());
    let sys = Sysmon::with(m.roots.clone(), Arc::new(Sent::default()))
        .with_notifier(notices.clone(), kurashi_mod_kit::texts::Texts::default());
    let e = enable(
        &sys,
        values(&[
            ("watch", json!(true)),
            ("ambient", json!(false)),
            ("notify", json!(false)),
        ]),
    );
    let writer = load_writer(m.roots.clone(), Instant::now(), 60);
    tokio::time::sleep(Duration::from_secs(90)).await;
    writer.abort();
    assert!(e.rec.ambient_calls().is_empty());
    assert!(notices.shown().is_empty());
    assert_eq!(e.rec.calls(), vec!["sysmon raise 70", "sysmon clear"]);
}

#[tokio::test(start_paused = true)]
async fn the_watch_is_off_until_its_setting_is_on_and_then_samples_every_ten_seconds() {
    let m = machine();
    let sys = Sysmon::with(m.roots.clone(), Arc::new(Sent::default()));
    let e = enable(&sys, Values::new());
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert_eq!(stat_reads(&m.roots), 0, "watch off: no read");
    e.settings.send_replace(values(&[("watch", json!(true))]));
    tokio::time::sleep(Duration::from_secs(35)).await;
    // Baseline on switch-on, then every 10 s: 0, 10, 20, 30 s.
    assert_eq!(stat_reads(&m.roots), 4);
    e.settings.send_replace(values(&[("watch", json!(false))]));
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert_eq!(stat_reads(&m.roots), 4, "switched off: no read");
}

#[tokio::test(start_paused = true)]
async fn leaving_the_summary_clears_a_trouble_that_nothing_else_measures() {
    let m = machine();
    let sys = Sysmon::with(m.roots.clone(), Arc::new(Sent::default()));
    let e = enable(&sys, Values::new());
    let writer = load_writer(m.roots.clone(), Instant::now(), 10_000);
    let task = subscribe(&e.summary, &e.summary_docs, &e.settings);
    tokio::time::sleep(Duration::from_secs(45)).await;
    let shown = e.summary_docs.lock().unwrap().last().cloned().unwrap();
    assert_eq!(
        shown["trouble"]["kind"],
        json!("cpu"),
        "raised while subscribed"
    );
    task.abort();
    tokio::time::sleep(Duration::from_millis(10)).await;
    writer.abort();
    assert_eq!(e.rec.calls(), vec!["sysmon raise 70", "sysmon clear"]);
}

#[tokio::test(start_paused = true)]
async fn the_process_list_says_why_an_end_is_not_offered() {
    let m = machine();
    process(&m.roots, 500, 100, 1000);
    process(&m.roots, 600, 200, 0);
    let sys = Sysmon::with(m.roots.clone(), Arc::new(Sent::default()));
    let e = enable(&sys, Values::new());
    let task = subscribe(&e.procs, &e.procs_docs, &e.settings);
    tokio::time::sleep(Duration::from_millis(10)).await;
    task.abort();
    let docs = e.procs_docs.lock().unwrap();
    let rows = docs[0]["procs"].as_array().unwrap();
    let own = rows.iter().find(|r| r["pid"] == json!(500)).unwrap();
    let theirs = rows.iter().find(|r| r["pid"] == json!(600)).unwrap();
    assert_eq!(own["can_end"], json!(true));
    assert_eq!(theirs["can_end"], json!(false));
    assert_eq!(theirs["end_reason"], json!("sysmon.error.not_yours"));
}

/// Records what the daemon would signal.
#[derive(Default)]
struct Sent(Mutex<Vec<(i32, Sig)>>);

impl Signaller for Sent {
    fn send(&self, pid: i32, sig: Sig) -> io::Result<()> {
        self.0.lock().unwrap().push((pid, sig));
        Ok(())
    }
}

/// Refuses every signal the way the kernel would.
struct Refuse(io::ErrorKind);

impl Signaller for Refuse {
    fn send(&self, _pid: i32, _sig: Sig) -> io::Result<()> {
        Err(io::Error::from(self.0))
    }
}

/// The daemon under test: pid 9999, in login session 77.
const ME: Me = Me {
    pid: 9999,
    session: 77,
};

fn end_args(pid: i64, start: u64) -> Value {
    json!({"pid": pid, "start": start})
}

#[test]
fn end_and_force_quit_signal_only_the_process_the_list_showed() {
    let m = machine();
    process(&m.roots, 4242, 777, 1000);
    let sent = Sent::default();
    let term = end_process(&m.roots, &sent, &end_args(4242, 777), Sig::Term, ME);
    assert_eq!(term, Ok(Some(json!({"pid": 4242, "signal": "TERM"}))));
    end_process(&m.roots, &sent, &end_args(4242, 777), Sig::Kill, ME).unwrap();
    assert_eq!(
        *sent.0.lock().unwrap(),
        vec![(4242, Sig::Term), (4242, Sig::Kill)]
    );

    // A reused pid has another start time: nothing is sent.
    let reused = end_process(&m.roots, &sent, &end_args(4242, 778), Sig::Term, ME);
    assert_eq!(
        reused,
        Err(ActionError::Unavailable("sysmon.error.changed".into()))
    );
    // Pid 1 and the daemon itself are never offered.
    let init = end_process(&m.roots, &sent, &end_args(1, 777), Sig::Kill, ME);
    assert_eq!(
        init,
        Err(ActionError::Unavailable("sysmon.error.protected".into()))
    );
    let itself = end_process(
        &m.roots,
        &sent,
        &end_args(ME.pid as i64, 777),
        Sig::Term,
        ME,
    );
    assert_eq!(
        itself,
        Err(ActionError::Unavailable("sysmon.error.shell".into())),
        "the daemon is part of the shell: its reason says so"
    );
    // Gone since the list was read.
    let gone = end_process(&m.roots, &sent, &end_args(5555, 1), Sig::Term, ME);
    assert_eq!(
        gone,
        Err(ActionError::Unavailable("sysmon.error.gone".into()))
    );
    // Another user's process: listed, not signalled.
    process(&m.roots, 4343, 888, 0);
    let theirs = end_process(&m.roots, &sent, &end_args(4343, 888), Sig::Kill, ME);
    assert_eq!(
        theirs,
        Err(ActionError::Unavailable("sysmon.error.not_yours".into()))
    );
    // A request without a pid is invalid.
    let bare = end_process(&m.roots, &sent, &json!({}), Sig::Term, ME);
    assert_eq!(
        bare,
        Err(ActionError::Invalid("sysmon.error.no_process".into()))
    );
    assert_eq!(
        sent.0.lock().unwrap().len(),
        2,
        "only the two own signals were sent"
    );
}

#[test]
fn the_kernels_refusals_map_to_the_reasons_the_list_shows() {
    let m = machine();
    process(&m.roots, 4242, 777, 1000);
    let args = end_args(4242, 777);
    let eperm = end_process(
        &m.roots,
        &Refuse(io::ErrorKind::PermissionDenied),
        &args,
        Sig::Term,
        ME,
    );
    assert_eq!(
        eperm,
        Err(ActionError::Unavailable("sysmon.error.refused".into())),
        "the kernel refused it past the owner check: the row says so, not that it is another user's"
    );
    let esrch = end_process(
        &m.roots,
        &Refuse(io::ErrorKind::NotFound),
        &args,
        Sig::Term,
        ME,
    );
    assert_eq!(
        esrch,
        Err(ActionError::Unavailable("sysmon.error.gone".into()))
    );
    let other = end_process(
        &m.roots,
        &Refuse(io::ErrorKind::Other),
        &args,
        Sig::Kill,
        ME,
    );
    assert_eq!(
        other,
        Err(ActionError::Internal("sysmon.error.failed".into()))
    );
}

/// Records what the daemon would start, and answers PATH lookups from a fixed list: no terminal is started.
#[derive(Default)]
struct Launch {
    path: Vec<&'static str>,
    started: Mutex<Vec<(String, Vec<String>)>>,
}

impl crate::launch::Launcher for Launch {
    fn on_path(&self, program: &str) -> bool {
        self.path.contains(&program)
    }

    fn spawn(&self, program: &str, args: &[&str]) -> io::Result<()> {
        let args = args.iter().map(|a| a.to_string()).collect();
        self.started
            .lock()
            .unwrap()
            .push((program.to_string(), args));
        Ok(())
    }
}

#[tokio::test(start_paused = true)]
async fn the_setting_pauses_and_only_the_setting_resumes() {
    let m = machine();
    let sys = Sysmon::with(m.roots.clone(), Arc::new(Sent::default()));
    let e = enable(&sys, values(&[("paused", json!(true))]));
    let task = subscribe(&e.summary, &e.summary_docs, &e.settings);
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert_eq!(
        stat_reads(&m.roots),
        0,
        "paused by the setting: nothing is read"
    );
    let first = e.summary_docs.lock().unwrap().last().cloned().unwrap();
    assert_eq!(first["paused"], json!(true));
    assert_eq!(first["paused_by"], json!("settings"));
    // The panel's Pause cannot resume a setting's pause; the refusal names the reason.
    let refused = act(&e, "sysmon.pause", json!({"paused": false})).await;
    assert!(
        matches!(refused, Err(ActionError::Unavailable(ref k)) if k == "sysmon.error.paused_in_settings"),
        "{refused:?}"
    );
    // Turning the setting off resumes sampling, from a fresh baseline.
    e.settings.send_replace(values(&[("paused", json!(false))]));
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(stat_reads(&m.roots) > 0, "resumed: reads again");
    assert_eq!(
        e.summary_docs.lock().unwrap().last().unwrap()["paused"],
        json!(false)
    );
    task.abort();
}

#[tokio::test(start_paused = true)]
async fn open_btop_starts_the_setting_terminal_and_refuses_what_it_cannot_run() {
    let m = machine();
    let launch = Arc::new(Launch {
        path: vec!["btop", "foot"],
        ..Launch::default()
    });
    let sys = Sysmon::with_launcher(m.roots.clone(), Arc::new(Sent::default()), launch.clone());
    let e = enable(&sys, Values::new());
    // The default terminal is foot, and the run is `foot -e btop`.
    act(&e, "sysmon.open_btop", json!({})).await.unwrap();
    assert_eq!(
        launch.started.lock().unwrap().clone(),
        vec![(
            "foot".to_string(),
            vec!["-e".to_string(), "btop".to_string()]
        )]
    );
    // A terminal the Settings list does not offer is refused, and nothing starts.
    let e = enable(&sys, values(&[("terminal", json!("rxvt"))]));
    assert!(matches!(
        act(&e, "sysmon.open_btop", json!({})).await,
        Err(ActionError::Invalid(ref k)) if k == "sysmon.error.terminal"
    ));
    // Offered, but not installed.
    let e = enable(&sys, values(&[("terminal", json!("kitty"))]));
    assert!(matches!(
        act(&e, "sysmon.open_btop", json!({})).await,
        Err(ActionError::Unavailable(ref k)) if k == "sysmon.error.no_terminal"
    ));
    assert_eq!(
        launch.started.lock().unwrap().len(),
        1,
        "refused runs start nothing"
    );
    // A terminal is there, btop is not.
    let bare = Arc::new(Launch {
        path: vec!["foot"],
        ..Launch::default()
    });
    let sys = Sysmon::with_launcher(m.roots.clone(), Arc::new(Sent::default()), bare.clone());
    let e = enable(&sys, Values::new());
    assert!(matches!(
        act(&e, "sysmon.open_btop", json!({})).await,
        Err(ActionError::Unavailable(ref k)) if k == "sysmon.error.no_btop"
    ));
    assert!(bare.started.lock().unwrap().is_empty());
}

#[test]
fn a_control_value_is_judged_by_floors_and_a_disabled_level_stays_off() {
    use crate::thermal::Kind;
    let (_, rx) = watch::channel(values(&[
        ("temp_activity", json!(60)),
        ("temp_critical", json!(85)),
    ]));
    let c = Cfg::of(&Settings::new(rx));
    assert_eq!(c.limits_for(Some(Kind::Die)).temp.critical, 85.0);
    let ctl = c.limits_for(Some(Kind::Control));
    assert_eq!(
        ctl.temp.critical, 95.0,
        "Tctl is never judged below its own 95 °C"
    );
    assert_eq!(ctl.temp.activity, 75.0);
    assert_eq!(c.limits_for(None), c.limits, "no reading, no floor");

    let (_, rx) = watch::channel(values(&[
        ("temp_activity", json!(0)),
        ("temp_critical", json!(0)),
    ]));
    let off = Cfg::of(&Settings::new(rx)).limits_for(Some(Kind::Control));
    assert_eq!(
        (off.temp.activity, off.temp.critical),
        (0.0, 0.0),
        "0 turns a level off"
    );
}

#[tokio::test(start_paused = true)]
async fn the_summary_names_the_battery_the_host_and_the_paths_searched() {
    let m = machine();
    let sys_dir = m._dir.path().join("sys");
    write(&sys_dir.join("class/power_supply/BAT0/type"), "Battery\n");
    write(
        &sys_dir.join("class/power_supply/BAT0/status"),
        "Discharging\n",
    );
    write(&sys_dir.join("class/power_supply/BAT0/capacity"), "64\n");
    write(
        &sys_dir.join("class/power_supply/BAT0/power_now"),
        "12000000\n",
    );
    write(
        &sys_dir.join("class/power_supply/BAT0/energy_now"),
        "24000000\n",
    );
    write(&sys_dir.join("class/hwmon/hwmon0/name"), "nvme\n");
    let sys = Sysmon::with(m.roots.clone(), Arc::new(Sent::default()));
    let e = enable(&sys, Values::new());
    let task = subscribe(&e.summary, &e.summary_docs, &e.settings);
    tokio::time::sleep(Duration::from_secs(3)).await;
    task.abort();
    let docs = e.summary_docs.lock().unwrap();
    let last = docs.last().unwrap();
    assert_eq!(last["battery"]["state"], json!("discharging"));
    assert_eq!(last["battery"]["percent"], json!(64.0));
    assert_eq!(last["battery"]["watts"], json!(12.0));
    assert_eq!(last["battery"]["minutes_left"], json!(120));
    assert!(last.get("temp").is_none(), "no sensor is omitted, never 0");
    assert_eq!(last["temp_search"]["found"], json!(["nvme"]));
    assert_eq!(last["temp_search"]["wanted"][0], json!("k10temp"));
    assert_eq!(
        last["host"],
        Value::Null,
        "a bare machine has no host label"
    );
    assert_eq!(last["glance"], json!("rings"), "W111: rings by default");
    assert_eq!(last["light"], json!(false));
    assert!(
        last["cost"]["sample_ms"].as_f64().is_some(),
        "the sample's own cost is published"
    );
}

#[test]
fn the_process_document_carries_the_hottest_process_by_cpu_of_the_whole_scan() {
    let row = |pid: i32, name: &str, cpu: Option<f64>| {
        let stat = crate::procs::Stat {
            pid,
            name: name.into(),
            state: 'S',
            ppid: 1,
            session: 1,
            ticks: 0,
            start: 1,
            rss_pages: 0,
        };
        let mut r = Row::scanned(&stat, cpu, 1 << 20, 0.1);
        r.uid = Some(1000);
        r
    };
    let me = Me {
        pid: 4242,
        session: 1,
    };
    // Not among the shown rows (the list is cut to eight): the hottest is still named.
    let mut rows: Vec<Row> = (1..=12).map(|i| row(i, "idle", Some(0.1))).collect();
    rows.push(row(99, "firefox", Some(31.5)));
    let hot = crate::procs::hottest(&rows, false);
    let doc = crate::doc::procs(&rows[..8], false, rows.len(), false, me, 1000, hot);
    assert_eq!(doc["hottest"]["name"], json!("firefox"));
    assert_eq!(doc["hottest"]["cpu"], json!(31.5));
    let unmeasured = [row(5, "x", None)];
    let none = crate::doc::procs(
        &unmeasured,
        false,
        1,
        false,
        me,
        1000,
        crate::procs::hottest(&unmeasured, false),
    );
    assert_eq!(
        none["hottest"],
        Value::Null,
        "no CPU share yet, so no top process"
    );
}

#[tokio::test(start_paused = true)]
async fn paused_reads_nothing_at_all() {
    let m = machine();
    let sys = Sysmon::with(m.roots.clone(), Arc::new(Sent::default()));
    let e = enable(&sys, Values::new());
    let task = subscribe(&e.summary, &e.summary_docs, &e.settings);
    tokio::time::sleep(Duration::from_secs(1)).await;
    act(&e, "sysmon.pause", json!({"paused": true}))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let reads = stat_reads(&m.roots);
    tokio::time::sleep(Duration::from_secs(10)).await;
    let last = e.summary_docs.lock().unwrap().last().cloned().unwrap();
    assert_eq!(last["paused"], json!(true));
    assert_eq!(last["paused_by"], json!("panel"));
    assert_eq!(stat_reads(&m.roots), reads, "paused: nothing is read");
    task.abort();
}

/// One process as the kernel shows it: its stat line (command name, session, start time), its owner, and when given
/// the executable link and the command line.
struct Proc<'a> {
    pid: i32,
    comm: &'a str,
    start: u64,
    uid: u32,
    session: u64,
    exe: Option<&'a str>,
    cmd: Option<&'a str>,
}

fn write_process(roots: &Roots, p: Proc) {
    let dir = roots.proc.join(p.pid.to_string());
    // Fields after the name: state, ppid, pgrp, session, … utime (14), stime (15), … starttime (22), rss (24).
    let stat = format!(
        "{} ({}) S 1 {} {} 0 -1 4194560 0 0 0 0 10 5 0 0 20 0 1 0 {} 1000 50\n",
        p.pid, p.comm, p.pid, p.session, p.start
    );
    write(&dir.join("stat"), &stat);
    write(
        &dir.join("status"),
        &format!("Name:\tx\nUid:\t{0}\t{0}\t{0}\t{0}\n", p.uid),
    );
    if let Some(exe) = p.exe {
        std::os::unix::fs::symlink(exe, dir.join("exe")).unwrap();
    }
    if let Some(cmd) = p.cmd {
        write(&dir.join("cmdline"), &cmd.replace(' ', "\0"));
    }
}

/// The login session of this test process: the daemon of these tests runs in it.
fn this_session() -> u64 {
    rustix::process::getsid(None).unwrap().as_raw_pid() as u64
}

/// The processes of the shell and two others, as a session shows them: this test process as the daemon, another
/// kurashid of the same user (another session), this session's frontend, a Firefox content process, and a
/// Quickshell of some other config. Returns the daemon's pid.
fn shell_and_others(roots: &Roots) -> i32 {
    let me = std::process::id() as i32;
    let session = this_session();
    let wrapped = "/nix/store/bbb-quickshell/bin/.quickshell-wrapped";
    write_process(
        roots,
        Proc {
            pid: me,
            comm: "kurashi-mod-sy",
            start: 100,
            uid: 1000,
            session,
            exe: Some("/nix/store/aaa-kurashid/bin/kurashid"),
            cmd: Some("kurashid"),
        },
    );
    write_process(
        roots,
        Proc {
            pid: 5001,
            comm: "kurashid",
            start: 101,
            uid: 1000,
            session: session + 1,
            exe: Some("/nix/store/aaa-kurashid/bin/kurashid"),
            cmd: Some("kurashid"),
        },
    );
    write_process(
        roots,
        Proc {
            pid: 6001,
            comm: ".quickshell-wra",
            start: 102,
            uid: 1000,
            session,
            exe: Some(wrapped),
            cmd: Some("qs -p /nix/store/ccc-kurashi/share/kurashi/frontend"),
        },
    );
    write_process(
        roots,
        Proc {
            pid: 7001,
            comm: "Isolated Web Co",
            start: 103,
            uid: 1000,
            session,
            exe: Some("/nix/store/ddd-firefox/lib/firefox/.firefox-wrapped"),
            cmd: Some("/nix/store/ddd-firefox/lib/firefox/firefox -contentproc"),
        },
    );
    write_process(
        roots,
        Proc {
            pid: 7002,
            comm: "quickshell",
            start: 104,
            uid: 1000,
            session,
            exe: Some(wrapped),
            cmd: Some("qs -p /home/maike/other-config"),
        },
    );
    me
}

fn act_end(pid: i32, start: u64) -> Value {
    json!({"pid": pid, "start": start})
}

#[test]
fn end_refuses_every_part_of_the_shell_and_signals_only_the_rest() {
    let m = machine();
    let me_pid = shell_and_others(&m.roots);
    let me = Me {
        pid: me_pid as u32,
        session: this_session(),
    };
    let sent = Sent::default();
    assert_eq!(
        end_process(&m.roots, &sent, &act_end(me_pid, 100), Sig::Kill, me),
        Err(ActionError::Unavailable("sysmon.error.shell".into())),
        "the daemon itself"
    );
    assert_eq!(
        end_process(&m.roots, &sent, &act_end(5001, 101), Sig::Term, me),
        Err(ActionError::Unavailable("sysmon.error.shell_other".into())),
        "another kurashid of the same user"
    );
    assert_eq!(
        end_process(&m.roots, &sent, &act_end(6001, 102), Sig::Kill, me),
        Err(ActionError::Unavailable("sysmon.error.shell".into())),
        "this session's frontend, even under its command name"
    );
    assert_eq!(
        end_process(&m.roots, &sent, &act_end(7002, 104), Sig::Term, me),
        Ok(Some(json!({"pid": 7002, "signal": "TERM"}))),
        "a Quickshell of another config is not the shell"
    );
    assert_eq!(
        end_process(&m.roots, &sent, &act_end(7001, 103), Sig::Kill, me),
        Ok(Some(json!({"pid": 7001, "signal": "KILL"}))),
        "a Firefox content process is the user's to end"
    );
    assert_eq!(
        *sent.0.lock().unwrap(),
        vec![(7002, Sig::Term), (7001, Sig::Kill)],
        "no signal reached any part of the shell"
    );
}

#[tokio::test(start_paused = true)]
async fn the_list_names_each_program_and_offers_no_end_for_the_shell() {
    let m = machine();
    let me_pid = shell_and_others(&m.roots);
    let sys = Sysmon::with(m.roots.clone(), Arc::new(Sent::default()));
    let e = enable(&sys, Values::new());
    let task = subscribe(&e.procs, &e.procs_docs, &e.settings);
    tokio::time::sleep(Duration::from_millis(10)).await;
    task.abort();
    let docs = e.procs_docs.lock().unwrap();
    let rows = docs[0]["procs"].as_array().unwrap();
    let row = |pid: i32| {
        rows.iter()
            .find(|r| r["pid"] == json!(pid))
            .unwrap()
            .clone()
    };
    let daemon = row(me_pid);
    assert_eq!(daemon["name"], json!("kurashid"));
    assert_eq!(daemon["can_end"], json!(false));
    assert_eq!(daemon["end_reason"], json!("sysmon.error.shell"));
    let other = row(5001);
    assert_eq!(other["end_reason"], json!("sysmon.error.shell_other"));
    let frontend = row(6001);
    assert_eq!(
        frontend["name"],
        json!("quickshell"),
        "the wrapper's marks are gone"
    );
    assert_eq!(frontend["end_reason"], json!("sysmon.error.shell"));
    assert_eq!(
        frontend["cmd"],
        json!("qs -p /nix/store/ccc-kurashi/share/kurashi/frontend"),
        "the full command line is there for the description"
    );
    let content = row(7001);
    assert_eq!(
        content["name"],
        json!("firefox"),
        "named by its executable, not `Isolated Web Co`"
    );
    assert_eq!(content["can_end"], json!(true));
    assert!(content.get("end_reason").is_none());
    assert_eq!(row(7002)["can_end"], json!(true));
}

/// W111: the processes grouped by their app's scope; the launcher's words find the app; End ends the whole app, and
/// never an app that holds a part of the shell.
#[tokio::test(start_paused = true)]
async fn apps_group_their_processes_and_end_as_one() {
    let m = machine();
    let me_pid = shell_and_others(&m.roots);
    let scope =
        "0::/user.slice/user-1000.slice/user@1000.service/app.slice/app-niri-firefox-4242.scope\n";
    write(&m.roots.proc.join("7001/cgroup"), scope);
    write(&m.roots.proc.join("7002/cgroup"), scope);
    // The shell's frontend and this daemon share one service: ending it would end the shell.
    let svc = "0::/user.slice/user-1000.slice/user@1000.service/kurashid.service\n";
    write(&m.roots.proc.join(format!("{me_pid}/cgroup")), svc);
    write(&m.roots.proc.join("6001/cgroup"), svc);
    let sent = Arc::new(Sent::default());
    let sys = Sysmon::with(m.roots.clone(), sent.clone());
    let e = enable(&sys, Values::new());
    let task = subscribe(&e.procs, &e.procs_docs, &e.settings);
    tokio::time::sleep(Duration::from_millis(10)).await;
    let apps = e.procs_docs.lock().unwrap().last().unwrap()["apps"].clone();
    let app = |id: &str| {
        apps.as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == json!(id))
            .cloned()
            .unwrap_or_else(|| panic!("no {id} in {apps}"))
    };
    let firefox = app("app:firefox");
    assert_eq!(firefox["n"], json!(2));
    assert_eq!(firefox["can_end"], json!(true));
    assert_eq!(firefox["icon"], json!("firefox"));
    assert_eq!(firefox["members"].as_array().unwrap().len(), 2);
    let shell = app("svc:kurashid");
    assert_eq!(
        shell["can_end"],
        json!(false),
        "a group with the shell in it"
    );

    // `> kill fire`: the panel's question names the app.
    act(&e, "sysmon.app.ask", json!({"app": "fire"}))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(10)).await;
    let ask = e.procs_docs.lock().unwrap().last().unwrap()["ask"].clone();
    assert_eq!(ask["id"], json!("app:firefox"));
    assert_eq!(ask["n"], json!(2));
    // No app of that name, but a program: its app and the program, so End ends only it.
    act(&e, "sysmon.app.ask", json!({"app": "isolated"}))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(10)).await;
    let ask = e.procs_docs.lock().unwrap().last().unwrap()["ask"].clone();
    assert_eq!(ask["id"], json!("app:firefox"), "{ask}");
    assert_eq!(ask["program"], json!("Isolated Web Co"));
    assert_eq!(ask["n"], json!(1));
    act(&e, "sysmon.app.ask", json!({"app": "nothing-like-it"}))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(10)).await;
    let ask = e.procs_docs.lock().unwrap().last().unwrap()["ask"].clone();
    assert_eq!(
        ask,
        json!({"query": "nothing-like-it"}),
        "no app: the query alone"
    );

    let refused = act(&e, "sysmon.app.end", json!({"app": "svc:kurashid"})).await;
    assert!(refused.is_err(), "the shell's group is never ended");
    // A program of the app: only its processes (the trouble's culprit, "End firefox").
    let none = act(
        &e,
        "sysmon.app.end",
        json!({"app": "app:firefox", "program": "no-such-program"}),
    )
    .await;
    assert!(none.is_err(), "no process of the app runs it");
    assert!(sent.0.lock().unwrap().is_empty());
    let done = act(&e, "sysmon.app.end", json!({"app": "app:firefox"}))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(done["ended"], json!(2));
    let mut got = sent.0.lock().unwrap().clone();
    got.sort_by_key(|(pid, _)| *pid);
    assert_eq!(got, vec![(7001, Sig::Term), (7002, Sig::Term)]);
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert_eq!(
        e.procs_docs.lock().unwrap().last().unwrap()["ask"],
        Value::Null,
        "the question goes with the answer"
    );
    task.abort();
}

#[tokio::test(start_paused = true)]
async fn the_summary_marks_the_rendering_gpu_and_lists_the_sleeping_one() {
    let m = machine();
    let sys_dir = m._dir.path().join("sys/class/drm");
    write(
        &sys_dir.join("card1/device/power/runtime_status"),
        "suspended\n",
    );
    write(&sys_dir.join("card1/device/vendor"), "0x10de\n");
    let amd = sys_dir.join("card2/device");
    write(&amd.join("power/runtime_status"), "active\n");
    write(&amd.join("vendor"), "0x1002\n");
    write(&amd.join("gpu_busy_percent"), "37\n");
    write(&amd.join("boot_vga"), "1\n");
    let sys = Sysmon::with(m.roots.clone(), Arc::new(Sent::default()));
    let e = enable(&sys, Values::new());
    let task = subscribe(&e.summary, &e.summary_docs, &e.settings);
    tokio::time::sleep(Duration::from_secs(1)).await;
    task.abort();
    let docs = e.summary_docs.lock().unwrap();
    let gpus = docs.last().unwrap()["gpus"].clone();
    // A fact not measured is absent, never null: no VRAM or temperature was offered for card2 here.
    assert_eq!(
        gpus,
        json!([
            {"id": "card1", "state": "asleep", "primary": false},
            {"id": "card2", "state": "awake", "primary": true, "vendor": "AMD", "util": 37}
        ])
    );
}

#[tokio::test(start_paused = true)]
async fn the_summary_shows_the_gpu_that_drives_a_lit_output_when_two_are_awake() {
    // The NVIDIA dGPU is awake and busy with a game; the panel is lit from the AMD iGPU. The tile shows the iGPU.
    let m = machine();
    let drm = m._dir.path().join("sys/class/drm");
    let nv = drm.join("card1/device");
    write(&nv.join("power/runtime_status"), "active\n");
    write(&nv.join("vendor"), "0x10de\n");
    write(&drm.join("card1-DP-1/status"), "disconnected\n");
    let amd = drm.join("card2/device");
    write(&amd.join("power/runtime_status"), "active\n");
    write(&amd.join("vendor"), "0x1002\n");
    write(&amd.join("gpu_busy_percent"), "12\n");
    write(&amd.join("boot_vga"), "1\n");
    write(&drm.join("card2-eDP-1/status"), "connected\n");
    let sys = Sysmon::with(m.roots.clone(), Arc::new(Sent::default()));
    let e = enable(&sys, Values::new());
    let task = subscribe(&e.summary, &e.summary_docs, &e.settings);
    tokio::time::sleep(Duration::from_secs(1)).await;
    task.abort();
    let docs = e.summary_docs.lock().unwrap();
    assert_eq!(
        docs.last().unwrap()["gpus"],
        json!([
            {"id": "card1", "state": "awake", "primary": false, "vendor": "NVIDIA"},
            {"id": "card2", "state": "awake", "primary": true, "vendor": "AMD", "util": 12}
        ])
    );
}

#[tokio::test(start_paused = true)]
async fn the_list_names_programs_in_the_session_language_and_a_version_by_its_program() {
    let m = machine();
    let apps = m._dir.path().join("share/applications");
    write(
        &apps.join("firefox.desktop"),
        "[Desktop Entry]\nName=Firefox\nName[ja]=Firefox ウェブブラウザー\nExec=/usr/lib/firefox/firefox %u\n",
    );
    let mut roots = m.roots.clone();
    roots.apps = vec![apps];
    roots.lang = "ja".into();
    write_process(
        &roots,
        Proc {
            pid: 7001,
            comm: ".firefox-wra",
            start: 10,
            uid: 1000,
            session: 1,
            exe: Some("/usr/lib/firefox/.firefox-wrapped"),
            cmd: Some("/usr/lib/firefox/firefox -contentproc"),
        },
    );
    // Claude Code's layout: the kernel's name is the version, the program is `claude`.
    write_process(
        &roots,
        Proc {
            pid: 7002,
            comm: "2.1.302",
            start: 20,
            uid: 1000,
            session: 1,
            exe: Some("/home/u/.local/share/claude/versions/2.1.302"),
            cmd: Some("claude --resume"),
        },
    );
    let sys = Sysmon::with(roots.clone(), Arc::new(Sent::default()));
    let e = enable(&sys, Values::new());
    let task = subscribe(&e.procs, &e.procs_docs, &e.settings);
    tokio::time::sleep(Duration::from_millis(10)).await;
    task.abort();
    let docs = e.procs_docs.lock().unwrap();
    let rows = docs[0]["procs"].as_array().unwrap();
    let name = |pid: i64| {
        rows.iter()
            .find(|r| r["pid"] == json!(pid))
            .map(|r| r["name"].clone())
    };
    assert_eq!(name(7001), Some(json!("Firefox ウェブブラウザー")));
    assert_eq!(name(7002), Some(json!("claude")));
}

#[tokio::test(start_paused = true)]
async fn the_fixture_tree_refuses_the_pids_it_is_told_to_as_the_kernel_would() {
    let dir = tempfile::tempdir().unwrap();
    let uid = rustix::process::getuid().as_raw();
    write_process(
        &Roots::fixture(dir.path(), uid),
        Proc {
            pid: 4343,
            comm: "burner",
            start: 777,
            uid,
            session: 1,
            exe: None,
            cmd: None,
        },
    );
    write(&dir.path().join("refuse"), "4343\n");
    let sys = Sysmon::fixture(dir.path());
    let e = enable(&sys, Values::new());
    assert_eq!(
        act(&e, "sysmon.process.term", act_end(4343, 777)).await,
        Err(ActionError::Unavailable("sysmon.error.refused".into())),
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("signals.log")).unwrap(),
        "4343 TERM refused\n",
        "the refusal is recorded, and nothing was signalled"
    );
}

#[tokio::test(start_paused = true)]
async fn the_fixture_tree_records_a_signal_and_sends_none() {
    let dir = tempfile::tempdir().unwrap();
    let uid = rustix::process::getuid().as_raw();
    write_process(
        &Roots::fixture(dir.path(), uid),
        Proc {
            pid: 4242,
            comm: "burner",
            start: 777,
            uid,
            session: 1,
            exe: None,
            cmd: None,
        },
    );
    let sys = Sysmon::fixture(dir.path());
    let e = enable(&sys, Values::new());
    act(&e, "sysmon.process.kill", act_end(4242, 777))
        .await
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.path().join("signals.log")).unwrap(),
        "4242 KILL\n",
        "the request is recorded in the tree, and no real signal is made"
    );
}
