//! The shell as the engine sees it in the tests: documents the tests set, actions they answer (each recorded), the
//! catalogue's classes, the notification server, the settings and tokio's paused clock.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{DateTime, FixedOffset};
use kurashi_mod_api::{ActionError, BoxFuture, JobCtx, ReachClass, Reachable, Settings, Values};
use kurashi_mod_automations::doc;
use kurashi_mod_automations::engine::{self, Now, Reacher, Shared};
use kurashi_mod_kit::notify::Recorder;
use kurashi_mod_kit::texts::Texts;
use serde_json::{Value, json};
use tokio::sync::watch;

type Handler = Box<dyn Fn(&Fake, &Value) + Send + Sync>;

/// Documents the tests set, actions they answer (each recorded), and the catalogue's classes.
#[derive(Default)]
pub struct Fake {
    docs: Mutex<BTreeMap<String, watch::Sender<Value>>>,
    calls: Mutex<Vec<(String, Value)>>,
    handlers: Mutex<BTreeMap<String, Handler>>,
}

impl Fake {
    /// The document's sender; a document nobody set yet reads `{available: false}` (its mod is off).
    pub fn sender(&self, doc: &str) -> watch::Sender<Value> {
        let mut docs = self.docs.lock().unwrap();
        let tx = docs
            .entry(doc.into())
            .or_insert_with(|| watch::channel(json!({"available": false})).0);
        tx.clone()
    }

    pub fn set(&self, doc: &str, v: Value) {
        self.sender(doc).send_replace(v);
    }

    pub fn get(&self, doc: &str) -> Value {
        self.sender(doc).borrow().clone()
    }

    /// How many feeds of `doc` are held (the engine's own and its forwarder's count as one each).
    pub fn followers(&self, doc: &str) -> usize {
        self.docs
            .lock()
            .unwrap()
            .get(doc)
            .map_or(0, watch::Sender::receiver_count)
    }

    pub fn calls(&self, action: &str) -> Vec<Value> {
        let calls = self.calls.lock().unwrap();
        calls
            .iter()
            .filter_map(|(a, v)| if a == action { Some(v.clone()) } else { None })
            .collect()
    }

    pub fn on(&self, action: &str, f: impl Fn(&Fake, &Value) + Send + Sync + 'static) {
        self.handlers
            .lock()
            .unwrap()
            .insert(action.into(), Box::new(f));
    }

    /// The windows of `svc.workspaces`: one output `DP-1` with workspace 1, plus `HDMI-A-1` with workspace 2 (shown).
    pub fn windows(&self, list: Value) {
        self.set(
            "svc.workspaces",
            json!({
                "outputs": {"DP-1": [{"id": 1, "idx": 1, "focused": true, "occupied": true}],
                            "HDMI-A-1": [{"id": 2, "idx": 1, "occupied": false}]},
                "windows": list,
            }),
        );
    }

    pub fn open(&self, id: u64, app: &str) {
        let mut ws = self.get("svc.workspaces");
        ws["windows"].as_array_mut().unwrap().push(
            json!({"id": id, "app_id": app, "workspace": 1, "output": "DP-1", "focused": false}),
        );
        self.set("svc.workspaces", ws);
    }

    pub fn close(&self, app: &str) {
        let mut ws = self.get("svc.workspaces");
        ws["windows"]
            .as_array_mut()
            .unwrap()
            .retain(|w| w["app_id"] != app);
        self.set("svc.workspaces", ws);
    }
}

pub struct Reach(pub Arc<Fake>);

const CATALOGUE: &[(&str, ReachClass)] = &[
    ("notify.dnd", ReachClass::Free),
    ("wallpaper.set", ReachClass::Free),
    ("launcher.launch", ReachClass::Free),
    ("window.move", ReachClass::Free),
    ("session.poweroff", ReachClass::Ask),
    ("window.close", ReachClass::Ask),
    ("mod.disable", ReachClass::Never),
];

impl Reacher for Reach {
    fn follow(&self, doc: &str) -> watch::Receiver<Value> {
        self.0.sender(doc).subscribe()
    }

    fn call(&self, action: &str, args: Value) -> BoxFuture<Result<Option<Value>, ActionError>> {
        self.0
            .calls
            .lock()
            .unwrap()
            .push((action.into(), args.clone()));
        if let Some(h) = self.0.handlers.lock().unwrap().get(action) {
            h(&self.0, &args);
        }
        Box::pin(async { Ok(None) })
    }

    fn catalogue(&self) -> Vec<Reachable> {
        CATALOGUE
            .iter()
            .map(|(id, class)| Reachable {
                id: (*id).into(),
                label: format!("action.{id}"),
                args: String::new(),
                schema: None,
                module: None,
                class: *class,
            })
            .collect()
    }
}

/// The shell as the engine sees it: the fake, the notification server, the settings and the clock.
pub struct Rig {
    pub fake: Arc<Fake>,
    pub notes: Arc<Recorder>,
    pub shared: Arc<Shared>,
    pub settings: watch::Sender<Values>,
    _dir: tempfile::TempDir,
    pub store: std::path::PathBuf,
}

/// A clock that starts at `at` and runs with tokio's (paused) time.
pub fn clock(at: &str) -> Now {
    let base = DateTime::parse_from_rfc3339(at).unwrap();
    let start = tokio::time::Instant::now();
    Arc::new(move || -> DateTime<FixedOffset> {
        base + chrono::Duration::from_std(start.elapsed()).unwrap()
    })
}

pub fn rule(id: &str, when: &str, then: &str) -> Value {
    json!({"id": id, "name": id, "enabled": true, "ask": false, "when": when, "only_if": "", "then": then, "else": ""})
}

pub fn values(rules: Vec<Value>) -> Values {
    let mut v = Values::new();
    v.insert("rules".into(), Value::Array(rules));
    v
}

impl Rig {
    pub fn new(at: &str, rules: Vec<Value>) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("automations.json");
        Rig::with_store(at, rules, dir, store, Arc::new(Fake::default()))
    }

    pub fn with_store(
        at: &str,
        rules: Vec<Value>,
        dir: tempfile::TempDir,
        store: std::path::PathBuf,
        fake: Arc<Fake>,
    ) -> Rig {
        let notes = Arc::new(Recorder::default());
        let shared = Arc::new(Shared::new(
            Arc::new(Reach(fake.clone())),
            notes.clone(),
            clock(at),
            Texts::default(),
            Some(store.clone()),
        ));
        let (settings, rx) = watch::channel(values(rules));
        let job = JobCtx::new(Settings::new(rx));
        tokio::spawn(engine::run(shared.clone(), job));
        Rig {
            fake,
            notes,
            shared,
            settings,
            _dir: dir,
            store,
        }
    }

    pub fn set_rules(&self, rules: Vec<Value>) {
        self.settings.send_replace(values(rules));
    }

    pub fn set(&self, key: &str, v: Value) {
        self.settings.send_modify(|s| {
            s.insert(key.into(), v);
        });
    }

    pub fn doc(&self) -> Value {
        doc::document(&self.shared)
    }

    pub fn rule(&self, id: &str) -> Value {
        self.doc()["rules"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .cloned()
            .unwrap_or(Value::Null)
    }

    pub fn outcomes(&self, id: &str) -> Vec<String> {
        let mut v: Vec<String> = self.doc()["log"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["rule"] == id)
            .map(|e| {
                format!(
                    "{}:{}",
                    e["kind"].as_str().unwrap(),
                    e["outcome"].as_str().unwrap()
                )
            })
            .collect();
        v.reverse();
        v
    }
}

/// Lets the engine and its runs work: a few turns of the runtime, a little paused time.
pub async fn settle() {
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    // Past the debounce a change waits before it makes an edge.
    tokio::time::sleep(Duration::from_millis(engine::DEBOUNCE_MS as u64 + 100)).await;
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
}
