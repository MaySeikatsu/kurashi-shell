//! The documents against their fixtures (rule 6: `fixtures/ipc/server/snap_mod_anki.json`, `snap_mod_anki_review.json`):
//! every key the fixture has, the crate's document has, at every level. A changed shape is a contract change:
//! `KURASHI_WRITE_FIXTURES=1 cargo nextest run -p kurashi-mod-anki` writes them anew, with docs/ux/anki.md beside it.

mod fake;

use std::sync::Arc;

use fake::Fake;
use kurashi_mod_anki::launch::Launch;
use kurashi_mod_anki::{Cfg, Shared};
use kurashi_mod_kit::secret::MemoryKeyring;
use kurashi_mod_kit::texts::Texts;
use serde_json::{Map, Value, json};

const NOW_S: i64 = 1_795_870_800;

struct Quiet(Fake);

impl Launch for Quiet {
    fn on_path(&self, _program: &str) -> bool {
        true
    }
    fn anki(&self, _hidden: bool) -> std::io::Result<()> {
        self.0.state().closed = false;
        Ok(())
    }
    fn play(&self, _files: Vec<std::path::PathBuf>) -> std::io::Result<()> {
        Ok(())
    }
}

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ipc/server")
}

/// Every key path of `fixture` is in `doc` (arrays: their first element).
fn missing(fixture: &Value, doc: &Value, path: &str, out: &mut Vec<String>) {
    match (fixture, doc) {
        (Value::Object(f), Value::Object(d)) => {
            for (k, v) in f {
                match d.get(k) {
                    Some(dv) => missing(v, dv, &format!("{path}.{k}"), out),
                    None => out.push(format!("{path}.{k}")),
                }
            }
        }
        (Value::Array(f), Value::Array(d)) => {
            if let (Some(a), Some(b)) = (f.first(), d.first()) {
                missing(a, b, &format!("{path}[0]"), out);
            }
        }
        _ => {}
    }
}

/// A believable moment: Anki started by the shell, a session on 日本語 with a Japanese card's answer shown, a search
/// in Browse and a duplicate under Add.
async fn moment() -> (Value, Value) {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::new(dir.path().to_path_buf(), "2026-11-28", NOW_S);
    let s = Shared::new(
        kurashi_mod_anki::connect::Conn::new(Arc::new(fake.clone()), "http://127.0.0.1:8765"),
        Arc::new(Quiet(fake.clone())),
        Arc::new(MemoryKeyring::default()),
        Texts::default(),
        Arc::new(|| NOW_S * 1000),
        None,
        None,
    );
    let cfg = Cfg {
        deck: "日本語".into(),
        ..Cfg::default()
    };
    fake.state().closed = true;
    s.review_start(&cfg, None).await.unwrap();
    s.answer(&cfg, 3).await.unwrap();
    s.reveal(&cfg, None).await.unwrap();
    s.search(&cfg, "猫").await.unwrap();
    let mut f = Map::new();
    f.insert("Expression".into(), json!("猫"));
    s.check(&cfg, "日本語", "Japanese", &f).await;
    s.ask_view("review", None, None);
    (s.document(&cfg), s.review_document(&cfg))
}

fn envelope(doc: &str, data: &Value) -> Value {
    json!({"t": "snap", "id": "s1", "doc": doc, "rev": 1, "data": data})
}

#[tokio::test]
async fn the_documents_have_the_fixtures_shape() {
    let (doc, review) = moment().await;
    for (file, name, data) in [
        ("snap_mod_anki.json", "mod.anki", &doc),
        ("snap_mod_anki_review.json", "mod.anki.review", &review),
    ] {
        let path = root().join(file);
        if std::env::var_os("KURASHI_WRITE_FIXTURES").is_some() {
            std::fs::write(
                &path,
                serde_json::to_string(&envelope(name, data)).unwrap() + "\n",
            )
            .unwrap();
            continue;
        }
        let fixture: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(fixture["doc"], name);
        let mut out = Vec::new();
        missing(&fixture["data"], data, "", &mut out);
        assert!(out.is_empty(), "{file}: the document lacks {out:?}");
    }
}

#[tokio::test]
async fn the_moment_is_the_one_the_fixtures_show() {
    let (doc, review) = moment().await;
    assert_eq!(doc["anki"]["by"], "shell");
    assert_eq!(review["state"], "answer");
    assert_eq!(review["card"]["kind"], "review");
    assert!(
        review["card"]["a"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["ruby"] == json!(true))
    );
    assert_eq!(doc["browse"]["notes"][0]["fields"][0]["text"], "猫");
    assert_eq!(doc["add"]["check"]["ok"], false);
    assert!(
        !doc.to_string().contains("null"),
        "absent keys, never null (B25)"
    );
    assert!(!review.to_string().contains("null"));
}
