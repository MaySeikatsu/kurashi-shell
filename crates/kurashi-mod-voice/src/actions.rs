//! The actions `voice.*` (declared with their arguments in `mods/voice/mod.toml`, K154): a key bind, the launcher's
//! `>`, a menu row, the tile, the glance and the panel all reach the same ones.

use std::sync::Arc;

use kurashi_mod_api::{ActionError, ModCtx, ModError};
use kurashi_mod_kit::texts::Texts;
use serde_json::{Value, json};

use crate::engine::{Mode, Shared, Target};

const ARGS: &str = "mod-voice.error.args";

fn bad() -> ActionError {
    ActionError::Invalid(ARGS.into())
}

fn str_arg<'a>(a: &'a Value, key: &str) -> Result<&'a str, ActionError> {
    a[key]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(bad)
}

fn id_arg(a: &Value) -> Result<String, ActionError> {
    let id = str_arg(a, "id")?;
    if !crate::library::valid_id(id) {
        return Err(bad());
    }
    Ok(id.to_string())
}

fn ms_arg(a: &Value, key: &str) -> Result<Option<u64>, ActionError> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_u64().map(Some).ok_or_else(bad),
    }
}

fn mode_target(a: &Value, mode: Mode) -> Result<(Mode, Target), ActionError> {
    let mode = match a.get("mode").and_then(Value::as_str) {
        None => mode,
        Some(m) => Mode::from_id(m).ok_or_else(bad)?,
    };
    let target = match a.get("target").and_then(Value::as_str) {
        None => Target::Window,
        Some(t) => Target::from_id(t).ok_or_else(bad)?,
    };
    Ok((mode, target))
}

/// A synchronous handler.
fn sync(
    ctx: &mut ModCtx,
    s: &Arc<Shared>,
    id: &str,
    f: impl Fn(&Shared, Value) -> Result<Option<Value>, ActionError> + Send + Sync + 'static,
) -> Result<(), ModError> {
    let (s, f) = (s.clone(), Arc::new(f));
    let label = format!("mod-voice.action.{}", id.trim_start_matches("voice."));
    ctx.action(id, &label, move |a| {
        let r = f(&s, a);
        async move { r }
    })
}

pub fn register(ctx: &mut ModCtx, s: &Arc<Shared>, texts: Texts) -> Result<(), ModError> {
    sync(ctx, s, "voice.listen", |s, a| {
        let (m, t) = mode_target(&a, Mode::Dictate)?;
        s.listen(m, t)
    })?;
    sync(ctx, s, "voice.dictate", |s, a| {
        let (_, t) = mode_target(&a, Mode::Dictate)?;
        s.listen(Mode::Dictate, t)
    })?;
    sync(ctx, s, "voice.command", |s, _| {
        s.listen(Mode::Command, Target::Window)
    })?;
    sync(ctx, s, "voice.ask", |s, _| s.listen(Mode::Ask, Target::Ai))?;
    sync(ctx, s, "voice.stop", |s, _| {
        s.stop();
        Ok(None)
    })?;
    sync(ctx, s, "voice.cancel", |s, _| {
        s.cancel();
        Ok(None)
    })?;
    sync(ctx, s, "voice.confirm", |s, a| {
        let yes = a["yes"].as_bool().ok_or_else(bad)?;
        if s.answer(yes) {
            Ok(None)
        } else {
            Err(ActionError::Invalid("mod-voice.error.nothing_asked".into()))
        }
    })?;
    sync(ctx, s, "voice.speak", |s, a| {
        s.speak(str_arg(&a, "text")?.to_string())
    })?;
    sync(ctx, s, "voice.hush", |s, _| {
        s.hush();
        Ok(None)
    })?;
    sync(ctx, s, "voice.record", |s, _| s.record())?;
    sync(ctx, s, "voice.record.pause", |s, _| {
        if s.state
            .borrow()
            .recording
            .as_ref()
            .is_some_and(|r| r.since_ms.is_none())
        {
            s.record_resume()
        } else {
            s.record_pause()
        }
    })?;
    sync(ctx, s, "voice.record.stop", |s, _| s.record_stop())?;
    sync(ctx, s, "voice.play", |s, a| {
        s.play(&id_arg(&a)?, ms_arg(&a, "from_ms")?)
    })?;
    sync(ctx, s, "voice.pause", |s, _| s.pause_playing())?;
    sync(ctx, s, "voice.stop_playing", |s, _| {
        s.stop_playing();
        Ok(None)
    })?;
    sync(ctx, s, "voice.rename", |s, a| {
        let title = a["title"].as_str().ok_or_else(bad)?;
        s.rename(&id_arg(&a)?, title)
    })?;
    sync(ctx, s, "voice.trim", |s, a| {
        let start = ms_arg(&a, "start_ms")?.unwrap_or(0);
        let end = ms_arg(&a, "end_ms")?.ok_or_else(bad)?;
        s.trim(&id_arg(&a)?, start, end)
    })?;
    sync(ctx, s, "voice.delete", |s, a| s.delete(&id_arg(&a)?))?;
    sync(ctx, s, "voice.transcribe", |s, a| {
        s.transcribe(&id_arg(&a)?)
    })?;
    sync(ctx, s, "voice.fetch", |s, a| {
        s.fetch(str_arg(&a, "kind")?, str_arg(&a, "name")?)
    })?;
    sync(ctx, s, "voice.fetch.cancel", |s, a| {
        s.fetch_cancel(str_arg(&a, "kind")?, str_arg(&a, "name")?);
        Ok(None)
    })?;
    sync(ctx, s, "voice.forget", |s, a| {
        s.forget(str_arg(&a, "kind")?, str_arg(&a, "name")?)
    })?;
    // A downloaded model put in use: a write of the setting, one undo step.
    let (x, writer) = (s.clone(), ctx.settings_writer());
    ctx.action("voice.model", "mod-voice.action.model", move |a| {
        let (s, w) = (x.clone(), writer.clone());
        async move {
            let name = str_arg(&a, "name")?.to_string();
            if crate::models::model(&name).is_none() {
                return Err(ActionError::Invalid("mod-voice.error.unknown_model".into()));
            }
            w.set("model", json!(name))
                .await
                .map_err(|e| ActionError::Invalid(e.i18n_key().into()))?;
            s.refresh_setup();
            Ok(None)
        }
    })?;
    let panel = s.clone();
    ctx.action("voice.open", "mod-voice.action.open", move |a| {
        let s = panel.clone();
        async move {
            let tab = a["tab"].as_str().unwrap_or("talk").to_string();
            if !matches!(tab.as_str(), "talk" | "recordings" | "setup") {
                return Err(bad());
            }
            s.state.send_modify(|st| {
                st.tab = tab;
                st.tab_n += 1;
            });
            // `mod.panel.open` toggles: asked while the panel shows, it would close it.
            let ui = s.d.shell.follow("runtime.ui").borrow().clone();
            if ui["panel"] == "mod:voice:voice" {
                return Ok(None);
            }
            s.d.shell
                .call("mod.panel.open", json!({"id": "voice", "panel": "voice"}))
                .await
        }
    })?;
    // The async ones: they wait on a program or another mod.
    let x = s.clone();
    ctx.action("voice.say", "mod-voice.action.say", move |a| {
        let s = x.clone();
        async move { s.say(a["text"].as_str().unwrap_or_default()).await }
    })?;
    let x = s.clone();
    ctx.action("voice.repeat", "mod-voice.action.repeat", move |a| {
        let s = x.clone();
        async move { s.repeat(a["turn"].as_u64()).await }
    })?;
    let x = s.clone();
    ctx.action("voice.copy", "mod-voice.action.copy", move |a| {
        let s = x.clone();
        async move { s.copy(a["turn"].as_u64()).await }
    })?;
    let x = s.clone();
    ctx.action("voice.copy_text", "mod-voice.action.copy_text", move |a| {
        let s = x.clone();
        async move { s.copy_text(&id_arg(&a)?).await }
    })?;
    let x = s.clone();
    ctx.action("voice.share", "mod-voice.action.share", move |a| {
        let (s, prompt) = (x.clone(), texts.t("mod-voice.share.prompt", &[]));
        async move { s.share(&id_arg(&a)?, &prompt).await }
    })?;
    Ok(())
}
