//! The client against a small server of its own: what it sends, and what it makes of the daemon's messages (the fixtures).

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use kurashi_client::{Client, Event, LinkState, Look, Options, Value, json};

const WAIT: Duration = Duration::from_secs(5);

fn fixtures() -> PathBuf {
    std::env::var_os("KURASHI_FIXTURES").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ipc"),
        PathBuf::from,
    )
}

fn fixture(name: &str) -> Value {
    let path = fixtures().join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

struct Server {
    listener: UnixListener,
    path: PathBuf,
}

struct Peer {
    lines: BufReader<UnixStream>,
    out: UnixStream,
}

impl Server {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("kc-{}-{name}.sock", std::process::id()));
        let _ = std::fs::remove_file(&path);
        Server {
            listener: UnixListener::bind(&path).unwrap(),
            path,
        }
    }

    fn client(&self) -> (Client, Receiver<Event>) {
        let (tx, rx) = channel();
        let options = Options {
            socket: Some(self.path.clone()),
            name: "test".into(),
            scope: None,
        };
        (Client::start(options, move |e| drop(tx.send(e))), rx)
    }

    fn accept(&self) -> Peer {
        let (stream, _) = self.listener.accept().unwrap();
        stream.set_read_timeout(Some(WAIT)).unwrap();
        Peer {
            lines: BufReader::new(stream.try_clone().unwrap()),
            out: stream,
        }
    }

    /// Accepts, and answers the hello.
    fn welcome(&self, instance: &str) -> Peer {
        let mut peer = self.accept();
        assert_eq!(peer.read()["t"], "hello");
        peer.write(
            &json!({"t": "welcome", "v": 1, "server": "t", "caps": [], "instance": instance}),
        );
        peer
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

impl Peer {
    fn read(&mut self) -> Value {
        let mut line = String::new();
        self.lines.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }
    fn write(&mut self, msg: &Value) {
        writeln!(self.out, "{msg}").unwrap();
    }
}

fn doc(name: &str) -> Event {
    Event::Doc(name.into())
}

#[test]
fn hello_and_sub_have_the_protocols_shape() {
    let server = Server::new("hello");
    let (client, events) = server.client();
    let _watch = client.watch("svc.audio");
    let mut peer = server.accept();
    let mut hello = peer.read();
    hello["client"] = "frontend".into();
    assert_eq!(hello, fixture("client/hello.json"));
    peer.write(&fixture("server/welcome.json"));
    assert_eq!(events.recv_timeout(WAIT), Ok(Event::Link(LinkState::Up)));
    let mut sub = peer.read();
    sub["id"] = "1".into();
    assert_eq!(sub, fixture("client/sub.json"));
}

#[test]
fn a_patch_is_applied_and_a_gap_asks_again() {
    let server = Server::new("patch");
    let (client, events) = server.client();
    let _watch = client.watch("svc.audio");
    let mut peer = server.welcome("a");
    events.recv_timeout(WAIT).unwrap();
    peer.read();
    peer.write(&fixture("server/snap.json"));
    assert_eq!(events.recv_timeout(WAIT), Ok(doc("svc.audio")));
    assert_eq!(client.doc("svc.audio").unwrap().num("volume"), 0.5);
    peer.write(&fixture("server/patch.json"));
    assert_eq!(events.recv_timeout(WAIT), Ok(doc("svc.audio")));
    assert_eq!(client.doc("svc.audio").unwrap().num("volume"), 0.62);
    peer.write(&json!({"t": "patch", "doc": "svc.audio", "rev": 50, "ops": {"volume": 1}}));
    assert_eq!(peer.read(), fixture("client/resync.json"));
    assert_eq!(client.doc("svc.audio").unwrap().num("volume"), 0.62);
}

#[test]
fn a_change_is_told_once_until_it_is_read() {
    let server = Server::new("once");
    let (client, events) = server.client();
    let _watch = client.watch("d");
    let mut peer = server.welcome("a");
    events.recv_timeout(WAIT).unwrap();
    peer.read();
    peer.write(&json!({"t": "snap", "doc": "d", "rev": 1, "data": {"n": 0}}));
    for n in 1..=5 {
        peer.write(&json!({"t": "patch", "doc": "d", "rev": n + 1, "ops": {"n": n}}));
    }
    // (an answer after them: the five have been handled)
    let (tx, rx) = channel();
    client.act_then("x", json!({}), move |r| drop(tx.send(r)));
    let id = peer.read()["id"].clone();
    peer.write(&json!({"t": "done", "id": id}));
    rx.recv_timeout(WAIT).unwrap().unwrap();
    assert_eq!(events.try_iter().collect::<Vec<_>>(), [doc("d")]);
    assert_eq!(client.doc("d").unwrap().int("n"), 5);
}

#[test]
fn uses_are_counted() {
    let server = Server::new("uses");
    let (client, events) = server.client();
    let mut peer = server.welcome("a");
    events.recv_timeout(WAIT).unwrap();
    let first = client.watch("d");
    let second = client.watch("d");
    assert_eq!(peer.read()["t"], "sub");
    drop(first);
    drop(second);
    assert_eq!(peer.read(), json!({"t": "unsub", "doc": "d"}));
    assert!(client.doc("d").is_none());
}

#[test]
fn answers_find_their_question_and_stale_ones_are_dropped() {
    let server = Server::new("answers");
    let (client, events) = server.client();
    let mut peer = server.welcome("a");
    events.recv_timeout(WAIT).unwrap();
    let (tx, rx) = channel();
    for q in ["f", "fi"] {
        let tx = tx.clone();
        client.query("launcher", q, move |r| drop(tx.send((q, r))));
    }
    let ids = [peer.read()["id"].clone(), peer.read()["id"].clone()];
    for id in ids {
        peer.write(&json!({"t": "results", "id": id, "items": [1]}));
    }
    assert_eq!(rx.recv_timeout(WAIT), Ok(("fi", Ok(json!([1])))));
    assert!(rx.try_recv().is_err());

    let (tx, rx) = channel();
    client.apply(json!([{"set": "a", "value": 1}]), move |r| drop(tx.send(r)));
    let mut rejected = fixture("server/rejected.json");
    rejected["id"] = peer.read()["id"].clone();
    peer.write(&rejected);
    let failure = rx.recv_timeout(WAIT).unwrap().unwrap_err();
    assert_eq!(failure.errors[0].text("code"), "error.range");
}

#[test]
fn a_lost_link_fails_what_waits_and_comes_back() {
    let server = Server::new("lost");
    let (client, events) = server.client();
    let _watch = client.watch("d");
    let mut peer = server.welcome("a");
    events.recv_timeout(WAIT).unwrap();
    peer.read();
    peer.write(&json!({"t": "snap", "doc": "d", "rev": 7, "data": {"n": 1}}));
    events.recv_timeout(WAIT).unwrap();
    assert!(client.doc("d").is_some());
    let (tx, rx) = channel();
    client.act_then("x", json!({}), move |r| drop(tx.send(r)));
    peer.read();
    drop(peer);
    assert_eq!(
        rx.recv_timeout(WAIT).unwrap().unwrap_err().msg,
        "disconnected"
    );
    assert_eq!(events.recv_timeout(WAIT), Ok(Event::Link(LinkState::Down)));
    // The last state stays, marked stale by the link; another daemon's welcome clears it.
    assert!(client.doc("d").is_some());
    let mut peer = server.welcome("b");
    assert_eq!(events.recv_timeout(WAIT), Ok(Event::Link(LinkState::Up)));
    assert_eq!(events.recv_timeout(WAIT), Ok(doc("d")));
    assert!(client.doc("d").is_none());
    assert_eq!(peer.read()["t"], "sub");
}

#[test]
fn a_document_nobody_serves_is_asked_for_again_when_a_mod_comes_up() {
    let server = Server::new("absent");
    let (client, events) = server.client();
    let _mods = client.watch("mods");
    let mut peer = server.welcome("a");
    events.recv_timeout(WAIT).unwrap();
    peer.read();
    let _watch = client.watch("mod.tea");
    let id = peer.read()["id"].clone();
    peer.write(&json!({"t": "err", "id": id, "kind": "unknown_doc", "msg": "no"}));
    assert_eq!(events.recv_timeout(WAIT), Ok(doc("mod.tea")));
    assert!(client.is_absent("mod.tea"));
    peer.write(&fixture("server/snap_mods.json"));
    assert_eq!(peer.read()["doc"], "mod.tea");
}

#[test]
fn a_refusal_is_final() {
    let server = Server::new("refused");
    let (client, events) = server.client();
    let mut peer = server.accept();
    peer.read();
    peer.write(&fixture("server/goodbye.json"));
    assert_eq!(
        events.recv_timeout(WAIT),
        Ok(Event::Link(LinkState::Refused))
    );
    drop(peer);
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(client.link(), LinkState::Refused);
    server.listener.set_nonblocking(true).unwrap();
    assert!(server.listener.accept().is_err(), "it must not come back");
}

/// Every document fixture is read by the typed views without a complaint.
#[test]
fn the_layout_fixture_reads() {
    let snap = fixture("server/snap_runtime_layout.json");
    let layout = kurashi_client::Layout::read(snap.get("data"));
    assert_ne!(layout, kurashi_client::Layout::default());
    for (name, output) in &layout.outputs {
        assert_eq!(output.edges.len(), 4, "{name}");
    }
}
