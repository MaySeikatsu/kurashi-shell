//! The documents (fixtures `fixtures/ipc/server/snap_mod_automations.json` and `snap_mod_automations_editor.json`):
//!
//! `mod.automations` — `{available, live, paused, following: [doc], counts {rules, on, today}, rules: [rule],
//! asking: [{run, rule, name, at_ms, until_ms}], log: [entry], presets: [preset], labels {<action>: <label key>}}` (the actions the rules and presets name). A **rule** is the config's row
//! (`id`, `name`, `enabled`, `ask`, `text {when, only_if, then, else}`) with what the engine knows: `state`
//! (`off` · `paused` · `inert` · `waiting` · `held` · `asking` · `running` · `ready`), `reason?` and `detail?` (why it is
//! inert or waiting: an i18n key and the words it is about), `problems?` (`[{field, key, at}]`), `ask_forced?` (an
//! `ask`-class step makes it ask), `truth?` (When now; absent while unknown), `step?` (the step a run is on), `last?`
//! (`{at_ms, outcome}`), `today` (runs today), and `parts` (the editor's form: `when` and `only_if` as `{join, facts}`
//! or `{editable: false}`, `then` and `else` as step rows). A **log entry** is `{at_ms, rule, name?, kind: do|end|test,
//! cause {kind: change|clock|start|test, doc?, by?}, outcome, detail?, steps?: [{text, ok, error?}]}`; outcomes `ran` ·
//! `ended` · `failed` · `declined` · `skipped` · `busy` · `held` · `loop` · `inert`. A **preset** is `{id, name, when,
//! only_if, then, else, parts}` (`name` an i18n key; `parts` as a rule's).
//!
//! `mod.automations.editor` — only while the editor is open: `{available, catalogue: [{id, label, args, schema?, mod?,
//! class: free|ask|never}], facts: [{kind, shape, picks}], ops, options {apps, outputs, bluetooth, wifi, phases, docs,
//! launch: [{id, name, icon?}]}}`.

use serde_json::{Value, json};

use crate::engine::{
    self, Phase, R_NEVER, R_NO_ACTION, R_OFF, R_PAUSED, R_PROBLEM, R_STORM, R_UNKNOWN, Shared,
};
use crate::parts;
use crate::presets::PRESETS;

/// `mod.automations`.
pub fn document(s: &Shared) -> Value {
    let today = (s.now)().format("%Y-%m-%d").to_string();
    let st = s.lock();
    let paused = st.cfg.as_ref().is_some_and(|c| c.paused);
    let mut on = 0;
    let mut ran_today = 0;
    let rules: Vec<Value> = st
        .rules
        .iter()
        .map(|r| {
            let status = st.status.get(&r.id);
            let (forced, inert) = engine::judge_steps(r, &st.catalogue);
            let mut v = json!({
                "id": r.id, "name": r.name, "enabled": r.enabled, "ask": r.ask,
                "text": {"when": r.text.when, "only_if": r.text.only_if, "then": r.text.then, "else": r.text.otherwise},
                "parts": parts_of(r),
                "today": 0,
            });
            if r.enabled {
                on += 1;
            }
            if forced && !r.ask {
                v["ask_forced"] = json!(true);
            }
            if !r.problems.is_empty() {
                v["problems"] = Value::Array(r.problems.iter().map(|p| p.json()).collect());
            }
            let (state, reason, detail): (&str, Option<&str>, String) = if !r.enabled {
                ("off", Some(R_OFF), String::new())
            } else if paused {
                ("paused", Some(R_PAUSED), String::new())
            } else if !r.sound() {
                ("inert", Some(R_PROBLEM), String::new())
            } else if let Some((key, what)) = inert.filter(|_| st.live) {
                ("inert", Some(key), what)
            } else if let Some(x) = status {
                match x.phase {
                    Phase::Asking { .. } => ("asking", None, String::new()),
                    Phase::Running { .. } => ("running", None, String::new()),
                    Phase::Idle if x.held => ("held", Some(R_STORM), String::new()),
                    Phase::Idle if !x.missing.is_empty() => ("waiting", Some(R_UNKNOWN), x.missing.join(", ")),
                    Phase::Idle => ("ready", None, String::new()),
                }
            } else {
                ("ready", None, String::new())
            };
            v["state"] = json!(state);
            if let Some(k) = reason {
                v["reason"] = json!(k);
            }
            if !detail.is_empty() {
                v["detail"] = json!(detail);
            }
            if let Some(x) = status {
                if let Some(t) = x.truth {
                    v["truth"] = json!(t);
                }
                if let Phase::Running { step, .. } = x.phase {
                    v["step"] = json!(step);
                }
                if let Some((at, outcome)) = x.last {
                    v["last"] = json!({"at_ms": at, "outcome": outcome});
                }
                if x.today.0 == today {
                    v["today"] = json!(x.today.1);
                    ran_today += x.today.1;
                }
            }
            v
        })
        .collect();
    let asking: Vec<Value> = st
        .asking
        .iter()
        .map(|(run, a)| {
            let name = st
                .rules
                .iter()
                .find(|r| r.id == a.rule)
                .map(|r| r.name.clone())
                .unwrap_or_default();
            json!({"run": run, "rule": a.rule, "name": name, "at_ms": a.at_ms, "until_ms": a.until_ms})
        })
        .collect();
    let presets: Vec<Value> = PRESETS
        .iter()
        .map(|p| {
            let r = crate::model::Rule::from_row(&json!({
                "id": p.id, "when": p.when, "only_if": p.only_if, "then": p.then, "else": p.otherwise,
            }));
            json!({
                "id": p.id, "name": p.name, "when": p.when, "only_if": p.only_if, "then": p.then, "else": p.otherwise,
                "parts": parts_of(&r), "icon": p.icon,
            })
        })
        .collect();
    // The label of every action a rule or a preset names, so the list reads in words without the editor's catalogue.
    let mut labels = serde_json::Map::new();
    let named = st
        .rules
        .iter()
        .flat_map(|r| r.steps().cloned().collect::<Vec<_>>());
    let preset_steps = PRESETS.iter().flat_map(|p| {
        crate::model::parse_steps(&format!("{}; {}", p.then, p.otherwise)).unwrap_or_default()
    });
    for step in named.chain(preset_steps) {
        if let crate::model::Step::Act { action, .. } = step
            && let Some(a) = st.catalogue.iter().find(|a| a.id == action)
        {
            labels.insert(action, json!(a.label));
        }
    }
    let mut d = json!({
        "available": true,
        "live": st.live,
        "paused": paused,
        "following": st.following,
        "counts": {"rules": st.rules.len(), "on": on, "today": ran_today},
        "rules": rules,
        "asking": asking,
        "log": st.log,
        "presets": presets,
        "labels": labels,
    });
    // Absent until Settings or a command asks the editor for a rule (B25: absent keys, never null).
    if let Some((id, n, at)) = &st.editor_ask {
        d["editor_ask"] = json!({"rule": id, "n": n, "at_ms": at});
    }
    d
}

/// The editor's form of a rule's parts (`when` and `only_if` as `{join, facts}`, `then` and `else` as step rows).
fn parts_of(r: &crate::model::Rule) -> Value {
    json!({
        "when": parts::expr_json(r.when.as_ref()),
        "only_if": parts::expr_json(r.only_if.as_ref()),
        "then": parts::steps_json(&r.then),
        "else": parts::steps_json(&r.otherwise),
    })
}

/// Keys the panel's text keys are named by, checked by a test against the copy (`R_*`).
pub const REASONS: &[&str] = &[
    R_OFF,
    R_PAUSED,
    R_PROBLEM,
    R_NO_ACTION,
    R_NEVER,
    R_UNKNOWN,
    R_STORM,
];

/// `mod.automations.editor`: the catalogue and the picks, from what exists now.
pub fn editor(s: &Shared, docs: &EditorDocs, launch: &[Value]) -> Value {
    let catalogue: Vec<Value> = s
        .reach
        .catalogue()
        .into_iter()
        .map(|a| {
            let mut v =
                json!({"id": a.id, "label": a.label, "args": a.args, "class": a.class.name()});
            if let Some(schema) = a.schema {
                v["schema"] = schema;
            }
            if let Some(m) = a.module {
                v["mod"] = json!(m);
            }
            v
        })
        .collect();
    let facts: Vec<Value> = parts::FACT_KINDS
        .iter()
        .map(|(kind, shape, picks)| json!({"kind": kind, "shape": shape, "picks": picks}))
        .collect();
    let st = s.lock();
    // The apps with a window now, then the ones the rules already name (so a rule's value is always offered).
    let mut apps: Vec<String> = Vec::new();
    for w in docs.workspaces["windows"].as_array().into_iter().flatten() {
        if let Some(a) = w["app_id"].as_str().filter(|a| !a.is_empty())
            && !apps.iter().any(|x| x == a)
        {
            apps.push(a.into());
        }
    }
    for r in &st.rules {
        for e in [&r.when, &r.only_if].into_iter().flatten() {
            for a in crate::model::atoms(e) {
                if let crate::model::Atom::App(x) | crate::model::Atom::Focused(x) = a
                    && !apps.contains(x)
                {
                    apps.push(x.clone());
                }
            }
        }
    }
    let outputs: Vec<&String> = docs.workspaces["outputs"]
        .as_object()
        .map(|o| o.keys().filter(|k| *k != "*").collect())
        .unwrap_or_default();
    let bluetooth: Vec<&str> = docs.bluetooth["devices"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["paired"] != false)
        .filter_map(|d| d["name"].as_str())
        .collect();
    let mut wifi: Vec<String> = Vec::new();
    if docs.network["primary"]["kind"] == "wifi"
        && let Some(n) = docs.network["primary"]["name"].as_str()
    {
        wifi.push(n.into());
    }
    for r in &st.rules {
        for e in [&r.when, &r.only_if].into_iter().flatten() {
            for a in crate::model::atoms(e) {
                if let crate::model::Atom::Wifi(x) = a
                    && !wifi.contains(x)
                {
                    wifi.push(x.clone());
                }
            }
        }
    }
    json!({
        "available": true,
        "catalogue": catalogue,
        "facts": facts,
        "ops": parts::ops(),
        "options": {
            "apps": apps, "outputs": outputs, "bluetooth": bluetooth, "wifi": wifi,
            "phases": ["focus", "short", "long"],
            "docs": ["svc.media", "svc.audio", "svc.power", "svc.network", "svc.bluetooth", "svc.notifications",
                     "svc.idle", "svc.nightlight", "svc.workspaces", "runtime.lock", "theme"],
            "launch": launch,
        },
    })
}

/// What the editor's picks read.
#[derive(Default)]
pub struct EditorDocs {
    pub workspaces: Value,
    pub bluetooth: Value,
    pub network: Value,
}
