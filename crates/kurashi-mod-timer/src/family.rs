//! The timer in the time family (W103, docs/ux/time-and-weather.md): what it asks of the shell — the ambient claims the
//! frame and bars draw and the do-not-disturb hold of a focus — as pure functions of the state, the settings and the
//! clock. `crate::shared` applies them after every change, and only when they changed.
//!
//! - `session` (ambient): the end that was just announced (an alert, it pulses while the island's end face is up), else
//!   the running focus (accent), else the nearest running break (tertiary) or countdown (secondary). A paused timer
//!   holds nothing (honest: nothing runs).
//! - `day` (ambient): the workday's arc while the clock is inside it (sky, faint secondary).
//! - `focus` (quiet): do-not-disturb while a focus runs, until its end.

use kurashi_mod_api::{Ambient, AmbientLevel, AmbientRole};

use crate::model::{Kind, Phase, State, Status, Timer};
use crate::settings::Cfg;
use crate::texts::Texts;

/// What the timer asks of the shell now.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Want {
    pub session: Option<Ambient>,
    pub day: Option<Ambient>,
    /// The hold's label and its end.
    pub quiet: Option<(String, u64)>,
}

/// The default name of a timer of its kind, or its label.
pub fn name_of(t: &Timer, tx: &Texts) -> String {
    let label = t.label.trim();
    if !label.is_empty() {
        return label.to_owned();
    }
    let key = match t.kind {
        Kind::Countdown => "mod-timer.name.timer",
        Kind::Pomodoro => "mod-timer.name.pomodoro",
        Kind::Focus => "mod-timer.name.focus",
    };
    tx.t(key, &[])
}

fn phase_name(p: Phase, tx: &Texts) -> String {
    tx.t(
        match p {
            Phase::Focus => "mod-timer.phase.name.focus",
            Phase::ShortBreak => "mod-timer.phase.name.short",
            Phase::LongBreak => "mod-timer.phase.name.long",
        },
        &[],
    )
}

/// "Focus · Write the report", "Short break", "Tea".
fn title(t: &Timer, tx: &Texts) -> String {
    match t.kind {
        Kind::Countdown => name_of(t, tx),
        Kind::Focus | Kind::Pomodoro => {
            let phase = if t.kind == Kind::Focus {
                Phase::Focus
            } else {
                t.phase.unwrap_or(Phase::Focus)
            };
            let name = phase_name(phase, tx);
            let label = t.label.trim();
            if phase == Phase::Focus && !label.is_empty() {
                format!("{name} · {label}")
            } else {
                name
            }
        }
    }
}

fn is_focus(t: &Timer) -> bool {
    t.kind == Kind::Focus || (t.kind == Kind::Pomodoro && t.phase == Some(Phase::Focus))
}

/// The local `HH:MM` of a moment is the caller's (`clock`): the tests pass a fixed one.
pub fn want(
    state: &State,
    end_face_until: Option<u64>,
    cfg: &Cfg,
    now: u64,
    tx: &Texts,
    workday: Option<(u64, u64)>,
    clock: &dyn Fn(u64) -> String,
) -> Want {
    let mut w = Want::default();
    if cfg.focus_quiet
        && let Some((t, end)) = state.running_focus()
    {
        w.quiet = Some((title(t, tx), end));
    }
    if !cfg.ambient {
        return w;
    }
    w.session = session(state, end_face_until, now, tx);
    if let Some((from, to)) = workday
        && from <= now
        && now < to
    {
        let label = tx.t("mod-timer.ambient.workday", &[("time", clock(to).as_str())]);
        w.day = Some(
            Ambient::new(AmbientLevel::Sky, AmbientRole::Secondary, label)
                .icon("work")
                .span(from, to)
                .until(to),
        );
    }
    w
}

fn session(state: &State, end_face_until: Option<u64>, now: u64, tx: &Texts) -> Option<Ambient> {
    // The end just announced: the newest end (a countdown or focus that rang, or a pomodoro phase that turned over).
    if let Some(until) = end_face_until.filter(|u| *u > now) {
        let rang = state
            .timers
            .iter()
            .filter(|t| matches!(t.status, Status::Ended { .. }))
            .max_by_key(|t| match t.status {
                Status::Ended { ended_at_ms } => ended_at_ms,
                _ => 0,
            });
        let turned = state
            .timers
            .iter()
            .filter(|t| t.kind == Kind::Pomodoro && matches!(t.status, Status::Running { .. }))
            .min_by_key(|t| match t.status {
                Status::Running { ends_at_ms } => ends_at_ms,
                _ => u64::MAX,
            });
        let alert = match (rang, turned) {
            (Some(t), _) => Some((
                tx.t(
                    "mod-timer.ambient.ended",
                    &[("name", title(t, tx).as_str())],
                ),
                AmbientRole::Accent,
                "alarm",
            )),
            (None, Some(t)) => {
                let role = if is_focus(t) {
                    AmbientRole::Accent
                } else {
                    AmbientRole::Tertiary
                };
                Some((
                    tx.t(
                        "mod-timer.ambient.started",
                        &[("name", title(t, tx).as_str())],
                    ),
                    role,
                    if is_focus(t) {
                        "self_improvement"
                    } else {
                        "coffee"
                    },
                ))
            }
            _ => None,
        };
        if let Some((label, role, icon)) = alert {
            return Some(
                Ambient::new(AmbientLevel::Alert, role, label)
                    .icon(icon)
                    .value(1.0)
                    .pulse()
                    .until(until),
            );
        }
    }
    // The running focus first, then the nearest running timer.
    let running = |t: &&Timer| matches!(t.status, Status::Running { .. });
    let end_of = |t: &Timer| match t.status {
        Status::Running { ends_at_ms } => ends_at_ms,
        _ => u64::MAX,
    };
    let pick = state
        .timers
        .iter()
        .filter(running)
        .filter(|t| is_focus(t))
        .min_by_key(|t| end_of(t))
        .or_else(|| {
            state
                .timers
                .iter()
                .filter(running)
                .min_by_key(|t| end_of(t))
        })?;
    let end = end_of(pick);
    let start = end.saturating_sub(pick.duration_ms);
    let role = if is_focus(pick) {
        AmbientRole::Accent
    } else if pick.kind == Kind::Pomodoro {
        AmbientRole::Tertiary
    } else {
        AmbientRole::Secondary
    };
    let icon = match pick.kind {
        Kind::Countdown => "timer",
        _ if is_focus(pick) => "self_improvement",
        _ => "coffee",
    };
    let label = match (pick.kind, pick.round, pick.rounds) {
        (Kind::Pomodoro, Some(r), Some(n)) if is_focus(pick) => tx.t(
            "mod-timer.ambient.round",
            &[
                ("name", title(pick, tx).as_str()),
                ("round", r.to_string().as_str()),
                ("rounds", n.to_string().as_str()),
            ],
        ),
        _ => title(pick, tx),
    };
    Some(
        Ambient::new(AmbientLevel::Session, role, label)
            .icon(icon)
            .span(start, end),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Cycle, MINUTE_MS};

    const T0: u64 = 1_800_000_000_000;

    fn cfg() -> Cfg {
        Cfg {
            presets: vec![5],
            cycle: Cycle {
                focus_ms: 25 * MINUTE_MS,
                short_ms: 5 * MINUTE_MS,
                long_ms: 15 * MINUTE_MS,
                rounds: 4,
                auto_advance: true,
            },
            sound: true,
            focus_quiet: true,
            ambient: true,
            goal: 8,
            workday: None,
        }
    }

    fn tx() -> Texts {
        Texts::load(&crate::texts::i18n_root(), "en", crate::texts::FILE)
    }

    fn hhmm(_: u64) -> String {
        "17:30".into()
    }

    #[test]
    fn a_focus_holds_quiet_and_fills_the_edge_in_the_accent() {
        let mut s = State::default();
        s.start_pomodoro(T0, &cfg().cycle, "Report");
        let w = want(&s, None, &cfg(), T0 + 1, &tx(), None, &hhmm);
        assert_eq!(
            w.quiet,
            Some(("Focus · Report".into(), T0 + 25 * MINUTE_MS))
        );
        let a = w.session.unwrap();
        assert_eq!(a.level, AmbientLevel::Session);
        assert_eq!(a.role, AmbientRole::Accent);
        assert_eq!(
            (a.start_ms, a.end_ms),
            (Some(T0), Some(T0 + 25 * MINUTE_MS))
        );
        assert_eq!(a.label, "Focus · Report · 1 of 4");
    }

    #[test]
    fn a_break_lets_notifications_through_and_draws_in_the_tertiary() {
        let mut s = State::default();
        let id = s.start_pomodoro(T0, &cfg().cycle, "Report");
        s.skip(T0, id, &cfg().cycle).unwrap();
        let w = want(&s, None, &cfg(), T0 + 1, &tx(), None, &hhmm);
        assert_eq!(w.quiet, None);
        assert_eq!(w.session.unwrap().role, AmbientRole::Tertiary);
    }

    #[test]
    fn a_paused_timer_holds_nothing_and_the_settings_switch_each_part_off() {
        let mut s = State::default();
        let id = s.start_focus(T0, 10 * MINUTE_MS, "");
        s.pause(T0 + 1, id).unwrap();
        assert_eq!(
            want(&s, None, &cfg(), T0 + 2, &tx(), None, &hhmm),
            Want::default()
        );
        s.resume(T0 + 2, id).unwrap();
        let mut c = cfg();
        c.focus_quiet = false;
        let w = want(&s, None, &c, T0 + 3, &tx(), None, &hhmm);
        assert!(w.quiet.is_none() && w.session.is_some());
        c.ambient = false;
        let w = want(&s, None, &c, T0 + 3, &tx(), None, &hhmm);
        assert!(w.session.is_none() && w.day.is_none());
    }

    #[test]
    fn the_end_pulses_while_its_face_is_up_then_the_next_timer_shows() {
        let mut s = State::default();
        s.start_countdown(T0, MINUTE_MS, "Tea");
        s.start_countdown(T0, 10 * MINUTE_MS, "Pasta");
        s.reconcile(T0 + MINUTE_MS, &cfg().cycle);
        let until = T0 + MINUTE_MS + 12_000;
        let a = want(&s, Some(until), &cfg(), T0 + MINUTE_MS, &tx(), None, &hhmm)
            .session
            .unwrap();
        assert_eq!(a.level, AmbientLevel::Alert);
        assert!(a.pulse);
        assert_eq!(a.until_ms, Some(until));
        assert_eq!(a.label, "Tea · time is up");
        let a = want(&s, Some(until), &cfg(), until, &tx(), None, &hhmm)
            .session
            .unwrap();
        assert_eq!(a.label, "Pasta", "the face is down: the running countdown");
        assert_eq!(a.role, AmbientRole::Secondary);
    }

    #[test]
    fn the_workday_arc_shows_only_inside_the_workday() {
        let s = State::default();
        let span = Some((T0, T0 + 8 * 60 * MINUTE_MS));
        let w = want(&s, None, &cfg(), T0 + 1, &tx(), span, &hhmm);
        let d = w.day.unwrap();
        assert_eq!(d.level, AmbientLevel::Sky);
        assert_eq!(d.label, "Workday · until 17:30");
        assert!(
            want(&s, None, &cfg(), T0 - 1, &tx(), span, &hhmm)
                .day
                .is_none()
        );
        assert!(
            want(
                &s,
                None,
                &cfg(),
                T0 + 8 * 60 * MINUTE_MS,
                &tx(),
                span,
                &hhmm
            )
            .day
            .is_none()
        );
    }
}
