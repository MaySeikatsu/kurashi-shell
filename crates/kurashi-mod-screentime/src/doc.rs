//! The document `mod.screentime` (fixture `fixtures/ipc/server/snap_mod_screentime.json`; docs/ux/screen-time.md):
//!
//! - `available` true while the mod is on; `state` `counting` · `idle` · `locked` · `paused`; `app` the app being
//!   counted now (absent when none, private or hidden), `private_now` while a private app is, `awake` while the time
//!   counted is held awake by an inhibitor.
//! - `notes`: what the mod cannot tell — `idle_off` (the idle watch is off: absence counts as use), `apps_unknown`
//!   (`svc.workspaces` does not answer).
//! - `hidden` `manual` · `sharing` (K169): the app names and lists are left out everywhere; `sharing_known` whether the
//!   compositor says when the screen is shared.
//! - `today` and `week` (below), `avg7_ms` the daily mean of the seven days before today since the record began.
//! - `limit {daily_min, apps {app: min}}`; `uptime {boot_ms?, session_ms?}`; `history {days, first?, keep_days,
//!   error?}`; `daymarks {date: minutes}` (the last 62 days, only while `daymarks` is on); `glance` `total` · `app`;
//!   `view {tab, date?, seq}` (what an action asked the panel to show); `at_ms`.
//! - A **day**: `{date, total_ms, bare_ms, awake_ms, private_ms, apps: [{app, ms, limit_min?}], others_ms, hours: [24],
//!   pickups, unlocks, first_ms?, last_ms?, longest_ms}` — the first twelve apps, the rest summed in `others_ms`.
//! - A **week** (Monday to Sunday): `{from, to, offset, total_ms, avg_ms, prev_avg_ms?, change_pct?, top: [app],
//!   days: [{date, total_ms, apps: [{app, ms}], rest_ms, future?}], apps: [{app, ms}], others_ms}` — `top` the week's
//!   first four (one per data colour), which the days are stacked by and the views colour by.
//!
//! Absent keys, never `null` (B25).

use chrono::{Datelike, Duration, NaiveDate};
use serde_json::{Map, Value, json};

use crate::model::{Day, Owner};
use crate::settings::Cfg;
use crate::shared::{Shared, State};

/// Apps a list names; the rest is one line.
pub const LISTED: usize = 12;
/// Apps the week's bars are stacked by: as many as the theme has data colours.
pub const CHARTED: usize = 4;
/// Days the clock's marks reach back.
pub const MARK_DAYS: i64 = 62;

fn d(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

fn put<T: Into<Value>>(m: &mut Map<String, Value>, key: &str, v: Option<T>) {
    if let Some(v) = v {
        m.insert(key.into(), v.into());
    }
}

/// One day for the views.
pub fn day_view(day: &Day, cfg: &Cfg, hidden: bool) -> Value {
    let ranked = day.ranked();
    let apps: Vec<Value> = if hidden {
        Vec::new()
    } else {
        ranked
            .iter()
            .take(LISTED)
            .map(|(app, ms)| {
                let mut row = json!({"app": app, "ms": ms});
                if let Some(min) = cfg.limits.get(*app) {
                    row["limit_min"] = json!(min);
                }
                row
            })
            .collect()
    };
    let listed: u64 = ranked.iter().take(LISTED).map(|x| x.1).sum();
    let all: u64 = ranked.iter().map(|x| x.1).sum();
    let mut hours = day.hours.clone();
    hours.resize(24, 0);
    let mut m = json!({
        "date": day.date,
        "total_ms": day.total_ms,
        "bare_ms": day.bare_ms,
        "awake_ms": day.awake_ms,
        "private_ms": day.private_ms,
        "apps": apps,
        "others_ms": if hidden { all } else { all - listed },
        "hours": hours,
        "pickups": day.pickups,
        "unlocks": day.unlocks,
        "longest_ms": day.longest_ms,
    });
    let o = m.as_object_mut().expect("an object");
    put(o, "first_ms", day.first_ms);
    put(o, "last_ms", day.last_ms);
    m
}

/// A day as the views see it: today with the stretch being counted, another day from the history.
fn day_of(s: &Shared, g: &State, date: NaiveDate) -> Option<Day> {
    if date == s.today() {
        Some(s.day_now(g, date))
    } else {
        g.history.get(date).cloned()
    }
}

/// The daily mean of `from..=to` since the record began (a day the machine was off counts as nothing).
fn mean(s: &Shared, g: &State, from: NaiveDate, to: NaiveDate) -> Option<u64> {
    let first = g.history.first()?;
    let from = from.max(first);
    if from > to {
        return None;
    }
    let n = (to - from).num_days() + 1;
    let total: u64 = (0..n)
        .filter_map(|i| day_of(s, g, from + Duration::days(i)))
        .map(|x| x.total_ms)
        .sum();
    Some(total / n as u64)
}

/// The week `offset` weeks before this one (0 = this week), Monday to Sunday.
pub fn week_view(s: &Shared, g: &State, offset: i64, hidden: bool) -> Value {
    let today = s.today();
    let monday = today - Duration::days(i64::from(today.weekday().num_days_from_monday()))
        + Duration::weeks(offset.min(0));
    let sunday = monday + Duration::days(6);
    let days: Vec<(NaiveDate, Option<Day>)> = (0..7)
        .map(|i| monday + Duration::days(i))
        .map(|date| (date, day_of(s, g, date)))
        .collect();
    let mut apps = std::collections::BTreeMap::<String, u64>::new();
    for (_, day) in &days {
        for (a, ms) in day.iter().flat_map(|x| x.apps.iter()) {
            *apps.entry(a.clone()).or_default() += ms;
        }
    }
    let mut ranked: Vec<(String, u64)> = apps.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let top: Vec<String> = if hidden {
        Vec::new()
    } else {
        ranked.iter().take(CHARTED).map(|x| x.0.clone()).collect()
    };
    let total: u64 = days.iter().flat_map(|x| &x.1).map(|x| x.total_ms).sum();
    let rows: Vec<Value> = days
        .iter()
        .map(|(date, day)| {
            let empty = Day::new(&d(*date));
            let day = day.as_ref().unwrap_or(&empty);
            let stacked: Vec<Value> = top
                .iter()
                .map(|a| json!({"app": a, "ms": day.apps.get(a).copied().unwrap_or(0)}))
                .collect();
            let in_top: u64 = top.iter().filter_map(|a| day.apps.get(a)).sum();
            let mut row = json!({"date": d(*date), "total_ms": day.total_ms, "apps": stacked, "rest_ms": day.total_ms - in_top.min(day.total_ms)});
            if *date > today {
                row["future"] = json!(true);
            }
            row
        })
        .collect();
    let avg = mean(s, g, monday, sunday.min(today)).unwrap_or(0);
    let prev = mean(
        s,
        g,
        monday - Duration::weeks(1),
        monday - Duration::days(1),
    );
    let listed: Vec<Value> = if hidden {
        Vec::new()
    } else {
        ranked
            .iter()
            .take(LISTED)
            .map(|(a, ms)| json!({"app": a, "ms": ms}))
            .collect()
    };
    let all: u64 = ranked.iter().map(|x| x.1).sum();
    let shown: u64 = if hidden {
        0
    } else {
        ranked.iter().take(LISTED).map(|x| x.1).sum()
    };
    let mut w = json!({
        "from": d(monday),
        "to": d(sunday),
        "offset": offset.min(0),
        "total_ms": total,
        "avg_ms": avg,
        "top": top,
        "days": rows,
        "apps": listed,
        "others_ms": all - shown,
    });
    if let Some(p) = prev.filter(|p| *p > 0) {
        w["prev_avg_ms"] = json!(p);
        w["change_pct"] = json!(((avg as f64 - p as f64) / p as f64 * 100.0).round() as i64);
    }
    w
}

/// The whole document.
pub fn document(s: &Shared, g: &State, cfg: &Cfg) -> Value {
    let today = s.today();
    let hidden = g.hidden.is_some();
    let state = if g.paused {
        "paused"
    } else if g.scene.locked {
        "locked"
    } else if !g.scene.active {
        "idle"
    } else {
        "counting"
    };
    let mut notes = Vec::new();
    if !g.idle_known {
        notes.push("idle_off");
    }
    if !g.apps_known {
        notes.push("apps_unknown");
    }
    let limits: Map<String, Value> = if hidden {
        Map::new()
    } else {
        cfg.limits
            .iter()
            .map(|(a, m)| (a.clone(), json!(m)))
            .collect()
    };
    let mut history = json!({"days": g.history.len(), "keep_days": cfg.keep_days});
    if let Some(first) = g.history.first() {
        history["first"] = json!(d(first));
    }
    if let Some(e) = &g.history_error {
        history["error"] = json!(e);
    }
    let mut uptime = Map::new();
    put(&mut uptime, "boot_ms", g.boot_ms);
    put(&mut uptime, "session_ms", g.session_ms);
    let mut view = json!({"tab": g.view.tab, "seq": g.view.seq});
    if let Some(date) = &g.view.date {
        view["date"] = json!(date);
    }
    let mut doc = json!({
        "available": true,
        "state": state,
        "awake": state == "counting" && g.scene.awake,
        "notes": notes,
        "sharing_known": g.sharing.is_some(),
        "glance": cfg.glance,
        "today": day_view(&s.day_now(g, today), cfg, hidden),
        "week": week_view(s, g, 0, hidden),
        "limit": {"daily_min": cfg.daily_limit, "apps": limits},
        "uptime": uptime,
        "history": history,
        "view": view,
        "at_ms": s.clock.now_ms(),
    });
    let o = doc.as_object_mut().expect("an object");
    put(o, "hidden", g.hidden);
    put(
        o,
        "avg7_ms",
        mean(s, g, today - Duration::days(7), today - Duration::days(1)),
    );
    if state == "counting" {
        match &g.scene.owner {
            Some(Owner::App(a)) if !hidden => {
                o.insert("app".into(), json!(a));
            }
            Some(Owner::Private) => {
                o.insert("private_now".into(), json!(true));
            }
            _ => {}
        }
    }
    if cfg.daymarks {
        let marks: Map<String, Value> = (0..MARK_DAYS)
            .map(|i| today - Duration::days(i))
            .filter_map(|date| {
                let ms = day_of(s, g, date)?.total_ms;
                (ms > 0).then(|| (d(date), json!(ms / 60_000)))
            })
            .collect();
        o.insert("daymarks".into(), Value::Object(marks));
    }
    doc
}

/// `{available: false}` and nothing else: the mod switched off.
pub fn off() -> Value {
    json!({"available": false})
}
