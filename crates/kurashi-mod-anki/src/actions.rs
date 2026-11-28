//! The actions (K154: every operation of a view is one, so `kurashi act`, the launcher's `>` mode and a key bind reach
//! each; `mods/anki/mod.toml` declares them with their arguments). A refusal is an i18n key the view shows where it
//! was asked. A review's keys are actions too: `anki.reveal`, `anki.answer {ease}`, `anki.undo`, `anki.end`.

use std::future::Future;
use std::sync::Arc;

use kurashi_mod_api::{ActionError, Call, Follow, ModCtx, ModError, Settings, SettingsWriter};
use serde_json::{Map, Value, json};

use crate::settings::Cfg;
use crate::shared::Shared;

/// What the actions use beyond the mod's own.
#[derive(Clone)]
pub struct Uses {
    pub panel: Call,
    /// `runtime.ui`: whether the panel is open already (`mod.panel.open` toggles).
    pub ui: Follow,
    pub writer: SettingsWriter,
}

pub const TABS: [&str; 4] = ["review", "decks", "browse", "add"];

type Out = Result<Option<Value>, ActionError>;

fn refused(key: &'static str) -> ActionError {
    ActionError::Invalid(key.into())
}

fn done(r: Result<(), &'static str>) -> Out {
    r.map(|_| None).map_err(refused)
}

fn text(args: &Value, key: &str) -> Option<String> {
    args.get(key).and_then(Value::as_str).map(String::from)
}

fn fields(args: &Value) -> Result<Map<String, Value>, ActionError> {
    let f = args
        .get("fields")
        .and_then(Value::as_object)
        .cloned()
        .ok_or_else(|| refused("mod-anki.error.fields"))?;
    if f.values().any(|v| !v.is_string()) {
        return Err(refused("mod-anki.error.fields"));
    }
    Ok(f)
}

fn tags(args: &Value, default: &str) -> Vec<String> {
    text(args, "tags")
        .unwrap_or_else(|| default.to_string())
        .split_whitespace()
        .map(String::from)
        .collect()
}

/// Registers one action whose body gets the shared state, the settings in effect and the arguments.
fn on<F, Fut>(
    ctx: &mut ModCtx,
    s: &Arc<Shared>,
    u: &Arc<Uses>,
    id: &str,
    f: F,
) -> Result<(), ModError>
where
    F: Fn(Arc<Shared>, Cfg, Arc<Uses>, Value) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Out> + Send + 'static,
{
    let s = s.clone();
    let u = u.clone();
    let settings: Settings = ctx.settings().clone();
    let label = format!(
        "mod-anki.action.{}",
        id.trim_start_matches("anki.").replace('.', "_")
    );
    let f = Arc::new(f);
    ctx.action(id, &label, move |args| {
        let cfg = Cfg::read(&settings);
        f(s.clone(), cfg, u.clone(), args)
    })
}

/// Opens the panel on `tab` (the Stage card, or wherever the user put it); an open panel stays open and turns to it.
async fn open(s: &Shared, u: &Uses, tab: &str, query: Option<String>, text: Option<String>) {
    s.ask_view(tab, query, text);
    let shown = u.ui.watch().borrow().get("panel").and_then(Value::as_str) == Some("mod:anki:anki");
    if !shown {
        let _ = u.panel.call(json!({"id": "anki", "panel": "anki"})).await;
    }
}

pub fn register(ctx: &mut ModCtx, s: &Arc<Shared>, u: Arc<Uses>) -> Result<(), ModError> {
    let u = &u;
    on(ctx, s, u, "anki.review", |s, cfg, u, args| async move {
        let deck = text(&args, "deck");
        if args.get("open").and_then(Value::as_bool) != Some(false) {
            open(&s, &u, "review", None, None).await;
        }
        // Starting Anki may take a while: the action answers at once, the document says how it goes.
        tokio::spawn(async move {
            let _ = s.review_start(&cfg, deck).await;
        });
        Ok(None)
    })?;
    on(ctx, s, u, "anki.reveal", |s, cfg, _, args| async move {
        done(s.reveal(&cfg, text(&args, "typed")).await)
    })?;
    on(ctx, s, u, "anki.answer", |s, cfg, _, args| async move {
        let ease = args
            .get("ease")
            .and_then(Value::as_u64)
            .filter(|e| (1..=4).contains(e))
            .ok_or_else(|| refused("mod-anki.error.ease"))? as u8;
        done(s.answer(&cfg, ease).await)
    })?;
    on(ctx, s, u, "anki.undo", |s, cfg, _, _| async move {
        done(s.undo(&cfg).await)
    })?;
    on(ctx, s, u, "anki.suspend", |s, cfg, _, _| async move {
        done(s.suspend(&cfg).await)
    })?;
    on(ctx, s, u, "anki.end", |s, cfg, _, _| async move {
        // The sync after a session runs on: the view closes at once.
        tokio::spawn(async move {
            let _ = s.end(&cfg).await;
        });
        Ok(None)
    })?;
    on(ctx, s, u, "anki.replay", |s, _, _, args| async move {
        let n = args.get("n").and_then(Value::as_u64).map(|n| n as usize);
        done(s.replay(n))
    })?;
    on(ctx, s, u, "anki.sync", |s, cfg, _, _| async move {
        done(s.sync(&cfg).await)
    })?;
    on(ctx, s, u, "anki.start", |s, cfg, _, args| async move {
        let shown = text(&args, "window").as_deref() == Some("shown");
        if shown {
            done(s.show_anki(&cfg).await)
        } else {
            done(
                s.ensure(&Cfg {
                    start: crate::settings::Start::Auto,
                    ..cfg
                })
                .await,
            )
        }
    })?;
    on(ctx, s, u, "anki.close", |s, cfg, _, _| async move {
        done(s.close_own(&cfg).await)
    })?;
    on(ctx, s, u, "anki.refresh", |s, cfg, _, _| async move {
        s.refresh(&cfg).await;
        Ok(None)
    })?;
    on(ctx, s, u, "anki.show", |s, _, u, args| async move {
        let tab = text(&args, "tab")
            .filter(|t| TABS.contains(&t.as_str()))
            .unwrap_or_else(|| "review".into());
        open(&s, &u, &tab, text(&args, "query"), None).await;
        Ok(None)
    })?;
    on(ctx, s, u, "anki.deck", |s, _, u, args| async move {
        let deck = text(&args, "deck").unwrap_or_default();
        if !deck.is_empty() && !s.lock().decks.iter().any(|d| d.name == deck) {
            return Err(refused("mod-anki.error.no_deck"));
        }
        u.writer
            .set("deck", json!(deck))
            .await
            .map_err(|e| refused_owned(e.i18n_key()))?;
        Ok(None)
    })?;
    on(ctx, s, u, "anki.find", |s, cfg, u, args| async move {
        let q = text(&args, "text").unwrap_or_default();
        open(&s, &u, "browse", Some(q.clone()), None).await;
        done(s.search(&cfg, &q).await)
    })?;
    on(ctx, s, u, "anki.search", |s, cfg, _, args| async move {
        done(
            s.search(&cfg, &text(&args, "query").unwrap_or_default())
                .await,
        )
    })?;
    on(ctx, s, u, "anki.compose", |s, _, u, args| async move {
        let mut t = text(&args, "text");
        if args.get("clipboard").and_then(Value::as_bool) == Some(true) {
            t = clipboard().await;
        }
        open(&s, &u, "add", None, Some(t.unwrap_or_default())).await;
        Ok(None)
    })?;
    on(ctx, s, u, "anki.check", |s, cfg, _, args| async move {
        let f = fields(&args)?;
        let deck = text(&args, "deck").unwrap_or_default();
        let model = text(&args, "model").unwrap_or_default();
        s.check(&cfg, &deck, &model, &f).await;
        Ok(None)
    })?;
    on(ctx, s, u, "anki.preview", |s, _, _, args| async move {
        s.preview(&text(&args, "text").unwrap_or_default());
        Ok(None)
    })?;
    on(ctx, s, u, "anki.add", |s, cfg, u, args| async move {
        let f = fields(&args)?;
        let deck = text(&args, "deck").unwrap_or_else(|| cfg.add_deck.clone());
        let model = text(&args, "model").unwrap_or_else(|| cfg.add_model.clone());
        let t = tags(&args, &cfg.add_tags);
        let id = s.add(&cfg, &deck, &model, &f, &t).await.map_err(refused)?;
        // The deck, the note type and the tags are remembered for the next word (undoable writes).
        for (key, now, was) in [
            ("add_deck", deck.clone(), cfg.add_deck.clone()),
            ("add_model", model.clone(), cfg.add_model.clone()),
            ("add_tags", t.join(" "), cfg.add_tags.clone()),
        ] {
            if now != was {
                let _ = u.writer.set(key, json!(now)).await;
            }
        }
        Ok(Some(json!({"note": id})))
    })?;
    on(ctx, s, u, "anki.note.save", |s, cfg, _, args| async move {
        let id = args
            .get("id")
            .and_then(Value::as_i64)
            .ok_or_else(|| refused("mod-anki.error.note"))?;
        let f = fields(&args)?;
        let t = args.get("tags").map(|_| tags(&args, ""));
        done(s.note_save(&cfg, id, &f, t).await)
    })?;
    on(ctx, s, u, "anki.key", |s, cfg, _, args| async move {
        let key = text(&args, "key")
            .filter(|k| !k.trim().is_empty())
            .ok_or_else(|| refused("mod-anki.error.key"))?;
        s.store_key(key.trim()).await.map_err(refused)?;
        s.refresh(&cfg).await;
        Ok(None)
    })?;
    on(ctx, s, u, "anki.key.forget", |s, cfg, _, _| async move {
        s.forget_key().await;
        s.refresh(&cfg).await;
        Ok(None)
    })?;
    Ok(())
}

fn refused_owned(key: &str) -> ActionError {
    ActionError::Invalid(key.to_string())
}

/// The clipboard's text (`wl-paste`), for "Add from the clipboard"; nothing when there is none.
async fn clipboard() -> Option<String> {
    let out = tokio::process::Command::new("wl-paste")
        .args(["--no-newline", "--type", "text"])
        .output()
        .await
        .ok()?;
    let t = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !t.is_empty()).then(|| t.chars().take(500).collect())
}
