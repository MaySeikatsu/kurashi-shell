//! A rule as the config holds it (`mods.automations.rules`, records with text fields) and as the engine runs it: the
//! text forms of facts and steps (docs/ux/automations.md "Facts", "Steps") parsed into types, printed back the same
//! way, and every error named by its field and an i18n key. Nothing is guessed: a part that does not read is a problem,
//! and the rule is inert with it.

use serde_json::{Map, Value, json};

/// A comparison of a fact's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
}

impl Op {
    fn parse(s: &str) -> Option<Op> {
        Some(match s {
            "=" | "==" => Op::Eq,
            "!=" => Op::Ne,
            "<" => Op::Lt,
            ">" => Op::Gt,
            "<=" => Op::Le,
            ">=" => Op::Ge,
            _ => return None,
        })
    }

    pub fn text(self) -> &'static str {
        match self {
            Op::Eq => "=",
            Op::Ne => "!=",
            Op::Lt => "<",
            Op::Gt => ">",
            Op::Le => "<=",
            Op::Ge => ">=",
        }
    }
}

/// A minute of the day, 0..1440.
pub type Minute = u16;

/// One atom of the facts vocabulary. The sugar kinds (wifi, bluetooth, battery, timer, …) stay kinds of their own so
/// the editor names them in words; `fact.rs` reads each from its document.
#[derive(Debug, Clone, PartialEq)]
pub enum Atom {
    App(String),
    Focused(String),
    Windows(Op, f64),
    Output(String),
    /// A range `from-to` (it may wrap midnight), or one minute (`to == from + 1`) for `time 09:00`.
    Time {
        from: Minute,
        to: Minute,
        single: bool,
    },
    Night,
    /// ISO weekdays 1 (Monday) ..= 7, as the user listed them.
    Weekday(Vec<u8>),
    /// Months 1 ..= 12.
    Month(Vec<u8>),
    Wifi(String),
    Bluetooth(String),
    Battery(Op, f64),
    Charging,
    Timer,
    Pomodoro(String),
    Idle,
    Locked,
    /// Any document: `doc <name>:<path> [op value]`; without a comparison the value is truthy.
    Doc {
        doc: String,
        path: String,
        cmp: Option<(Op, Value)>,
    },
}

/// A fact expression: atoms, `not`, `and` (binds first) and `or`.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Atom(Atom),
    Not(Box<Expr>),
    And(Vec<Expr>),
    Or(Vec<Expr>),
}

/// Where a launched app's window goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    Output(String),
    Workspace(u8),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// An action of the catalogue with its arguments (an object; `{window}` and the like filled in at run time).
    Act {
        action: String,
        args: Value,
    },
    /// `launcher.launch {id}`; placed when asked.
    Launch {
        app: String,
        place: Option<Place>,
    },
    Wait {
        secs: u32,
    },
}

/// A problem of one field: the field (`when`, `only_if`, `then`, `else`, `id`), an i18n key, and the words it is about.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub field: &'static str,
    pub key: &'static str,
    pub at: String,
}

impl Problem {
    fn new(field: &'static str, key: &'static str, at: &str) -> Self {
        Self {
            field,
            key,
            at: at.into(),
        }
    }

    pub fn json(&self) -> Value {
        json!({"field": self.field, "key": self.key, "at": self.at})
    }
}

pub const P_EMPTY: &str = "mod-automations.problem.empty";
pub const P_UNKNOWN_FACT: &str = "mod-automations.problem.unknown_fact";
pub const P_FACT_VALUE: &str = "mod-automations.problem.fact_value";
pub const P_TIME: &str = "mod-automations.problem.time";
pub const P_DAYS: &str = "mod-automations.problem.days";
pub const P_MONTHS: &str = "mod-automations.problem.months";
pub const P_PATH: &str = "mod-automations.problem.path";
pub const P_OP: &str = "mod-automations.problem.op";
pub const P_SYNTAX: &str = "mod-automations.problem.syntax";
pub const P_ACTION: &str = "mod-automations.problem.action";
pub const P_ARGS: &str = "mod-automations.problem.args";
pub const P_WAIT: &str = "mod-automations.problem.wait";
pub const P_LAUNCH: &str = "mod-automations.problem.launch";

/// A rule as the engine runs it.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub ask: bool,
    /// The text forms, as the config holds them (printed back canonical where they read).
    pub text: Texts,
    pub when: Option<Expr>,
    pub only_if: Option<Expr>,
    pub then: Vec<Step>,
    pub otherwise: Vec<Step>,
    pub problems: Vec<Problem>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Texts {
    pub when: String,
    pub only_if: String,
    pub then: String,
    pub otherwise: String,
}

impl Rule {
    /// A row of the records setting (every field present: the config fills defaults in).
    pub fn from_row(row: &Value) -> Rule {
        let s = |k: &str| row[k].as_str().unwrap_or_default().trim().to_string();
        let text = Texts {
            when: s("when"),
            only_if: s("only_if"),
            then: s("then"),
            otherwise: s("else"),
        };
        let mut problems = Vec::new();
        let when = match parse_expr(&text.when) {
            Ok(Some(e)) => Some(e),
            Ok(None) => {
                problems.push(Problem::new("when", P_EMPTY, ""));
                None
            }
            Err((key, at)) => {
                problems.push(Problem::new("when", key, &at));
                None
            }
        };
        let only_if = match parse_expr(&text.only_if) {
            Ok(e) => e,
            Err((key, at)) => {
                problems.push(Problem::new("only_if", key, &at));
                None
            }
        };
        let then = match parse_steps(&text.then) {
            Ok(v) if v.is_empty() => {
                problems.push(Problem::new("then", P_EMPTY, ""));
                v
            }
            Ok(v) => v,
            Err((key, at)) => {
                problems.push(Problem::new("then", key, &at));
                Vec::new()
            }
        };
        let otherwise = match parse_steps(&text.otherwise) {
            Ok(v) => v,
            Err((key, at)) => {
                problems.push(Problem::new("else", key, &at));
                Vec::new()
            }
        };
        Rule {
            id: s("id"),
            name: s("name"),
            enabled: row["enabled"].as_bool().unwrap_or(true),
            ask: row["ask"].as_bool().unwrap_or(false),
            text,
            when,
            only_if,
            then,
            otherwise,
            problems,
        }
    }

    /// The row the config holds, with the text forms printed canonical where they read.
    pub fn to_row(&self) -> Value {
        let pr =
            |e: &Option<Expr>, raw: &str| e.as_ref().map_or_else(|| raw.to_string(), print_expr);
        let ps = |s: &[Step], raw: &str| {
            if s.is_empty() {
                raw.to_string()
            } else {
                print_steps(s)
            }
        };
        json!({
            "id": self.id,
            "name": self.name,
            "enabled": self.enabled,
            "when": pr(&self.when, &self.text.when),
            "only_if": pr(&self.only_if, &self.text.only_if),
            "then": ps(&self.then, &self.text.then),
            "else": ps(&self.otherwise, &self.text.otherwise),
            "ask": self.ask,
        })
    }

    /// Whether it reads: every part it has parses.
    pub fn sound(&self) -> bool {
        self.problems.is_empty()
    }

    /// Every step of Do and When it ends.
    pub fn steps(&self) -> impl Iterator<Item = &Step> {
        self.then.iter().chain(self.otherwise.iter())
    }
}

// ---- tokens ----

/// Splits on spaces, keeping `"quoted words"` (with `\"` inside) and `{…}` JSON objects as one token each.
fn tokens(s: &str) -> Result<Vec<String>, (&'static str, String)> {
    let mut out = Vec::new();
    let mut chars = s.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }
        if c == '"' {
            chars.next();
            let mut t = String::from("\"");
            let mut closed = false;
            while let Some(c) = chars.next() {
                match c {
                    '\\' => {
                        if let Some(n) = chars.next() {
                            t.push(n);
                        }
                    }
                    '"' => {
                        closed = true;
                        break;
                    }
                    _ => t.push(c),
                }
            }
            if !closed {
                return Err((P_SYNTAX, s.into()));
            }
            out.push(t);
            continue;
        }
        if c == '{' {
            let mut depth = 0;
            let mut t = String::new();
            let mut in_str = false;
            for c in chars.by_ref() {
                t.push(c);
                match c {
                    '"' => in_str = !in_str,
                    '{' if !in_str => depth += 1,
                    '}' if !in_str => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if depth != 0 {
                return Err((P_ARGS, t));
            }
            out.push(t);
            continue;
        }
        let mut t = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_whitespace() {
                break;
            }
            t.push(c);
            chars.next();
        }
        out.push(t);
    }
    Ok(out)
}

/// A token's words: a quoted one without its quote mark.
fn word(t: &str) -> &str {
    t.strip_prefix('"').unwrap_or(t)
}

/// A word printed back: quoted when it holds a space, a quote or is empty.
fn quote(w: &str) -> String {
    if w.is_empty() || w.chars().any(|c| c.is_whitespace() || c == '"' || c == ';') {
        format!("\"{}\"", w.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        w.to_string()
    }
}

// ---- facts ----

type Perr = (&'static str, String);

/// The `when` / `only_if` text: `None` when empty.
pub fn parse_expr(s: &str) -> Result<Option<Expr>, Perr> {
    let toks = tokens(s)?;
    if toks.is_empty() {
        return Ok(None);
    }
    let mut ors = Vec::new();
    for part in split_on(&toks, "or") {
        let mut ands = Vec::new();
        for piece in split_on(part, "and") {
            ands.push(parse_negated(piece)?);
        }
        ors.push(if ands.len() == 1 {
            ands.remove(0)
        } else {
            Expr::And(ands)
        });
    }
    Ok(Some(if ors.len() == 1 {
        ors.remove(0)
    } else {
        Expr::Or(ors)
    }))
}

fn split_on<'a>(toks: &'a [String], kw: &str) -> Vec<&'a [String]> {
    toks.split(|t| t == kw).collect()
}

fn parse_negated(toks: &[String]) -> Result<Expr, Perr> {
    match toks.split_first() {
        None => Err((P_SYNTAX, String::new())),
        Some((first, rest)) if first == "not" => Ok(Expr::Not(Box::new(parse_negated(rest)?))),
        Some(_) => parse_atom(toks).map(Expr::Atom),
    }
}

fn parse_atom(toks: &[String]) -> Result<Atom, Perr> {
    let all = toks.join(" ");
    let (kind, rest) = toks.split_first().ok_or((P_SYNTAX, String::new()))?;
    let one = || -> Result<String, Perr> {
        match rest {
            [w] if !word(w).is_empty() => Ok(word(w).to_string()),
            _ => Err((P_FACT_VALUE, all.clone())),
        }
    };
    let none = |a: Atom| -> Result<Atom, Perr> {
        if rest.is_empty() {
            Ok(a)
        } else {
            Err((P_FACT_VALUE, all.clone()))
        }
    };
    let num = || -> Result<(Op, f64), Perr> {
        match rest {
            [op, n] => {
                let op = Op::parse(op).ok_or((P_OP, all.clone()))?;
                let n: f64 = n.parse().map_err(|_| (P_FACT_VALUE, all.clone()))?;
                Ok((op, n))
            }
            _ => Err((P_FACT_VALUE, all.clone())),
        }
    };
    Ok(match kind.as_str() {
        "app" => Atom::App(one()?),
        "focused" => Atom::Focused(one()?),
        "output" => Atom::Output(one()?),
        "wifi" => Atom::Wifi(one()?),
        "bluetooth" => Atom::Bluetooth(one()?),
        "pomodoro" => {
            let p = one()?;
            if !["focus", "short", "long"].contains(&p.as_str()) {
                return Err((P_FACT_VALUE, all));
            }
            Atom::Pomodoro(p)
        }
        "windows" => {
            let (op, n) = num()?;
            Atom::Windows(op, n)
        }
        "battery" => {
            let (op, n) = num()?;
            Atom::Battery(op, n)
        }
        "time" => parse_time(&one()?).ok_or((P_TIME, all))?,
        "weekday" => Atom::Weekday(parse_list(&one()?, &WEEKDAYS, 7).ok_or((P_DAYS, all))?),
        "month" => Atom::Month(parse_list(&one()?, &MONTHS, 12).ok_or((P_MONTHS, all))?),
        "night" => none(Atom::Night)?,
        "charging" => none(Atom::Charging)?,
        "timer" => none(Atom::Timer)?,
        "idle" => none(Atom::Idle)?,
        "locked" => none(Atom::Locked)?,
        "doc" => parse_doc(rest).ok_or((P_PATH, all))?,
        _ => return Err((P_UNKNOWN_FACT, all)),
    })
}

pub const WEEKDAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
pub const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

pub fn parse_hhmm(s: &str) -> Option<Minute> {
    let (h, m) = s.split_once(':')?;
    let (h, m): (u16, u16) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60 && s.len() <= 5).then_some(h * 60 + m)
}

pub fn hhmm(m: Minute) -> String {
    format!("{:02}:{:02}", m / 60, m % 60)
}

fn parse_time(s: &str) -> Option<Atom> {
    match s.split_once('-') {
        Some((a, b)) => {
            let (from, to) = (parse_hhmm(a)?, parse_hhmm(b)?);
            (from != to).then_some(Atom::Time {
                from,
                to,
                single: false,
            })
        }
        None => {
            let from = parse_hhmm(s)?;
            Some(Atom::Time {
                from,
                to: (from + 1) % 1440,
                single: true,
            })
        }
    }
}

/// `mon-fri`, `sat,sun`, `nov`, `11`, `dec-feb` (a range may wrap): the members 1-based, in the order written.
fn parse_list(s: &str, names: &[&str], max: u8) -> Option<Vec<u8>> {
    let one = |w: &str| -> Option<u8> {
        let w = w.to_ascii_lowercase();
        names
            .iter()
            .position(|n| w.starts_with(n) && w.len() >= 3)
            .map(|i| i as u8 + 1)
            .or_else(|| w.parse::<u8>().ok().filter(|n| (1..=max).contains(n)))
    };
    let mut out = Vec::new();
    for part in s.split(',') {
        match part.split_once('-') {
            Some((a, b)) => {
                let (a, b) = (one(a)?, one(b)?);
                let mut i = a;
                loop {
                    if !out.contains(&i) {
                        out.push(i);
                    }
                    if i == b {
                        break;
                    }
                    i = i % max + 1;
                }
            }
            None => {
                let n = one(part)?;
                if !out.contains(&n) {
                    out.push(n);
                }
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

fn print_list(v: &[u8], names: &[&str]) -> String {
    // Consecutive runs (in the written order) print as ranges: mon-fri, dec-feb.
    let max = names.len() as u8;
    let mut parts = Vec::new();
    let mut i = 0;
    while i < v.len() {
        let mut j = i;
        while j + 1 < v.len() && v[j + 1] == v[j] % max + 1 {
            j += 1;
        }
        let name = |n: u8| names[(n - 1) as usize];
        if j >= i + 2 {
            parts.push(format!("{}-{}", name(v[i]), name(v[j])));
        } else {
            for n in &v[i..=j] {
                parts.push(name(*n).to_string());
            }
        }
        i = j + 1;
    }
    parts.join(",")
}

fn parse_doc(rest: &[String]) -> Option<Atom> {
    let (target, cmp) = rest.split_first()?;
    let (doc, path) = target.split_once(':')?;
    let doc_ok = !doc.is_empty()
        && doc
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    if !doc_ok || path.is_empty() || crate::world::Path::parse(path).is_none() {
        return None;
    }
    let cmp = match cmp {
        [] => None,
        [op, v] => Some((Op::parse(op)?, value_of(v))),
        _ => return None,
    };
    Some(Atom::Doc {
        doc: doc.into(),
        path: path.into(),
        cmp,
    })
}

/// A literal: `true`/`false`, a number, else the words (quoted or not).
fn value_of(t: &str) -> Value {
    if t.starts_with('"') {
        return json!(word(t));
    }
    match t {
        "true" => json!(true),
        "false" => json!(false),
        _ => t
            .parse::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map(|n| match t.parse::<i64>() {
                Ok(i) => json!(i),
                Err(_) => Value::Number(n),
            })
            .unwrap_or_else(|| json!(t)),
    }
}

fn print_value(v: &Value) -> String {
    match v {
        Value::String(s) => {
            let looks_like = matches!(s.as_str(), "true" | "false") || s.parse::<f64>().is_ok();
            if looks_like {
                format!("\"{s}\"")
            } else {
                quote(s)
            }
        }
        other => other.to_string(),
    }
}

fn num_text(n: f64) -> String {
    if n.fract() == 0.0 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

pub fn print_atom(a: &Atom) -> String {
    match a {
        Atom::App(x) => format!("app {}", quote(x)),
        Atom::Focused(x) => format!("focused {}", quote(x)),
        Atom::Output(x) => format!("output {}", quote(x)),
        Atom::Wifi(x) => format!("wifi {}", quote(x)),
        Atom::Bluetooth(x) => format!("bluetooth {}", quote(x)),
        Atom::Pomodoro(x) => format!("pomodoro {x}"),
        Atom::Windows(op, n) => format!("windows {} {}", op.text(), num_text(*n)),
        Atom::Battery(op, n) => format!("battery {} {}", op.text(), num_text(*n)),
        Atom::Time { from, single, .. } if *single => format!("time {}", hhmm(*from)),
        Atom::Time { from, to, .. } => format!("time {}-{}", hhmm(*from), hhmm(*to)),
        Atom::Night => "night".into(),
        Atom::Weekday(v) => format!("weekday {}", print_list(v, &WEEKDAYS)),
        Atom::Month(v) => format!("month {}", print_list(v, &MONTHS)),
        Atom::Charging => "charging".into(),
        Atom::Timer => "timer".into(),
        Atom::Idle => "idle".into(),
        Atom::Locked => "locked".into(),
        Atom::Doc { doc, path, cmp } => match cmp {
            None => format!("doc {doc}:{path}"),
            Some((op, v)) => format!("doc {doc}:{path} {} {}", op.text(), print_value(v)),
        },
    }
}

pub fn print_expr(e: &Expr) -> String {
    match e {
        Expr::Atom(a) => print_atom(a),
        Expr::Not(inner) => format!("not {}", print_expr(inner)),
        Expr::And(v) => v.iter().map(print_expr).collect::<Vec<_>>().join(" and "),
        Expr::Or(v) => v.iter().map(print_expr).collect::<Vec<_>>().join(" or "),
    }
}

/// Every atom of an expression, in order.
pub fn atoms(e: &Expr) -> Vec<&Atom> {
    match e {
        Expr::Atom(a) => vec![a],
        Expr::Not(i) => atoms(i),
        Expr::And(v) | Expr::Or(v) => v.iter().flat_map(atoms).collect(),
    }
}

// ---- steps ----

/// The `then` / `else` text: steps joined with `;` (a `;` inside quotes or a JSON object stays).
pub fn parse_steps(s: &str) -> Result<Vec<Step>, Perr> {
    let mut out = Vec::new();
    for part in split_steps(s) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        out.push(parse_step(part)?);
    }
    Ok(out)
}

fn split_steps(s: &str) -> Vec<String> {
    let (mut out, mut cur) = (Vec::new(), String::new());
    let (mut depth, mut in_str, mut esc) = (0i32, false, false);
    for c in s.chars() {
        if esc {
            esc = false;
            cur.push(c);
            continue;
        }
        match c {
            '\\' if in_str => esc = true,
            '"' => in_str = !in_str,
            '{' if !in_str => depth += 1,
            '}' if !in_str => depth -= 1,
            ';' if !in_str && depth == 0 => {
                out.push(std::mem::take(&mut cur));
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    out.push(cur);
    out
}

fn action_id_ok(id: &str) -> bool {
    id.contains('.')
        && !id.starts_with('.')
        && !id.ends_with('.')
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c))
}

fn parse_step(s: &str) -> Result<Step, Perr> {
    let toks = tokens(s)?;
    let (head, rest) = toks.split_first().ok_or((P_SYNTAX, s.to_string()))?;
    match head.as_str() {
        "wait" => match rest {
            [n] => n
                .parse::<u32>()
                .ok()
                .filter(|n| (1..=600).contains(n))
                .map(|secs| Step::Wait { secs })
                .ok_or((P_WAIT, s.into())),
            _ => Err((P_WAIT, s.into())),
        },
        "launch" => {
            let (app, place) = rest.split_first().ok_or((P_LAUNCH, s.to_string()))?;
            let app = word(app).to_string();
            if app.is_empty() {
                return Err((P_LAUNCH, s.into()));
            }
            let place = match place {
                [] => None,
                [kw, o] if kw == "on" && !word(o).is_empty() => {
                    Some(Place::Output(word(o).to_string()))
                }
                [kw, n] if kw == "workspace" => Some(Place::Workspace(
                    n.parse::<u8>()
                        .ok()
                        .filter(|n| *n >= 1)
                        .ok_or((P_LAUNCH, s.to_string()))?,
                )),
                _ => return Err((P_LAUNCH, s.into())),
            };
            Ok(Step::Launch { app, place })
        }
        action => {
            if !action_id_ok(action) {
                return Err((P_ACTION, action.into()));
            }
            let args = match rest {
                [] => json!({}),
                [a] => match serde_json::from_str::<Value>(a) {
                    Ok(v @ Value::Object(_)) => v,
                    _ => return Err((P_ARGS, a.clone())),
                },
                _ => return Err((P_ARGS, rest.join(" "))),
            };
            Ok(Step::Act {
                action: action.into(),
                args,
            })
        }
    }
}

pub fn print_step(s: &Step) -> String {
    match s {
        Step::Wait { secs } => format!("wait {secs}"),
        Step::Launch { app, place } => match place {
            None => format!("launch {}", quote(app)),
            Some(Place::Output(o)) => format!("launch {} on {}", quote(app), quote(o)),
            Some(Place::Workspace(n)) => format!("launch {} workspace {n}", quote(app)),
        },
        Step::Act { action, args } => {
            let empty = args.as_object().is_none_or(Map::is_empty);
            if empty {
                action.clone()
            } else {
                format!("{action} {args}")
            }
        }
    }
}

pub fn print_steps(v: &[Step]) -> String {
    v.iter().map(print_step).collect::<Vec<_>>().join("; ")
}

/// A slug for a new rule's id from its name: `[a-z0-9-]`, 1..32, never empty.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
        if out.len() >= 28 {
            break;
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() { "rule".into() } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(s: &str) -> String {
        print_expr(&parse_expr(s).unwrap().unwrap())
    }

    #[test]
    fn facts_read_and_print_back() {
        for s in [
            "app steam",
            "app a and app b",
            "not app discord",
            "time 22:00-07:00",
            "time 09:00",
            "weekday mon-fri",
            "month nov",
            "month dec-feb",
            "windows = 1",
            "battery < 20",
            "bluetooth \"WH-1000XM4 Pro\"",
            "wifi Home and bluetooth Buds",
            "pomodoro focus and not app firefox",
            "doc svc.media:state = playing",
            "doc mod.timer:timers[*].state = running",
            "doc svc.bluetooth:devices[name=Buds].connected = true",
            "doc svc.power:percent >= 80",
            "doc svc.network:primary.name = \"42\"",
            "night or locked",
        ] {
            assert_eq!(roundtrip(s), s, "{s}");
        }
        assert_eq!(roundtrip("weekday sat,sun"), "weekday sat,sun");
        assert_eq!(roundtrip("weekday 1-5"), "weekday mon-fri");
        assert_eq!(roundtrip("month 11"), "month nov");
        let e = parse_expr("app a or app b and night").unwrap().unwrap();
        assert!(matches!(e, Expr::Or(ref v) if v.len() == 2 && matches!(v[1], Expr::And(_))));
    }

    #[test]
    fn a_fact_that_does_not_read_names_its_words() {
        assert_eq!(parse_expr("app").unwrap_err().0, P_FACT_VALUE);
        assert_eq!(parse_expr("rain").unwrap_err().0, P_UNKNOWN_FACT);
        assert_eq!(parse_expr("time 25:00").unwrap_err().0, P_TIME);
        assert_eq!(parse_expr("time 10:00-10:00").unwrap_err().0, P_TIME);
        assert_eq!(parse_expr("weekday funday").unwrap_err().0, P_DAYS);
        assert_eq!(parse_expr("windows ~ 1").unwrap_err().0, P_OP);
        assert_eq!(parse_expr("doc svc.media").unwrap_err().0, P_PATH);
        assert_eq!(parse_expr("app a and").unwrap_err().0, P_SYNTAX);
        assert_eq!(parse_expr("pomodoro nap").unwrap_err().0, P_FACT_VALUE);
        assert_eq!(parse_expr("  ").unwrap(), None);
    }

    #[test]
    fn steps_read_and_print_back() {
        for s in [
            "notify.dnd {\"on\":true}",
            "wallpaper.next",
            "launch discord.desktop",
            "launch org.gnome.Nautilus.desktop on HDMI-A-1",
            "launch foot.desktop workspace 2",
            "wait 5",
            "wallpaper.set {\"path\":\"/a; b.jpg\"}; wait 2; notify.dnd {\"on\":false}",
            "window.move {\"id\":\"{window}\",\"workspace\":3}",
        ] {
            assert_eq!(print_steps(&parse_steps(s).unwrap()), s, "{s}");
        }
        assert_eq!(parse_steps("wait 0").unwrap_err().0, P_WAIT);
        assert_eq!(parse_steps("Notify").unwrap_err().0, P_ACTION);
        assert_eq!(parse_steps("notify.dnd [1]").unwrap_err().0, P_ARGS);
        assert_eq!(
            parse_steps("notify.dnd {\"on\": tru}").unwrap_err().0,
            P_ARGS
        );
        assert_eq!(parse_steps("launch").unwrap_err().0, P_LAUNCH);
        assert_eq!(parse_steps("launch x on").unwrap_err().0, P_LAUNCH);
    }

    #[test]
    fn a_row_reads_into_a_rule_with_its_problems() {
        let r = Rule::from_row(&json!({
            "id": "steam", "name": "Steam", "enabled": true, "when": "app steam",
            "only_if": "not app discord", "then": "launch discord.desktop", "else": "", "ask": false
        }));
        assert!(r.sound());
        assert_eq!(r.then.len(), 1);
        assert_eq!(r.to_row()["when"], "app steam");
        let bad = Rule::from_row(&json!({"id": "x", "when": "", "then": "nope"}));
        let fields: Vec<_> = bad.problems.iter().map(|p| (p.field, p.key)).collect();
        assert_eq!(fields, [("when", P_EMPTY), ("then", P_ACTION)]);
        // A part that does not read is kept as the user wrote it.
        assert_eq!(bad.to_row()["then"], "nope");
    }

    #[test]
    fn a_slug_comes_from_the_name() {
        assert_eq!(slug("Steam brings Discord!"), "steam-brings-discord");
        assert_eq!(slug("夜"), "rule");
    }
}
