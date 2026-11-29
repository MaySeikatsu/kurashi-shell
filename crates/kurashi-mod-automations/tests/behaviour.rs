//! The engine against fake documents and actions, on tokio's paused clock (docs/ux/automations.md "Definition of
//! done" 2): edges, Only if, When it ends, Ask first, one run at a time, the storm and loop guards, the saved truth,
//! the clock facts, launch-and-place, unknown documents, pause, and Ma (nothing followed without a rule).

mod fake;

use std::sync::Arc;
use std::time::Duration;

use fake::{Fake, Rig, Windows, rule, settle};
use kurashi_mod_automations::engine;
use serde_json::json;

const NOON: &str = "2026-11-28T12:00:00+09:00";

#[tokio::test(start_paused = true)]
async fn a_rule_fires_when_an_app_opens_and_ends_when_it_closes() {
    let mut r = rule("steam", "app steam", "notify.dnd {\"on\":true}");
    r["else"] = json!("notify.dnd {\"on\":false}");
    let rig = Rig::new(NOON, vec![r]);
    rig.fake.windows(json!([]));
    settle().await;
    assert_eq!(rig.rule("steam")["state"], "ready");
    assert_eq!(rig.rule("steam")["truth"], false);
    assert!(
        rig.fake.calls("notify.dnd").is_empty(),
        "a new rule starts from its present truth"
    );

    rig.fake.open(5, "steam");
    settle().await;
    assert_eq!(rig.fake.calls("notify.dnd"), [json!({"on": true})]);
    rig.fake.open(6, "steam");
    settle().await;
    assert_eq!(
        rig.fake.calls("notify.dnd").len(),
        1,
        "while it stays true nothing more happens"
    );

    tokio::time::sleep(Duration::from_secs(3)).await;
    rig.fake.close("steam");
    settle().await;
    assert_eq!(
        rig.fake.calls("notify.dnd"),
        [json!({"on": true}), json!({"on": false})]
    );
    assert_eq!(rig.outcomes("steam"), ["do:ran", "end:ended"]);
    let entry = &rig.doc()["log"][1];
    assert_eq!(
        entry["cause"],
        json!({"kind": "change", "doc": "svc.workspaces"})
    );
    assert_eq!(entry["steps"][0]["text"], "notify.dnd {\"on\":true}");
    assert_eq!(rig.rule("steam")["today"], 2);
}

#[tokio::test(start_paused = true)]
async fn only_if_is_checked_at_the_moment_and_a_skipped_run_has_nothing_to_end() {
    let mut r = rule("steam", "app steam", "launch discord.desktop");
    r["only_if"] = json!("not app discord");
    r["else"] = json!("notify.dnd {\"on\":false}");
    let rig = Rig::new(NOON, vec![r]);
    rig.fake
        .windows(json!([{"id": 1, "app_id": "discord", "workspace": 1, "output": "DP-1"}]));
    settle().await;
    rig.fake.open(5, "steam");
    settle().await;
    assert!(rig.fake.calls("launcher.launch").is_empty());
    rig.fake.close("steam");
    settle().await;
    assert!(rig.fake.calls("notify.dnd").is_empty());
    assert_eq!(rig.outcomes("steam"), ["do:skipped"]);

    rig.fake.close("discord");
    rig.fake.open(7, "steam");
    settle().await;
    assert_eq!(
        rig.fake.calls("launcher.launch"),
        [json!({"id": "discord.desktop"})]
    );
}

#[tokio::test(start_paused = true)]
async fn ask_first_waits_for_run_or_not_now_and_an_unanswered_question_is_not_now() {
    let mut r = rule("night", "app foot", "wallpaper.set {\"path\":\"/n.jpg\"}");
    r["ask"] = json!(true);
    let rig = Rig::new(NOON, vec![r]);
    rig.fake.windows(json!([]));
    settle().await;

    rig.fake.open(1, "foot");
    settle().await;
    assert_eq!(rig.rule("night")["state"], "asking");
    assert_eq!(rig.doc()["asking"][0]["rule"], "night");
    let shown = rig.notes.shown();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].actions[0].0, "run");
    assert!(
        rig.fake.calls("wallpaper.set").is_empty(),
        "nothing before the answer"
    );
    rig.notes.press(1, "run");
    settle().await;
    assert_eq!(rig.fake.calls("wallpaper.set").len(), 1);
    assert!(rig.doc()["asking"].as_array().unwrap().is_empty());

    tokio::time::sleep(Duration::from_secs(3)).await;
    rig.fake.close("foot");
    settle().await;
    rig.fake.open(2, "foot");
    settle().await;
    rig.notes.press(2, "skip");
    settle().await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    rig.fake.close("foot");
    settle().await;
    rig.fake.open(3, "foot");
    settle().await;
    tokio::time::sleep(Duration::from_secs(121)).await;
    settle().await;
    assert_eq!(rig.fake.calls("wallpaper.set").len(), 1);
    assert_eq!(
        rig.outcomes("night"),
        ["do:ran", "do:declined", "do:declined"]
    );
}

#[tokio::test(start_paused = true)]
async fn two_rules_that_start_each_other_are_cut_as_a_loop() {
    // A turns do-not-disturb off whenever it comes on; B turns it on whenever it goes off: a ping-pong.
    let a = rule(
        "a",
        "doc svc.notifications:dnd = true",
        "notify.dnd {\"on\":false}",
    );
    let b = rule(
        "b",
        "doc svc.notifications:dnd = false",
        "notify.dnd {\"on\":true}",
    );
    let rig = Rig::new(NOON, vec![a, b]);
    rig.fake.on("notify.dnd", |f, args| {
        f.set(
            "svc.notifications",
            json!({"available": true, "dnd": args["on"]}),
        );
    });
    rig.fake.set(
        "svc.notifications",
        json!({"available": true, "dnd": false}),
    );
    settle().await;
    // The user turns it on: A fires (the user's change), B answers A's change, A would answer B's: a loop.
    rig.fake
        .set("svc.notifications", json!({"available": true, "dnd": true}));
    for _ in 0..6 {
        settle().await;
    }
    assert_eq!(rig.outcomes("a"), ["do:ran", "do:loop"]);
    assert_eq!(rig.outcomes("b"), ["do:ran"]);
    assert_eq!(rig.fake.calls("notify.dnd").len(), 2, "cut after A → B");
    let looped = rig.doc()["log"][0].clone();
    assert_eq!(looped["cause"]["by"], json!(["a", "b"]));
}

#[tokio::test(start_paused = true)]
async fn a_rule_that_runs_too_often_is_held_until_resumed() {
    let rig = Rig::new(
        NOON,
        vec![rule("flap", "app foot", "notify.dnd {\"on\":true}")],
    );
    rig.fake.windows(json!([]));
    settle().await;
    for i in 0..7 {
        rig.fake.open(10 + i, "foot");
        settle().await;
        tokio::time::sleep(Duration::from_secs(3)).await;
        rig.fake.close("foot");
        settle().await;
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
    assert_eq!(rig.fake.calls("notify.dnd").len(), 5);
    assert_eq!(rig.rule("flap")["state"], "held");
    assert_eq!(rig.rule("flap")["reason"], engine::R_STORM);
    assert!(rig.outcomes("flap").contains(&"do:held".to_string()));

    rig.shared.resume("flap");
    engine::wake(&rig.shared);
    rig.fake.open(30, "foot");
    settle().await;
    assert_eq!(rig.fake.calls("notify.dnd").len(), 6, "resumed");
}

#[tokio::test(start_paused = true)]
async fn a_never_action_makes_the_rule_inert_and_an_ask_action_always_asks() {
    let rig = Rig::new(
        NOON,
        vec![
            rule("bad", "app foot", "mod.disable {\"id\":\"timer\"}"),
            rule("off", "app foot", "session.poweroff"),
            rule("gone", "app foot", "terminal.run"),
        ],
    );
    rig.fake.windows(json!([]));
    settle().await;
    assert_eq!(rig.rule("bad")["state"], "inert");
    assert_eq!(rig.rule("bad")["reason"], engine::R_NEVER);
    assert_eq!(rig.rule("bad")["detail"], "mod.disable");
    assert_eq!(rig.rule("gone")["reason"], engine::R_NO_ACTION);
    assert_eq!(rig.rule("off")["ask_forced"], true);
    rig.fake.open(1, "foot");
    settle().await;
    assert!(rig.fake.calls("mod.disable").is_empty());
    assert!(
        rig.fake.calls("session.poweroff").is_empty(),
        "asked first, not run"
    );
    assert_eq!(rig.rule("off")["state"], "asking");
    assert_eq!(rig.notes.shown().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn the_saved_truth_fires_what_changed_while_the_shell_was_off_and_only_that() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("automations.json");
    // October 31st, evening: the month rule is false and saved so.
    let mut nov = rule(
        "nov",
        "month nov",
        "wallpaper.set {\"path\":\"/autumn.jpg\"}",
    );
    nov["else"] = json!("wallpaper.set {\"path\":\"/plain.jpg\"}");
    {
        let fake = Arc::new(Fake::default());
        let rig = Rig::with_store(
            "2026-10-31T20:00:00+09:00",
            vec![nov.clone()],
            tempfile::tempdir().unwrap(),
            store.clone(),
            fake,
        );
        settle().await;
        assert_eq!(rig.rule("nov")["truth"], false);
        assert!(rig.store.exists());
    }
    // The shell starts again on November 2nd: it fires once.
    let fake = Arc::new(Fake::default());
    let rig = Rig::with_store(
        "2026-11-02T09:00:00+09:00",
        vec![nov.clone()],
        tempfile::tempdir().unwrap(),
        store.clone(),
        fake,
    );
    settle().await;
    assert_eq!(
        rig.fake.calls("wallpaper.set"),
        [json!({"path": "/autumn.jpg"})]
    );
    assert_eq!(rig.doc()["log"][0]["cause"]["kind"], "start");
    drop(rig);
    // And again on the 3rd: already true, nothing.
    let fake = Arc::new(Fake::default());
    let rig = Rig::with_store(
        "2026-11-03T09:00:00+09:00",
        vec![nov.clone()],
        tempfile::tempdir().unwrap(),
        store.clone(),
        fake,
    );
    settle().await;
    assert!(rig.fake.calls("wallpaper.set").is_empty());
    drop(rig);
    // December: it ran, so When it ends runs.
    let fake = Arc::new(Fake::default());
    let rig = Rig::with_store("2026-12-01T09:00:00+09:00", vec![nov], dir, store, fake);
    settle().await;
    assert_eq!(
        rig.fake.calls("wallpaper.set"),
        [json!({"path": "/plain.jpg"})]
    );
}

#[tokio::test(start_paused = true)]
async fn a_time_rule_wakes_at_its_minute_and_never_polls_in_between() {
    let mut r = rule("quiet", "time 22:00-07:00", "notify.dnd {\"on\":true}");
    r["else"] = json!("notify.dnd {\"on\":false}");
    let rig = Rig::new("2026-11-28T21:59:00+09:00", vec![r]);
    settle().await;
    assert!(rig.fake.calls("notify.dnd").is_empty());
    tokio::time::sleep(Duration::from_secs(61)).await;
    settle().await;
    assert_eq!(rig.fake.calls("notify.dnd"), [json!({"on": true})]);
    assert_eq!(rig.doc()["log"][0]["cause"]["kind"], "clock");
    tokio::time::sleep(Duration::from_secs(9 * 3600)).await;
    settle().await;
    assert_eq!(
        rig.fake.calls("notify.dnd"),
        [json!({"on": true}), json!({"on": false})]
    );
    assert_eq!(
        rig.doc()["following"],
        json!([]),
        "the clock alone: no document followed"
    );
}

#[tokio::test(start_paused = true)]
async fn launch_on_a_screen_waits_for_the_window_and_moves_it_there() {
    let rig = Rig::new(
        NOON,
        vec![rule(
            "two",
            "app steam",
            "launch discord.desktop on HDMI-A-1",
        )],
    );
    rig.fake.windows(json!([]));
    rig.fake.on("launcher.launch", |f, _| f.open(40, "discord"));
    settle().await;
    rig.fake.open(5, "steam");
    settle().await;
    assert_eq!(
        rig.fake.calls("launcher.launch"),
        [json!({"id": "discord.desktop"})]
    );
    assert_eq!(
        rig.fake.calls("window.move"),
        [json!({"id": 40, "workspace": 2})]
    );
    assert_eq!(rig.outcomes("two"), ["do:ran"]);

    // An app whose window never comes: the step fails after its wait, and says so.
    rig.set_rules(vec![rule(
        "ghost",
        "app mpv",
        "launch ghost.desktop on HDMI-A-1",
    )]);
    settle().await;
    rig.fake.open(6, "mpv");
    settle().await;
    tokio::time::sleep(Duration::from_secs(11)).await;
    settle().await;
    assert_eq!(rig.outcomes("ghost"), ["do:failed"]);
    assert_eq!(
        rig.doc()["log"][0]["steps"][0]["error"],
        engine::E_NO_WINDOW
    );
}

#[tokio::test(start_paused = true)]
async fn the_window_the_when_matched_is_the_one_the_steps_act_on() {
    let rig = Rig::new(
        NOON,
        vec![rule(
            "mv",
            "app foot",
            "window.move {\"id\":\"{window}\",\"workspace\":2}",
        )],
    );
    rig.fake.windows(json!([]));
    settle().await;
    rig.fake.open(77, "foot");
    settle().await;
    assert_eq!(
        rig.fake.calls("window.move"),
        [json!({"id": 77, "workspace": 2})]
    );
}

#[tokio::test(start_paused = true)]
async fn an_unknown_document_waits_and_never_reads_as_false() {
    let mut r = rule("focus", "pomodoro focus", "notify.dnd {\"on\":true}");
    r["else"] = json!("notify.dnd {\"on\":false}");
    let rig = Rig::new(NOON, vec![r]);
    rig.fake.set(
        "mod.timer",
        json!({"available": true, "timers": [{"kind": "pomodoro", "state": "running", "phase": "short"}]}),
    );
    settle().await;
    rig.fake.set(
        "mod.timer",
        json!({"available": true, "timers": [{"kind": "pomodoro", "state": "running", "phase": "focus"}]}),
    );
    settle().await;
    assert_eq!(rig.fake.calls("notify.dnd").len(), 1);
    // The timer mod goes off: unknown, not "the focus ended".
    rig.fake.set("mod.timer", json!({"available": false}));
    settle().await;
    assert_eq!(rig.fake.calls("notify.dnd").len(), 1);
    assert_eq!(rig.rule("focus")["state"], "waiting");
    assert_eq!(rig.rule("focus")["detail"], "mod.timer");
}

#[tokio::test(start_paused = true)]
async fn nothing_is_followed_without_a_rule_that_needs_it_or_while_paused() {
    let rig = Rig::new(NOON, vec![]);
    settle().await;
    assert_eq!(rig.fake.followers("svc.workspaces"), 0);
    rig.set_rules(vec![rule("steam", "app steam", "notify.dnd")]);
    settle().await;
    assert!(rig.fake.followers("svc.workspaces") > 0);
    assert_eq!(rig.doc()["following"], json!(["svc.workspaces"]));
    rig.set("paused", json!(true));
    settle().await;
    assert_eq!(rig.fake.followers("svc.workspaces"), 0);
    assert_eq!(rig.rule("steam")["state"], "paused");
    assert_eq!(rig.doc()["paused"], true);
}

#[tokio::test(start_paused = true)]
async fn test_it_runs_do_now_whatever_when_says() {
    let rig = Rig::new(
        NOON,
        vec![rule("t", "app nope", "wallpaper.set {\"path\":\"/x.jpg\"}")],
    );
    rig.fake.windows(json!([]));
    settle().await;
    assert!(rig.shared.tell(engine::Cmd::Test("t".into())));
    settle().await;
    assert_eq!(rig.fake.calls("wallpaper.set").len(), 1);
    assert_eq!(rig.outcomes("t"), ["test:ran"]);
}

#[tokio::test(start_paused = true)]
async fn a_rule_that_does_not_read_is_inert_with_its_problem() {
    let rig = Rig::new(NOON, vec![rule("x", "rain", "notify.dnd")]);
    settle().await;
    let r = rig.rule("x");
    assert_eq!(r["state"], "inert");
    assert_eq!(r["problems"][0]["field"], "when");
    assert_eq!(
        r["problems"][0]["key"],
        "mod-automations.problem.unknown_fact"
    );
}

#[tokio::test(start_paused = true)]
async fn a_flicker_shorter_than_the_debounce_makes_no_edge() {
    let rig = Rig::new(
        NOON,
        vec![rule("f", "app foot", "notify.dnd {\"on\":true}")],
    );
    rig.fake.windows(json!([]));
    settle().await;
    rig.fake.open(1, "foot");
    tokio::time::sleep(Duration::from_millis(100)).await;
    rig.fake.close("foot");
    settle().await;
    assert!(
        rig.fake.calls("notify.dnd").is_empty(),
        "mapped and gone again: no edge"
    );
    rig.fake.open(2, "foot");
    settle().await;
    assert_eq!(rig.fake.calls("notify.dnd").len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_rules_own_end_after_its_own_do_is_not_a_loop() {
    // Do closes the window When matched, so When ends at once: When it ends runs, and that is no loop.
    let mut r = rule("tidy", "app foot", "window.close {\"id\":\"{window}\"}");
    r["else"] = json!("notify.dnd {\"on\":false}");
    let rig = Rig::new(NOON, vec![r]);
    rig.fake.on("window.close", |f, _| f.close("foot"));
    rig.fake.windows(json!([]));
    settle().await;
    rig.fake.open(3, "foot");
    settle().await;
    // `window.close` is an ask-class action: the user answers Run.
    rig.notes.press(1, "run");
    settle().await;
    settle().await;
    assert_eq!(rig.fake.calls("window.close"), [json!({"id": 3})]);
    assert_eq!(rig.outcomes("tidy"), ["do:ran", "end:ended"]);
}
