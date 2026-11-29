//! The nudges (K168): the break reminder, the walk suggestion, the wind-down and the morning brief. Each is a pure
//! decision over the figures, the clock and the scene (what the shell knows: do not disturb, the lock, whether the user
//! is at the desk, a video, a meeting), so the tests drive it with a clock of their own. The jobs feed it and act on
//! what it decides. Every nudge is rare (at most once a day, or once per cooldown), silent while the user is away or
//! does not want to be disturbed, and says which signal it is based on.

use serde::{Deserialize, Serialize};

use crate::model::Day;
use crate::settings::Cfg;

/// Synced stress counts only while it is this fresh: older data would claim a "now" it cannot know.
pub const STRESS_FRESH_MIN: i64 = 20;
/// The share of a window live heart rate must cover to count.
pub const LIVE_COVERAGE: f64 = 0.8;

/// What the shell knows about the moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub dnd: bool,
    pub locked: bool,
    /// The session is in use (the idle policy's stage is `active`).
    pub active: bool,
    /// Something keeps the screen awake for a video or a call (an idle inhibitor).
    pub video: bool,
    /// A calendar event runs now, and when it ends (ms).
    pub event_until_ms: Option<i64>,
    /// The next gap of at least ten minutes in today's calendar, after now (ms).
    pub next_free_ms: Option<i64>,
    /// The night light is on.
    pub warm_light: bool,
}

impl Scene {
    /// Nothing may interrupt: away, locked, do not disturb, a video or a call.
    pub fn quiet(&self) -> bool {
        self.dnd || self.locked || !self.active || self.video
    }
}

/// What the nudges remember (the mod's state file): when each last came, and what the user asked.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    #[serde(default)]
    pub break_last_ms: i64,
    #[serde(default)]
    pub break_snoozed_until_ms: i64,
    /// "Not today": the date the user said it.
    #[serde(default)]
    pub break_off_date: String,
    #[serde(default)]
    pub brief_date: String,
    #[serde(default)]
    pub walk_date: String,
    #[serde(default)]
    pub winddown_date: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BreakSignal {
    /// Synced stress at or over the limit for the whole window.
    Stress { avg: u16 },
    /// Live heart rate at or over resting + margin for the whole window.
    HeartRate { avg: u16, resting: u16 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Break {
    pub signal: BreakSignal,
    /// Since when the signal held.
    pub since_ms: i64,
    /// A meeting runs: the reminder waits until it ends (and offers the next free gap).
    pub wait_until_ms: Option<i64>,
}

/// Whether a break is due now. `live` is the minute averages of live heart rate, (minute start ms, bpm), oldest first.
#[allow(clippy::too_many_arguments)]
pub fn break_due(
    cfg: &Cfg,
    now_ms: i64,
    today: &str,
    day: Option<&Day>,
    day_start_ms: i64,
    live: &[(i64, u16)],
    mem: &Memory,
    scene: &Scene,
) -> Option<Break> {
    if !cfg.breaks || mem.break_off_date == today || now_ms < mem.break_snoozed_until_ms {
        return None;
    }
    if mem.break_last_ms > 0 && now_ms - mem.break_last_ms < cfg.break_cooldown_min as i64 * 60_000
    {
        return None;
    }
    if scene.quiet() {
        return None;
    }
    let window = cfg.break_minutes as i64 * 60_000;
    let signal = stress_signal(cfg, now_ms, day, day_start_ms, window).or_else(|| {
        let resting = day.and_then(|d| d.resting_hr)?;
        live_signal(cfg, now_ms, live, resting, window)
    })?;
    Some(Break {
        signal: signal.0,
        since_ms: signal.1,
        wait_until_ms: scene.event_until_ms.filter(|t| *t > now_ms),
    })
}

fn stress_signal(
    cfg: &Cfg,
    now_ms: i64,
    day: Option<&Day>,
    start: i64,
    window: i64,
) -> Option<(BreakSignal, i64)> {
    let day = day?;
    if now_ms - day.until_ms > STRESS_FRESH_MIN * 60_000 {
        return None;
    }
    let from = day.until_ms - window;
    let at = |m: u16| start + m as i64 * 60_000;
    let inside: Vec<u16> = day
        .stress
        .iter()
        .filter(|(m, _)| at(*m) >= from)
        .map(|p| p.1)
        .collect();
    // A rating at least every half hour of the window, and every one high.
    if (inside.len() as i64) < (window / (30 * 60_000)).max(1)
        || inside.iter().any(|v| *v < cfg.break_stress)
    {
        return None;
    }
    let avg = (inside.iter().map(|&v| v as u32).sum::<u32>() / inside.len() as u32) as u16;
    Some((BreakSignal::Stress { avg }, from))
}

fn live_signal(
    cfg: &Cfg,
    now_ms: i64,
    live: &[(i64, u16)],
    resting: u16,
    window: i64,
) -> Option<(BreakSignal, i64)> {
    let from = now_ms - window;
    let inside: Vec<u16> = live
        .iter()
        .filter(|(t, _)| *t >= from)
        .map(|p| p.1)
        .collect();
    let want = (window / 60_000) as f64 * LIVE_COVERAGE;
    let limit = resting + cfg.break_hr_margin;
    if (inside.len() as f64) < want || inside.iter().any(|v| *v < limit) {
        return None;
    }
    let avg = (inside.iter().map(|&v| v as u32).sum::<u32>() / inside.len() as u32) as u16;
    Some((BreakSignal::HeartRate { avg, resting }, from))
}

/// The walk suggestion: in the afternoon, once a day, while few steps were taken, the Body Battery allows it and the
/// next hour is dry and light. `dry` is `None` without weather (then the walk is suggested without the sky).
pub fn walk_due(
    cfg: &Cfg,
    minute: u16,
    today: &str,
    day: Option<&Day>,
    dry_until_min: Option<Option<u16>>,
    mem: &Memory,
    scene: &Scene,
) -> bool {
    if !cfg.walk || mem.walk_date == today || !(14 * 60..17 * 60 + 30).contains(&minute) {
        return false;
    }
    if scene.quiet() || scene.event_until_ms.is_some() {
        return false;
    }
    let Some(day) = day else { return false };
    let low_steps = day.steps.is_some_and(|s| s < cfg.walk_steps);
    let battery = day.body_battery.last().is_some_and(|p| p.1 >= 30);
    // With weather: dry and light for at least the next 45 min. Without: no claim about the sky.
    let sky = match dry_until_min {
        Some(Some(until)) => until >= minute + 45,
        Some(None) => false,
        None => true,
    };
    low_steps && battery && sky
}

/// The wind-down: before bedtime (an hour before after a poor night, else half an hour), once a night.
pub fn winddown_due(
    cfg: &Cfg,
    minute: u16,
    today: &str,
    last_sleep: Option<u16>,
    mem: &Memory,
    scene: &Scene,
) -> Option<u16> {
    if !cfg.winddown || mem.winddown_date == today || scene.locked || scene.dnd {
        return None;
    }
    let lead: u16 = if last_sleep.is_some_and(|s| s < 60) {
        60
    } else {
        30
    };
    let from = cfg.bedtime.saturating_sub(lead);
    (from..cfg.bedtime).contains(&minute).then_some(lead)
}

/// The morning brief: on the first return to the desk of the morning (an unlock, or the first activity after a long
/// idle), between 04:00 and 12:00, once a day.
pub fn brief_due(cfg: &Cfg, minute: u16, today: &str, returned: bool, mem: &Memory) -> bool {
    cfg.brief && returned && mem.brief_date != today && (4 * 60..12 * 60).contains(&minute)
}

/// The next gap of at least `need` minutes in `busy` (sorted (from, to) ms) after `now`, before `day_end`.
pub fn next_free(busy: &[(i64, i64)], now: i64, need_ms: i64, day_end: i64) -> Option<i64> {
    let mut t = now;
    let mut list: Vec<(i64, i64)> = busy.iter().copied().filter(|(_, to)| *to > now).collect();
    list.sort();
    for (from, to) in list {
        if from - t >= need_ms {
            break;
        }
        t = t.max(to);
    }
    (t + need_ms <= day_end).then_some(t)
}

/// I654 (W110, docs/ux/time-and-weather.md "The family"): whether the timer runs a Pomodoro break now — a timer of the
/// `mod.timer` document (`uses = ["doc:mod.timer?"]`) in a short or long break, running. Such a break is the break this
/// mod asks for: the watch counts it as taken, so no reminder comes on top of it and the cooldown starts again.
pub fn pomodoro_break(timer_doc: &serde_json::Value) -> bool {
    timer_doc["timers"].as_array().is_some_and(|l| {
        l.iter().any(|t| {
            t["state"] == "running"
                && matches!(t["phase"].as_str(), Some("short_break" | "long_break"))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_pomodoro_break_counts_as_a_break() {
        use serde_json::json;
        let running = |phase: &str| json!({"timers": [{"kind": "pomodoro", "state": "running", "phase": phase}]});
        assert!(pomodoro_break(&running("short_break")));
        assert!(pomodoro_break(&running("long_break")));
        assert!(!pomodoro_break(&running("focus")));
        assert!(!pomodoro_break(
            &json!({"timers": [{"kind": "pomodoro", "state": "paused", "phase": "short_break"}]})
        ));
        assert!(!pomodoro_break(&json!({"available": false})));
        assert!(!pomodoro_break(&serde_json::Value::Null));
    }

    fn cfg() -> Cfg {
        Cfg {
            breaks: true,
            walk: true,
            winddown: true,
            ..Cfg::default()
        }
    }
    fn desk() -> Scene {
        Scene {
            active: true,
            ..Scene::default()
        }
    }
    const DAY_START: i64 = 1_000_000_000_000;
    fn at(min: i64) -> i64 {
        DAY_START + min * 60_000
    }
    fn stressed(until_min: i64, level: u16) -> Day {
        Day {
            until_ms: at(until_min),
            resting_hr: Some(55),
            stress: (0..until_min / 15)
                .map(|i| ((i * 15) as u16, level))
                .collect(),
            ..Day::default()
        }
    }

    #[test]
    fn high_synced_stress_asks_for_a_break_and_says_so() {
        let d = stressed(14 * 60, 70);
        let now = at(14 * 60 + 10);
        let b = break_due(
            &cfg(),
            now,
            "x",
            Some(&d),
            DAY_START,
            &[],
            &Memory::default(),
            &desk(),
        )
        .unwrap();
        assert_eq!(b.signal, BreakSignal::Stress { avg: 70 });
        assert_eq!(b.since_ms, at(14 * 60 - 30));
    }

    #[test]
    fn old_stress_or_a_quiet_scene_or_the_cooldown_say_nothing() {
        let d = stressed(14 * 60, 70);
        let late = at(14 * 60 + 25);
        assert!(
            break_due(
                &cfg(),
                late,
                "x",
                Some(&d),
                DAY_START,
                &[],
                &Memory::default(),
                &desk()
            )
            .is_none(),
            "stale"
        );
        let now = at(14 * 60 + 5);
        for scene in [
            Scene {
                dnd: true,
                ..desk()
            },
            Scene {
                locked: true,
                ..desk()
            },
            Scene {
                video: true,
                ..desk()
            },
            Scene::default(),
        ] {
            assert!(
                break_due(
                    &cfg(),
                    now,
                    "x",
                    Some(&d),
                    DAY_START,
                    &[],
                    &Memory::default(),
                    &scene
                )
                .is_none()
            );
        }
        let mem = Memory {
            break_last_ms: now - 30 * 60_000,
            ..Memory::default()
        };
        assert!(
            break_due(&cfg(), now, "x", Some(&d), DAY_START, &[], &mem, &desk()).is_none(),
            "cooldown"
        );
        let mem = Memory {
            break_off_date: "x".into(),
            ..Memory::default()
        };
        assert!(
            break_due(&cfg(), now, "x", Some(&d), DAY_START, &[], &mem, &desk()).is_none(),
            "not today"
        );
        let off = Cfg {
            breaks: false,
            ..cfg()
        };
        assert!(
            break_due(
                &off,
                now,
                "x",
                Some(&d),
                DAY_START,
                &[],
                &Memory::default(),
                &desk()
            )
            .is_none(),
            "opt-in"
        );
    }

    #[test]
    fn live_heart_rate_well_over_resting_counts_and_a_meeting_makes_it_wait() {
        let d = stressed(14 * 60, 20);
        let now = at(15 * 60);
        let live: Vec<(i64, u16)> = (0..30).map(|i| (now - (30 - i) * 60_000, 80)).collect();
        let scene = Scene {
            event_until_ms: Some(now + 20 * 60_000),
            ..desk()
        };
        let b = break_due(
            &cfg(),
            now,
            "x",
            Some(&d),
            DAY_START,
            &live,
            &Memory::default(),
            &scene,
        )
        .unwrap();
        assert_eq!(
            b.signal,
            BreakSignal::HeartRate {
                avg: 80,
                resting: 55
            }
        );
        assert_eq!(b.wait_until_ms, Some(now + 20 * 60_000));
        let calm: Vec<(i64, u16)> = live.iter().map(|(t, _)| (*t, 70)).collect();
        assert!(
            break_due(
                &cfg(),
                now,
                "x",
                Some(&d),
                DAY_START,
                &calm,
                &Memory::default(),
                &desk()
            )
            .is_none()
        );
    }

    #[test]
    fn the_walk_waits_for_the_afternoon_a_dry_sky_and_few_steps() {
        let mut d = Day {
            steps: Some(2100),
            body_battery: vec![(840, 45)],
            ..Day::default()
        };
        let m = Memory::default();
        assert!(walk_due(
            &cfg(),
            15 * 60,
            "x",
            Some(&d),
            Some(Some(16 * 60)),
            &m,
            &desk()
        ));
        assert!(
            !walk_due(&cfg(), 11 * 60, "x", Some(&d), None, &m, &desk()),
            "morning"
        );
        assert!(
            !walk_due(
                &cfg(),
                15 * 60,
                "x",
                Some(&d),
                Some(Some(15 * 60 + 20)),
                &m,
                &desk()
            ),
            "rain soon"
        );
        assert!(
            !walk_due(&cfg(), 15 * 60, "x", Some(&d), Some(None), &m, &desk()),
            "rain now"
        );
        d.steps = Some(9000);
        assert!(
            !walk_due(&cfg(), 15 * 60, "x", Some(&d), None, &m, &desk()),
            "walked enough"
        );
    }

    #[test]
    fn wind_down_comes_earlier_after_a_poor_night_and_once() {
        let c = Cfg {
            bedtime: 23 * 60,
            ..cfg()
        };
        let m = Memory::default();
        assert_eq!(
            winddown_due(&c, 22 * 60 + 40, "x", Some(80), &m, &desk()),
            Some(30)
        );
        assert_eq!(
            winddown_due(&c, 22 * 60 + 10, "x", Some(80), &m, &desk()),
            None
        );
        assert_eq!(
            winddown_due(&c, 22 * 60 + 10, "x", Some(52), &m, &desk()),
            Some(60)
        );
        let shown = Memory {
            winddown_date: "x".into(),
            ..m
        };
        assert_eq!(
            winddown_due(&c, 22 * 60 + 40, "x", Some(80), &shown, &desk()),
            None
        );
    }

    #[test]
    fn the_next_free_gap_skips_back_to_back_meetings() {
        let busy = [(at(600), at(660)), (at(665), at(720)), (at(780), at(840))];
        assert_eq!(
            next_free(&busy, at(610), 10 * 60_000, at(1080)),
            Some(at(720))
        );
        assert_eq!(
            next_free(&busy, at(500), 10 * 60_000, at(1080)),
            Some(at(500))
        );
    }
}
