//! The documents against their fixtures (rule 6: `fixtures/ipc/server/snap_mod_automations.json` and
//! `snap_mod_automations_editor.json`): every key the fixture has, the crate's document has, at every level. A changed
//! shape is a contract change: `KURASHI_WRITE_FIXTURES=1 cargo nextest run -p kurashi-mod-automations` writes them
//! anew, with docs/ux/automations.md beside it.

mod fake;

use std::time::Duration;

use fake::{Rig, rule, settle};
use kurashi_mod_automations::doc::{self, EditorDocs};
use serde_json::{Value, json};

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ipc/server")
}

/// The key paths of `fixture` that `doc` lacks (an array: its first element against the document's first).
fn lacks(fixture: &Value, doc: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let mut todo = vec![(String::new(), fixture, doc)];
    while let Some((at, f, d)) = todo.pop() {
        if let (Some(fo), Some(dobj)) = (f.as_object(), d.as_object()) {
            for (k, fv) in fo {
                let here = format!("{at}.{k}");
                match dobj.get(k) {
                    None => out.push(here),
                    Some(dv) => todo.push((here, fv, dv)),
                }
            }
        } else if let (Some(fa), Some(da)) = (f.as_array(), d.as_array())
            && let (Some(f0), Some(d0)) = (fa.first(), da.first())
        {
            todo.push((format!("{at}[0]"), f0, d0));
        }
    }
    out.sort();
    out
}

/// A believable desk: Steam brought Discord (ran), the quiet hours wait for the night, a rule that names a mod that is
/// off, one that does not read, one held by the storm guard, and a question waiting for its answer.
async fn moment() -> (Rig, Value, Value) {
    let mut steam = rule("steam-discord", "app steam", "launch discord.desktop");
    steam["name"] = json!("Steam brings Discord");
    steam["only_if"] = json!("not app discord");
    let mut quiet = rule(
        "quiet-hours",
        "time 22:00-07:00",
        "notify.dnd {\"on\":true}",
    );
    quiet["else"] = json!("notify.dnd {\"on\":false}");
    let mut ask = rule(
        "night",
        "app foot",
        "wallpaper.set {\"path\":\"/night.jpg\"}",
    );
    ask["ask"] = json!(true);
    let rig = Rig::new(
        "2026-11-28T12:00:00+09:00",
        vec![
            steam,
            quiet,
            ask,
            rule(
                "timer-off",
                "pomodoro focus and not app firefox",
                "launch anki.desktop",
            ),
            rule("typo", "rain", "notify.dnd"),
            rule("gone", "app mpv", "terminal.run"),
        ],
    );
    rig.fake.windows(json!([]));
    rig.fake.set("svc.bluetooth", json!({"available": true, "devices": [{"name": "Buds", "paired": true, "connected": true}]}));
    rig.fake.set(
        "svc.network",
        json!({"state": "connected", "primary": {"kind": "wifi", "name": "Home"}}),
    );
    settle().await;
    rig.fake.open(5, "steam");
    settle().await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    rig.fake.open(6, "foot");
    settle().await;
    let launch = vec![json!({"id": "discord.desktop", "name": "Discord", "icon": "discord"})];
    let docs = EditorDocs {
        workspaces: rig.fake.get("svc.workspaces"),
        bluetooth: rig.fake.get("svc.bluetooth"),
        network: rig.fake.get("svc.network"),
    };
    let editor = doc::editor(&rig.shared, &docs, &launch);
    let main = rig.doc();
    (rig, main, editor)
}

#[tokio::test(start_paused = true)]
async fn the_documents_have_the_fixtures_shape() {
    let (_rig, main, editor) = moment().await;
    for (file, name, data) in [
        ("snap_mod_automations.json", "mod.automations", &main),
        (
            "snap_mod_automations_editor.json",
            "mod.automations.editor",
            &editor,
        ),
    ] {
        let path = root().join(file);
        if std::env::var_os("KURASHI_WRITE_FIXTURES").is_some() {
            let env = json!({"t": "snap", "id": "s1", "doc": name, "rev": 1, "data": data});
            std::fs::write(&path, serde_json::to_string(&env).unwrap() + "\n").unwrap();
            continue;
        }
        let fixture: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(fixture["doc"], name);
        let out = lacks(&fixture["data"], data);
        assert!(out.is_empty(), "{file}: the document lacks {out:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn the_moment_is_the_one_the_fixtures_show() {
    let (_rig, main, editor) = moment().await;
    let state = |id: &str| {
        main["rules"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .map(|r| r["state"].clone())
            .unwrap()
    };
    assert_eq!(state("steam-discord"), "ready");
    assert_eq!(state("quiet-hours"), "ready");
    assert_eq!(state("night"), "asking");
    assert_eq!(state("timer-off"), "waiting");
    assert_eq!(state("typo"), "inert");
    assert_eq!(state("gone"), "inert");
    assert_eq!(main["asking"][0]["rule"], "night");
    assert_eq!(main["log"][0]["outcome"], "ran");
    assert_eq!(main["presets"].as_array().unwrap().len(), 3);
    assert_eq!(
        editor["options"]["apps"],
        json!(["steam", "foot", "discord", "firefox", "mpv"])
    );
    assert_eq!(editor["options"]["bluetooth"], json!(["Buds"]));
    assert_eq!(editor["options"]["wifi"], json!(["Home"]));
    assert!(
        editor["catalogue"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["class"] == "never")
    );
    for d in [&main, &editor] {
        assert!(
            !d.to_string().contains("null"),
            "absent keys, never null (B25)"
        );
    }
}
