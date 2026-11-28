//! The Anki mod against an AnkiConnect of the tests' own (`fake/`): a review from the first card to the last by its
//! actions, Undo, the counts and the streak following, the sync at the end; Anki closed, started by the mod and closed
//! again only when it was the mod's; the key; Browse, edit and Add with the duplicate check; the launcher's rows; and the
//! registrations against the manifest.

mod fake;

use std::sync::{Arc, Mutex};

use fake::{Fake, Launcher};
use kurashi_mod_anki::launch::Launch;
use kurashi_mod_anki::{AnkiMod, By, Cfg, Shared, Start};
use kurashi_mod_api::{FaceUpdate, Hooks, ModCtx, NativeMod, Registration, Settings};
use kurashi_mod_kit::secret::{MemoryKeyring, Secrets};
use serde_json::{Map, Value, json};
use tokio::sync::watch;

/// 2026-11-28 14:00 local-ish: the fake's "now" in seconds; the mod's clock in ms.
const NOW_S: i64 = 1_795_870_800;

struct World {
    fake: Fake,
    launch: Arc<Launcher>,
    s: Arc<Shared>,
    _dir: tempfile::TempDir,
}

fn world(installed: bool) -> World {
    world_with(Launcher {
        installed,
        ..Launcher::default()
    })
}

fn world_with(launcher: Launcher) -> World {
    let dir = tempfile::tempdir().unwrap();
    let media = dir.path().join("collection.media");
    std::fs::create_dir_all(&media).unwrap();
    std::fs::write(media.join("tori.mp3"), b"ID3").unwrap();
    let fake = Fake::new(media, &today_of(&Cfg::default()), NOW_S);
    let launch = Arc::new(launcher);
    *launch.fake.lock().unwrap() = Some(fake.clone());
    let s = Arc::new(fake::shared(
        &fake,
        launch.clone(),
        NOW_S,
        Some(dir.path().join("anki.json")),
    ));
    World {
        fake,
        launch,
        s,
        _dir: dir,
    }
}

fn today_of(cfg: &Cfg) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_millis_opt(NOW_S * 1000 - cfg.rollover as i64 * 3_600_000)
        .unwrap()
        .format("%Y-%m-%d")
        .to_string()
}

fn first_text(blocks: &Value) -> String {
    blocks[0]["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["t"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn a_review_runs_from_the_first_card_to_the_last_and_syncs() {
    let w = world(true);
    let cfg = Cfg {
        deck: "日本語".into(),
        ..Cfg::default()
    };
    w.s.refresh(&cfg).await;
    let doc = w.s.document(&cfg);
    assert_eq!(doc["anki"]["state"], "ready");
    assert_eq!(
        doc["due"]["total"], 4,
        "猫 and 食べる due, 犬 learning, 鳥 new: {}",
        doc["due"]
    );
    assert_eq!(
        doc["streak"]["days"], 2,
        "yesterday and the day before; today not yet"
    );
    assert_eq!(doc["streak"]["today"], false);

    w.s.review_start(&cfg, None).await.unwrap();
    let r = w.s.review_document(&cfg);
    assert_eq!(r["state"], "question");
    assert_eq!(r["card"]["kind"], "learn", "learning cards come first");
    assert_eq!(first_text(&r["card"]["q"]), "犬");
    assert_eq!(r["card"]["intervals"], json!(["<1m", "<6m", "<10m", "4d"]));
    assert_eq!(
        r["card"]["q"][0]["runs"][0]["s"], 3,
        "the note type's 40px over the card's 20px"
    );

    w.s.reveal(&cfg, None).await.unwrap();
    let r = w.s.review_document(&cfg);
    assert_eq!(r["state"], "answer");
    let ruby = r["card"]["a"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["ruby"] == json!(true))
        .expect("the reading is ruby");
    assert_eq!(ruby["runs"][0]["t"], "犬");
    assert_eq!(ruby["runs"][0]["r"], "いぬ");

    // Good on 犬, then Again on the next (it comes back as learning within the learn-ahead limit).
    w.s.answer(&cfg, 3).await.unwrap();
    let r = w.s.review_document(&cfg);
    assert_eq!(r["done"], 1);
    assert_eq!(r["undo"], true);
    let second = first_text(&r["card"]["q"]);
    w.s.answer(&cfg, 1).await.unwrap();
    assert_eq!(w.s.review_document(&cfg)["again"], 1);

    // Undo puts the Again back: the same card, unanswered in the collection.
    w.s.undo(&cfg).await.unwrap();
    let r = w.s.review_document(&cfg);
    assert_eq!(first_text(&r["card"]["q"]), second);
    assert_eq!(r["done"], 1);
    assert_eq!(w.fake.state().answered.len(), 1);

    // Everything Good to the end: the cloze is drawn as one, the new card plays its sound on the answer.
    let mut seen = vec![];
    for _ in 0..10 {
        let r = w.s.review_document(&cfg);
        if r["state"] != "question" {
            break;
        }
        seen.push(first_text(&r["card"]["q"]));
        if r["card"]["model"] == "Cloze" {
            assert!(
                r["card"]["q"][0]["runs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|x| x["cz"] == json!(true))
            );
        }
        w.s.reveal(&cfg, None).await.unwrap();
        w.s.answer(&cfg, 3).await.unwrap();
    }
    assert!(
        seen.iter().any(|t| t == "鳥"),
        "the new card came: {seen:?}"
    );
    assert!(
        w.launch
            .played
            .lock()
            .unwrap()
            .iter()
            .any(|p| p.iter().any(|f| f.ends_with("tori.mp3"))),
        "鳥's sound played on its answer"
    );
    let r = w.s.review_document(&cfg);
    assert_eq!(r["state"], "done");
    assert_eq!(r["left"]["total"], 0);
    let doc = w.s.document(&cfg);
    assert_eq!(doc["today"]["reviewed"], 4);
    assert_eq!(doc["streak"]["days"], 3, "today counts now");
    assert_eq!(doc["streak"]["today"], true);

    w.s.end(&cfg).await.unwrap();
    assert_eq!(w.fake.state().syncs, 1, "the session ends with a sync");
    assert_eq!(w.s.review_document(&cfg)["state"], "idle");
    assert_eq!(w.s.document(&cfg)["sync"]["state"], "idle");
}

#[tokio::test]
async fn a_closed_anki_is_said_and_started_only_when_allowed() {
    let w = world(true);
    w.fake.state().closed = true;
    let ask = Cfg {
        start: Start::Ask,
        ..Cfg::default()
    };
    w.s.refresh(&ask).await;
    assert_eq!(w.s.document(&ask)["anki"]["state"], "closed");
    assert_eq!(
        w.s.review_start(&ask, None).await,
        Err("mod-anki.state.closed")
    );
    assert_eq!(w.s.review_document(&ask)["state"], "error");
    assert!(
        w.launch.started.lock().unwrap().is_empty(),
        "ask: never started"
    );

    // Auto: started hidden, the review goes on, the document says the shell runs it and when it closes.
    let auto = Cfg::default();
    w.s.review_start(&auto, None).await.unwrap();
    assert_eq!(*w.launch.started.lock().unwrap(), vec![true]);
    let doc = w.s.document(&auto);
    assert_eq!(doc["anki"]["by"], "shell");
    assert_eq!(doc["anki"]["window"], "hidden");
    assert!(doc["anki"]["closes_ms"].as_i64().is_some());
    assert_eq!(w.s.review_document(&auto)["state"], "question");

    // Closing the mod's own: synced first, then Anki's own close (SIGTERM to the Anki it started, not guiExitAnki,
    // which never fires in Anki 26.09).
    w.s.close_own(&auto).await.unwrap();
    assert_eq!(w.fake.state().syncs, 1);
    assert_eq!(*w.launch.closes.lock().unwrap(), vec![false]);
    assert_eq!(w.fake.state().exits, 0, "guiExitAnki is not relied on");
    assert_eq!(w.s.document(&auto)["anki"]["state"], "closed");
}

#[tokio::test]
async fn an_anki_with_a_full_sync_to_choose_is_not_closed() {
    // Anki 26.09 asks for the direction of a full sync when it closes, on no screen when hidden: it would never end.
    let w = world(true);
    w.fake.state().closed = true;
    let cfg = Cfg::default();
    w.s.ensure(&cfg).await.unwrap();
    w.fake.state().sync_error = Some(
        "Sync status 4 not one of [0, 1] - see SyncCollectionResponse.ChangesRequired for list of sync statuses: \
         https://github.com/ankitects/anki/blob/e41c4573d789afe8b020fab5d9d1eede50c3fa3d/proto/anki/sync.proto#L57-L65"
            .into(),
    );
    assert_eq!(w.s.close_own(&cfg).await, Err("mod-anki.sync.full"));
    assert!(w.launch.closes.lock().unwrap().is_empty(), "left open");
    let doc = w.s.document(&cfg);
    assert_eq!(doc["sync"]["reason"], "mod-anki.sync.full");
    assert_eq!(doc["anki"]["state"], "ready");
}

#[tokio::test(start_paused = true)]
async fn a_first_start_is_shown_and_a_silent_hidden_anki_is_ended() {
    // Anki has never run: its first start asks for the language, so it comes up on a screen, and the state says why.
    let w = world_with(Launcher {
        installed: true,
        first: true,
        ..Launcher::default()
    });
    w.fake.state().closed = true;
    let cfg = Cfg::default();
    w.s.ensure(&cfg).await.unwrap();
    assert_eq!(*w.launch.started.lock().unwrap(), vec![false]);
    assert_eq!(w.s.document(&cfg)["anki"]["window"], "shown");

    // A hidden Anki that runs and never answers waits on a dialog no one can see: ended, and Show Anki offered.
    let w = world_with(Launcher {
        installed: true,
        silent: true,
        ..Launcher::default()
    });
    w.fake.state().closed = true;
    assert_eq!(w.s.ensure(&cfg).await, Err("mod-anki.error.hidden_wait"));
    assert_eq!(*w.launch.closes.lock().unwrap(), vec![true]);
    assert!(!w.launch.running());
    let doc = w.s.document(&cfg);
    assert_eq!(doc["anki"]["state"], "error");
    assert_eq!(doc["anki"]["reason"], "mod-anki.error.hidden_wait");
}

#[tokio::test]
async fn the_anki_the_mod_started_stays_its_own_after_the_mod_is_turned_on_again() {
    let w = world(true);
    w.fake.state().closed = true;
    let cfg = Cfg::default();
    w.s.ensure(&cfg).await.unwrap();
    // The mod off and on: a new state, the same launcher (it lives with the mod's registration).
    let again = fake::shared(&w.fake, w.launch.clone(), NOW_S, None);
    again.refresh(&cfg).await;
    assert_eq!(again.lock().anki.by, Some(By::Shell));
    again.close_own(&cfg).await.unwrap();
    assert_eq!(*w.launch.closes.lock().unwrap(), vec![false]);
}

#[tokio::test]
async fn the_anki_the_mod_started_is_taken_back_after_a_daemon_restart() {
    let w = world(true);
    w.fake.state().closed = true;
    let cfg = Cfg::default();
    w.s.ensure(&cfg).await.unwrap();
    let file = w._dir.path().join("anki.json");
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved["anki_pid"], 4242, "{saved}");
    // A new daemon: a launcher that knows nothing, the state file left behind.
    let fresh = Arc::new(Launcher {
        installed: true,
        ..Launcher::default()
    });
    let again = fake::shared(&w.fake, fresh.clone(), NOW_S, Some(file));
    assert_eq!(*fresh.adopted.lock().unwrap(), Some(4242));
    assert_eq!(
        again.lock().last_use_ms,
        NOW_S * 1000,
        "close_after counts from the restart"
    );
    again.refresh(&cfg).await;
    assert_eq!(again.lock().anki.by, Some(By::Shell));
}

#[tokio::test(start_paused = true)]
async fn an_anki_that_hands_over_to_one_already_open_is_not_the_mods() {
    // `anki` finds the user's Anki open, hands over and exits: AnkiConnect answers, but that Anki is the user's.
    let w = world(true);
    w.fake.state().closed = true;
    w.launch.started.lock().unwrap().clear();
    let cfg = Cfg::default();
    let s = w.s.clone();
    let launch = w.launch.clone();
    let run = tokio::spawn(async move { s.ensure(&cfg).await });
    tokio::task::yield_now().await;
    *launch.running.lock().unwrap() = false;
    run.await.unwrap().unwrap();
    assert_eq!(w.s.lock().anki.by, Some(By::User));
    assert_eq!(
        w.s.close_own(&Cfg::default()).await,
        Err("mod-anki.error.not_ours")
    );
}

#[tokio::test]
async fn an_anki_the_user_opened_is_never_closed_and_a_missing_one_is_named() {
    let w = world(true);
    let cfg = Cfg::default();
    w.s.refresh(&cfg).await;
    assert_eq!(w.s.lock().anki.by, Some(By::User));
    assert_eq!(w.s.close_own(&cfg).await, Err("mod-anki.error.not_ours"));
    assert_eq!(w.fake.state().exits, 0);

    let none = world(false);
    none.fake.state().closed = true;
    none.s.refresh(&cfg).await;
    let doc = none.s.document(&cfg);
    assert_eq!(doc["anki"]["state"], "missing");
    assert_eq!(doc["anki"]["reason"], "mod-anki.state.missing");
    assert_eq!(none.s.ensure(&cfg).await, Err("mod-anki.state.missing"));
}

#[tokio::test]
async fn ankiconnects_key_is_asked_kept_in_the_keyring_and_sent() {
    let w = world(true);
    w.fake.state().key = Some("s3cret".into());
    let cfg = Cfg::default();
    w.s.refresh(&cfg).await;
    assert_eq!(w.s.document(&cfg)["anki"]["state"], "key");
    w.s.store_key("s3cret").await.unwrap();
    w.s.refresh(&cfg).await;
    let doc = w.s.document(&cfg);
    assert_eq!(doc["anki"]["state"], "ready");
    assert_eq!(doc["anki"]["key"], true);
    assert!(
        !doc.to_string().contains("s3cret"),
        "the key is never in a document"
    );
}

#[tokio::test]
async fn a_failed_sync_says_why_in_anki_words() {
    let w = world(true);
    w.fake.state().sync_error = Some("sync: auth not configured".into());
    let cfg = Cfg::default();
    assert_eq!(w.s.sync(&cfg).await, Err("mod-anki.sync.login"));
    let doc = w.s.document(&cfg);
    assert_eq!(doc["sync"]["state"], "failed");
    assert_eq!(doc["sync"]["reason"], "mod-anki.sync.login");
}

#[tokio::test]
async fn browse_edits_a_note_and_add_checks_for_a_duplicate() {
    let w = world(true);
    let cfg = Cfg::default();
    w.s.search(&cfg, "猫").await.unwrap();
    let doc = w.s.document(&cfg);
    assert_eq!(doc["browse"]["state"], "ok");
    let note = &doc["browse"]["notes"][0];
    assert_eq!(note["id"], 100);
    let reading = &note["fields"][1];
    assert_eq!(reading["value"], "猫[ねこ]");
    assert_eq!(
        reading["blocks"][0]["runs"][0]["r"], "ねこ",
        "a raw field's brackets are ruby"
    );

    let mut f = Map::new();
    f.insert("Meaning".into(), json!("cat, kitty"));
    w.s.note_save(&cfg, 100, &f, Some(vec!["n5".into()]))
        .await
        .unwrap();
    assert_eq!(w.fake.state().notes[&100].fields[2].1, "cat, kitty");
    assert_eq!(
        w.s.document(&cfg)["browse"]["notes"][0]["fields"][2]["text"],
        "cat, kitty"
    );

    let mut new = Map::new();
    new.insert("Expression".into(), json!("猫"));
    new.insert("Reading".into(), json!("猫[ねこ]"));
    new.insert("Meaning".into(), json!("cat"));
    w.s.check(&cfg, "日本語", "Japanese", &new).await;
    assert_eq!(
        w.s.document(&cfg)["add"]["check"]["reason"],
        "mod-anki.add.duplicate"
    );
    assert_eq!(
        w.s.add(&cfg, "日本語", "Japanese", &new, &[]).await,
        Err("mod-anki.add.duplicate")
    );
    new.insert("Expression".into(), json!("魚"));
    let id =
        w.s.add(&cfg, "日本語", "Japanese", &new, &["n5".into()])
            .await
            .unwrap();
    assert!(w.fake.state().notes.contains_key(&id));
    assert_eq!(
        w.s.document(&cfg)["due"]["new"],
        2,
        "the new note's card is due as new"
    );
}

#[tokio::test]
async fn the_launcher_finds_a_note_by_its_word_or_reading() {
    let w = world(true);
    let cfg = Cfg::default();
    w.s.refresh(&cfg).await;
    assert!(
        w.s.launcher_rows("猫", false).is_empty(),
        "the index is read in the background first"
    );
    for _ in 0..50 {
        tokio::task::yield_now().await;
        if w.s.lock().index.is_some() {
            break;
        }
    }
    let rows = w.s.launcher_rows("猫", false);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].action, "anki.find");
    assert_eq!(rows[0].args, json!({"text": "nid:100"}));
    assert!(rows[0].sub.contains("cat"));
    assert_eq!(
        w.s.launcher_rows("ねこ", false)[0].name,
        "猫",
        "found by its reading"
    );
    assert!(
        w.s.launcher_rows("ca", false).is_empty(),
        "no prefix: two Latin letters are too few"
    );
    let with = w.s.launcher_rows("魚", true);
    assert_eq!(
        with.last().unwrap().action,
        "anki.compose",
        "with a prefix: Add “魚” to Anki"
    );
}

// ---- The registrations against the manifest.

struct Quiet {
    faces: Mutex<Vec<FaceUpdate>>,
}

impl Hooks for Quiet {
    fn face(&self, _face: &str, update: FaceUpdate) {
        self.faces.lock().unwrap().push(update);
    }
    fn choices_changed(&self, _source: &str) {}
}

fn manifest() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../mods/anki/mod.toml"
    ))
    .unwrap()
}

/// The manifest's top-level list `key`, one quoted item a line (the crate has no TOML reader of its own).
fn list(text: &str, key: &str) -> Vec<String> {
    let head = format!("\n{key} = [");
    let Some(at) = text.find(&head) else {
        return Vec::new();
    };
    let body = &text[at + head.len()..];
    let body = &body[..body.find(']').unwrap_or(body.len())];
    // Inside the brackets every second piece between quotes is an item.
    body.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

#[tokio::test]
async fn every_action_registered_is_declared_and_the_enable_is_accepted() {
    let text = manifest();
    let provides = list(&text, "provides");
    // The daemon adds the base set every mod may use (`kurashi_mods::contract::BASE_ACTIONS`).
    let mut uses = list(&text, "uses");
    uses.push("action:mod.panel.open".into());
    uses.push("doc:runtime.ui".into());
    let caps = list(&text, "capabilities");
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::new(dir.path().to_path_buf(), "2026-11-28", NOW_S);
    let m = AnkiMod::with(
        Arc::new(fake),
        Arc::new(Launcher::default()),
        Arc::new(MemoryKeyring::default()) as Arc<dyn Secrets>,
        Arc::new(|| NOW_S * 1000),
        dir.path().join("anki.json"),
    );
    let feed = watch::channel(Default::default()).1;
    let mut ctx = ModCtx::new(
        &provides,
        Settings::new(feed),
        Arc::new(Quiet {
            faces: Mutex::default(),
        }),
    )
    .with_uses(&uses)
    .with_capabilities(&caps);
    m.enable(&mut ctx).unwrap();
    let jobs = ctx.take_jobs();
    assert_eq!(jobs.len(), 1);
    let regs = ctx.finish().unwrap();
    let declared: Vec<String> = text
        .lines()
        .filter_map(|l| {
            l.strip_prefix("id = \"")
                .and_then(|l| l.strip_suffix('"'))
                .map(String::from)
        })
        .collect();
    let mut actions = 0;
    for r in &regs {
        if let Registration::Action { id, .. } = r {
            actions += 1;
            assert!(declared.contains(id), "{id} is declared in mod.toml");
        }
    }
    assert_eq!(
        actions,
        declared.len() - 1,
        "every declared action is registered (the manifest's own id aside)"
    );
    assert!(Registration::service(&regs, "anki").is_some());
    assert!(Registration::service(&regs, "anki.review").is_some());
}

#[test]
fn the_cache_keeps_the_last_counts_for_a_closed_anki() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let w = world(true);
    let cfg = Cfg::default();
    rt.block_on(w.s.refresh(&cfg));
    let file = w._dir.path().join("anki.json");
    let again = fake::shared(&w.fake, w.launch.clone(), NOW_S, Some(file));
    let doc = again.document(&cfg);
    assert_eq!(doc["anki"]["state"], "closed");
    assert_eq!(
        doc["due"]["total"], 4,
        "the last count known, with its time"
    );
    assert_eq!(doc["due"]["at_ms"], NOW_S * 1000);
    let _ = Value::Null;
}
