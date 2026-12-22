//! The connection: one thread that reads, a write half under a lock, one cell per document (K188).

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::value::merge_patch;

const PROTOCOL_VERSION: u64 = 1;
const RETRY_FIRST: Duration = Duration::from_millis(250);
const RETRY_LAST: Duration = Duration::from_secs(4);
const RETRY_SOON: Duration = Duration::from_secs(10);

/// Who connects, and where.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Default: `$KURASHI_SOCKET`, else `$XDG_RUNTIME_DIR/kurashi/ipc.sock`.
    pub socket: Option<PathBuf>,
    /// The name in the hello (`frontend-gpui`).
    pub name: String,
    /// A mod's host program: its id and its one-time token (K38).
    pub scope: Option<(String, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkState {
    /// Not welcomed yet, or the daemon is gone: what the cells hold is stale.
    Down,
    /// Welcomed; the documents are on their way.
    Up,
    /// The daemon refused this client for good (version or scope); it is not asked again.
    Refused,
}

/// What the sink hears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Link(LinkState),
    /// The document changed, came or went. Not repeated until it is read.
    Doc(Arc<str>),
}

/// Why a request failed: the daemon's `err` or `rejected`, or the link went down.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub kind: String,
    /// An i18n key, for most errors.
    pub msg: String,
    /// A rejected `apply`: `[{key?, output?, code, msg}]`.
    pub errors: Vec<Value>,
}

impl Failure {
    fn link() -> Self {
        Failure {
            kind: "unavailable".into(),
            msg: "disconnected".into(),
            errors: Vec::new(),
        }
    }
}

/// An answer: `done` gives its `data` (or null), `results` the items, `applied` `{rev, undo}`, `preview` the diff,
/// `cfg.val` the provenanced value, `cfg.why` the layers.
pub type Reply = Result<Value, Failure>;
type OnReply = Box<dyn FnOnce(Reply) + Send>;

struct Pending {
    /// A query's kind: an answer that is not to the newest query of its kind is dropped.
    query: Option<String>,
    then: OnReply,
}

#[derive(Default)]
struct Cell {
    uses: usize,
    data: Option<Arc<Value>>,
    rev: Option<u64>,
    /// The daemon does not serve it (its `err`).
    absent: bool,
    /// Told to the sink and not read since.
    told: bool,
}

struct State {
    link: LinkState,
    instance: String,
    out: Option<UnixStream>,
    cells: HashMap<Arc<str>, Cell>,
    pending: HashMap<String, Pending>,
    newest: HashMap<String, String>,
    next_id: u64,
}

struct Shared {
    options: Options,
    state: Mutex<State>,
    sink: Box<dyn Fn(Event) + Send + Sync>,
}

/// The handle; clones share one connection, which closes with the last of them.
#[derive(Clone)]
pub struct Client {
    shared: Arc<Shared>,
    _closer: Arc<Closer>,
}

/// Ends the reader thread when the last `Client` goes (the thread itself holds the state only weakly while it waits).
struct Closer(Weak<Shared>);

impl Drop for Closer {
    fn drop(&mut self) {
        if let Some(shared) = self.0.upgrade()
            && let Some(out) = shared.lock().out.take()
        {
            let _ = out.shutdown(std::net::Shutdown::Both);
        }
    }
}

/// A use of a document. The first use subscribes, the last one that goes unsubscribes (rule 5).
pub struct Watch {
    shared: Arc<Shared>,
    doc: Arc<str>,
}

impl Watch {
    pub fn doc(&self) -> &str {
        &self.doc
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let mut state = self.shared.lock();
        let Some(cell) = state.cells.get_mut(&self.doc) else {
            return;
        };
        cell.uses -= 1;
        if cell.uses == 0 {
            state.cells.remove(&self.doc);
            if state.link == LinkState::Up {
                state.send(&json!({"t": "unsub", "doc": &*self.doc}));
            }
        }
    }
}

impl State {
    fn send(&mut self, msg: &Value) -> bool {
        let Some(out) = self.out.as_mut() else {
            return false;
        };
        let mut line = msg.to_string();
        line.push('\n');
        // (a failed write is a dead socket: the reader sees its end and starts the retry)
        out.write_all(line.as_bytes()).is_ok()
    }

    fn subscribe(&mut self, doc: &str) {
        self.send(&json!({"t": "sub", "id": format!("s:{doc}"), "doc": doc}));
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        // A panic in a sink must not take the whole frontend's state with it.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn socket(&self) -> PathBuf {
        if let Some(path) = &self.options.socket {
            return path.clone();
        }
        if let Some(path) = std::env::var_os("KURASHI_SOCKET").filter(|p| !p.is_empty()) {
            return path.into();
        }
        PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_default())
            .join("kurashi/ipc.sock")
    }

    fn hello(&self) -> Value {
        let mut hello = json!({"t": "hello", "v": PROTOCOL_VERSION, "client": self.options.name,
            "caps": ["intents", "resync"]});
        if let Some((id, token)) = &self.options.scope {
            hello["scope"] = json!({"mod": id, "token": token});
        }
        hello
    }

    fn handle(&self, line: &str) {
        let mut msg = match serde_json::from_str::<Value>(line) {
            Ok(Value::Object(msg)) => msg,
            _ => {
                log::warn!("kurashi-client: a line that is no message was dropped");
                return;
            }
        };
        let kind = match msg.remove("t") {
            Some(Value::String(t)) => t,
            _ => return,
        };
        let id = match msg.remove("id") {
            Some(Value::String(id)) => Some(id),
            _ => None,
        };
        match kind.as_str() {
            "welcome" => self.welcomed(&msg),
            "goodbye" => {
                log::warn!(
                    "kurashi-client: refused by the daemon: {}",
                    Value::Object(msg)
                );
                self.lock().link = LinkState::Refused;
                (self.sink)(Event::Link(LinkState::Refused));
            }
            "snap" => self.snap(&mut msg),
            "patch" => self.patch(&msg),
            "ping" => {
                self.lock().send(&json!({"t": "pong"}));
            }
            _ => {
                if let Some(id) = id {
                    self.answer(&kind, id, msg);
                }
            }
        }
    }

    fn welcomed(&self, msg: &Map<String, Value>) {
        let instance = msg.get("instance").and_then(Value::as_str).unwrap_or("");
        let mut gone = Vec::new();
        {
            let mut state = self.lock();
            // Another daemon: what it may not serve must not stay as if it did.
            if !state.instance.is_empty() && state.instance != instance {
                for (doc, cell) in state.cells.iter_mut() {
                    if cell.data.take().is_some() {
                        gone.push(doc.clone());
                    }
                }
            }
            state.instance = instance.to_owned();
            state.link = LinkState::Up;
            let docs: Vec<Arc<str>> = state.cells.keys().cloned().collect();
            for cell in state.cells.values_mut() {
                cell.rev = None;
                cell.absent = false;
            }
            for doc in docs {
                state.subscribe(&doc);
            }
        }
        (self.sink)(Event::Link(LinkState::Up));
        gone.into_iter().for_each(|doc| self.tell(&doc));
    }

    /// Tells the sink about a document, unless it already knows and has not looked.
    fn tell(&self, doc: &str) {
        let name = {
            let mut state = self.lock();
            let Some((name, _)) = state.cells.get_key_value(doc) else {
                return;
            };
            let name = name.clone();
            match state.cells.get_mut(doc) {
                Some(cell) if !cell.told => cell.told = true,
                _ => return,
            }
            name
        };
        (self.sink)(Event::Doc(name));
    }

    fn snap(&self, msg: &mut Map<String, Value>) {
        let Some(Value::String(doc)) = msg.remove("doc") else {
            return;
        };
        {
            let mut state = self.lock();
            let Some(cell) = state.cells.get_mut(doc.as_str()) else {
                return;
            };
            cell.rev = msg.get("rev").and_then(Value::as_u64);
            cell.data = msg.remove("data").map(Arc::new);
            cell.absent = false;
        }
        self.tell(&doc);
        if doc == "mods" {
            self.ask_absent();
        }
    }

    fn patch(&self, msg: &Map<String, Value>) {
        let (Some(doc), Some(rev), Some(ops)) = (
            msg.get("doc").and_then(Value::as_str),
            msg.get("rev").and_then(Value::as_u64),
            msg.get("ops"),
        ) else {
            return;
        };
        {
            let mut state = self.lock();
            let Some(cell) = state.cells.get_mut(doc) else {
                return;
            };
            let (Some(data), Some(had)) = (cell.data.as_mut(), cell.rev) else {
                return;
            };
            if rev != had + 1 {
                // (an older one than the snapshot in hand is simply late)
                if rev > had {
                    state.send(&json!({"t": "resync", "doc": doc}));
                }
                return;
            }
            merge_patch(Arc::make_mut(data), ops);
            cell.rev = Some(rev);
        }
        self.tell(doc);
        if doc == "mods" {
            self.ask_absent();
        }
    }

    /// A mod's document asked for before the mod was up was refused; `mods` changes when one comes up, and what is
    /// still wanted is asked for once more then, never on a timer (B162).
    fn ask_absent(&self) {
        let mut state = self.lock();
        let docs: Vec<Arc<str>> = state
            .cells
            .iter_mut()
            .filter_map(|(doc, cell)| std::mem::take(&mut cell.absent).then(|| doc.clone()))
            .collect();
        for doc in docs {
            state.subscribe(&doc);
        }
    }

    fn answer(&self, kind: &str, id: String, mut msg: Map<String, Value>) {
        if kind == "err"
            && let Some(doc) = id.strip_prefix("s:")
        {
            {
                let mut state = self.lock();
                let Some(cell) = state.cells.get_mut(doc) else {
                    return;
                };
                cell.absent = true;
                cell.rev = None;
                cell.data = None;
            }
            self.tell(doc);
            return;
        }
        let pending = {
            let mut state = self.lock();
            let Some(pending) = state.pending.remove(&id) else {
                return;
            };
            if let Some(query) = &pending.query
                && state.newest.get(query) != Some(&id)
            {
                return;
            }
            pending
        };
        let mut take = |key: &str| msg.remove(key).unwrap_or(Value::Null);
        let text = |v: Value| v.as_str().unwrap_or_default().to_owned();
        let reply = match kind {
            "done" => Ok(take("data")),
            "results" => Ok(take("items")),
            "preview" => Ok(take("diff")),
            "cfg.val" => Ok(take("v")),
            "cfg.why" => Ok(take("layers")),
            "applied" => Ok(Value::Object(msg)),
            "rejected" => Err(Failure {
                kind: "rejected".into(),
                msg: String::new(),
                errors: match take("errors") {
                    Value::Array(errors) => errors,
                    _ => Vec::new(),
                },
            }),
            _ => Err(Failure {
                kind: text(take("kind")),
                msg: text(take("msg")),
                errors: Vec::new(),
            }),
        };
        (pending.then)(reply);
    }

    fn down(&self) {
        let (pending, refused) = {
            let mut state = self.lock();
            state.out = None;
            let refused = state.link == LinkState::Refused;
            if !refused {
                state.link = LinkState::Down;
            }
            state.newest.clear();
            (std::mem::take(&mut state.pending), refused)
        };
        for (_, pending) in pending {
            (pending.then)(Err(Failure::link()));
        }
        if !refused {
            (self.sink)(Event::Link(LinkState::Down));
        }
    }
}

/// Reads one connection to its end. True when the daemon had welcomed it.
fn run(shared: &Weak<Shared>, stream: UnixStream) -> bool {
    let Some(strong) = shared.upgrade() else {
        return false;
    };
    let Ok(out) = stream.try_clone() else {
        return false;
    };
    {
        let mut state = strong.lock();
        state.out = Some(out);
        let hello = strong.hello();
        state.send(&hello);
    }
    drop(strong);
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    let mut welcomed = false;
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let Some(shared) = shared.upgrade() else {
            return welcomed;
        };
        if !line.trim().is_empty() {
            shared.handle(line.trim_end());
        }
        welcomed |= shared.lock().link == LinkState::Up;
        // The i18n snapshot is 400 KiB: its line must not stay allocated for good.
        if line.capacity() > 64 * 1024 {
            line = String::new();
        }
    }
    if let Some(shared) = shared.upgrade() {
        shared.down();
    }
    welcomed
}

fn keep_connected(shared: Weak<Shared>) {
    let mut wait = RETRY_FIRST;
    let mut lost = Instant::now();
    loop {
        let Some(strong) = shared.upgrade() else {
            return;
        };
        if strong.lock().link == LinkState::Refused {
            return;
        }
        let path = strong.socket();
        drop(strong);
        if let Ok(stream) = UnixStream::connect(&path)
            && run(&shared, stream)
        {
            wait = RETRY_FIRST;
            lost = Instant::now();
        }
        std::thread::sleep(wait);
        // At login the daemon comes up beside the frontend: the first frame waits for it, so it is asked often then.
        if lost.elapsed() > RETRY_SOON {
            wait = (wait * 2).min(RETRY_LAST);
        }
    }
}

impl Client {
    /// Starts the connection and its reader thread. `sink` is called on that thread.
    pub fn start(options: Options, sink: impl Fn(Event) + Send + Sync + 'static) -> Client {
        let shared = Arc::new(Shared {
            options,
            state: Mutex::new(State {
                link: LinkState::Down,
                instance: String::new(),
                out: None,
                cells: HashMap::new(),
                pending: HashMap::new(),
                newest: HashMap::new(),
                next_id: 0,
            }),
            sink: Box::new(sink),
        });
        let weak = Arc::downgrade(&shared);
        let reader = weak.clone();
        std::thread::Builder::new()
            .name("kurashi-ipc".into())
            .stack_size(512 * 1024)
            .spawn(move || keep_connected(reader))
            .expect("the ipc thread starts");
        Client {
            shared,
            _closer: Arc::new(Closer(weak)),
        }
    }

    pub fn link(&self) -> LinkState {
        self.shared.lock().link
    }

    /// Wants a document until the `Watch` is dropped.
    #[must_use = "the document is let go with the Watch"]
    pub fn watch(&self, doc: &str) -> Watch {
        let mut state = self.shared.lock();
        let name = match state.cells.get_key_value(doc) {
            Some((name, _)) => name.clone(),
            None => Arc::from(doc),
        };
        let cell = state.cells.entry(name.clone()).or_default();
        cell.uses += 1;
        if cell.uses == 1 && state.link == LinkState::Up {
            state.subscribe(doc);
        }
        Watch {
            shared: self.shared.clone(),
            doc: name,
        }
    }

    /// The document as it stands; nothing while it is not wanted, not here yet or not served.
    pub fn doc(&self, doc: &str) -> Option<Arc<Value>> {
        let mut state = self.shared.lock();
        let cell = state.cells.get_mut(doc)?;
        cell.told = false;
        cell.data.clone()
    }

    /// Whether the daemon said that it does not serve a wanted document.
    pub fn is_absent(&self, doc: &str) -> bool {
        self.shared.lock().cells.get(doc).is_some_and(|c| c.absent)
    }

    fn request(&self, mut msg: Value, query: Option<&str>, then: OnReply) {
        {
            let mut state = self.shared.lock();
            if state.link == LinkState::Up {
                state.next_id += 1;
                let id = state.next_id.to_string();
                msg["id"] = Value::from(id.clone());
                if let Some(kind) = query {
                    state.newest.insert(kind.to_owned(), id.clone());
                }
                state.pending.insert(
                    id,
                    Pending {
                        query: query.map(str::to_owned),
                        then,
                    },
                );
                state.send(&msg);
                return;
            }
        }
        then(Err(Failure::link()));
    }

    /// Runs an action and forgets the answer (a refusal is logged).
    pub fn act(&self, action: &str, args: Value) {
        let name = action.to_owned();
        self.act_then(action, args, move |reply| {
            if let Err(e) = reply {
                log::info!("{name}: {} ({})", e.msg, e.kind);
            }
        });
    }

    /// Runs an action; `then` is called on the reader thread with its answer.
    pub fn act_then(&self, action: &str, args: Value, then: impl FnOnce(Reply) + Send + 'static) {
        let args = if args.is_null() { json!({}) } else { args };
        self.request(
            json!({"t": "act", "action": action, "args": args}),
            None,
            Box::new(then),
        );
    }

    /// Asks a query. Only the newest of a kind is answered: `then` of an older one is dropped uncalled.
    pub fn query(&self, kind: &str, q: &str, then: impl FnOnce(Reply) + Send + 'static) {
        self.request(
            json!({"t": "query", "kind": kind, "q": q}),
            Some(kind),
            Box::new(then),
        );
    }

    /// One atomic, undoable change: `ops` as in PROTOCOL §5.
    pub fn apply(&self, ops: Value, then: impl FnOnce(Reply) + Send + 'static) {
        self.request(json!({"t": "apply", "ops": ops}), None, Box::new(then));
    }

    pub fn undo(&self, then: impl FnOnce(Reply) + Send + 'static) {
        self.request(json!({"t": "undo"}), None, Box::new(then));
    }

    pub fn redo(&self, then: impl FnOnce(Reply) + Send + 'static) {
        self.request(json!({"t": "redo"}), None, Box::new(then));
    }

    /// Every layer that has the key (`cfg.why`).
    pub fn explain(&self, key: &str, then: impl FnOnce(Reply) + Send + 'static) {
        self.request(
            json!({"t": "cfg.explain", "key": key}),
            None,
            Box::new(then),
        );
    }

    /// A value that moves many times a second (a drag). The daemon keeps the newest per tick.
    pub fn intent(&self, key: &str, value: impl Into<Value>) {
        let msg = json!({"t": "intent", "key": key, "value": value.into(),
            "origin": self.shared.options.name, "coalesce": true});
        self.shared.lock().send(&msg);
    }

    /// A message as it is, for the mock's control messages (tests and benchmarks).
    pub fn raw(&self, msg: &Value) -> bool {
        self.shared.lock().send(msg)
    }
}
