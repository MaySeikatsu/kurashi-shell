//! The voice mod's documents (pinned by `fixtures/ipc/server/snap_mod_voice*.json`; absent keys, no null):
//!
//! `mod.voice` — `{available, ready, reason?, phase: idle|listening|transcribing|cleaning|thinking|asking|done|failed,
//! mode: dictate|command|ask, target: window|clipboard|launcher|terminal|ai, mic {live, use?: listen|record, since_ms?,
//! level?}, heard?, outcome? {kind, text?, say {key, fields}, action?, reason?, detail?, fallback?}, asking? {action,
//! label?, say, why: risky|guess|line|confirm, since_ms, timeout_ms}, app?, style, speaking? {level}, history: [{id,
//! at_ms, mode, heard, kind, text?, say}], setup {recognizer {kind: local|cloud, state:
//! ready|no_program|no_model|fetching|failed, model, mb?, local, host?, progress?, reason?, detail?}, recorder {state},
//! typing {state: ready|clipboard|no_program}, speech {state: ready|no_program|no_voice|fetching|failed, voice,
//! progress?}, microphone {state: ready|muted|none|unknown, name?}}, models: [{id, mb, english, have, active?,
//! progress?}], settings {language, deliver, cleanup, auto_stop, speak_replies}}`. `mic.level` (0..1) moves at 15 Hz
//! while the microphone is live and is absent otherwise; `since_ms` is the daemon's clock.
//!
//! `mod.voice.recordings` — `{available, list: [{id, title?, created_ms, duration_ms, peaks: [0..100 ×64], transcript?,
//! transcribing?, bytes}], recording? {id, started_ms, before_ms, since_ms?, paused}, playing? {id, offset_ms,
//! since_ms?, paused, duration_ms}, count, total_bytes, keep_days}`. A view runs the recording's clock and the
//! playhead itself from `since_ms` (no ticks over IPC).

use serde_json::{Map, Value, json};

use crate::engine::{Cfg, Outcome, Shared, State};
use crate::intent::Say;
use crate::models;

fn say_json(s: &Say) -> Value {
    let mut fields = Map::new();
    for (k, v) in &s.fields {
        fields.insert(k.clone(), json!(v));
    }
    json!({"key": s.key, "fields": fields})
}

fn outcome_json(o: &Outcome) -> Value {
    let mut v = json!({"kind": o.kind, "say": say_json(&o.say)});
    if !o.text.is_empty() {
        v["text"] = json!(o.text);
    }
    if !o.action.is_empty() {
        v["action"] = json!(o.action);
    }
    if !o.reason.is_empty() {
        v["reason"] = json!(o.reason);
    }
    if !o.detail.is_empty() {
        v["detail"] = json!(o.detail);
    }
    if o.fallback {
        v["fallback"] = json!(true);
    }
    v
}

pub(crate) fn pct((got, total): (u64, u64)) -> u64 {
    (got * 100).checked_div(total).unwrap_or(0).min(100)
}

/// The microphone as the core's `svc.audio` says it is.
pub fn microphone(audio: &Value) -> Value {
    if audio["available"] != true {
        return json!({"state": "unknown"});
    }
    match audio.get("source") {
        Some(src) => {
            let mut v = json!({"state": if src["muted"] == true { "muted" } else { "ready" }});
            if let Some(n) = src["description"].as_str().or(src["name"].as_str()) {
                v["name"] = json!(n);
            }
            v
        }
        None if audio["sources"].as_array().is_some_and(|a| a.is_empty()) => {
            json!({"state": "none"})
        }
        None => json!({"state": "unknown"}),
    }
}

pub fn voice(s: &State, cfg: &Cfg, audio: &Value, label: &dyn Fn(&str) -> String) -> Value {
    let su = &s.setup;
    let model_key = format!("model:{}", cfg.model);
    let voice_key = format!("voice:{}", cfg.voice);
    let mut rec = json!({
        "kind": if su.cloud { "cloud" } else { "local" },
        "model": cfg.model,
        "local": !su.cloud,
    });
    if let Some(m) = models::model(&cfg.model) {
        rec["mb"] = json!(m.mb);
    }
    let fetch_err = |key: &str| {
        s.fetch_error
            .as_ref()
            .filter(|(k, _)| k == key)
            .map(|(_, f)| f.clone())
    };
    let rstate = if su.cloud {
        rec["host"] = json!(su.cloud_host);
        "ready"
    } else if !su.whisper {
        "no_program"
    } else if let Some(p) = s.fetching.get(&model_key) {
        rec["progress"] = json!(pct(*p));
        "fetching"
    } else if su.model_have {
        "ready"
    } else if let Some(f) = fetch_err(&model_key) {
        rec["reason"] = json!(f.reason);
        if !f.detail.is_empty() {
            rec["detail"] = json!(f.detail);
        }
        "failed"
    } else {
        "no_model"
    };
    rec["state"] = json!(rstate);
    let mut speech = json!({"voice": cfg.voice});
    let sstate = if !su.piper {
        "no_program"
    } else if let Some(p) = s.fetching.get(&voice_key) {
        speech["progress"] = json!(pct(*p));
        "fetching"
    } else if su.voice_have {
        "ready"
    } else if let Some(f) = fetch_err(&voice_key) {
        speech["reason"] = json!(f.reason);
        "failed"
    } else {
        "no_voice"
    };
    speech["state"] = json!(sstate);
    let typing = if su.typing {
        "ready"
    } else if su.clipboard {
        "clipboard"
    } else {
        "no_program"
    };
    let mic_doc = microphone(audio);
    let reason = if !su.recorder {
        Some("mod-voice.error.no_recorder")
    } else if rstate == "no_program" {
        Some("mod-voice.error.no_whisper")
    } else if rstate != "ready" {
        Some("mod-voice.error.no_model")
    } else if mic_doc["state"] == "muted" {
        Some("mod-voice.error.muted")
    } else if mic_doc["state"] == "none" {
        Some("mod-voice.error.no_microphone")
    } else {
        None
    };

    let mut mic = json!({"live": s.mic.live});
    if s.mic.live {
        mic["use"] = json!(s.mic.use_);
        mic["since_ms"] = json!(s.mic.since_ms);
        mic["level"] = json!((f64::from(s.mic.level) * 100.0).round() / 100.0);
    }
    let mut d = json!({
        "available": true,
        "ready": reason.is_none(),
        "phase": s.phase.id(),
        "mode": s.mode.id(),
        "target": s.target.id(),
        "mic": mic,
        "style": if s.style.is_empty() { cfg.style.id() } else { s.style },
        "history": s.history.iter().map(|t| {
            let mut v = json!({"id": t.id, "at_ms": t.at_ms, "mode": t.mode.id(), "heard": t.heard,
                "kind": t.outcome.kind, "say": say_json(&t.outcome.say)});
            if !t.outcome.text.is_empty() {
                v["text"] = json!(t.outcome.text);
            }
            v
        }).collect::<Vec<_>>(),
        "setup": {
            "recognizer": rec,
            "recorder": {"state": if su.recorder { "ready" } else { "no_program" }},
            "typing": {"state": typing},
            "speech": speech,
            "microphone": mic_doc,
        },
        "models": models::MODELS.iter().map(|m| {
            let mut v = json!({"id": m.id, "mb": m.mb, "english": m.english, "have": su.models_have.iter().any(|h| h == m.id)});
            if m.id == cfg.model {
                v["active"] = json!(true);
            }
            if let Some(p) = s.fetching.get(&format!("model:{}", m.id)) {
                v["progress"] = json!(pct(*p));
            }
            v
        }).collect::<Vec<_>>(),
        "settings": {
            "language": cfg.language, "deliver": cfg.deliver, "cleanup": cfg.cleanup,
            "auto_stop": cfg.auto_stop_ms / 1000, "speak_replies": cfg.speak_replies,
        },
    });
    if let Some(r) = reason {
        d["reason"] = json!(r);
    }
    if !s.heard.is_empty() {
        d["heard"] = json!(s.heard);
    }
    if !s.app.is_empty() {
        d["app"] = json!(s.app);
    }
    if let Some(o) = &s.outcome {
        d["outcome"] = outcome_json(o);
    }
    if let Some(p) = &s.pending {
        let mut a = json!({
            "action": p.action, "say": say_json(&p.say), "why": p.why, "since_ms": p.since_ms,
            "timeout_ms": crate::engine::ASK_TIMEOUT.as_millis() as u64,
        });
        let l = label(&p.action);
        if !l.is_empty() {
            a["label"] = json!(l);
        }
        d["asking"] = a;
    }
    if s.tab_n > 0 {
        d["tab"] = json!({"name": s.tab, "n": s.tab_n});
    }
    if s.speaking {
        d["speaking"] = json!({"level": (f64::from(s.speak_level) * 100.0).round() / 100.0});
    }
    d
}

pub fn recordings(sh: &Shared, s: &State, cfg: &Cfg) -> Value {
    let lib = sh.library();
    let total: u64 = lib.iter().map(|r| r.bytes).sum();
    let list: Vec<Value> = lib
        .iter()
        .map(|r| {
            let mut v = json!({"id": r.id, "created_ms": r.created_ms, "duration_ms": r.duration_ms,
                "peaks": r.peaks, "bytes": r.bytes});
            if !r.title.is_empty() {
                v["title"] = json!(r.title);
            }
            if !r.transcript.is_empty() {
                v["transcript"] = json!(r.transcript);
            }
            if s.transcribing.contains(&r.id) {
                v["transcribing"] = json!(true);
            }
            v
        })
        .collect();
    let mut d = json!({
        "available": true, "count": list.len(), "list": list, "total_bytes": total, "keep_days": cfg.keep_days,
    });
    if let Some(r) = &s.recording {
        let mut v = json!({"id": r.id, "started_ms": r.started_ms, "before_ms": r.before_ms, "paused": r.since_ms.is_none()});
        if let Some(t) = r.since_ms {
            v["since_ms"] = json!(t);
        }
        d["recording"] = v;
    }
    if let Some(p) = &s.playing {
        let mut v = json!({"id": p.id, "offset_ms": p.offset_ms, "paused": p.since_ms.is_none(), "duration_ms": p.duration_ms});
        if let Some(t) = p.since_ms {
            v["since_ms"] = json!(t);
        }
        d["playing"] = v;
    }
    d
}
