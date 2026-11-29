//! The documents against their fixtures (rule 6: `fixtures/ipc/server/snap_mod_anki.json`, `snap_mod_anki_review.json`):
//! every key the fixture has, the crate's document has, at every level. A changed shape is a contract change:
//! `KURASHI_WRITE_FIXTURES=1 cargo nextest run -p kurashi-mod-anki` writes them anew, with docs/ux/anki.md beside it.

mod fake;

use std::sync::Arc;

use fake::{Fake, Launcher};
use kurashi_mod_anki::Cfg;
use kurashi_testkit::mods::fixture_shape;
use serde_json::{Map, Value, json};

const NOW_S: i64 = 1_795_870_800;

/// A believable moment: Anki started by the shell, a session on 日本語 with a Japanese card's answer shown, a search
/// in Browse and a duplicate under Add.
async fn moment() -> (Value, Value) {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::new(dir.path().to_path_buf(), "2026-11-28", NOW_S);
    let launch = Arc::new(Launcher {
        installed: true,
        fake: std::sync::Mutex::new(Some(fake.clone())),
        ..Launcher::default()
    });
    let s = fake::shared(&fake, launch, NOW_S, None);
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
    s.preview("猫[ねこ]");
    s.ask_view("review", None, None);
    (s.document(&cfg), s.review_document(&cfg))
}

#[tokio::test]
async fn the_documents_have_the_fixtures_shape() {
    let (doc, review) = moment().await;
    fixture_shape("snap_mod_anki.json", "mod.anki", &doc);
    fixture_shape("snap_mod_anki_review.json", "mod.anki.review", &review);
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
