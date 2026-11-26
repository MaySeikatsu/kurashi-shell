//! The demo source (K168): a believable year of one person's data, made up on the spot and the same every time for the
//! same date, so every view, nudge and pattern can be built and tested before a watch is connected. Everything it
//! delivers is marked as demo data in the document and in every view (Shōjiki): it is never mistaken for the user's.
//!
//! The person: works weekdays with meetings, runs Tuesday and Thursday evening and Sunday morning, sleeps worse after a
//! late evening at the PC and has more stress on long meeting days (so the patterns have something true to find).

use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Weekday};

use crate::model::{Activity, Context, Day, Hrv, Point, Sleep, Split, Stage};
use crate::time::Clock;

/// The watch "synced" this long before now: today's data runs up to here.
pub const SYNC_LAG_MIN: i64 = 12;

/// A small deterministic generator (xorshift64*), seeded per date and purpose.
struct Rng(u64);

impl Rng {
    fn new(date: NaiveDate, salt: u64) -> Self {
        let seed = (date.num_days_from_ce() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ salt.wrapping_mul(0xD1B5_4A32_D192_ED03);
        Rng(seed | 1)
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Uniform in [0, 1).
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.f()
    }
    fn chance(&mut self, p: f64) -> bool {
        self.f() < p
    }
}

fn weekend(d: NaiveDate) -> bool {
    matches!(d.weekday(), Weekday::Sat | Weekday::Sun)
}

/// Minutes in meetings on `d` (weekdays only).
pub fn meeting_min(d: NaiveDate) -> u16 {
    if weekend(d) {
        return 0;
    }
    let mut r = Rng::new(d, 1);
    let heavy = matches!(d.weekday(), Weekday::Tue | Weekday::Wed) || r.chance(0.25);
    let m = if heavy {
        r.range(230.0, 340.0)
    } else {
        r.range(40.0, 200.0)
    };
    (m / 15.0).round() as u16 * 15
}

/// Minutes at the PC after 23:30 on the evening of `d`.
pub fn late_use_min(d: NaiveDate) -> u16 {
    let mut r = Rng::new(d, 2);
    let p = match d.weekday() {
        Weekday::Fri | Weekday::Sat => 0.55,
        Weekday::Sun => 0.15,
        _ => 0.25,
    };
    if r.chance(p) {
        r.range(20.0, 95.0) as u16
    } else {
        0
    }
}

/// The run planned for `d`: (start, kind, minutes, km).
fn plan(d: NaiveDate) -> Option<(NaiveTime, &'static str, f64, f64)> {
    let mut r = Rng::new(d, 3);
    match d.weekday() {
        Weekday::Tue | Weekday::Thu if r.chance(0.85) => {
            let km = r.range(5.0, 8.5);
            Some((
                NaiveTime::from_hms_opt(18, 30, 0)?,
                "run",
                km * r.range(5.1, 5.7),
                km,
            ))
        }
        Weekday::Sun if r.chance(0.8) => {
            let km = r.range(9.0, 14.0);
            Some((
                NaiveTime::from_hms_opt(9, 30, 0)?,
                "run",
                km * r.range(5.4, 6.0),
                km,
            ))
        }
        Weekday::Sat if r.chance(0.5) => {
            let km = r.range(3.0, 6.0);
            Some((
                NaiveTime::from_hms_opt(15, 0, 0)?,
                "walk",
                km * r.range(11.0, 13.0),
                km,
            ))
        }
        _ => None,
    }
}

/// The fitness the year built: 0 a year ago, 1 today, the demo person got fitter.
fn progress(d: NaiveDate, today: NaiveDate) -> f64 {
    (1.0 - (today - d).num_days() as f64 / 365.0).clamp(0.0, 1.0)
}

fn sleep_for(d: NaiveDate, clock: &Clock) -> (Sleep, i64 /* wake ms */) {
    // The night that ends on the morning of `d` starts on the evening before.
    let eve = d - Duration::days(1);
    let mut r = Rng::new(d, 4);
    let late = late_use_min(eve) as f64;
    let start_min = 23.0 * 60.0 + 10.0 + r.range(-35.0, 35.0) + late * 0.8;
    let mut length = r.range(390.0, 490.0) - late * 0.6;
    if weekend(d) {
        length += 35.0;
    }
    let start = clock.at(eve, 0) + (start_min * 60_000.0) as i64;
    let end = start + (length * 60_000.0) as i64;
    let mut stages = Vec::new();
    let mut t = start;
    let mut cycle = 0;
    while t < end {
        let early = (3 - cycle.min(3)) as f64;
        let parts = [
            ("light", r.range(25.0, 45.0)),
            ("deep", 6.0 + early * r.range(4.0, 8.0) - late * 0.05),
            ("light", r.range(10.0, 20.0)),
            ("rem", 8.0 + cycle as f64 * r.range(3.0, 7.0)),
        ];
        for (kind, mins) in parts {
            if t >= end {
                break;
            }
            let to = (t + (mins.max(2.0) * 60_000.0) as i64).min(end);
            stages.push(Stage {
                kind: kind.into(),
                from_ms: t,
                to_ms: to,
            });
            t = to;
        }
        if t < end && r.chance(0.35 + late * 0.004) {
            let to = (t + (r.range(3.0, 12.0) * 60_000.0) as i64).min(end);
            stages.push(Stage {
                kind: "awake".into(),
                from_ms: t,
                to_ms: to,
            });
            t = to;
        }
        cycle += 1;
    }
    let mut s = Sleep {
        start_ms: start,
        end_ms: end,
        score: 0,
        stages,
    };
    let asleep = s.asleep() as f64;
    let deep = s.in_stage("deep") as f64 / asleep.max(1.0);
    let awake = s.in_stage("awake") as f64;
    let score = 66.0 + (asleep - 360.0) * 0.17 + (deep - 0.13) * 120.0 - awake * 0.4 - late * 0.12
        + r.range(-3.0, 3.0);
    s.score = score.clamp(35.0, 97.0).round() as u16;
    (s, end)
}

fn hrv_last_night(d: NaiveDate, today: NaiveDate) -> u16 {
    let mut r = Rng::new(d, 5);
    let late = late_use_min(d - Duration::days(1)) as f64;
    let hard = plan(d - Duration::days(1)).is_some_and(|p| p.3 > 9.0);
    let v = 42.0 + progress(d, today) * 5.0 + r.range(-5.0, 5.0)
        - late * 0.07
        - if hard { 4.0 } else { 0.0 };
    v.round().clamp(25.0, 75.0) as u16
}

fn resting(d: NaiveDate, today: NaiveDate) -> u16 {
    let mut r = Rng::new(d, 6);
    let late = late_use_min(d - Duration::days(1)) as f64;
    (55.0 - progress(d, today) * 4.0 + r.range(-1.5, 1.5) + late * 0.03).round() as u16
}

fn vo2(d: NaiveDate, today: NaiveDate) -> u16 {
    // Changes on run days only: the value of the last run day.
    let mut day = d;
    for _ in 0..14 {
        if plan(day).is_some_and(|p| p.1 == "run") {
            break;
        }
        day -= Duration::days(1);
    }
    let mut r = Rng::new(day, 7);
    (490.0 + progress(day, today) * 22.0 + r.range(-3.0, 3.0)).round() as u16
}

/// A loop route: a circle with a few deterministic bends, normalised to the unit square.
fn route(d: NaiveDate, points: usize) -> Vec<[f32; 2]> {
    let mut r = Rng::new(d, 8);
    let harmonics: Vec<(f64, f64, f64)> = (2..6)
        .map(|k| {
            (
                k as f64,
                r.range(0.03, 0.16),
                r.range(0.0, std::f64::consts::TAU),
            )
        })
        .collect();
    let squash = r.range(0.6, 1.0);
    let raw: Vec<(f64, f64)> = (0..points)
        .map(|i| {
            let a = i as f64 / (points - 1) as f64 * std::f64::consts::TAU;
            let rad = 1.0
                + harmonics
                    .iter()
                    .map(|(k, amp, ph)| amp * (k * a + ph).sin())
                    .sum::<f64>();
            (rad * a.cos(), rad * a.sin() * squash)
        })
        .collect();
    let (minx, maxx) = raw.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
        (lo.min(p.0), hi.max(p.0))
    });
    let (miny, maxy) = raw.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
        (lo.min(p.1), hi.max(p.1))
    });
    let span = (maxx - minx).max(maxy - miny).max(1e-6);
    raw.iter()
        .map(|(x, y)| {
            [
                ((x - minx) / span + (1.0 - (maxx - minx) / span) / 2.0) as f32,
                ((y - miny) / span + (1.0 - (maxy - miny) / span) / 2.0) as f32,
            ]
        })
        .collect()
}

fn activity(d: NaiveDate, clock: &Clock, today: NaiveDate) -> Option<Activity> {
    let (at, kind, minutes, km) = plan(d)?;
    let mut r = Rng::new(d, 9);
    let start = clock.at(d, at.signed_duration_since(NaiveTime::MIN).num_minutes());
    let run = kind == "run";
    let base = if run { 148.0 } else { 108.0 } - progress(d, today) * 3.0;
    let n = 100usize;
    let hr: Vec<u16> = (0..n)
        .map(|i| {
            let x = i as f64 / n as f64;
            let warm = (x * 6.0).min(1.0);
            (base * (0.78 + 0.22 * warm) + x * 9.0 + r.range(-3.0, 3.0)).round() as u16
        })
        .collect();
    let avg = (hr.iter().map(|&v| v as u32).sum::<u32>() / n as u32) as u16;
    let max = hr.iter().copied().max().unwrap_or(avg) + r.range(2.0, 7.0) as u16;
    let pace = minutes * 60.0 / km;
    let splits = (0..km.floor() as usize)
        .map(|i| Split {
            pace_s: (pace + r.range(-12.0, 12.0) + i as f64 * 1.5).round() as u16,
            hr: (avg as f64 + (i as f64 - km / 2.0) * 1.6).round() as u16,
        })
        .collect();
    Some(Activity {
        id: format!("demo-{}", d.format("%Y%m%d")),
        kind: kind.into(),
        start_ms: start,
        duration_s: (minutes * 60.0) as u32,
        distance_m: Some((km * 1000.0) as u32),
        avg_hr: avg,
        max_hr: max,
        calories: (km * if run { 68.0 } else { 52.0 }) as u16,
        effect_x10: if run {
            (24.0 + km * 1.4 + r.range(-3.0, 3.0)).min(48.0) as u16
        } else {
            12
        },
        route: route(d, 96),
        hr,
        splits,
    })
}

/// The meeting blocks of `d` as (from, to) minutes of the day, adding up to `meeting_min(d)`.
pub fn meetings(d: NaiveDate) -> Vec<(u16, u16)> {
    let mut left = meeting_min(d) as i32;
    let mut r = Rng::new(d, 10);
    let mut out = Vec::new();
    let mut t = 9 * 60 + 30;
    while left > 0 && t < 17 * 60 {
        let len = ([30, 45, 60, 90][(r.next() % 4) as usize]).min(left);
        out.push((t as u16, (t + len) as u16));
        left -= len;
        t += len + [0, 15, 30, 60][(r.next() % 4) as usize];
        if (12 * 60..13 * 60).contains(&t) {
            t = 13 * 60;
        }
    }
    out
}

/// The record the demo source delivers for `d`, as of the clock's now. `None` for a day that has not started.
pub fn day(d: NaiveDate, clock: &Clock) -> Option<Day> {
    let now = clock.now_ms();
    let today = clock.today();
    if d > today {
        return None;
    }
    let day_start = clock.at(d, 0);
    let until = if d < today {
        clock.at(d + Duration::days(1), 0)
    } else {
        now - SYNC_LAG_MIN * 60_000
    };
    let until_min = ((until - day_start) / 60_000).clamp(0, 1440) as u16;
    let mut r = Rng::new(d, 11);
    let (sleep, wake) = sleep_for(d, clock);
    let wake_min = ((wake - day_start) / 60_000).clamp(0, 1440) as u16;
    let (tonight, _) = sleep_for(d + Duration::days(1), clock);
    let bed_min = ((tonight.start_ms - day_start) / 60_000).clamp(0, 1440) as u16;
    let rest = resting(d, today);
    let act = activity(d, clock, today);
    let act_span = act.as_ref().map(|a| {
        let from = ((a.start_ms - day_start) / 60_000) as u16;
        (from, from + (a.duration_s / 60) as u16)
    });
    let meet = meetings(d);
    let in_meeting = |m: u16| meet.iter().any(|(a, b)| (*a..*b).contains(&m));
    let in_act = |m: u16| act_span.is_some_and(|(a, b)| (a..b).contains(&m));

    let mut stress: Vec<Point> = Vec::new();
    let mut hr: Vec<Point> = Vec::new();
    let mut bb: Vec<Point> = Vec::new();
    let mut steps: Vec<(u16, u32)> = Vec::new();
    let mut battery = (35.0 + sleep.score as f64 * 0.65).min(100.0) - 8.0;
    // Before waking the battery still charges toward its morning value.
    let night_from = battery - 20.0;
    let mut walked = 0.0f64;
    let mut m = 0u16;
    while m < until_min {
        let asleep = m < wake_min || m >= bed_min;
        let s = if in_act(m) {
            None
        } else if asleep {
            Some(r.range(2.0, 14.0))
        } else {
            let work = !weekend(d) && (9 * 60..18 * 60).contains(&m);
            let mut v: f64 = if work { 30.0 } else { 22.0 } + r.range(-8.0, 10.0);
            if in_meeting(m) {
                v += r.range(18.0, 42.0);
            }
            if (12 * 60..13 * 60).contains(&m) {
                v -= 10.0;
            }
            Some(v.clamp(5.0, 96.0))
        };
        if let Some(v) = s {
            stress.push((m, v.round() as u16));
        }
        let beat = if in_act(m) {
            act.as_ref().map_or(150.0, |a| a.avg_hr as f64) + r.range(-6.0, 6.0)
        } else if asleep {
            rest as f64 + r.range(0.0, 5.0)
        } else {
            rest as f64 + 14.0 + s.unwrap_or(30.0) * 0.25 + r.range(-4.0, 4.0)
        };
        hr.push((m, beat.round() as u16));
        if m < wake_min {
            let share = m as f64 / wake_min.max(1) as f64;
            bb.push((
                m,
                (night_from + 20.0 * share).clamp(5.0, 100.0).round() as u16,
            ));
        } else {
            let drain = if in_act(m) {
                4.0
            } else if asleep {
                -3.0
            } else {
                0.35 + s.unwrap_or(30.0) * 0.025
            };
            battery = (battery - drain
                + if (12 * 60..13 * 60).contains(&m) {
                    0.8
                } else {
                    0.0
                })
            .clamp(5.0, 100.0);
            bb.push((m, battery.round() as u16));
        }
        if !asleep {
            walked += if in_act(m) {
                act.as_ref()
                    .map_or(0.0, |a| if a.kind == "run" { 2500.0 } else { 1600.0 })
            } else if [8 * 60 + 30, 12 * 60 + 15, 17 * 60 + 45].contains(&m) {
                r.range(500.0, 1300.0)
            } else {
                r.range(20.0, 160.0)
            };
        }
        steps.push((m, walked.round() as u32));
        m += 15;
    }
    let rated: Vec<u16> = stress
        .iter()
        .filter(|(m, _)| *m >= wake_min && *m < bed_min)
        .map(|p| p.1)
        .collect();
    let stress_avg = (!rated.is_empty())
        .then(|| (rated.iter().map(|&v| v as u32).sum::<u32>() / rated.len() as u32) as u16);
    let night: Vec<u16> = (0..7)
        .map(|i| hrv_last_night(d - Duration::days(i), today))
        .collect();
    let last = night[0];
    let week = (night.iter().map(|&v| v as u32).sum::<u32>() / 7) as u16;
    let low = (40.0 + progress(d, today) * 3.0) as u16;
    let high = low + 15;
    let status = if week < low.saturating_sub(4) {
        "low"
    } else if week < low || week > high {
        "unbalanced"
    } else {
        "balanced"
    };
    let ran_hard = act.as_ref().is_some_and(|a| a.effect_x10 > 35);
    let mut out = Day {
        date: d.format("%Y-%m-%d").to_string(),
        synced_ms: until,
        until_ms: until,
        complete: d < today,
        resting_hr: Some(rest),
        hr_max: hr.iter().map(|p| p.1).max(),
        steps: steps.last().map(|p| p.1),
        steps_goal: Some(8000),
        stress_avg,
        stress_max: rated.iter().copied().max(),
        stress,
        body_battery: bb,
        hr,
        steps_series: steps,
        spo2: Some(r.range(94.0, 98.5).round() as u16),
        respiration_x10: Some(r.range(132.0, 156.0).round() as u16),
        sleep: (until >= wake).then_some(sleep),
        hrv: (until >= wake).then(|| Hrv {
            last_night: last,
            week_avg: week,
            low,
            high,
            status: status.into(),
        }),
        vo2max_x10: Some(vo2(d, today)),
        training_status: Some(
            if ran_hard {
                "recovery"
            } else if progress(d, today) > 0.6 {
                "productive"
            } else {
                "maintaining"
            }
            .into(),
        ),
        recovery_h: act
            .as_ref()
            .filter(|a| a.kind == "run")
            .map(|a| (a.effect_x10 * 6 / 10).max(10)),
        activities: act
            .into_iter()
            .filter(|a| a.start_ms + a.duration_s as i64 * 1000 <= until)
            .collect(),
        context: Context {
            meeting_min: Some(meeting_min(d)),
            late_use_min: (d < today).then(|| late_use_min(d)),
        },
    };
    if out.steps_series.is_empty() {
        out.steps = None;
    }
    Some(out)
}

/// The demo's live heart rate at `ms`: resting plus the desk's load, a slow wave and a little noise; calmer while a
/// breathing exercise runs (`calm` 0..1 is how far into it).
pub fn live_hr(clock: &Clock, ms: i64, calm: f64) -> u16 {
    let today = clock.today();
    let rest = resting(today, today) as f64;
    let t = ms as f64 / 1000.0;
    let mut r = Rng::new(today, 12 ^ (ms / 1000) as u64);
    let v = rest + 22.0 + 7.0 * (t / 240.0).sin() + 3.0 * (t / 37.0).sin() + r.range(-2.0, 2.0)
        - calm * 14.0;
    v.round().clamp(40.0, 190.0) as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::Clock;

    fn clock() -> Clock {
        Clock::fixed("2026-11-26T15:00:00+01:00")
    }

    #[test]
    fn the_same_date_gives_the_same_day() {
        let c = clock();
        let d = NaiveDate::from_ymd_opt(2026, 10, 3).unwrap();
        assert_eq!(day(d, &c), day(d, &c));
        assert!(
            day(c.today() + Duration::days(1), &c).is_none(),
            "no future"
        );
    }

    #[test]
    fn today_runs_up_to_the_last_sync_and_a_past_day_is_complete() {
        let c = clock();
        let t = day(c.today(), &c).unwrap();
        assert!(!t.complete);
        assert_eq!(t.until_ms, c.now_ms() - SYNC_LAG_MIN * 60_000);
        let last = t.body_battery.last().unwrap().0;
        assert!((14 * 60..=15 * 60).contains(&last), "{last}");
        let y = day(c.today() - Duration::days(1), &c).unwrap();
        assert!(y.complete && y.body_battery.len() == 96 && y.sleep.is_some());
    }

    #[test]
    fn late_evenings_cost_sleep_on_average() {
        let c = clock();
        let (mut late, mut early) = (Vec::new(), Vec::new());
        for i in 1..200 {
            let d = c.today() - Duration::days(i);
            let score = day(d, &c).unwrap().sleep.unwrap().score as f64;
            if late_use_min(d - Duration::days(1)) > 0 {
                late.push(score)
            } else {
                early.push(score)
            }
        }
        let avg = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        assert!(
            avg(&late) + 5.0 < avg(&early),
            "{} vs {}",
            avg(&late),
            avg(&early)
        );
    }

    #[test]
    fn a_route_is_a_closed_loop_in_the_unit_square() {
        let r = route(NaiveDate::from_ymd_opt(2026, 11, 24).unwrap(), 96);
        assert_eq!(r.len(), 96);
        assert!(
            r.iter()
                .all(|p| (0.0..=1.0).contains(&p[0]) && (0.0..=1.0).contains(&p[1]))
        );
        let (a, b) = (r[0], r[95]);
        assert!((a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3);
    }
}
