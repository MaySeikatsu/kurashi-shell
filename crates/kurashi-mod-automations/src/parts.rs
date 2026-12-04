//! The rule as the editor builds it: a list of facts joined one way and a list of steps, as JSON the panel can draw
//! with pickers (docs/ux/automations.md "The editor"). The daemon turns them into the text forms (and back): the
//! panel never prints or parses the grammar itself (rule 1).

use serde_json::{Value, json};

use crate::model::{
    Atom, Expr, MONTHS, Op, Place, Step, WEEKDAYS, hhmm, parse_expr, parse_hhmm, parse_steps,
    print_expr, print_steps,
};

/// The fact kinds the editor offers, in its order, with the shape of their value (`value` · `count` · `time` · `days`
/// · `months` · `none` · `doc`) and where its picks come from (`apps`, `outputs`, …).
pub const FACT_KINDS: &[(&str, &str, &str)] = &[
    ("app", "value", "apps"),
    ("focused", "value", "apps"),
    ("windows", "count", ""),
    ("output", "value", "outputs"),
    ("time", "time", ""),
    ("night", "none", ""),
    ("weekday", "days", ""),
    ("month", "months", ""),
    ("wifi", "value", "wifi"),
    ("bluetooth", "value", "bluetooth"),
    ("battery", "count", ""),
    ("charging", "none", ""),
    ("timer", "none", ""),
    ("pomodoro", "value", "phases"),
    ("idle", "none", ""),
    ("locked", "none", ""),
    ("doc", "doc", "docs"),
];

fn n_json(n: f64) -> Value {
    if n.fract() == 0.0 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

/// One atom as the editor's row.
pub fn atom_json(a: &Atom, not: bool) -> Value {
    let mut v = match a {
        Atom::App(x) => json!({"kind": "app", "value": x}),
        Atom::Focused(x) => json!({"kind": "focused", "value": x}),
        Atom::Output(x) => json!({"kind": "output", "value": x}),
        Atom::Wifi(x) => json!({"kind": "wifi", "value": x}),
        Atom::Bluetooth(x) => json!({"kind": "bluetooth", "value": x}),
        Atom::Pomodoro(x) => json!({"kind": "pomodoro", "value": x}),
        Atom::Windows(op, n) => json!({"kind": "windows", "op": op.text(), "n": n_json(*n)}),
        Atom::Battery(op, n) => json!({"kind": "battery", "op": op.text(), "n": n_json(*n)}),
        Atom::Time {
            from, single: true, ..
        } => json!({"kind": "time", "from": hhmm(*from)}),
        Atom::Time { from, to, .. } => {
            json!({"kind": "time", "from": hhmm(*from), "to": hhmm(*to)})
        }
        Atom::Night => json!({"kind": "night"}),
        Atom::Weekday(d) => json!({"kind": "weekday", "days": d}),
        Atom::Month(m) => json!({"kind": "month", "days": m}),
        Atom::Charging => json!({"kind": "charging"}),
        Atom::Timer => json!({"kind": "timer"}),
        Atom::Idle => json!({"kind": "idle"}),
        Atom::Locked => json!({"kind": "locked"}),
        Atom::Doc { doc, path, cmp } => {
            let mut v = json!({"kind": "doc", "doc": doc, "path": path});
            if let Some((op, val)) = cmp {
                v["op"] = json!(op.text());
                v["value"] = val.clone();
            }
            v
        }
    };
    if not {
        v["not"] = json!(true);
    }
    v
}

/// The editor's form of an expression: `{join: and|or, facts: [...]}`, or `{editable: false}` when it mixes `and`
/// with `or` (the text is then edited as text).
pub fn expr_json(e: Option<&Expr>) -> Value {
    let Some(e) = e else {
        return json!({"join": "and", "facts": []});
    };
    let flat = |e: &Expr| -> Option<Value> {
        match e {
            Expr::Atom(a) => Some(atom_json(a, false)),
            Expr::Not(i) => match &**i {
                Expr::Atom(a) => Some(atom_json(a, true)),
                _ => None,
            },
            _ => None,
        }
    };
    let (join, list): (&str, Vec<&Expr>) = match e {
        Expr::And(v) => ("and", v.iter().collect()),
        Expr::Or(v) => ("or", v.iter().collect()),
        other => ("and", vec![other]),
    };
    let facts: Option<Vec<Value>> = list.into_iter().map(flat).collect();
    match facts {
        Some(f) => json!({"join": join, "facts": f}),
        None => json!({"editable": false}),
    }
}

pub fn step_json(s: &Step) -> Value {
    match s {
        Step::Act { action, args } => json!({"kind": "act", "action": action, "args": args}),
        Step::Wait { secs } => json!({"kind": "wait", "secs": secs}),
        Step::Launch { app, place } => {
            let mut v = json!({"kind": "launch", "app": app});
            match place {
                Some(Place::Output(o)) => v["on"] = json!(o),
                Some(Place::Workspace(n)) => v["workspace"] = json!(n),
                None => {}
            }
            v
        }
    }
}

pub fn steps_json(v: &[Step]) -> Value {
    Value::Array(v.iter().map(step_json).collect())
}

fn words(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// A quoted word for the grammar.
fn q(w: &str) -> String {
    if w.is_empty() || w.chars().any(|c| c.is_whitespace() || c == '"') {
        format!("\"{}\"", w.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        w.into()
    }
}

fn list_text(v: &Value, names: &[&str]) -> String {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| n.as_u64())
        .filter(|n| (1..=names.len() as u64).contains(n))
        .map(|n| names[(n - 1) as usize])
        .collect::<Vec<_>>()
        .join(",")
}

/// One editor row as a fact's text (checked by parsing it back).
fn fact_text(f: &Value) -> String {
    let kind = f["kind"].as_str().unwrap_or_default();
    let body = match kind {
        "app" | "focused" | "output" | "wifi" | "bluetooth" | "pomodoro" => {
            format!("{kind} {}", q(&words(&f["value"])))
        }
        "windows" | "battery" => format!("{kind} {} {}", words(&f["op"]), words(&f["n"])),
        "time" => match f["to"].as_str() {
            Some(to) if !to.is_empty() => format!("time {}-{to}", words(&f["from"])),
            _ => format!("time {}", words(&f["from"])),
        },
        "weekday" => format!("weekday {}", list_text(&f["days"], &WEEKDAYS)),
        "month" => format!("month {}", list_text(&f["days"], &MONTHS)),
        "doc" => {
            let target = format!("doc {}:{}", words(&f["doc"]), words(&f["path"]));
            match f["op"].as_str() {
                Some(op) if !op.is_empty() => {
                    let v = match &f["value"] {
                        Value::String(s) => q(s),
                        other => other.to_string(),
                    };
                    format!("{target} {op} {v}")
                }
                _ => target,
            }
        }
        other => other.to_string(),
    };
    if f["not"] == true {
        format!("not {body}")
    } else {
        body
    }
}

/// A field as the editor sends it — a string (the text form) or `{join, facts}` — as its text, read back through the
/// parser so the result is canonical (or the parser's error).
pub fn expr_text(v: &Value) -> Result<String, (&'static str, String)> {
    let text = match v {
        Value::String(s) => s.clone(),
        Value::Object(_) => {
            let join = if v["join"] == "or" { " or " } else { " and " };
            v["facts"]
                .as_array()
                .into_iter()
                .flatten()
                .map(fact_text)
                .collect::<Vec<_>>()
                .join(join)
        }
        _ => String::new(),
    };
    Ok(parse_expr(&text)?
        .as_ref()
        .map(print_expr)
        .unwrap_or_default())
}

fn step_text(s: &Value) -> String {
    match s["kind"].as_str().unwrap_or_default() {
        "wait" => format!("wait {}", words(&s["secs"])),
        "launch" => {
            let app = q(&words(&s["app"]));
            match (s["on"].as_str(), s["workspace"].as_u64()) {
                (Some(o), _) if !o.is_empty() => format!("launch {app} on {}", q(o)),
                (_, Some(n)) => format!("launch {app} workspace {n}"),
                _ => format!("launch {app}"),
            }
        }
        _ => {
            let action = words(&s["action"]);
            match &s["args"] {
                Value::Object(o) if !o.is_empty() => format!("{action} {}", s["args"]),
                _ => action,
            }
        }
    }
}

/// Steps as the editor sends them — a string or a list of rows — as canonical text.
pub fn steps_text(v: &Value) -> Result<String, (&'static str, String)> {
    let text = match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(step_text).collect::<Vec<_>>().join("; "),
        _ => String::new(),
    };
    Ok(print_steps(&parse_steps(&text)?))
}

/// A row's value of a picked op, for the editor's choices.
pub fn ops() -> Value {
    json!([
        Op::Eq.text(),
        Op::Ne.text(),
        Op::Lt.text(),
        Op::Gt.text(),
        Op::Le.text(),
        Op::Ge.text()
    ])
}

/// For tests and the editor: a time field the user typed.
pub fn time_ok(s: &str) -> bool {
    parse_hhmm(s).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_editor_form_and_the_text_meet() {
        for s in [
            "app steam and not app discord",
            "time 22:00-07:00",
            "weekday mon-fri or month dec-feb",
            "windows = 1",
            "doc svc.media:state = playing",
            "bluetooth \"WH 1000\" and wifi Home",
        ] {
            let e = parse_expr(s).unwrap();
            let j = expr_json(e.as_ref());
            assert_ne!(j["editable"], false, "{s}");
            assert_eq!(expr_text(&j).unwrap(), s, "{s}");
        }
        // Mixed and/or is edited as text.
        let e = parse_expr("app a or app b and night").unwrap();
        assert_eq!(expr_json(e.as_ref())["editable"], false);
        assert_eq!(expr_text(&json!("app  x")).unwrap(), "app x");
        assert!(
            expr_text(&json!({"join": "and", "facts": [{"kind": "time", "from": "25:00"}]}))
                .is_err()
        );
    }

    #[test]
    fn steps_as_rows_print_as_text() {
        let s = "launch discord.desktop on HDMI-A-1; wait 3; notify.dnd {\"on\":true}";
        let rows = steps_json(&parse_steps(s).unwrap());
        assert_eq!(steps_text(&rows).unwrap(), s);
        assert_eq!(
            steps_text(&json!([{"kind": "act", "action": "wallpaper.next"}])).unwrap(),
            "wallpaper.next"
        );
        assert!(steps_text(&json!([{"kind": "wait", "secs": 0}])).is_err());
        assert!(time_ok("07:30") && !time_ok("7h"));
        assert_eq!(FACT_KINDS.len(), 17);
    }
}
