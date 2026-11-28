//! Facts judged against the world: true, false, or unknown (`None`: the document a fact reads is not there — its mod is
//! off, its service not up — which the engine never takes for false). What a fact matched is bound for the steps:
//! `{window}`, `{app}`, `{workspace}`, `{output}`.

use std::collections::BTreeSet;

use chrono::{DateTime, FixedOffset};
use serde_json::Value;

use crate::clock;
use crate::model::{Atom, Expr, Op};
use crate::world::{Path, World, loose_eq};

pub const WORKSPACES: &str = "svc.workspaces";
pub const LOCATION: &str = "svc.location";

/// What a fact matched, for the steps' arguments.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bindings {
    pub window: Option<u64>,
    pub app: Option<String>,
    pub workspace: Option<u64>,
    pub output: Option<String>,
}

impl Bindings {
    fn take(&mut self, w: &Value) {
        if self.window.is_none() {
            self.window = w["id"].as_u64();
            self.app = w["app_id"].as_str().map(str::to_owned);
            self.workspace = w["workspace"].as_u64();
            self.output = w["output"].as_str().map(str::to_owned);
        }
    }

    /// The words a placeholder stands for (`{window}` → `"42"`), if bound.
    pub fn get(&self, name: &str) -> Option<Value> {
        match name {
            "window" => self.window.map(Value::from),
            "app" => self.app.clone().map(Value::from),
            "workspace" => self.workspace.map(Value::from),
            "output" => self.output.clone().map(Value::from),
            _ => None,
        }
    }
}

/// The document an atom reads (`None` for the clock alone).
pub fn doc_of(a: &Atom) -> Option<&str> {
    Some(match a {
        Atom::App(_) | Atom::Focused(_) | Atom::Windows(..) | Atom::Output(_) => WORKSPACES,
        Atom::Night => LOCATION,
        Atom::Wifi(_) => "svc.network",
        Atom::Bluetooth(_) => "svc.bluetooth",
        Atom::Battery(..) | Atom::Charging => "svc.power",
        Atom::Timer | Atom::Pomodoro(_) => "mod.timer",
        Atom::Idle => "svc.idle",
        Atom::Locked => "runtime.lock",
        Atom::Doc { doc, .. } => doc,
        Atom::Time { .. } | Atom::Weekday(_) | Atom::Month(_) => return None,
    })
}

/// Every document an expression reads.
pub fn docs(e: &Expr, out: &mut BTreeSet<String>) {
    for a in crate::model::atoms(e) {
        if let Some(d) = doc_of(a) {
            out.insert(d.to_string());
        }
    }
}

/// Whether an expression reads the clock (so the engine wakes when its answer may change).
pub fn reads_clock(e: &Expr) -> bool {
    crate::model::atoms(e).iter().any(|a| {
        matches!(
            a,
            Atom::Time { .. } | Atom::Weekday(_) | Atom::Month(_) | Atom::Night
        )
    })
}

/// Kleene logic: unknown stays unknown unless the other side settles it.
pub fn eval(e: &Expr, w: &World, b: &mut Bindings) -> Option<bool> {
    match e {
        Expr::Atom(a) => atom(a, w, b),
        Expr::Not(i) => {
            // A negated fact binds nothing: "Discord is not open" names no window.
            let mut scratch = Bindings::default();
            eval(i, w, &mut scratch).map(|v| !v)
        }
        Expr::And(v) => {
            let mut unknown = false;
            for x in v {
                match eval(x, w, b) {
                    Some(false) => return Some(false),
                    None => unknown = true,
                    Some(true) => {}
                }
            }
            if unknown { None } else { Some(true) }
        }
        Expr::Or(v) => {
            let mut unknown = false;
            for x in v {
                match eval(x, w, b) {
                    Some(true) => return Some(true),
                    None => unknown = true,
                    Some(false) => {}
                }
            }
            if unknown { None } else { Some(false) }
        }
    }
}

fn cmp_num(v: Option<f64>, op: Op, n: f64) -> bool {
    let Some(v) = v else { return false };
    match op {
        Op::Eq => (v - n).abs() < f64::EPSILON,
        Op::Ne => (v - n).abs() >= f64::EPSILON,
        Op::Lt => v < n,
        Op::Gt => v > n,
        Op::Le => v <= n,
        Op::Ge => v >= n,
    }
}

fn cmp_value(v: &Value, op: Op, want: &Value) -> bool {
    match (op, want) {
        (Op::Eq, Value::String(s)) => loose_eq(v, s),
        (Op::Ne, Value::String(s)) => !loose_eq(v, s),
        (Op::Eq, _) => v == want || cmp_num(v.as_f64(), Op::Eq, want.as_f64().unwrap_or(f64::NAN)),
        (Op::Ne, _) => v != want && !cmp_num(v.as_f64(), Op::Eq, want.as_f64().unwrap_or(f64::NAN)),
        (op, want) => want.as_f64().is_some_and(|n| cmp_num(v.as_f64(), op, n)),
    }
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

fn windows(w: &World) -> Option<&Vec<Value>> {
    w.doc(WORKSPACES)?["windows"].as_array()
}

/// The workspace the user is on: the focused window's, else the one marked focused.
pub fn focused_workspace(ws: &Value) -> Option<u64> {
    let by_window = ws["windows"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|x| x["focused"] == true)
        .and_then(|x| x["workspace"].as_u64());
    by_window.or_else(|| {
        ws["outputs"]
            .as_object()?
            .iter()
            .filter(|(k, _)| *k != "*")
            .flat_map(|(_, l)| l.as_array().into_iter().flatten())
            .find(|x| x["focused"] == true)
            .and_then(|x| x["id"].as_u64())
    })
}

fn atom(a: &Atom, w: &World, b: &mut Bindings) -> Option<bool> {
    let (weekday, month) = clock::weekday_month(&w.now);
    match a {
        Atom::Time { from, to, .. } => Some(clock::in_range(clock::minute_of(&w.now), *from, *to)),
        Atom::Weekday(days) => Some(days.contains(&weekday)),
        Atom::Month(months) => Some(months.contains(&month)),
        Atom::Night => {
            let place = w.doc(LOCATION)?;
            let (lat, lon) = (place["lat"].as_f64()?, place["lon"].as_f64()?);
            Some(clock::night(&w.now, lat, lon).0)
        }
        Atom::App(app) => {
            let list = windows(w)?;
            // The newest window of the app (the highest id) is the one the steps act on.
            let hit = list
                .iter()
                .filter(|x| {
                    x["app_id"]
                        .as_str()
                        .is_some_and(|s| s.eq_ignore_ascii_case(app))
                })
                .max_by_key(|x| x["id"].as_u64());
            if let Some(x) = hit {
                b.take(x);
            }
            Some(hit.is_some())
        }
        Atom::Focused(app) => {
            let hit = windows(w)?.iter().find(|x| {
                x["focused"] == true
                    && x["app_id"]
                        .as_str()
                        .is_some_and(|s| s.eq_ignore_ascii_case(app))
            });
            if let Some(x) = hit {
                b.take(x);
            }
            Some(hit.is_some())
        }
        Atom::Windows(op, n) => {
            let ws = w.doc(WORKSPACES)?;
            let Some(id) = focused_workspace(ws) else {
                return Some(cmp_num(Some(0.0), *op, *n));
            };
            let on: Vec<&Value> = ws["windows"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|x| x["workspace"].as_u64() == Some(id))
                .collect();
            let ok = cmp_num(Some(on.len() as f64), *op, *n);
            if ok {
                if let Some(x) = on.iter().find(|x| x["focused"] == true).or(on.first()) {
                    b.take(x);
                }
                b.workspace = b.workspace.or(Some(id));
            }
            Some(ok)
        }
        Atom::Output(name) => {
            let outs = w.doc(WORKSPACES)?["outputs"].as_object()?;
            let hit = outs
                .keys()
                .any(|k| k != "*" && k.eq_ignore_ascii_case(name));
            if hit && b.output.is_none() {
                b.output = Some(name.clone());
            }
            Some(hit)
        }
        Atom::Wifi(name) => {
            let p = &w.doc("svc.network")?["primary"];
            Some(p["kind"] == "wifi" && p["name"].as_str().is_some_and(|s| s == name))
        }
        Atom::Bluetooth(name) => {
            let d = w.doc("svc.bluetooth")?;
            Some(d["devices"].as_array().into_iter().flatten().any(|x| {
                x["connected"] == true
                    && (x["name"]
                        .as_str()
                        .is_some_and(|s| s.eq_ignore_ascii_case(name))
                        || x["address"]
                            .as_str()
                            .is_some_and(|s| s.eq_ignore_ascii_case(name)))
            }))
        }
        Atom::Battery(op, n) => {
            let d = w.doc("svc.power")?;
            if d["present"] != true {
                return Some(false);
            }
            Some(cmp_num(d["percent"].as_f64(), *op, *n))
        }
        Atom::Charging => {
            let d = w.doc("svc.power")?;
            Some(d["present"] == true && d["on_battery"] == false)
        }
        Atom::Timer => {
            let d = w.doc("mod.timer")?;
            Some(
                d["timers"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|t| t["state"] == "running"),
            )
        }
        Atom::Pomodoro(phase) => {
            let d = w.doc("mod.timer")?;
            Some(d["timers"].as_array().into_iter().flatten().any(|t| {
                t["kind"] == "pomodoro"
                    && t["state"] == "running"
                    && t["phase"].as_str() == Some(phase)
            }))
        }
        Atom::Idle => {
            let d = w.doc("svc.idle")?;
            Some(d["stage"].as_str().is_some_and(|s| s != "active"))
        }
        Atom::Locked => Some(w.doc("runtime.lock")?["locked"] == true),
        Atom::Doc { doc, path, cmp } => {
            let d = w.doc(doc)?;
            let path = Path::parse(path)?;
            let vals = path.values(d);
            Some(match cmp {
                None => vals.iter().any(|v| truthy(v)),
                Some((op, want)) => vals.iter().any(|v| cmp_value(v, *op, want)),
            })
        }
    }
}

/// The next moment after `now` at which a clock atom of `e` may change its answer.
pub fn next_change(e: &Expr, w: &World) -> Option<DateTime<FixedOffset>> {
    let now = &w.now;
    crate::model::atoms(e)
        .into_iter()
        .filter_map(|a| match a {
            Atom::Time { from, to, .. } => {
                Some(clock::next_minute(now, *from).min(clock::next_minute(now, *to)))
            }
            Atom::Weekday(_) | Atom::Month(_) => Some(clock::next_midnight(now)),
            Atom::Night => {
                let place = w.doc(LOCATION)?;
                clock::night(now, place["lat"].as_f64()?, place["lon"].as_f64()?).1
            }
            _ => None,
        })
        .min()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::parse_expr;
    use serde_json::json;

    fn world(now: &str) -> World {
        let mut w = World::new(DateTime::parse_from_rfc3339(now).unwrap());
        w.docs.insert(
            WORKSPACES.into(),
            json!({"outputs": {"DP-1": [{"id": 1, "idx": 1, "focused": true}], "HDMI-A-1": [{"id": 2, "idx": 1}], "*": []},
                   "windows": [{"id": 5, "app_id": "steam", "workspace": 1, "output": "DP-1", "focused": true},
                               {"id": 9, "app_id": "steam", "workspace": 1, "output": "DP-1", "focused": false},
                               {"id": 7, "app_id": "firefox", "workspace": 2, "output": "HDMI-A-1", "focused": false}]}),
        );
        w.docs.insert("svc.bluetooth".into(), json!({"available": true, "devices": [{"name": "Buds", "address": "AA", "connected": true}]}));
        w.docs.insert(
            "svc.network".into(),
            json!({"state": "connected", "primary": {"kind": "wifi", "name": "Home"}}),
        );
        w.docs.insert(
            "svc.power".into(),
            json!({"available": true, "present": true, "percent": 15.0, "on_battery": true}),
        );
        w.docs
            .insert("mod.timer".into(), json!({"available": false}));
        w.docs.insert(
            LOCATION.into(),
            json!({"available": true, "lat": 35.01, "lon": 135.77}),
        );
        w
    }

    fn check(s: &str, w: &World) -> (Option<bool>, Bindings) {
        let mut b = Bindings::default();
        (eval(&parse_expr(s).unwrap().unwrap(), w, &mut b), b)
    }

    #[test]
    fn the_facts_read_their_documents() {
        let w = world("2026-11-28T23:30:00+09:00");
        assert_eq!(check("app steam", &w).0, Some(true));
        assert_eq!(
            check("app STEAM", &w).1.window,
            Some(9),
            "the newest window"
        );
        assert_eq!(check("app discord", &w).0, Some(false));
        assert_eq!(check("app steam and app firefox", &w).0, Some(true));
        assert_eq!(check("focused steam", &w).1.window, Some(5));
        assert_eq!(check("windows = 2", &w).0, Some(true));
        assert_eq!(check("windows = 1", &w).0, Some(false));
        assert_eq!(check("output HDMI-A-1", &w).0, Some(true));
        assert_eq!(check("output \"*\"", &w).0, Some(false));
        assert_eq!(check("bluetooth buds and wifi Home", &w).0, Some(true));
        assert_eq!(check("wifi Office", &w).0, Some(false));
        assert_eq!(check("battery < 20 and not charging", &w).0, Some(true));
        assert_eq!(check("time 22:00-07:00", &w).0, Some(true));
        assert_eq!(check("time 23:30", &w).0, Some(true));
        assert_eq!(check("weekday sat", &w).0, Some(true));
        assert_eq!(check("month nov", &w).0, Some(true));
        assert_eq!(check("night", &w).0, Some(true));
        assert_eq!(
            check("doc svc.bluetooth:devices[name=Buds].connected = true", &w).0,
            Some(true)
        );
        assert_eq!(check("doc svc.power:percent >= 80", &w).0, Some(false));
        assert_eq!(check("doc svc.network:primary.name", &w).0, Some(true));
    }

    #[test]
    fn a_document_that_is_not_there_is_unknown_unless_the_other_side_settles_it() {
        let w = world("2026-11-28T12:00:00+09:00");
        assert_eq!(check("timer", &w).0, None);
        assert_eq!(check("not timer", &w).0, None);
        assert_eq!(check("timer and app discord", &w).0, Some(false));
        assert_eq!(check("timer or app steam", &w).0, Some(true));
        assert_eq!(check("pomodoro focus and app steam", &w).0, None);
        assert_eq!(check("idle", &w).0, None, "not followed: unknown");
        assert_eq!(
            check("not app discord", &w).1,
            Bindings::default(),
            "a negation binds nothing"
        );
    }

    #[test]
    fn the_clock_facts_say_when_they_change() {
        let w = world("2026-11-28T21:30:00+09:00");
        let e = parse_expr("time 22:00-07:00").unwrap().unwrap();
        assert_eq!(
            next_change(&e, &w).unwrap().to_rfc3339(),
            "2026-11-28T22:00:00+09:00"
        );
        let e = parse_expr("month nov and app steam").unwrap().unwrap();
        assert_eq!(
            next_change(&e, &w).unwrap().to_rfc3339(),
            "2026-11-29T00:00:00+09:00"
        );
        assert!(reads_clock(&e));
        let e = parse_expr("app steam").unwrap().unwrap();
        assert!(next_change(&e, &w).is_none() && !reads_clock(&e));
        let mut d = BTreeSet::new();
        docs(
            &parse_expr("night and bluetooth x and doc mod.anki:due.total > 0")
                .unwrap()
                .unwrap(),
            &mut d,
        );
        assert_eq!(
            d.into_iter().collect::<Vec<_>>(),
            ["mod.anki", "svc.bluetooth", "svc.location"]
        );
    }
}
