//! The documents (K168; fixtures `fixtures/ipc/server/snap_mod_health.json` and `snap_mod_health_live.json`).
//!
//! `mod.health`: the figures. `source` (which, its state, when it last synced), `demo` (made-up data: every view says
//! so), `metrics` (each figure the glance, the card and the desk may show: value, band, the time it is from, `stale`),
//! `today` (the day's series for the ribbon), `sleep`, `hrv`, `training`, `activities`, `trends`, `week`, `patterns`,
//! `daymarks`, `history`, and the user's choice of figures (`glance`, `card`).
//!
//! `mod.health.live`: what moves. `live` (heart rate now and the last minute of beats), `brk`, `walk`, `winddown`,
//! `brief`, `breath`, `privacy`, `view`.

use chrono::Duration;
use serde_json::{Map, Value, json};

use crate::insights::{self, battery_band, sleep_band, stress_band, zone};
use crate::model::{Activity, Day};
use crate::nudges::BreakSignal;
use crate::settings::{Cfg, METRICS};
use crate::shared::{LIVE_LOST_MS, Shared};

/// A figure from a quarter-hour series reads stale after this, or three refreshes, whichever is longer.
const STALE_MIN: i64 = 60;

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn pairs(series: &[(u16, u16)]) -> Value {
    Value::Array(series.iter().map(|(m, v)| json!([m, v])).collect())
}

fn activity_json(a: &Activity, full: bool) -> Value {
    let mut m = Map::new();
    m.insert("id".into(), json!(a.id));
    m.insert("kind".into(), json!(a.kind));
    m.insert("start_ms".into(), json!(a.start_ms));
    m.insert("duration_s".into(), json!(a.duration_s));
    if let Some(d) = a.distance_m {
        m.insert("distance_m".into(), json!(d));
        if d > 0 {
            m.insert(
                "pace_s".into(),
                json!((a.duration_s as f64 / (d as f64 / 1000.0)).round() as u32),
            );
        }
    }
    m.insert("avg_hr".into(), json!(a.avg_hr));
    m.insert("max_hr".into(), json!(a.max_hr));
    m.insert("calories".into(), json!(a.calories));
    m.insert("effect".into(), json!(a.effect_x10 as f64 / 10.0));
    if full {
        m.insert(
            "route".into(),
            json!(
                a.route
                    .iter()
                    .map(|p| [round3(p[0]), round3(p[1])])
                    .collect::<Vec<_>>()
            ),
        );
        m.insert("hr".into(), json!(a.hr));
        m.insert(
            "splits".into(),
            json!(
                a.splits
                    .iter()
                    .map(|s| [s.pace_s, s.hr])
                    .collect::<Vec<_>>()
            ),
        );
    }
    Value::Object(m)
}

fn round3(v: f32) -> f64 {
    (v as f64 * 1000.0).round() / 1000.0
}

impl Shared {
    /// `mod.health` for the settings in effect.
    pub fn document(&self, cfg: &Cfg) -> Value {
        let g = self.lock();
        let now = self.clock.now_ms();
        let today = self.clock.today();
        let h = &g.history;
        let day = h.get(today).filter(|d| d.synced_ms > 0);
        let start = self.clock.at(today, 0);
        let mut doc = Map::new();
        doc.insert("available".into(), json!(true));
        doc.insert("demo".into(), json!(g.demo));
        let mut source = json!({
            "id": g.source_id,
            "state": if g.source_error.is_some() { "error" } else if g.last_sync_ms == 0 { "loading" } else { "ok" },
            "synced_ms": g.last_sync_ms,
            "until_ms": day.map_or(0, |d| d.until_ms),
            "refresh_min": cfg.refresh_min,
        });
        if let Some(e) = &g.source_error {
            source["reason"] = json!(e);
        }
        if g.source_id == "garmin" {
            // I618: built against Garmin's paths; its answers' shapes are read by a best guess until a real account is
            // tried. The panel says so (Shōjiki).
            let mut garmin = json!({
                "key": match g.garmin_key { Some(true) => "set", Some(false) => "missing", None => "unknown" },
                "key_page": crate::garmin::KEY_PAGE,
                "unverified": true,
            });
            if let Some((at, reason)) = &g.garmin_test {
                garmin["test"] = json!({"at_ms": at, "ok": reason.is_none()});
                if let Some(r) = reason {
                    garmin["test"]["reason"] = json!(r);
                }
            }
            source["garmin"] = garmin;
        }
        doc.insert("source".into(), source);
        doc.insert("glance".into(), json!(cfg.glance));
        doc.insert("card".into(), json!(cfg.card));
        doc.insert("metrics_all".into(), json!(METRICS));
        doc.insert("zones".into(), json!(insights::zones(cfg.max_hr)));
        doc.insert(
            "history".into(),
            json!({"days": h.len(), "from": h.first().map(|d| d.format("%Y-%m-%d").to_string()),
                   "backfill_left": g.backfill_left, "keep_days": cfg.keep_days}),
        );

        // The figures.
        let stale_ms = (STALE_MIN.max(cfg.refresh_min as i64 * 3)) * 60_000;
        let mut metrics = Map::new();
        // A figure of the quarter hour is stale by its own time; a figure of the day (last night, resting heart rate)
        // by the day's last sync.
        let synced = day.map_or(0, |d| d.until_ms);
        let mut put = |id: &str, v: Value, at: i64, extra: Value| {
            let daily = !matches!(id, "hr" | "stress" | "body_battery" | "steps");
            let reference = if daily { synced } else { at };
            let mut m =
                json!({"v": v, "at_ms": at, "stale": reference > 0 && now - reference > stale_ms});
            if let (Value::Object(o), Value::Object(e)) = (&mut m, extra) {
                o.extend(e);
            }
            metrics.insert(id.into(), m);
        };
        let live = &g.live;
        let live_fresh = live.wanted() && live.state == "on" && now - live.at_ms < LIVE_LOST_MS;
        if let Some(d) = day {
            let at = |m: u16| start + m as i64 * 60_000;
            if live_fresh {
                put(
                    "hr",
                    json!(live.hr),
                    live.at_ms,
                    json!({"live": true, "zone": zone(live.hr, cfg.max_hr)}),
                );
            } else if let Some((m, v)) = d.hr.last() {
                put(
                    "hr",
                    json!(v),
                    at(*m),
                    json!({"live": false, "zone": zone(*v, cfg.max_hr)}),
                );
            }
            if let Some(v) = d.resting_hr {
                put("resting_hr", json!(v), d.until_ms, json!({}));
            }
            if let Some((m, v)) = d.stress.last() {
                put(
                    "stress",
                    json!(v),
                    at(*m),
                    json!({"band": stress_band(*v), "avg": d.stress_avg}),
                );
            }
            if let Some((m, v)) = d.body_battery.last() {
                put(
                    "body_battery",
                    json!(v),
                    at(*m),
                    json!({"band": battery_band(*v)}),
                );
            }
            if let Some(s) = &d.sleep {
                put(
                    "sleep_score",
                    json!(s.score),
                    s.end_ms,
                    json!({"band": sleep_band(s.score)}),
                );
                put("sleep_duration", json!(s.asleep()), s.end_ms, json!({}));
            }
            if let Some(hv) = &d.hrv {
                put(
                    "hrv",
                    json!(hv.last_night),
                    d.sleep.as_ref().map_or(d.until_ms, |s| s.end_ms),
                    json!({"status": hv.status}),
                );
            }
            if let Some(v) = d.steps {
                put("steps", json!(v), d.until_ms, json!({"goal": d.steps_goal}));
            }
            if let Some(v) = d.vo2max_x10 {
                put("vo2max", json!(v as f64 / 10.0), d.until_ms, json!({}));
            }
            if let Some(v) = d.spo2 {
                put("spo2", json!(v), d.until_ms, json!({}));
            }
            if let Some(v) = d.respiration_x10 {
                put("respiration", json!(v as f64 / 10.0), d.until_ms, json!({}));
            }
            if let Some(v) = &d.training_status {
                put("training_status", json!(v), d.until_ms, json!({}));
            }
        }
        // The last activity of the past two weeks.
        let recent: Vec<&Activity> = h
            .range(today - Duration::days(30), today)
            .rev()
            .flat_map(|(_, d)| d.activities.iter().rev())
            .collect();
        if let Some(a) = recent
            .first()
            .filter(|a| now - a.start_ms < 14 * 86_400_000)
        {
            put(
                "last_activity",
                json!(a.kind),
                a.start_ms,
                json!({"distance_m": a.distance_m, "duration_s": a.duration_s}),
            );
        }
        doc.insert("metrics".into(), Value::Object(metrics));

        // Today, for the ribbon: the series up to the last sync, the night it began with, the calendar time.
        if let Some(d) = day {
            let wake = d
                .sleep
                .as_ref()
                .map(|s| ((s.end_ms - start) / 60_000).max(0));
            let busy: Vec<Value> = g
                .busy
                .iter()
                .map(|(a, b)| {
                    json!([
                        ((a - start) / 60_000).clamp(0, 1440),
                        ((b - start) / 60_000).clamp(0, 1440)
                    ])
                })
                .collect();
            let acts: Vec<Value> = d
                .activities
                .iter()
                .map(|a| {
                    let from = (a.start_ms - start) / 60_000;
                    json!([from, from + a.duration_s as i64 / 60, a.kind])
                })
                .collect();
            doc.insert(
                "today".into(),
                json!({
                    "date": d.date,
                    "until_min": ((d.until_ms - start) / 60_000).clamp(0, 1440),
                    "wake_min": wake,
                    "stress": pairs(&d.stress),
                    "body_battery": pairs(&d.body_battery),
                    "hr": pairs(&d.hr),
                    "steps": d.steps_series.iter().map(|(m, v)| json!([m, v])).collect::<Vec<_>>(),
                    "stress_avg": d.stress_avg,
                    "stress_max": d.stress_max,
                    "steps_total": d.steps,
                    "steps_goal": d.steps_goal,
                    "busy": busy,
                    "activities": acts,
                    "notes": insights::today_notes(d),
                }),
            );
        }

        // Last night.
        if let Some(d) = day
            && let Some(s) = &d.sleep
        {
            let prev: Vec<&Day> = h
                .range(today - Duration::days(14), today - Duration::days(1))
                .map(|(_, x)| x)
                .collect();
            let stages: Vec<Value> = s
                .stages
                .iter()
                .map(|st| {
                    json!([
                        st.kind,
                        (st.from_ms - s.start_ms) / 60_000,
                        (st.to_ms - s.start_ms) / 60_000
                    ])
                })
                .collect();
            let week: Vec<Value> = (0..7)
                .rev()
                .map(|i| {
                    let date = today - Duration::days(i);
                    h.get(date)
                        .and_then(|x| x.sleep.as_ref())
                        .map_or(Value::Null, |x| json!(x.score))
                })
                .collect();
            doc.insert(
                "sleep".into(),
                json!({
                    "night_of": (today - Duration::days(1)).format("%Y-%m-%d").to_string(),
                    "score": s.score,
                    "band": sleep_band(s.score),
                    "start_ms": s.start_ms,
                    "end_ms": s.end_ms,
                    "asleep_min": s.asleep(),
                    "stages": stages,
                    "totals": {"deep": s.in_stage("deep"), "light": s.in_stage("light"), "rem": s.in_stage("rem"), "awake": s.in_stage("awake")},
                    "resting_hr": d.resting_hr,
                    "spo2": d.spo2,
                    "respiration": d.respiration_x10.map(|v| v as f64 / 10.0),
                    "week": week,
                    "notes": insights::sleep_notes(d, &prev),
                }),
            );
        }

        let trends = insights::trends(h, today, 28);
        if let Some(hv) = day.and_then(|d| d.hrv.as_ref()) {
            doc.insert(
                "hrv".into(),
                json!({"last": hv.last_night, "week": hv.week_avg, "low": hv.low, "high": hv.high, "status": hv.status,
                       "series": trends["hrv"]}),
            );
        }
        if let Some(d) = day {
            let vo2_then = h.get(today - Duration::days(28)).and_then(|x| x.vo2max_x10);
            let last = recent.first();
            let recovery_until = last.and_then(|a| {
                let hrs = h.get(self.clock.date_of(a.start_ms))?.recovery_h?;
                Some(a.start_ms + a.duration_s as i64 * 1000 + hrs as i64 * 3_600_000)
            });
            doc.insert(
                "training".into(),
                json!({
                    "vo2max": d.vo2max_x10.map(|v| v as f64 / 10.0),
                    "vo2max_delta": match (d.vo2max_x10, vo2_then) { (Some(a), Some(b)) => json!(round1((a as f64 - b as f64) / 10.0)), _ => Value::Null },
                    "status": d.training_status,
                    "recovery_until_ms": recovery_until.filter(|t| *t > now),
                    "vo2_series": trends["vo2max"],
                }),
            );
        }
        doc.insert(
            "activities".into(),
            Value::Array(
                recent
                    .iter()
                    .take(6)
                    .enumerate()
                    .map(|(i, a)| activity_json(a, i < 3))
                    .collect(),
            ),
        );
        doc.insert("trends".into(), trends);
        doc.insert("week".into(), insights::week(h, today));
        doc.insert("patterns".into(), insights::patterns(h, today));
        if cfg.daymarks {
            let mut marks = Map::new();
            for (date, d) in h.range(today - Duration::days(42), today) {
                if let Some(s) = &d.sleep {
                    marks.insert(
                        date.format("%Y-%m-%d").to_string(),
                        json!({"score": s.score, "band": sleep_band(s.score)}),
                    );
                }
            }
            doc.insert("daymarks".into(), Value::Object(marks));
        }
        Value::Object(doc)
    }

    /// `mod.health.live`.
    pub fn live_document(&self, cfg: &Cfg) -> Value {
        let g = self.lock();
        let now = self.clock.now_ms();
        let l = &g.live;
        let state = if !l.wanted() {
            "off".to_string()
        } else if l.state == "on" && now - l.at_ms > LIVE_LOST_MS {
            "lost".to_string()
        } else {
            l.state.clone()
        };
        let mut live = json!({
            "on": l.wanted(),
            "why": if l.manual { "manual" } else if l.by_hours { "hours" } else { "" },
            "auto": cfg.live_auto,
            "hours": [cfg.live_hours.0, cfg.live_hours.1],
            "state": state,
            "beats": l.beats.iter().collect::<Vec<_>>(),
            "device": if g.demo { "demo" } else { "" },
        });
        if state == "on" {
            live["hr"] = json!(l.hr);
            live["at_ms"] = json!(l.at_ms);
            live["zone"] = json!(zone(l.hr, cfg.max_hr));
        }
        if state == "pending" {
            live["reason"] = json!(crate::source::PENDING);
        }
        let brk = match &g.brk {
            Some(b) => {
                let (signal, value, resting) = match b.signal {
                    BreakSignal::Stress { avg } => ("stress", avg, None),
                    BreakSignal::HeartRate { avg, resting } => ("hr", avg, Some(resting)),
                };
                json!({"enabled": cfg.breaks, "due": b.wait_until_ms.is_none(), "waiting": b.wait_until_ms.is_some(),
                       "signal": signal, "value": value, "resting": resting,
                       "minutes": ((now - b.since_ms) / 60_000).max(0),
                       "wait_until_ms": b.wait_until_ms, "next_free_ms": g.scene.next_free_ms})
            }
            None => json!({"enabled": cfg.breaks, "due": false,
                           "snoozed_until_ms": (g.mem.break_snoozed_until_ms > now).then_some(g.mem.break_snoozed_until_ms),
                           "off_today": g.mem.break_off_date == self.today_str()}),
        };
        let breath = match &g.breath {
            Some(b) => {
                json!({"active": true, "pattern": b.pattern, "phases": b.phases, "rounds": b.rounds,
                              "started_ms": b.started_ms, "ends_ms": b.started_ms + b.length_ms(), "hr_from": b.hr_from})
            }
            None => {
                let mut v = json!({"active": false});
                if let Some((from, to, at)) = g.breath_last
                    && now - at < 10 * 60_000
                {
                    v["last"] = json!({"hr_from": from, "hr_to": to, "ended_ms": at});
                }
                v
            }
        };
        let walk = match g.walk {
            Some((steps, dry)) => {
                json!({"due": true, "steps": steps, "dry_until_min": dry, "goal": cfg.walk_steps})
            }
            None => json!({"due": false, "enabled": cfg.walk}),
        };
        let winddown = match g.winddown {
            Some(lead) => {
                json!({"due": true, "lead_min": lead, "bedtime": insights::hm(cfg.bedtime),
                                 "warm_light": g.scene.warm_light})
            }
            None => json!({"due": false, "enabled": cfg.winddown}),
        };
        json!({
            "available": true,
            "demo": g.demo,
            "live": live,
            "brk": brk,
            "breath": breath,
            "walk": walk,
            "winddown": winddown,
            "brief": g.brief.clone().unwrap_or_else(|| json!({"due": false})),
            "privacy": {"hidden": g.hidden.is_some(), "reason": g.hidden, "auto": cfg.hide_when_sharing,
                        "sharing_known": g.sharing_known},
            "view": {"tab": g.view.0, "activity": g.view.1},
        })
    }
}
