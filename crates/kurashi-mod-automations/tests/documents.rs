//! The documents against their fixtures (rule 6: `fixtures/ipc/server/snap_mod_automations.json` and
//! `snap_mod_automations_editor.json`): every key the fixture has, the crate's document has, at every level. A changed
//! shape is a contract change: `KURASHI_WRITE_FIXTURES=1 cargo nextest run -p kurashi-mod-automations` writes them
//! anew, with docs/ux/automations.md beside it.

mod fake;

use std::time::Duration;

use fake::{Rig, Windows, rule, settle};
use kurashi_mod_automations::doc::{self, EditorDocs};
use kurashi_testkit::mods::fixture_shape;
use serde_json::{Value, json};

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
    fixture_shape("snap_mod_automations.json", "mod.automations", &main);
    fixture_shape(
        "snap_mod_automations_editor.json",
        "mod.automations.editor",
        &editor,
    );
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
