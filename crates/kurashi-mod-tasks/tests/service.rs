//! The mod enabled the way the daemon does it (a `ModCtx` with a settings feed), on real files in a temporary folder:
//! the actions write, the service publishes, an edit made behind its back arrives through the watch, and the watch
//! ends with the service (Ma).

use std::sync::Arc;
use std::time::Duration;

use kurashi_mod_api::Values;
use kurashi_mod_tasks::{Paths, TasksMod};
use kurashi_testkit::mods::enable;
use serde_json::{Value, json};

fn texts(d: &Value) -> Vec<String> {
    d["tasks"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|t| t["text"].as_str().unwrap_or("").to_owned())
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn add_toggle_external_edit_and_notes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = Paths {
        data_dir: dir.path().join("data/kurashi"),
        home: dir.path().to_path_buf(),
    };
    let m = TasksMod::with(paths, Arc::new(|| "2026-10-20".to_owned()));
    let values: Values = [
        ("file".to_owned(), json!("~/vault/Tasks.md")),
        ("notes_file".to_owned(), json!("")),
        ("show_done".to_owned(), json!(true)),
    ]
    .into_iter()
    .collect();
    let e = enable(&m, values);
    let initial = e.initial("tasks");
    assert_eq!(initial["state"], "missing");
    assert_eq!(initial["notes"]["state"], "missing");
    let file = dir.path().join("vault/Tasks.md");
    assert_eq!(initial["file"], file.to_string_lossy().as_ref());

    let seen = e.subscribe("tasks");
    seen.until("first publish", |d| d["state"] == "missing")
        .await;

    // Two adds: the file and its folder are made.
    let add = e.handler("tasks.add");
    let first = add(json!({"text": "Buy milk"}))
        .await
        .expect("add")
        .expect("reply");
    add(json!({"text": "  Call\nmum  "})).await.expect("add");
    let d = seen.until("two tasks", |d| d["open"] == 2).await;
    assert_eq!(d["state"], "ready");
    assert_eq!(texts(&d), ["Buy milk", "Call mum"]);
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "- [ ] Buy milk\n- [ ] Call mum\n"
    );

    // Toggle: done today, kept in the list, struck through by the views.
    let toggle = e.handler("tasks.toggle");
    let r = toggle(json!({"id": first["id"]}))
        .await
        .expect("toggle")
        .expect("reply");
    assert_eq!(r["done"], true);
    let d = seen.until("one done", |d| d["done"] == 1).await;
    assert_eq!(d["tasks"][0]["done"], true);
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("- [x] Buy milk ✅ 2026-10-20\n")
    );

    // An edit behind the daemon's back: the watch publishes it; the untouched item keeps its id.
    let call_id = d["tasks"][1]["id"].clone();
    std::fs::write(
        &file,
        "# Inbox\n- [ ] Call mum\n- [ ] Water plants 📅 2026-10-21\n",
    )
    .unwrap();
    let d = seen
        .until("external edit", |d| {
            texts(d).contains(&"Water plants".to_owned())
        })
        .await;
    assert_eq!(d["tasks"][0]["id"], call_id);
    assert_eq!(d["tasks"][1]["due"], "2026-10-21");
    assert_eq!(d["tasks"][1]["section"], "Inbox");

    // An action for an item that is gone answers so, and the file stays.
    let err = toggle(json!({"id": first["id"]})).await.unwrap_err();
    assert_eq!(
        err,
        kurashi_mod_api::ActionError::Unavailable("mod-tasks.error.gone".into())
    );
    let bad = add(json!({"text": "   "})).await.unwrap_err();
    assert_eq!(
        bad,
        kurashi_mod_api::ActionError::Invalid("mod-tasks.error.text".into())
    );

    // Edit, remove, clear done.
    let edit = e.handler("tasks.edit");
    let r = edit(json!({"id": call_id, "text": "Call mum back"}))
        .await
        .expect("edit")
        .expect("reply");
    assert_ne!(r["id"], call_id);
    e.handler("tasks.remove")(json!({"id": r["id"]}))
        .await
        .expect("remove");
    let d = seen.until("removed", |d| d["open"] == 1).await;
    assert_eq!(texts(&d), ["Water plants"]);
    let water = d["tasks"][0]["id"].clone();
    toggle(json!({"id": water})).await.expect("toggle");
    let r = e.handler("tasks.clear_done")(json!({}))
        .await
        .expect("clear")
        .expect("reply");
    assert_eq!(r["removed"], 1);
    let d = seen
        .until("cleared", |d| d["open"] == 0 && d["done"] == 0)
        .await;
    assert_eq!(d["state"], "ready");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "# Inbox\n");

    // The note: written whole, published as LF.
    let notes = e.handler("tasks.notes.set");
    notes(json!({"text": "# Groceries\nmilk\n"}))
        .await
        .expect("notes");
    let d = seen.until("note", |d| d["notes"]["state"] == "ready").await;
    assert_eq!(d["notes"]["text"], "# Groceries\nmilk\n");
    let note_file = dir.path().join("data/kurashi/notes.md");
    assert_eq!(
        std::fs::read_to_string(&note_file).unwrap(),
        "# Groceries\nmilk\n"
    );

    // `> note <text>`: one more line at the end, the rest untouched.
    e.handler("tasks.notes.add")(json!({"text": "eggs"}))
        .await
        .expect("notes.add");
    let d = seen
        .until("note line", |d| {
            d["notes"]["text"] == "# Groceries\nmilk\neggs\n"
        })
        .await;
    assert_eq!(d["notes"]["state"], "ready");
    assert!(
        e.handler("tasks.notes.add")(json!({"text": "  "}))
            .await
            .is_err(),
        "an empty line is refused"
    );

    // The settings feed ends (the mod is disabled): the service ends with its watch.
    drop(e.values);
    assert!(
        seen.ends_within(Duration::from_secs(2)).await,
        "the service ends with its settings feed"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn read_only_refuses_writes() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("tempdir");
    let file = dir.path().join("t.md");
    std::fs::write(&file, "- [ ] a\n").unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o444)).unwrap();
    let paths = Paths {
        data_dir: dir.path().to_path_buf(),
        home: dir.path().to_path_buf(),
    };
    let m = TasksMod::with(paths, Arc::new(|| "2026-10-20".to_owned()));
    let values: Values = [("file".to_owned(), json!(file.to_string_lossy()))]
        .into_iter()
        .collect();
    let e = enable(&m, values);
    let initial = e.initial("tasks");
    assert_eq!(initial["state"], "ready");
    assert_eq!(initial["reason"], "mod-tasks.read_only");
    let err = e.handler("tasks.add")(json!({"text": "b"}))
        .await
        .unwrap_err();
    assert_eq!(
        err,
        kurashi_mod_api::ActionError::Unavailable("mod-tasks.error.read_only".into())
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "- [ ] a\n");
}
