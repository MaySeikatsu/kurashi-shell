//! The client against `kurashi-mock` (from KURASHI_BIN_DIR, else the checkout's target/debug). Without the binary the
//! test says so and passes: the crate can live without the shell's checkout.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::time::Duration;

use kurashi_client::{
    Client, Event, Layout, LinkState, Look, Options, Rgba, Strings, Tokens, json,
};

struct Mock(Child, PathBuf);

impl Drop for Mock {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let _ = std::fs::remove_file(&self.1);
    }
}

fn mock() -> Option<Mock> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let bin = std::env::var_os("KURASHI_BIN_DIR")
        .map_or_else(|| root.join("target/debug"), PathBuf::from)
        .join("kurashi-mock");
    if !bin.exists() {
        eprintln!("skipped: no {}", bin.display());
        return None;
    }
    let socket = std::env::temp_dir().join(format!("kc-mock-{}.sock", std::process::id()));
    let child = Command::new(bin)
        .arg("--socket")
        .arg(&socket)
        .env("KURASHI_DATA_DIR", root)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    Some(Mock(child, socket))
}

#[test]
fn the_mock_serves_the_shells_first_documents() {
    let Some(mock) = mock() else { return };
    let (tx, rx) = channel();
    let options = Options {
        socket: Some(mock.1.clone()),
        name: "test".into(),
        scope: None,
    };
    let client = Client::start(options, move |e| drop(tx.send(e)));
    let names = ["theme", "i18n", "runtime.layout", "svc.audio"];
    let _watches = names.map(|d| client.watch(d));
    let wait = Duration::from_secs(10);
    let mut seen = Vec::new();
    while seen.len() < names.len() {
        match rx.recv_timeout(wait).expect("the mock answers") {
            Event::Doc(d) => seen.push(d),
            Event::Link(state) => assert_ne!(state, LinkState::Refused),
        }
    }
    let tokens = Tokens::new(client.doc("theme"));
    assert!(
        tokens
            .maybe_color("color.accent")
            .is_some_and(|c| c != Rgba::CLEAR)
    );
    assert!(tokens.curves().open.ms() > 0.0);
    assert!(Strings::new(client.doc("i18n")).has("island.quick.back"));
    let layout = Layout::read(client.doc("runtime.layout").as_deref());
    assert!(layout.outputs.contains_key("HEADLESS-1"));

    let before = client.doc("svc.audio").unwrap().on("muted");
    let (tx, answer) = channel();
    client.act_then("audio.mute.toggle", json!({}), move |r| drop(tx.send(r)));
    answer.recv_timeout(wait).unwrap().unwrap();
    while rx.recv_timeout(wait).unwrap() != Event::Doc("svc.audio".into()) {}
    assert_eq!(client.doc("svc.audio").unwrap().on("muted"), !before);

    client.intent("audio.volume", 0.25);
    while client.doc("svc.audio").unwrap().num("volume") != 0.25 {
        rx.recv_timeout(wait).unwrap();
    }
}
