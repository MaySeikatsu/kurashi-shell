mod common;

use std::collections::HashMap;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use common::{Rec, TestBus, assert_no_null};
use futures_util::StreamExt;
use kurashi_notify::{
    Commands, DocSink, MAX_BODY_BYTES, MAX_SUMMARY_BYTES, NotifyConfig, NotifyHandle, Server,
};
use tokio::sync::mpsc;
use zbus::zvariant::{StructureBuilder, Value};
use zbus::{Connection, MatchRule, MessageStream};

type Hints = HashMap<&'static str, Value<'static>>;

struct Fixture {
    _bus: TestBus,
    rec: std::sync::Arc<Rec>,
    cmds: Commands,
    _handle: NotifyHandle,
    client: Connection,
    dest: String,
    sigs: mpsc::UnboundedReceiver<String>,
    cache: tempfile::TempDir,
}

async fn fixture(tweak: impl FnOnce(&mut NotifyConfig)) -> Fixture {
    let bus = TestBus::start();
    let rec = Rec::new();
    let server = bus.conn().await;
    let dest = server.unique_name().unwrap().to_string();
    let cache = tempfile::tempdir().unwrap();
    let mut cfg = NotifyConfig::new(cache.path().join("img"));
    cfg.claim_name = false;
    tweak(&mut cfg);
    let (handle, cmds) = Server::serve(server, rec.clone(), cfg).await.unwrap();

    let client = bus.conn().await;
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface("org.freedesktop.Notifications")
        .unwrap()
        .build();
    let mut stream = MessageStream::for_match_rule(rule, &client, None)
        .await
        .unwrap();
    let (tx, sigs) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Some(Ok(m)) = stream.next().await {
            let h = m.header();
            let member = h.member().unwrap().to_string();
            let body = m.body();
            let s = match member.as_str() {
                "NotificationClosed" => {
                    let (id, r): (u32, u32) = body.deserialize().unwrap();
                    format!("closed:{id}:{r}")
                }
                "ActionInvoked" => {
                    let (id, k): (u32, String) = body.deserialize().unwrap();
                    format!("action:{id}:{k}")
                }
                "NotificationReplied" => {
                    let (id, t): (u32, String) = body.deserialize().unwrap();
                    format!("replied:{id}:{t}")
                }
                _ => continue,
            };
            let _ = tx.send(s);
        }
    });
    Fixture {
        _bus: bus,
        rec,
        cmds,
        _handle: handle,
        client,
        dest,
        sigs,
        cache,
    }
}

impl Fixture {
    async fn notify(
        &self,
        replaces: u32,
        summary: &str,
        body: &str,
        actions: &[&str],
        hints: Hints,
        timeout: i32,
    ) -> u32 {
        let actions: Vec<String> = actions.iter().map(|s| s.to_string()).collect();
        let r = self
            .client
            .call_method(
                Some(self.dest.as_str()),
                "/org/freedesktop/Notifications",
                Some("org.freedesktop.Notifications"),
                "Notify",
                &(
                    "app", replaces, "icon", summary, body, actions, hints, timeout,
                ),
            )
            .await
            .unwrap();
        r.body().deserialize().unwrap()
    }

    async fn call<B: serde::Serialize + zbus::zvariant::DynamicType>(
        &self,
        method: &str,
        body: &B,
    ) -> zbus::Message {
        self.client
            .call_method(
                Some(self.dest.as_str()),
                "/org/freedesktop/Notifications",
                Some("org.freedesktop.Notifications"),
                method,
                body,
            )
            .await
            .unwrap()
    }

    async fn sig(&mut self) -> String {
        tokio::time::timeout(Duration::from_secs(5), self.sigs.recv())
            .await
            .expect("signal timeout")
            .unwrap()
    }
}

fn urgency(u: u8) -> Hints {
    HashMap::from([("urgency", Value::U8(u))])
}

#[tokio::test]
async fn notify_creates_document() {
    let f = fixture(|_| {}).await;
    let init = f.rec.wait("initial", |_| true).await;
    assert_eq!(init["items"], serde_json::json!([]));
    let id = f
        .notify(0, "Hi", "body", &["default", "Open"], HashMap::new(), -1)
        .await;
    assert_eq!(id, 1);
    let d = f
        .rec
        .wait("item", |d| d["items"].as_array().unwrap().len() == 1)
        .await;
    assert_no_null(&d);
    assert_eq!(d["toasts"], serde_json::json!([1]));
    assert_eq!(d["unread"], 1);
    assert_eq!(d["items"][0]["summary"], "Hi");
    assert_eq!(d["items"][0]["actions"][0]["label"], "Open");
    assert_eq!(d["items"][0]["urgency"], "normal");
    f.cmds.mark_read(1);
    let d = f.rec.wait("read", |d| d["unread"] == 0).await;
    assert_eq!(
        d["toasts"],
        serde_json::json!([1]),
        "read does not hide toast"
    );
}

#[tokio::test]
async fn replaces_id_updates_in_place() {
    let f = fixture(|_| {}).await;
    let a = f.notify(0, "one", "", &[], HashMap::new(), 0).await;
    let b = f.notify(a, "two", "", &[], HashMap::new(), 0).await;
    assert_eq!(a, b);
    let d = f
        .rec
        .wait("replaced", |d| d["items"][0]["summary"] == "two")
        .await;
    assert_eq!(d["items"].as_array().unwrap().len(), 1);
    let c = f.notify(0, "three", "", &[], HashMap::new(), 0).await;
    assert_ne!(c, a);
    let d = f
        .rec
        .wait("two items", |d| d["items"].as_array().unwrap().len() == 2)
        .await;
    assert_eq!(d["items"][0]["summary"], "three", "newest first");
}

#[tokio::test]
async fn expiry_via_deadline() {
    let mut f = fixture(|_| {}).await;
    let id = f.notify(0, "t", "", &[], HashMap::new(), 150).await;
    let d = f
        .rec
        .wait("toast", |d| d["toasts"] == serde_json::json!([id]))
        .await;
    assert!(d["items"][0]["expires_at"].is_u64());
    assert_eq!(f.sig().await, format!("closed:{id}:1"));
    let d = f
        .rec
        .wait("expired", |d| d["toasts"] == serde_json::json!([]))
        .await;
    assert_eq!(d["items"].as_array().unwrap().len(), 1, "stays in history");
    assert!(d["items"][0].get("expires_at").is_none());
}

#[tokio::test]
async fn default_timeout_from_config_and_zero_never() {
    let mut f = fixture(|c| c.timeout_normal_ms = 100).await;
    let never = f.notify(0, "never", "", &[], HashMap::new(), 0).await;
    let dflt = f.notify(0, "dflt", "", &[], HashMap::new(), -1).await;
    assert_eq!(f.sig().await, format!("closed:{dflt}:1"));
    let d = f
        .rec
        .wait("only never", |d| d["toasts"] == serde_json::json!([never]))
        .await;
    assert_no_null(&d);
}

#[tokio::test]
async fn dnd_stores_silently_critical_ignores() {
    let f = fixture(|c| c.dnd = true).await;
    let quiet = f.notify(0, "q", "", &[], HashMap::new(), 0).await;
    let loud = f.notify(0, "c", "", &[], urgency(2), 0).await;
    let d = f
        .rec
        .wait("both", |d| d["items"].as_array().unwrap().len() == 2)
        .await;
    assert_eq!(d["dnd"], true);
    assert_eq!(d["toasts"], serde_json::json!([loud]));
    assert!(
        d["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["id"] == quiet)
    );
    f.cmds.set_dnd(false);
    f.rec.wait("dnd off", |d| d["dnd"] == false).await;
}

#[tokio::test]
async fn dnd_until_turns_itself_off_once() {
    fn now_ms() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
    }
    let f = fixture(|_| {}).await;
    let until = now_ms() + 400;
    f.cmds.set_dnd_until(until);
    let d = f.rec.wait("dnd until", |d| d["dnd"] == true).await;
    assert_eq!(d["dnd_until"], until);

    // The timer ends it: off, and no until left in the document.
    let d = f.rec.wait("dnd ended", |d| d["dnd"] == false).await;
    assert!(d.get("dnd_until").is_none());
    assert_no_null(&d);
    // Once: nothing is published after the end (idle is silent, rule 5).
    let settled = f.rec.count();
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(f.rec.count(), settled, "a document after the end");

    // An indefinite do-not-disturb drops a pending end time; a time already past is off at once.
    f.cmds.set_dnd_until(now_ms() + 60_000);
    f.rec.wait("timed again", |d| d["dnd_until"].is_u64()).await;
    f.cmds.set_dnd(true);
    let d = f.rec.wait("indefinite", |d| d["dnd"] == true).await;
    assert!(d.get("dnd_until").is_none());
    f.cmds.set_dnd_until(now_ms().saturating_sub(1));
    f.rec.wait("past means off", |d| d["dnd"] == false).await;
}

#[tokio::test]
async fn a_hold_silences_names_itself_can_be_waived_and_ends_by_itself() {
    use kurashi_notify::Hold;
    use std::collections::BTreeMap;
    fn now_ms() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
    }
    let f = fixture(|_| {}).await;
    let focus = |until: u64| {
        BTreeMap::from([(
            "timer:focus".to_string(),
            Hold {
                label: "Focus · Report".into(),
                until_ms: Some(until),
            },
        )])
    };
    let until = now_ms() + 60_000;
    f.cmds.set_holds(&focus(until));
    let d = f.rec.wait("held", |d| d["dnd"] == true).await;
    assert_eq!(d["dnd_own"], false, "the user's switch stays off");
    assert_eq!(d["held_by"][0]["by"], "timer:focus");
    assert_eq!(d["held_by"][0]["label"], "Focus · Report");
    assert_eq!(d["held_by"][0]["until"], until);
    assert_no_null(&d);
    // The golden fixture's shape (rule 6): the same keys on the document and on a hold.
    let golden: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/ipc/server/snap_notifications_held.json"
    ))
    .unwrap();
    let keys = |v: &serde_json::Value| -> Vec<String> {
        let mut k: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
        k.sort();
        k
    };
    assert_eq!(keys(&d), keys(&golden["data"]));
    assert_eq!(keys(&d["held_by"][0]), keys(&golden["data"]["held_by"][0]));
    let quiet = f.notify(0, "q", "", &[], HashMap::new(), 0).await;
    let d = f
        .rec
        .wait("stored", |d| d["items"].as_array().unwrap().len() == 1)
        .await;
    assert_eq!(d["toasts"], serde_json::json!([]), "held: no toast");
    assert_eq!(d["items"][0]["id"], quiet);

    // Let through: the same hold stays waived; a changed one (the next round) holds again.
    f.cmds.waive_holds();
    let d = f.rec.wait("waived", |d| d["dnd"] == false).await;
    assert_eq!(d["held_by"][0]["waived"], true);
    f.cmds.set_holds(&focus(until));
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(
        f.rec.last().unwrap()["dnd"],
        false,
        "unchanged: still waived"
    );
    f.cmds.set_holds(&focus(until + 1));
    f.rec.wait("held again", |d| d["dnd"] == true).await;

    // A short hold ends by itself, and releasing all leaves the document as it was without holds.
    f.cmds.set_holds(&focus(now_ms() + 300));
    let d = f
        .rec
        .wait("ended", |d| d["dnd"] == false && d.get("held_by").is_none())
        .await;
    assert!(d.get("dnd_own").is_none());
    f.cmds.set_holds(&BTreeMap::new());
}

#[tokio::test]
async fn actions_round_trip_with_signals() {
    let mut f = fixture(|_| {}).await;
    let id = f
        .notify(
            0,
            "a",
            "",
            &["default", "Open", "x", "X"],
            HashMap::new(),
            0,
        )
        .await;
    f.cmds.invoke_action(id, "bogus").await;
    f.cmds.invoke_action(id, "x").await;
    assert_eq!(f.sig().await, format!("action:{id}:x"));
    assert_eq!(f.sig().await, format!("closed:{id}:2"));
    let d = f
        .rec
        .wait("gone", |d| d["items"].as_array().unwrap().is_empty())
        .await;
    assert_eq!(d["unread"], 0);

    // Resident: action fires, toast hides, history keeps it, no Closed signal.
    let r = f
        .notify(
            0,
            "r",
            "",
            &["k", "K"],
            HashMap::from([("resident", Value::Bool(true))]),
            0,
        )
        .await;
    f.cmds.invoke_action(r, "k").await;
    assert_eq!(f.sig().await, format!("action:{r}:k"));
    let d = f
        .rec
        .wait("resident kept", |d| d["toasts"] == serde_json::json!([]))
        .await;
    assert_eq!(d["items"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn inline_reply_signal() {
    let mut f = fixture(|_| {}).await;
    let id = f.notify(0, "m", "", &[], HashMap::new(), 0).await;
    f.cmds.reply(id, "hello").await;
    assert_eq!(f.sig().await, format!("replied:{id}:hello"));
    assert_eq!(f.sig().await, format!("closed:{id}:2"));
}

#[tokio::test]
async fn close_reasons() {
    let mut f = fixture(|_| {}).await;
    let a = f.notify(0, "a", "", &[], HashMap::new(), 0).await;
    let b = f.notify(0, "b", "", &[], HashMap::new(), 0).await;
    let c = f.notify(0, "c", "", &[], HashMap::new(), 0).await;
    f.call("CloseNotification", &(a,)).await;
    assert_eq!(f.sig().await, format!("closed:{a}:3"));
    f.cmds.dismiss(b).await;
    assert_eq!(f.sig().await, format!("closed:{b}:2"));
    f.cmds.dismiss_all().await;
    assert_eq!(f.sig().await, format!("closed:{c}:2"));
    f.rec
        .wait("empty", |d| d["items"].as_array().unwrap().is_empty())
        .await;
    // Unknown id: no signal, no panic.
    f.cmds.dismiss(999).await;
}

#[tokio::test]
async fn markup_is_sanitised() {
    let f = fixture(|_| {}).await;
    f.notify(
        0,
        "s",
        "<b>ok</b><script>steal()</script><img src=\"file:///etc/passwd\"/> <a href=\"javascript:x\">l</a>",
        &[],
        HashMap::new(),
        0,
    )
    .await;
    let d = f
        .rec
        .wait("item", |d| !d["items"].as_array().unwrap().is_empty())
        .await;
    assert_eq!(d["items"][0]["body"], "<b>ok</b> l");
}

#[tokio::test]
async fn oversized_summary_and_body_are_cut_with_ellipsis() {
    let f = fixture(|_| {}).await;
    let long = "x".repeat(1 << 20);
    f.notify(0, &long, &long, &[], HashMap::new(), 0).await;
    let d = f
        .rec
        .wait("item", |d| !d["items"].as_array().unwrap().is_empty())
        .await;
    let item = &d["items"][0];
    let summary = item["summary"].as_str().unwrap();
    let body = item["body"].as_str().unwrap();
    let ell = '…'.len_utf8();
    assert_eq!(summary.len(), MAX_SUMMARY_BYTES + ell);
    assert!(summary.ends_with('…'));
    assert_eq!(body.len(), MAX_BODY_BYTES + ell);
    assert!(body.ends_with('…'));
}

#[tokio::test]
async fn image_hint_is_cached_as_file() {
    let f = fixture(|_| {}).await;
    let px: Vec<u8> = (0..2 * 2).flat_map(|i| [i * 10, 0, 255, 255]).collect();
    let img = StructureBuilder::new()
        .add_field(2i32)
        .add_field(2i32)
        .add_field(8i32)
        .add_field(true)
        .add_field(8i32)
        .add_field(4i32)
        .add_field(px)
        .build()
        .unwrap();
    f.notify(
        0,
        "pic",
        "",
        &[],
        HashMap::from([("image-data", Value::Structure(img))]),
        0,
    )
    .await;
    let d = f
        .rec
        .wait("image", |d| d["items"][0].get("image").is_some())
        .await;
    let path = d["items"][0]["image"].as_str().unwrap();
    assert!(path.starts_with(f.cache.path().to_str().unwrap()));
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(&bytes[1..4], b"PNG");
    assert!(
        !d.to_string().contains("255, 255"),
        "no pixel data in the doc"
    );
}

#[tokio::test]
async fn history_is_bounded() {
    let f = fixture(|c| c.history_max = 3).await;
    for i in 0..5 {
        f.notify(0, &format!("n{i}"), "", &[], HashMap::new(), 0)
            .await;
    }
    let d = f
        .rec
        .wait("bounded", |d| d["items"][0]["summary"] == "n4")
        .await;
    assert_eq!(d["items"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn capabilities_and_server_information() {
    let f = fixture(|_| {}).await;
    let caps: Vec<String> = f
        .call("GetCapabilities", &())
        .await
        .body()
        .deserialize()
        .unwrap();
    for c in [
        "body",
        "body-markup",
        "actions",
        "icon-static",
        "persistence",
    ] {
        assert!(caps.iter().any(|x| x == c), "missing {c}");
    }
    let (name, _vendor, _ver, spec): (String, String, String, String) = f
        .call("GetServerInformation", &())
        .await
        .body()
        .deserialize()
        .unwrap();
    assert_eq!(name, "kurashi");
    assert_eq!(spec, "1.2");
}

/// Panics once, inside the state lock, then records like `Rec`.
struct PanicOnce {
    armed: AtomicBool,
    rec: Arc<Rec>,
}

impl DocSink for PanicOnce {
    fn set(&self, doc: serde_json::Value) {
        if self.armed.swap(false, Ordering::SeqCst) {
            panic!("sink failure (test)");
        }
        self.rec.set(doc);
    }
}

#[tokio::test]
async fn panicking_sink_does_not_wedge_the_server() {
    let bus = TestBus::start();
    let conn = bus.conn().await;
    let cache = tempfile::tempdir().unwrap();
    let mut cfg = NotifyConfig::new(cache.path().join("img"));
    cfg.claim_name = false;
    let sink = Arc::new(PanicOnce {
        armed: AtomicBool::new(false),
        rec: Rec::new(),
    });
    let (_h, cmds) = Server::serve(conn, sink.clone(), cfg).await.unwrap();
    sink.armed.store(true, Ordering::SeqCst);
    // The sink panics while the state lock is held; catch it so the test can carry on.
    let crashed = std::panic::catch_unwind(AssertUnwindSafe(|| cmds.set_dnd(true)));
    assert!(crashed.is_err());
    // The mutex is now poisoned and the sink never took `dnd: true`: the same change must reach
    // it again, and later mutations must still work.
    cmds.set_dnd(true);
    assert_eq!(sink.rec.last().unwrap()["dnd"], true);
    cmds.set_dnd(false);
    assert_eq!(sink.rec.last().unwrap()["dnd"], false);
}

#[tokio::test]
async fn claims_name_only_when_told() {
    // Private bus only: claim_name = true here never touches the user's session.
    let bus = TestBus::start();
    let conn = bus.conn().await;
    let cache = tempfile::tempdir().unwrap();
    let dbus = zbus::fdo::DBusProxy::new(&conn).await.unwrap();
    let name = zbus::names::BusName::try_from("org.freedesktop.Notifications").unwrap();

    let mut cfg = NotifyConfig::new(cache.path().into());
    cfg.claim_name = false;
    let (h, _c) = Server::serve(conn.clone(), Rec::new(), cfg).await.unwrap();
    assert!(!dbus.name_has_owner(name.clone()).await.unwrap());
    drop(h);

    let conn2 = bus.conn().await;
    let dbus2 = zbus::fdo::DBusProxy::new(&conn2).await.unwrap();
    let cfg = NotifyConfig::new(cache.path().into());
    let (_h, _c) = Server::serve(conn2, Rec::new(), cfg).await.unwrap();
    assert!(dbus2.name_has_owner(name).await.unwrap());
}
