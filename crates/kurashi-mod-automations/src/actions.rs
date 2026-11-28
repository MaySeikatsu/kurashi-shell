//! The actions (K154: every operation of the panel is one; `mods/automations/mod.toml` declares them). The rule store
//! is the config: `save`, `toggle`, `delete`, `preset` and `pause` are writes of the mod's own settings (one undoable
//! step each); `run`, `resume`, `answer` and `clear_log` reach the engine. A refusal is an i18n key.

use std::future::Future;
use std::sync::Arc;

use kurashi_mod_api::{ActionError, Call, ModCtx, ModError, Settings, SettingsWriter};
use serde_json::{Value, json};

use crate::engine::{Cmd, Shared, wake};
use crate::model::{Rule, slug};
use crate::parts;
use crate::presets;
use crate::settings::Cfg;

pub const E_RULE: &str = "mod-automations.error.rule";
pub const E_NOT_RUNNING: &str = "mod-automations.error.not_running";
pub const E_NO_QUESTION: &str = "mod-automations.error.no_question";
pub const E_PRESET: &str = "mod-automations.error.preset";
pub const E_WRITE: &str = "mod-automations.error.write";

/// What the actions use beyond the mod's own.
#[derive(Clone)]
pub struct Uses {
    pub writer: SettingsWriter,
    pub panel: Call,
}

type Out = Result<Option<Value>, ActionError>;

fn refused(key: &str) -> ActionError {
    ActionError::Invalid(key.into())
}

fn rule_arg(args: &Value) -> Result<String, ActionError> {
    args.get("rule")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| refused(E_RULE))
}

/// The row of `id` in the config's list, by id or (for `> automation <name>`) by name.
fn find(rows: &[Value], id: &str) -> Option<usize> {
    rows.iter()
        .position(|r| r["id"].as_str() == Some(id))
        .or_else(|| {
            rows.iter().position(|r| {
                r["name"]
                    .as_str()
                    .is_some_and(|n| n.eq_ignore_ascii_case(id))
            })
        })
}

async fn write(u: &Uses, rows: Vec<Value>) -> Result<(), ActionError> {
    u.writer
        .set("rules", Value::Array(rows))
        .await
        .map_err(|e| refused(e.i18n_key()))
}

/// A unique id from `base`, against the rows.
fn unique(rows: &[Value], base: &str) -> String {
    let taken = |id: &str| rows.iter().any(|r| r["id"].as_str() == Some(id));
    if !taken(base) {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|id| !taken(id))
        .expect("an id")
}

/// The draft the editor sends (`{id?, name, enabled?, ask?, when, only_if?, then, else?}`, each part as text or as the
/// editor's form) as a row of the config, or the first problem (`{field, key, at}`).
pub fn draft_row(d: &Value) -> Result<Value, Value> {
    let field = |f: &'static str, r: Result<String, (&'static str, String)>| {
        r.map_err(|(key, at)| json!({"field": f, "key": key, "at": at}))
    };
    let when = field("when", parts::expr_text(&d["when"]))?;
    let only_if = field("only_if", parts::expr_text(&d["only_if"]))?;
    let then = field("then", parts::steps_text(&d["then"]))?;
    let otherwise = field("else", parts::steps_text(&d["else"]))?;
    let row = json!({
        "id": d["id"].as_str().unwrap_or_default(),
        "name": d["name"].as_str().unwrap_or_default().trim(),
        "enabled": d["enabled"].as_bool().unwrap_or(true),
        "ask": d["ask"].as_bool().unwrap_or(false),
        "when": when, "only_if": only_if, "then": then, "else": otherwise,
    });
    let rule = Rule::from_row(&row);
    match rule.problems.first() {
        Some(p) => Err(p.json()),
        None => Ok(rule.to_row()),
    }
}

/// Registers action `id`; its body gets the shared state, the settings in effect, the uses and the arguments.
fn on<F, Fut>(
    ctx: &mut ModCtx,
    id: &str,
    with: (&Arc<Shared>, &Arc<Uses>),
    f: F,
) -> Result<(), ModError>
where
    F: Fn(Arc<Shared>, Cfg, Arc<Uses>, Value) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Out> + Send + 'static,
{
    let label = format!(
        "mod-automations.action.{}",
        id.trim_start_matches("automations.")
    );
    let settings: Settings = ctx.settings().clone();
    let (s, u, f) = (with.0.clone(), with.1.clone(), Arc::new(f));
    ctx.action(id, &label, move |args| {
        f(s.clone(), Cfg::read(&settings), u.clone(), args)
    })
}

pub fn register(ctx: &mut ModCtx, s: &Arc<Shared>, u: Arc<Uses>) -> Result<(), ModError> {
    // Run one now ("Test it", `> automation <name>`, a key bind): Do, whatever When says.
    on(
        ctx,
        "automations.run",
        (s, &u),
        |s, cfg, _u, args| async move {
            let id = rule_arg(&args)?;
            let i = find(&cfg.rows, &id).ok_or_else(|| refused(E_RULE))?;
            let id = cfg.rows[i]["id"].as_str().unwrap_or_default().to_string();
            if !s.tell(Cmd::Test(id)) {
                return Err(ActionError::Unavailable(E_NOT_RUNNING.into()));
            }
            Ok(None)
        },
    )?;
    on(
        ctx,
        "automations.resume",
        (s, &u),
        |s, _cfg, _u, args| async move {
            let id = rule_arg(&args)?;
            s.resume(&id);
            wake(&s);
            Ok(None)
        },
    )?;
    on(
        ctx,
        "automations.answer",
        (s, &u),
        |s, _cfg, _u, args| async move {
            let run = args["run"].as_u64().ok_or_else(|| refused(E_NO_QUESTION))?;
            let yes = args["yes"].as_bool().unwrap_or(false);
            if s.answer(run, yes) {
                Ok(None)
            } else {
                Err(refused(E_NO_QUESTION))
            }
        },
    )?;
    on(
        ctx,
        "automations.clear_log",
        (s, &u),
        |s, _cfg, _u, _args| async move {
            s.clear_log();
            Ok(None)
        },
    )?;
    on(
        ctx,
        "automations.toggle",
        (s, &u),
        |_s, cfg, u, args| async move {
            let id = rule_arg(&args)?;
            let mut rows = cfg.rows;
            let i = find(&rows, &id).ok_or_else(|| refused(E_RULE))?;
            let on = args["on"]
                .as_bool()
                .unwrap_or_else(|| rows[i]["enabled"] != true);
            rows[i]["enabled"] = json!(on);
            write(&u, rows).await?;
            Ok(Some(json!({"on": on})))
        },
    )?;
    on(
        ctx,
        "automations.delete",
        (s, &u),
        |_s, cfg, u, args| async move {
            let id = rule_arg(&args)?;
            let mut rows = cfg.rows;
            let i = find(&rows, &id).ok_or_else(|| refused(E_RULE))?;
            rows.remove(i);
            write(&u, rows).await?;
            Ok(None)
        },
    )?;
    // A dry run of the editor's draft: the text forms and the first problem, nothing written.
    on(
        ctx,
        "automations.preview",
        (s, &u),
        |_s, _cfg, _u, args| async move {
            Ok(Some(match draft_row(&args["rule"]) {
                Ok(row) => json!({"ok": true, "text": row}),
                Err(p) => json!({"ok": false, "problem": p}),
            }))
        },
    )?;
    // The editor's Save: a new rule gets an id from its name; an existing one keeps its place.
    on(
        ctx,
        "automations.save",
        (s, &u),
        |_s, cfg, u, args| async move {
            let draft = &args["rule"];
            let mut row = draft_row(draft).map_err(|p| {
                ActionError::Invalid(p["key"].as_str().unwrap_or(E_RULE).to_string())
            })?;
            let mut rows = cfg.rows;
            let id = row["id"].as_str().unwrap_or_default().to_string();
            let at = (!id.is_empty()).then(|| find(&rows, &id)).flatten();
            match at {
                Some(i) => rows[i] = row.clone(),
                None => {
                    let name = row["name"].as_str().unwrap_or_default();
                    let base = if id.is_empty() { slug(name) } else { slug(&id) };
                    row["id"] = json!(unique(&rows, &base));
                    rows.push(row.clone());
                }
            }
            write(&u, rows).await?;
            Ok(Some(json!({"id": row["id"]})))
        },
    )?;
    on(
        ctx,
        "automations.preset",
        (s, &u),
        |s, cfg, u, args| async move {
            let id = args["preset"].as_str().unwrap_or_default();
            let p = presets::get(id).ok_or_else(|| refused(E_PRESET))?;
            let mut rows = cfg.rows;
            let new_id = unique(&rows, p.id);
            rows.push(json!({
                "id": new_id, "name": s.text(p.name), "enabled": false, "ask": true,
                "when": p.when, "only_if": p.only_if, "then": p.then, "else": p.otherwise,
            }));
            write(&u, rows).await?;
            Ok(Some(json!({"id": new_id})))
        },
    )?;
    on(
        ctx,
        "automations.pause",
        (s, &u),
        |_s, cfg, u, args| async move {
            let on = args["on"].as_bool().unwrap_or(!cfg.paused);
            u.writer
                .set("paused", json!(on))
                .await
                .map_err(|e| refused(e.i18n_key()))?;
            Ok(Some(json!({"paused": on})))
        },
    )?;
    // The panel, from the launcher's `>` mode, a bind or the module menu.
    on(
        ctx,
        "automations.open",
        (s, &u),
        |_s, _cfg, u, _args| async move {
            u.panel
                .call(json!({"id": "automations", "panel": "automations"}))
                .await
        },
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_becomes_a_row_or_names_its_problem() {
        let row = draft_row(&json!({
            "name": " Steam ", "when": {"join": "and", "facts": [{"kind": "app", "value": "steam"}]},
            "then": [{"kind": "launch", "app": "discord.desktop"}],
        }))
        .unwrap();
        assert_eq!(row["name"], "Steam");
        assert_eq!(row["when"], "app steam");
        assert_eq!(row["then"], "launch discord.desktop");
        assert_eq!(row["enabled"], true);
        let p = draft_row(&json!({"when": "app steam", "then": ""})).unwrap_err();
        assert_eq!(p["field"], "then");
        let p = draft_row(&json!({"when": "rain", "then": "wallpaper.next"})).unwrap_err();
        assert_eq!(p["field"], "when");
        assert_eq!(p["key"], crate::model::P_UNKNOWN_FACT);
    }

    #[test]
    fn ids_are_unique_and_rows_found_by_id_or_name() {
        let rows = vec![
            json!({"id": "steam", "name": "Steam"}),
            json!({"id": "steam-2", "name": "Night"}),
        ];
        assert_eq!(unique(&rows, "steam"), "steam-3");
        assert_eq!(unique(&rows, "night"), "night");
        assert_eq!(find(&rows, "night"), Some(1));
        assert_eq!(find(&rows, "steam-2"), Some(1));
        assert_eq!(find(&rows, "nope"), None);
    }
}
