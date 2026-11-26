//! What the figures mean (K168): Garmin's own bands with their words, the short notes the card says in plain sentences,
//! the trends, the week against the one before, and the patterns the history can honestly count. All of it is computed
//! here, in the daemon (rule 1); the views translate the keys and fill in the numbers. Nothing here is a diagnosis: the
//! notes describe, the patterns count and always carry their n, and none claims a cause.

use chrono::{Datelike, Duration, NaiveDate};
use serde_json::{Value, json};

use crate::history::History;
use crate::model::Day;

/// A note the views translate: `mod-health.note.<id>` with its arguments.
pub fn note(id: &str, args: Value) -> Value {
    json!({"k": format!("mod-health.note.{id}"), "a": args})
}

/// Garmin's stress bands: rest 0–25, low 26–50, medium 51–75, high 76–100.
pub fn stress_band(v: u16) -> &'static str {
    match v {
        0..=25 => "rest",
        26..=50 => "low",
        51..=75 => "medium",
        _ => "high",
    }
}

/// Body Battery in words: 76–100 charged, 51–75 good, 26–50 low, 0–25 drained.
pub fn battery_band(v: u16) -> &'static str {
    match v {
        76.. => "charged",
        51..=75 => "good",
        26..=50 => "low",
        _ => "drained",
    }
}

/// Garmin's sleep score bands: 90–100 excellent, 80–89 good, 60–79 fair, below 60 poor.
pub fn sleep_band(v: u16) -> &'static str {
    match v {
        90.. => "excellent",
        80..=89 => "good",
        60..=79 => "fair",
        _ => "poor",
    }
}

/// The heart-rate zone of `bpm` for a maximum of `max` (Garmin's default: % of max HR, 50/60/70/80/90).
pub fn zone(bpm: u16, max: u16) -> u8 {
    let p = bpm as f32 / max.max(1) as f32;
    match p {
        p if p >= 0.9 => 5,
        p if p >= 0.8 => 4,
        p if p >= 0.7 => 3,
        p if p >= 0.6 => 2,
        p if p >= 0.5 => 1,
        _ => 0,
    }
}

/// The zone bounds (bpm) for the views: the lower edge of zones 1–5 and the maximum.
pub fn zones(max: u16) -> Vec<u16> {
    [0.5, 0.6, 0.7, 0.8, 0.9, 1.0]
        .iter()
        .map(|f| (max as f32 * f).round() as u16)
        .collect()
}

/// What the card says about last night, in order of what matters.
pub fn sleep_notes(day: &Day, prev: &[&Day]) -> Vec<Value> {
    let Some(s) = &day.sleep else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let asleep = s.asleep();
    out.push(note(
        "slept",
        json!({"h": asleep / 60, "m": asleep % 60, "band": sleep_band(s.score)}),
    ));
    let deep = s.in_stage("deep") as f32 / asleep.max(1) as f32;
    if deep < 0.12 {
        out.push(note("deep_low", json!({"pct": (deep * 100.0).round()})));
    } else if deep > 0.2 {
        out.push(note("deep_good", json!({"pct": (deep * 100.0).round()})));
    }
    let awake = s.in_stage("awake");
    if awake >= 25 {
        out.push(note("restless", json!({"m": awake})));
    }
    let scores: Vec<u16> = prev
        .iter()
        .filter_map(|d| d.sleep.as_ref().map(|s| s.score))
        .collect();
    if scores.len() >= 5 {
        let avg = scores.iter().map(|&v| v as f32).sum::<f32>() / scores.len() as f32;
        let diff = s.score as f32 - avg;
        if diff >= 8.0 {
            out.push(note("better_than_usual", json!({"by": diff.round()})));
        } else if diff <= -8.0 {
            out.push(note("worse_than_usual", json!({"by": (-diff).round()})));
        }
    }
    if let Some(late) = day_before(prev, day)
        .and_then(|d| d.context.late_use_min)
        .filter(|m| *m > 0)
    {
        out.push(note("late_evening", json!({"m": late})));
    }
    out
}

fn day_before<'a>(prev: &[&'a Day], day: &Day) -> Option<&'a Day> {
    let d = crate::history::parse(&day.date)? - Duration::days(1);
    prev.iter()
        .find(|x| crate::history::parse(&x.date) == Some(d))
        .copied()
}

/// What the card says about today so far.
pub fn today_notes(day: &Day) -> Vec<Value> {
    let mut out = Vec::new();
    if let (Some(first), Some(last)) = (day.body_battery.first(), day.body_battery.last()) {
        let peak = day
            .body_battery
            .iter()
            .map(|p| p.1)
            .max()
            .unwrap_or(first.1);
        out.push(note(
            "battery",
            json!({"peak": peak, "now": last.1, "band": battery_band(last.1)}),
        ));
    }
    // The longest stretch of high stress today (≥ 51, "medium" and up), when it is 45 min or longer.
    let mut best: Option<(u16, u16)> = None;
    let mut run: Option<(u16, u16)> = None;
    for &(m, v) in &day.stress {
        if v > 50 {
            run = Some(run.map_or((m, m + 15), |(a, _)| (a, m + 15)));
        } else {
            run = None;
        }
        if let Some((a, b)) = run
            && best.is_none_or(|(x, y)| b - a > y - x)
        {
            best = Some((a, b));
        }
    }
    if let Some((a, b)) = best.filter(|(a, b)| b - a >= 45) {
        out.push(note("stress_stretch", json!({"from": hm(a), "to": hm(b)})));
    } else if day.stress_avg.is_some_and(|v| v <= 25) {
        out.push(note("calm_day", json!({})));
    }
    if let (Some(steps), Some(goal)) = (day.steps, day.steps_goal)
        && steps >= goal
    {
        out.push(note("steps_goal", json!({"steps": steps})));
    }
    out
}

pub fn hm(minute: u16) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// One value per day from `from` to `to` (null where the history has none).
pub fn series(
    h: &History,
    from: NaiveDate,
    to: NaiveDate,
    f: impl Fn(&Day) -> Option<f64>,
) -> Vec<Value> {
    let mut out = Vec::new();
    let mut d = from;
    while d <= to {
        out.push(
            h.get(d)
                .and_then(&f)
                .map_or(Value::Null, |v| json!((v * 10.0).round() / 10.0)),
        );
        d += Duration::days(1);
    }
    out
}

pub fn sleep_score(d: &Day) -> Option<f64> {
    d.sleep.as_ref().map(|s| s.score as f64)
}
pub fn sleep_hours(d: &Day) -> Option<f64> {
    d.sleep.as_ref().map(|s| s.asleep() as f64 / 60.0)
}
pub fn resting(d: &Day) -> Option<f64> {
    d.resting_hr.map(f64::from)
}
pub fn hrv(d: &Day) -> Option<f64> {
    d.hrv.as_ref().map(|h| h.last_night as f64)
}
pub fn stress(d: &Day) -> Option<f64> {
    d.stress_avg.map(f64::from)
}
pub fn steps(d: &Day) -> Option<f64> {
    d.steps.map(f64::from)
}
pub fn vo2(d: &Day) -> Option<f64> {
    d.vo2max_x10.map(|v| v as f64 / 10.0)
}
pub fn battery_end(d: &Day) -> Option<f64> {
    d.body_battery.last().map(|p| p.1 as f64)
}
fn km(d: &Day) -> f64 {
    d.activities
        .iter()
        .filter(|a| a.kind == "run")
        .filter_map(|a| a.distance_m)
        .sum::<u32>() as f64
        / 1000.0
}

/// The mean of `f` over the complete days from `from` to `to`, and how many days had a value.
fn mean(
    h: &History,
    from: NaiveDate,
    to: NaiveDate,
    f: impl Fn(&Day) -> Option<f64>,
) -> (Option<f64>, usize) {
    let v: Vec<f64> = h.range(from, to).filter_map(|(_, d)| f(d)).collect();
    if v.is_empty() {
        (None, 0)
    } else {
        (Some(v.iter().sum::<f64>() / v.len() as f64), v.len())
    }
}

/// The trends: the last `days` days of each figure, oldest first.
pub fn trends(h: &History, today: NaiveDate, days: i64) -> Value {
    let from = today - Duration::days(days - 1);
    json!({
        "from": from.format("%Y-%m-%d").to_string(),
        "to": today.format("%Y-%m-%d").to_string(),
        "sleep_score": series(h, from, today, sleep_score),
        "sleep_hours": series(h, from, today, sleep_hours),
        "resting_hr": series(h, from, today, resting),
        "hrv": series(h, from, today, hrv),
        "stress": series(h, from, today, stress),
        "steps": series(h, from, today, steps),
        "vo2max": series(h, from, today, vo2),
        "body_battery": series(h, from, today, battery_end),
    })
}

/// The week (Tier 3 "Your week"): the seven complete days before today against the seven before those, figure by
/// figure, with the direction that is better for each, and stress by weekday.
pub fn week(h: &History, today: NaiveDate) -> Value {
    let to = today - Duration::days(1);
    let from = to - Duration::days(6);
    let (pto, pfrom) = (from - Duration::days(1), from - Duration::days(7));
    let row = |id: &str, f: &dyn Fn(&Day) -> Option<f64>, better: &str, unit: &str| {
        let (now, n) = mean(h, from, to, f);
        let (before, _) = mean(h, pfrom, pto, f);
        // The verdict (W100, contract row 822b): within `SAME_WITHIN` it is the same; otherwise better or worse by
        // the figure's own direction.
        let verdict = match (now, before) {
            (Some(a), Some(b)) if b.abs() > 1e-6 && ((a - b) / b).abs() >= SAME_WITHIN => {
                if (better == "up") == (a > b) {
                    "better"
                } else {
                    "worse"
                }
            }
            (Some(_), Some(_)) => "same",
            _ => "unknown",
        };
        json!({"id": id, "now": now.map(|v| (v * 10.0).round() / 10.0), "before": before.map(|v| (v * 10.0).round() / 10.0),
               "n": n, "better": better, "unit": unit, "verdict": verdict})
    };
    let mut by_weekday = vec![Value::Null; 7];
    let mut sleep_days = Vec::new();
    let mut d = from;
    while d <= to {
        let i = d.weekday().num_days_from_monday() as usize;
        if let Some(day) = h.get(d) {
            by_weekday[i] = day.stress_avg.map_or(Value::Null, |v| json!(v));
            sleep_days.push(json!({"date": d.format("%Y-%m-%d").to_string(), "score": day.sleep.as_ref().map(|s| s.score),
                                   "hours": day.sleep.as_ref().map(|s| (s.asleep() as f64 / 6.0).round() / 10.0)}));
        }
        d += Duration::days(1);
    }
    let runs: Vec<&crate::model::Activity> = h
        .range(from, to)
        .flat_map(|(_, d)| d.activities.iter())
        .filter(|a| a.kind == "run")
        .collect();
    let km_now: f64 = h.range(from, to).map(|(_, d)| km(d)).sum();
    let km_before: f64 = h.range(pfrom, pto).map(|(_, d)| km(d)).sum();
    let rows = vec![
        row("sleep_score", &sleep_score, "up", ""),
        row("sleep_hours", &sleep_hours, "up", "h"),
        row("stress", &stress, "down", ""),
        row("resting_hr", &resting, "down", "bpm"),
        row("hrv", &hrv, "up", "ms"),
        row("steps", &steps, "up", ""),
    ];
    let mut notes = Vec::new();
    for r in &rows {
        if let (Some(a), Some(b)) = (r["now"].as_f64(), r["before"].as_f64()) {
            let rel = if b.abs() > 1e-6 { (a - b) / b } else { 0.0 };
            if rel.abs() >= SAME_WITHIN {
                let better = (r["better"] == "up") == (a > b);
                notes.push(note(
                    if better { "week_better" } else { "week_worse" },
                    json!({"what": r["id"], "pct": (rel.abs() * 100.0).round()}),
                ));
            }
        }
    }
    if let Some((i, v)) = by_weekday
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.as_f64().map(|v| (i, v)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
    {
        notes.push(note("week_hardest_day", json!({"weekday": i, "stress": v})));
    }
    json!({
        "from": from.format("%Y-%m-%d").to_string(),
        "to": to.format("%Y-%m-%d").to_string(),
        "rows": rows,
        "stress_by_weekday": by_weekday,
        "sleep": sleep_days,
        "runs": runs.len(),
        "km": (km_now * 10.0).round() / 10.0,
        "km_before": (km_before * 10.0).round() / 10.0,
        "notes": notes,
    })
}

/// Within this share of the week before, a figure is "about the same".
pub const SAME_WITHIN: f64 = 0.06;

/// The fewest days on each side before a pattern is said (Tier 3: honest counting).
pub const PATTERN_MIN_N: usize = 5;
/// The history a pattern looks back over.
pub const PATTERN_DAYS: i64 = 90;

/// The patterns (Tier 3): two groups of days and what differed between them, said only with enough days on each side,
/// always with the counts, never as a cause. Each compares means; the difference must be at least `min_diff`.
pub fn patterns(h: &History, today: NaiveDate) -> Value {
    let from = today - Duration::days(PATTERN_DAYS);
    let to = today - Duration::days(1);
    let days: Vec<(NaiveDate, &Day)> = h.range(from, to).map(|(d, x)| (*d, x)).collect();
    let next = |d: NaiveDate| h.get(d + Duration::days(1));
    let mut items = Vec::new();
    // Long meeting days and the day's stress.
    let split = |pred: &dyn Fn(NaiveDate, &Day) -> Option<bool>,
                 val: &dyn Fn(NaiveDate, &Day) -> Option<f64>| {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for (d, x) in &days {
            if let (Some(p), Some(v)) = (pred(*d, x), val(*d, x)) {
                if p { a.push(v) } else { b.push(v) }
            }
        }
        (a, b)
    };
    let avg = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let mut say = |id: &str, (a, b): (Vec<f64>, Vec<f64>), min_diff: f64, extra: Value| {
        if a.len() < PATTERN_MIN_N || b.len() < PATTERN_MIN_N {
            return;
        }
        let (ma, mb) = (avg(&a), avg(&b));
        if (ma - mb).abs() < min_diff {
            return;
        }
        let mut args = json!({"a": ma.round(), "b": mb.round(), "na": a.len(), "nb": b.len()});
        if let (Value::Object(m), Value::Object(e)) = (&mut args, extra) {
            m.extend(e);
        }
        items.push(json!({"id": id, "k": format!("mod-health.pattern.{id}"), "a": args}));
    };
    say(
        "meetings_stress",
        split(&|_, x| x.context.meeting_min.map(|m| m >= 240), &|_, x| {
            x.stress_avg.map(f64::from)
        }),
        5.0,
        json!({"hours": 4}),
    );
    say(
        "late_sleep",
        split(&|_, x| x.context.late_use_min.map(|m| m > 0), &|d, _| {
            next(d).and_then(sleep_score)
        }),
        4.0,
        json!({"time": "23:30"}),
    );
    say(
        "active_sleep",
        split(&|_, x| x.steps.map(|s| s >= 10_000), &|d, _| {
            next(d).and_then(sleep_score)
        }),
        3.0,
        json!({"steps": 10000}),
    );
    say(
        "run_hrv",
        split(
            &|_, x| {
                Some(
                    x.activities
                        .iter()
                        .any(|a| a.kind == "run" && a.effect_x10 >= 35),
                )
            },
            &|d, _| next(d).and_then(hrv),
        ),
        3.0,
        json!({}),
    );
    let observed = days
        .iter()
        .filter(|(_, x)| x.context.meeting_min.is_some() || x.context.late_use_min.is_some())
        .count();
    json!({
        "state": if items.is_empty() { "few_days" } else { "ok" },
        "days": days.len(),
        "observed": observed,
        "need": PATTERN_MIN_N * 2,
        "items": items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::Clock;

    fn year() -> (History, NaiveDate) {
        let c = Clock::fixed("2026-11-26T15:00:00+01:00");
        let mut h = History::memory();
        for i in 0..120 {
            let d = c.today() - Duration::days(i);
            h.put(crate::demo::day(d, &c).unwrap());
        }
        (h, c.today())
    }

    #[test]
    fn the_demo_year_shows_its_patterns_with_their_counts() {
        let (h, today) = year();
        let p = patterns(&h, today);
        assert_eq!(p["state"], "ok", "{p}");
        let ids: Vec<&str> = p["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["id"].as_str().unwrap())
            .collect();
        assert!(
            ids.contains(&"meetings_stress") && ids.contains(&"late_sleep"),
            "{ids:?}"
        );
        for i in p["items"].as_array().unwrap() {
            assert!(i["a"]["na"].as_u64().unwrap() >= PATTERN_MIN_N as u64);
            assert!(i["a"]["nb"].as_u64().unwrap() >= PATTERN_MIN_N as u64);
        }
    }

    #[test]
    fn too_few_days_say_nothing() {
        let (full, today) = year();
        let mut h = History::memory();
        for (_, d) in full.range(today - Duration::days(6), today) {
            h.put(d.clone());
        }
        assert_eq!(patterns(&h, today)["state"], "few_days");
    }

    #[test]
    fn the_week_compares_with_the_week_before_and_says_the_hardest_day() {
        let (h, today) = year();
        let w = week(&h, today);
        assert_eq!(w["rows"].as_array().unwrap().len(), 6);
        assert_eq!(w["stress_by_weekday"].as_array().unwrap().len(), 7);
        assert!(
            w["notes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|n| n["k"] == "mod-health.note.week_hardest_day")
        );
        assert_eq!(w["rows"][0]["n"], 7);
    }

    #[test]
    fn bands_follow_garmins_words() {
        assert_eq!(
            (stress_band(25), stress_band(26), stress_band(76)),
            ("rest", "low", "high")
        );
        assert_eq!((battery_band(80), battery_band(20)), ("charged", "drained"));
        assert_eq!((sleep_band(90), sleep_band(59)), ("excellent", "poor"));
        assert_eq!(zone(171, 190), 5);
        assert_eq!(zones(200), [100, 120, 140, 160, 180, 200]);
    }
}
