//! The voice engine's behaviour over fakes (docs/ux/voice.md "Definition of done" 2): a WAV in, the right thing out.
//! Every test runs on tokio's paused clock; no real microphone, program or network is touched.

mod fake;

use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::Ordering;
use std::time::Duration;

use fake::{Rig, utterance};
use kurashi_mod_api::{ActionError, ReachClass};
use kurashi_mod_voice::doc;
use kurashi_mod_voice::engine::{Mode, Target};
use kurashi_mod_voice::io::Delivery;
use serde_json::{Value, json};

fn done(r: &Rig) -> bool {
    matches!(r.phase(), "done" | "failed")
}

#[tokio::test(start_paused = true)]
async fn dictation_types_the_cleaned_words_and_closes_the_microphone() {
    let r = Rig::new(json!({}));
    r.shell.set(
        "svc.workspaces",
        json!({"windows": [{"app_id": "firefox", "focused": true}]}),
    );
    r.says("um so I I think we should ship it");
    r.s.listen(Mode::Dictate, Target::Window).unwrap();
    assert_eq!(r.phase(), "listening");
    assert!(
        r.mic.live.load(Ordering::SeqCst),
        "the microphone is open while listening"
    );
    assert!(r.s.state.borrow().mic.live);
    // Silence after speech ends the turn by itself (auto_stop = 2 s).
    r.until("the turn is done", done).await;
    assert!(
        !r.mic.live.load(Ordering::SeqCst),
        "the microphone closed with the turn"
    );
    assert!(!r.s.state.borrow().mic.live);
    assert_eq!(
        r.typist.got.lock().unwrap().clone(),
        vec![(Delivery::Type, "So I think we should ship it.".to_string())]
    );
    assert_eq!(r.outcome(), ("typed".into(), "typed_into".into()));
    let (req, samples) = r.stt.requests.lock().unwrap()[0].clone();
    assert!(
        samples >= kurashi_mod_voice::audio::samples_of(1200),
        "the recognizer heard the whole utterance"
    );
    assert!(
        !req.wav.exists(),
        "the turn's WAV is gone after recognition"
    );
    assert!(req.model.ends_with("ggml-base.bin"));
    assert_eq!(r.s.state.borrow().history.len(), 1);
    // The result stays a moment, then the face lets go.
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(r.phase(), "idle");
    assert_eq!(r.faces.lock().unwrap().last(), Some(&0));
}

#[tokio::test(start_paused = true)]
async fn a_terminal_gets_the_words_without_a_full_stop_and_a_stop_ends_listening() {
    let r = Rig::new(json!({"auto_stop": 0}));
    r.shell.set(
        "svc.workspaces",
        json!({"windows": [{"app_id": "foot", "focused": true}]}),
    );
    r.says("git status.");
    r.s.listen(Mode::Dictate, Target::Window).unwrap();
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(
        r.phase(),
        "listening",
        "auto stop off: it listens until told"
    );
    // The same key again ends it (a toggle: niri has no key release).
    r.s.listen(Mode::Dictate, Target::Window).unwrap();
    r.until("done", done).await;
    assert_eq!(r.typist.got.lock().unwrap()[0].1, "git status");
    assert_eq!(r.s.state.borrow().style, "code");
}

#[tokio::test(start_paused = true)]
async fn a_cancelled_turn_does_nothing() {
    let r = Rig::new(json!({}));
    r.says("hello");
    r.s.listen(Mode::Dictate, Target::Window).unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    r.s.cancel();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!r.mic.live.load(Ordering::SeqCst));
    assert_eq!(r.phase(), "idle");
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(r.stt.requests.lock().unwrap().is_empty());
    assert!(r.typist.got.lock().unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn nothing_heard_says_so() {
    let r = Rig::new(json!({}));
    r.says("");
    r.s.listen(Mode::Dictate, Target::Window).unwrap();
    r.s.stop();
    r.until("done", done).await;
    assert_eq!(r.outcome().0, "nothing");
    assert!(
        r.s.state.borrow().history.is_empty(),
        "an empty turn is not history"
    );
}

#[tokio::test(start_paused = true)]
async fn it_says_why_it_cannot_listen() {
    let r = Rig::with(json!({}), false);
    assert_eq!(
        r.s.listen(Mode::Dictate, Target::Window),
        Err(ActionError::Unavailable("mod-voice.error.no_model".into()))
    );
    assert_eq!(
        r.mic.opens.load(Ordering::SeqCst),
        0,
        "the microphone is not opened for a turn that cannot work"
    );
    r.programs.0.lock().unwrap().remove("whisper-cli");
    assert_eq!(
        r.s.listen(Mode::Dictate, Target::Window),
        Err(ActionError::Unavailable(
            "mod-voice.error.no_whisper".into()
        ))
    );
    let ok = Rig::new(json!({}));
    ok.shell.set(
        "svc.audio",
        json!({"available": true, "sources": [{"id": 1}], "source": {"id": 1, "muted": true}}),
    );
    assert_eq!(
        ok.s.listen(Mode::Dictate, Target::Window),
        Err(ActionError::Unavailable("mod-voice.error.muted".into()))
    );
    ok.shell
        .set("svc.audio", json!({"available": true, "sources": []}));
    assert_eq!(
        ok.s.listen(Mode::Dictate, Target::Window),
        Err(ActionError::Unavailable(
            "mod-voice.error.no_microphone".into()
        ))
    );
    // The cloud recognizer needs no model.
    let cloud = Rig::with(json!({"recognizer": "cloud"}), false);
    cloud.says("hello");
    assert!(cloud.s.listen(Mode::Dictate, Target::Window).is_ok());
}

#[tokio::test(start_paused = true)]
async fn the_model_downloads_only_when_asked_and_resumes_after_a_failure() {
    let r = Rig::with(json!({}), false);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(
        r.fetch.urls.lock().unwrap().is_empty(),
        "nothing is fetched without the user's yes"
    );
    r.fetch.fail.store(true, Ordering::SeqCst);
    r.s.fetch("model", "base").unwrap();
    assert!(r.s.state.borrow().fetching.contains_key("model:base"));
    r.until("the download failed", |r| {
        r.s.state.borrow().fetch_error.is_some()
    })
    .await;
    let d = doc::voice(&r.s.state.borrow(), &r.s.cfg(), &json!({}), &|_| {
        String::new()
    });
    assert_eq!(d["setup"]["recognizer"]["state"], "failed");
    assert_eq!(
        d["setup"]["recognizer"]["reason"],
        "mod-voice.error.offline"
    );
    r.fetch.fail.store(false, Ordering::SeqCst);
    r.s.fetch("model", "base").unwrap();
    r.until("the model is there", |r| {
        r.s.state.borrow().setup.model_have
    })
    .await;
    let d = doc::voice(&r.s.state.borrow(), &r.s.cfg(), &json!({}), &|_| {
        String::new()
    });
    assert_eq!(d["setup"]["recognizer"]["state"], "ready");
    assert_eq!(d["ready"], true);
    assert!(r.fetch.urls.lock().unwrap()[1].ends_with("ggml-base.bin"));
    assert_eq!(
        r.s.fetch("model", "huge"),
        Err(ActionError::Invalid("mod-voice.error.unknown_model".into()))
    );
    r.s.forget("model", "base").unwrap();
    assert!(!r.s.state.borrow().setup.model_have);
}

#[tokio::test(start_paused = true)]
async fn a_command_runs_its_action() {
    let r = Rig::new(json!({}));
    r.says("Set a timer for five minutes.");
    r.s.listen(Mode::Command, Target::Window).unwrap();
    r.until("done", done).await;
    assert_eq!(r.shell.called("timer.start"), vec![json!({"minutes": 5})]);
    assert_eq!(r.outcome(), ("ran".into(), "timer".into()));
    assert!(r.typist.got.lock().unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_risky_command_waits_for_yes_and_a_spoken_yes_answers() {
    let r = Rig::new(json!({}));
    r.shell.ok("session.lock", ReachClass::Ask);
    r.says("lock the screen");
    r.s.listen(Mode::Command, Target::Window).unwrap();
    r.until("asking", |r| r.phase() == "asking").await;
    assert!(
        r.shell.called("session.lock").is_empty(),
        "nothing runs before the yes"
    );
    let d = doc::voice(&r.s.state.borrow(), &r.s.cfg(), &json!({}), &|_| {
        "Lock".into()
    });
    assert_eq!(d["asking"]["action"], "session.lock");
    assert_eq!(d["asking"]["why"], "risky");
    assert_eq!(d["asking"]["label"], "Lock");
    // The answer by voice: the next command turn.
    r.says("yes");
    r.s.listen(Mode::Command, Target::Window).unwrap();
    r.until("ran", |r| !r.shell.called("session.lock").is_empty())
        .await;
    r.until("done", done).await;
    assert_eq!(r.outcome().0, "ran");

    // No, by the action; and a question left alone times out as No.
    r.says("lock the screen");
    tokio::time::sleep(Duration::from_secs(5)).await;
    r.s.listen(Mode::Command, Target::Window).unwrap();
    r.until("asking", |r| r.phase() == "asking").await;
    assert!(r.s.answer(false));
    assert_eq!(r.outcome().0, "cancelled");
    r.says("lock the screen");
    tokio::time::sleep(Duration::from_secs(5)).await;
    r.s.listen(Mode::Command, Target::Window).unwrap();
    r.until("asking", |r| r.phase() == "asking").await;
    tokio::time::sleep(Duration::from_secs(31)).await;
    assert!(r.s.state.borrow().pending.is_none());
    assert_eq!(r.shell.called("session.lock").len(), 1);
}

#[tokio::test(start_paused = true)]
async fn the_catalogue_and_then_the_ai_understand_what_the_grammar_does_not() {
    let r = Rig::new(json!({}));
    r.shell.ok("notify.dismiss", ReachClass::Free);
    assert_eq!(
        r.s.say("please dismiss the notifications").await.unwrap(),
        Some(json!({"outcome": "ran"}))
    );
    assert_eq!(r.shell.called("notify.dismiss").len(), 1);
    // Unknown words, the AI on: its guess is always asked.
    r.shell
        .has("ai.complete", ReachClass::Free, "action.ai.complete", |a| {
            assert!(a["system"].as_str().unwrap().contains("timer.start"));
            Ok(Some(
                json!({"text": "{\"action\": \"timer.start\", \"args\": {\"minutes\": 3}}"}),
            ))
        });
    tokio::time::sleep(Duration::from_secs(5)).await;
    r.s.say("boil an egg for me").await.unwrap();
    assert_eq!(r.phase(), "asking");
    assert_eq!(r.s.state.borrow().pending.as_ref().unwrap().why, "guess");
    r.s.answer(true);
    r.until("ran", |r| !r.shell.called("timer.start").is_empty())
        .await;
    assert_eq!(r.shell.called("timer.start")[0], json!({"minutes": 3}));
    // The AI off: it says it did not understand.
    tokio::time::sleep(Duration::from_secs(5)).await;
    r.set("commands_ai", json!(false));
    assert_eq!(
        r.s.say("boil an egg for me").await.unwrap(),
        Some(json!({"outcome": "unknown"}))
    );
}

#[tokio::test(start_paused = true)]
async fn a_command_whose_mod_is_off_says_so() {
    let r = Rig::new(json!({}));
    assert_eq!(
        r.s.say("next wallpaper").await.unwrap(),
        Some(json!({"outcome": "unavailable"}))
    );
    assert_eq!(
        r.s.state.borrow().outcome.as_ref().unwrap().action,
        "wallpaper.next"
    );
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert_eq!(
        r.s.say("calendar entry dentist tomorrow at 3 pm")
            .await
            .unwrap(),
        Some(json!({"outcome": "unavailable"}))
    );
    assert_eq!(
        r.s.state.borrow().outcome.as_ref().unwrap().say.key,
        "no_calendar"
    );
    // Once the calendar can add events, the entry is asked first.
    r.shell.ok("calendar.add", ReachClass::Free);
    tokio::time::sleep(Duration::from_secs(10)).await;
    r.s.say("calendar entry dentist tomorrow at 3 pm")
        .await
        .unwrap();
    let p = r.s.state.borrow().pending.clone().unwrap();
    assert_eq!(p.action, "calendar.add");
    assert_eq!(p.args["title"], "dentist");
    assert!(p.args["start"].as_str().unwrap().ends_with("T15:00"));
}

#[tokio::test(start_paused = true)]
async fn apps_open_by_name() {
    let r = Rig::new(json!({}));
    r.s.say("open firefox").await.unwrap();
    assert_eq!(
        r.shell.called("launcher.launch"),
        vec![json!({"id": "firefox.desktop"})]
    );
    tokio::time::sleep(Duration::from_secs(5)).await;
    r.s.say("open zzz").await.unwrap();
    assert_eq!(r.outcome(), ("unknown".into(), "no_app".into()));
}

#[tokio::test(start_paused = true)]
async fn the_ai_cleans_dictation_and_its_absence_falls_back() {
    let r = Rig::new(json!({"cleanup": "ai"}));
    r.says("um send it to mia no wait to tom");
    r.s.listen(Mode::Dictate, Target::Window).unwrap();
    r.until("done", done).await;
    assert_eq!(
        r.typist.got.lock().unwrap()[0].1,
        "So send it to mia no wait to tom.".replace("So s", "S")
    );
    assert!(
        r.s.state.borrow().outcome.as_ref().unwrap().fallback,
        "no AI: the local text, said as a fallback"
    );
    r.shell.has("ai.complete", ReachClass::Free, "", |a| {
        assert!(
            a["system"]
                .as_str()
                .unwrap()
                .contains("clean up dictated text")
        );
        Ok(Some(json!({"text": "Send it to Tom."})))
    });
    tokio::time::sleep(Duration::from_secs(5)).await;
    r.s.listen(Mode::Dictate, Target::Window).unwrap();
    r.until("done", done).await;
    assert_eq!(r.typist.got.lock().unwrap()[1].1, "Send it to Tom.");
}

#[tokio::test(start_paused = true)]
async fn refused_typing_lands_on_the_clipboard() {
    let r = Rig::new(json!({}));
    r.typist.refuse_typing.store(true, Ordering::SeqCst);
    r.says("hello there");
    r.s.listen(Mode::Dictate, Target::Window).unwrap();
    r.until("done", done).await;
    assert_eq!(
        r.typist.got.lock().unwrap().clone(),
        vec![(Delivery::Copy, "Hello there.".to_string())]
    );
    assert_eq!(r.outcome(), ("copied".into(), "copied_instead".into()));
}

#[tokio::test(start_paused = true)]
async fn the_terminal_target_asks_before_running_a_line() {
    let r = Rig::new(json!({}));
    r.shell.ok("terminal.run", ReachClass::Free);
    r.says("ls -la.");
    r.s.listen(Mode::Dictate, Target::Terminal).unwrap();
    r.until("asking", |r| r.phase() == "asking").await;
    assert!(r.shell.called("terminal.run").is_empty());
    r.s.answer(true);
    r.until("ran", |r| !r.shell.called("terminal.run").is_empty())
        .await;
    assert_eq!(
        r.shell.called("terminal.run")[0],
        json!({"text": "ls -la", "show": true})
    );
}

#[tokio::test(start_paused = true)]
async fn a_voice_turn_with_the_ai_and_its_answer_read_aloud() {
    let r = Rig::new(json!({"speak_replies": true}));
    std::fs::create_dir_all(r.dir.path().join("data/voices")).unwrap();
    std::fs::write(
        r.dir.path().join("data/voices/en_US-lessac-medium.onnx"),
        b"v",
    )
    .unwrap();
    r.s.refresh_setup();
    let shell = r.shell.clone();
    r.shell.has("ai.ask", ReachClass::Free, "", move |_| {
        shell.set("mod.ai", json!({"available": true, "busy": true}));
        Ok(Some(json!({"conversation": "1"})))
    });
    r.says("what is a monad");
    r.s.listen(Mode::Ask, Target::Ai).unwrap();
    r.until("asked", done).await;
    assert_eq!(
        r.shell.called("ai.ask"),
        vec![json!({"text": "what is a monad"})]
    );
    assert_eq!(
        r.shell.called("mod.panel.open")[0],
        json!({"id": "ai", "panel": "ai"})
    );
    assert_eq!(
        r.shell.followers("mod.ai"),
        1,
        "the answer is followed only while it is awaited"
    );
    r.shell.set("mod.ai", json!({"available": true, "busy": false, "current": {"messages": [
        {"role": "user", "text": "what is a monad"},
        {"role": "assistant", "blocks": [{"kind": "think", "text": "hm"}, {"kind": "text", "text": "A **monoid** in the category of endofunctors."}]}
    ]}}));
    r.until("spoken", |r| !r.synth.said.lock().unwrap().is_empty())
        .await;
    assert_eq!(
        r.synth.said.lock().unwrap()[0],
        "A monoid in the category of endofunctors."
    );
    assert!(r.s.state.borrow().speaking);
    r.until("quiet", |r| !r.s.state.borrow().speaking).await;
    assert!(r.speakers.samples.load(Ordering::SeqCst) > 0);
    assert_eq!(r.shell.followers("mod.ai"), 0);
}

#[tokio::test(start_paused = true)]
async fn the_recorder_keeps_a_private_memo_through_a_pause() {
    let r = Rig::new(json!({}));
    *r.mic.pcm.lock().unwrap() = utterance(3000, 0);
    r.s.record().unwrap();
    assert!(r.mic.live.load(Ordering::SeqCst));
    assert_eq!(r.s.state.borrow().mic.use_, "record");
    assert_eq!(
        r.s.listen(Mode::Dictate, Target::Window),
        Err(ActionError::Unavailable("mod-voice.error.recording".into())),
        "one user of the microphone at a time"
    );
    tokio::time::sleep(Duration::from_millis(1000)).await;
    r.s.record_pause().unwrap();
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(
        !r.mic.live.load(Ordering::SeqCst),
        "paused: the microphone is closed"
    );
    assert!(
        r.s.state
            .borrow()
            .recording
            .as_ref()
            .unwrap()
            .since_ms
            .is_none()
    );
    r.s.record_resume().unwrap();
    assert!(r.mic.live.load(Ordering::SeqCst));
    tokio::time::sleep(Duration::from_millis(1000)).await;
    let v = r.s.record().unwrap().unwrap();
    assert_eq!(v["kept"], true);
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(!r.mic.live.load(Ordering::SeqCst));
    let lib = r.s.library();
    assert_eq!(lib.len(), 1);
    let rec = &lib[0];
    assert!(
        (1800..=2200).contains(&rec.duration_ms),
        "{} ms",
        rec.duration_ms
    );
    assert_eq!(rec.peaks.len(), 64);
    assert!(rec.peaks.iter().any(|p| *p > 50));
    let dir = r.s.library_dir();
    assert_eq!(
        std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
        0o700
    );
    let wav = dir.join(format!("{}.wav", rec.id));
    assert_eq!(
        std::fs::metadata(&wav).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        kurashi_mod_voice::audio::ms_of(
            kurashi_mod_voice::audio::read_wav_file(&wav).unwrap().len()
        ),
        rec.duration_ms
    );

    // Its words, by the same recognizer; renamed; shared to the AI.
    *r.stt.text.lock().unwrap() = "buy milk and eggs".into();
    r.s.transcribe(&rec.id).unwrap();
    r.until("transcribed", |r| !r.s.library()[0].transcript.is_empty())
        .await;
    r.s.rename(&rec.id, "Groceries").unwrap();
    r.shell.ok("ai.ask", ReachClass::Free);
    r.s.share(&rec.id, "Summarize this voice memo.")
        .await
        .unwrap();
    assert_eq!(
        r.shell.called("ai.ask")[0]["text"],
        "Summarize this voice memo.\n\nbuy milk and eggs"
    );
    let d = doc::recordings(&r.s, &r.s.state.borrow(), &r.s.cfg());
    assert_eq!(d["list"][0]["title"], "Groceries");
    assert_eq!(d["list"][0]["transcript"], "buy milk and eggs");
    assert_eq!(d["count"], 1);
}

#[tokio::test(start_paused = true)]
async fn playing_pausing_and_trimming_a_memo() {
    let r = Rig::new(json!({}));
    *r.mic.pcm.lock().unwrap() = utterance(4000, 0);
    r.s.record().unwrap();
    tokio::time::sleep(Duration::from_millis(3000)).await;
    r.s.record_stop().unwrap();
    let id = r.s.library()[0].id.clone();
    r.s.play(&id, None).unwrap();
    assert!(
        r.s.state
            .borrow()
            .playing
            .as_ref()
            .unwrap()
            .since_ms
            .is_some()
    );
    tokio::time::sleep(Duration::from_millis(500)).await;
    r.s.pause_playing().unwrap();
    let at = r.s.state.borrow().playing.clone().unwrap();
    assert!(
        at.since_ms.is_none() && (400..=700).contains(&at.offset_ms),
        "{at:?}"
    );
    // Play goes on from there, and the end clears it.
    r.s.play(&id, None).unwrap();
    assert_eq!(
        r.s.state.borrow().playing.as_ref().unwrap().offset_ms,
        at.offset_ms
    );
    r.until("played out", |r| r.s.state.borrow().playing.is_none())
        .await;
    r.s.trim(&id, 1000, 2000).unwrap();
    assert_eq!(r.s.library()[0].duration_ms, 1000);
    r.s.delete(&id).unwrap();
    assert!(r.s.library().is_empty());
    assert_eq!(
        r.s.play(&id, None),
        Err(ActionError::Invalid(
            "mod-voice.error.unknown_recording".into()
        ))
    );
}

#[tokio::test(start_paused = true)]
async fn the_document_says_what_is_live_and_nothing_more() {
    let r = Rig::new(json!({}));
    let idle = doc::voice(
        &r.s.state.borrow(),
        &r.s.cfg(),
        &json!({"available": false}),
        &|_| String::new(),
    );
    assert_eq!(
        idle["mic"],
        json!({"live": false}),
        "no level while the microphone is closed"
    );
    assert_eq!(idle["phase"], "idle");
    assert_eq!(idle["ready"], true);
    assert!(
        idle.get("outcome").is_none()
            && idle.get("asking").is_none()
            && idle.get("speaking").is_none()
    );
    r.says("hello");
    r.s.listen(Mode::Dictate, Target::Window).unwrap();
    tokio::time::sleep(Duration::from_millis(400)).await;
    let live = doc::voice(&r.s.state.borrow(), &r.s.cfg(), &json!({}), &|_| {
        String::new()
    });
    assert_eq!(live["mic"]["live"], true);
    assert_eq!(live["mic"]["use"], "listen");
    assert!(live["mic"]["level"].as_f64().unwrap() > 0.4);
    check_fixture("snap_mod_voice.json", &idle);
    let rec = doc::recordings(&r.s, &r.s.state.borrow(), &r.s.cfg());
    check_fixture("snap_mod_voice_recordings.json", &rec);
}

/// The documents' shapes are pinned by the fixtures (rule 6): the keys, recursively (values move with the machine).
fn check_fixture(name: &str, doc: &Value) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/ipc/server")
        .join(name);
    if std::env::var_os("VOICE_FIXTURES").is_some() {
        let snap = json!({"t": "snap", "id": "s1", "doc": if name.contains("recordings") { "mod.voice.recordings" } else { "mod.voice" }, "rev": 1, "data": doc});
        std::fs::write(&path, serde_json::to_string(&snap).unwrap() + "\n").unwrap();
    }
    let fixture: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("{name}")))
            .unwrap();
    let data = fixture.get("data").unwrap_or(&fixture);
    fn keys(a: &Value, b: &Value, at: &str) {
        if let (Value::Object(x), Value::Object(y)) = (a, b) {
            let (kx, ky): (Vec<_>, Vec<_>) = (x.keys().collect(), y.keys().collect());
            assert_eq!(kx, ky, "{at}: the fixture's keys and the document's");
            for k in x.keys() {
                keys(&x[k], &y[k], &format!("{at}.{k}"));
            }
        }
    }
    keys(data, doc, name);
}
