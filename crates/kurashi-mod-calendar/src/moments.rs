//! The calendar in the time family (W103, docs/ux/time-and-weather.md "Calendar"): what the next or the running event
//! asks of the shell — an ambient claim the frame and bars draw, and a do-not-disturb hold while a meeting runs — and
//! the job that sends it (`job:moments`). Pure planning (`plan`) and a job that wakes only at the next boundary.
//!
//! - From `ambient_s` before a timed event: a schedule claim filling towards its start (tertiary, "Standup at 10:30").
//! - At the start: a short alert, 15 s ("Standup now").
//! - While it runs: a schedule claim through it (secondary, "Standup · until 11:00").
//! - `quiet`: `busy` holds do-not-disturb while a timed event that is not marked free runs, `all` for every timed one.
//!   All-day events never claim nor hold.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use kurashi_mod_api::{Ambient, AmbientHandle, AmbientLevel, AmbientRole, JobCtx, QuietHandle};
use kurashi_mod_kit::texts::Texts;

use crate::doc::Entry;
use crate::service::Shared;
use crate::sources::{Config, Quiet};

/// The daemon-side strings (K153: the catalogue reader is the kit's).
pub const TEXTS: &str = "mod-calendar.toml";
/// The longest the job sleeps without a boundary (s).
const LOOK_AGAIN_S: i64 = 15 * 60;
/// How long the "now" alert stays (s).
pub const START_ALERT_S: i64 = 15;

/// What the calendar asks of the shell at one moment, and when to look again.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    pub ambient: Option<Ambient>,
    /// The hold's label and its end (Unix ms).
    pub quiet: Option<(String, u64)>,
    /// The next boundary after now (Unix s): a claim comes, changes or goes then.
    pub wake: Option<i64>,
}

fn ms(s: i64) -> u64 {
    u64::try_from(s.max(0)).unwrap_or(0) * 1000
}

/// The plan for `entries` at `now` (Unix s). `hhmm` formats a moment in the session's zone.
pub fn plan(
    entries: &[Entry],
    now: i64,
    cfg: &Config,
    tx: &Texts,
    hhmm: &dyn Fn(i64) -> String,
) -> Plan {
    let timed: Vec<&Entry> = entries
        .iter()
        .filter(|e| !e.occ.all_day && e.occ.end > e.occ.start)
        .collect();
    let running: Vec<&Entry> = timed
        .iter()
        .copied()
        .filter(|e| e.occ.start <= now && now < e.occ.end)
        .collect();
    let next = timed
        .iter()
        .copied()
        .filter(|e| e.occ.start > now)
        .min_by_key(|e| e.occ.start);
    let title = |e: &Entry| {
        let t = e.occ.title.trim();
        if t.is_empty() {
            tx.t("mod-calendar.moments.untitled", &[])
        } else {
            t.to_owned()
        }
    };
    let mut plan = Plan::default();
    let mut wakes: BTreeSet<i64> = BTreeSet::new();
    if let Some(n) = next {
        wakes.insert(n.occ.start);
        wakes.insert(n.occ.start - cfg.ambient_s);
    }
    for e in &running {
        wakes.insert(e.occ.end);
        wakes.insert(e.occ.start + START_ALERT_S);
    }

    if cfg.ambient {
        // The newest start among the running events speaks: back-to-back, the one that just began.
        let now_event = running.iter().copied().max_by_key(|e| e.occ.start);
        plan.ambient = match (now_event, next) {
            (Some(e), _) if now < e.occ.start + START_ALERT_S => Some(
                Ambient::new(
                    AmbientLevel::Alert,
                    AmbientRole::Tertiary,
                    tx.t("mod-calendar.moments.now", &[("title", title(e).as_str())]),
                )
                .icon("event")
                .value(1.0)
                .pulse()
                .until(ms(e.occ.start + START_ALERT_S)),
            ),
            (Some(e), _) => Some(
                Ambient::new(
                    AmbientLevel::Schedule,
                    AmbientRole::Secondary,
                    tx.t(
                        "mod-calendar.moments.during",
                        &[
                            ("title", title(e).as_str()),
                            ("time", hhmm(e.occ.end).as_str()),
                        ],
                    ),
                )
                .icon("event")
                .span(ms(e.occ.start), ms(e.occ.end)),
            ),
            (None, Some(n)) if n.occ.start - now <= cfg.ambient_s => Some(
                Ambient::new(
                    AmbientLevel::Schedule,
                    AmbientRole::Tertiary,
                    tx.t(
                        "mod-calendar.moments.soon",
                        &[
                            ("title", title(n).as_str()),
                            ("time", hhmm(n.occ.start).as_str()),
                        ],
                    ),
                )
                .icon("schedule")
                .span(ms(n.occ.start - cfg.ambient_s), ms(n.occ.start)),
            ),
            _ => None,
        };
    }

    let holds = running
        .iter()
        .copied()
        .filter(|e| match cfg.quiet {
            Quiet::Off => false,
            Quiet::Busy => !e.occ.free,
            Quiet::All => true,
        })
        .max_by_key(|e| e.occ.end);
    if let Some(e) = holds {
        plan.quiet = Some((
            tx.t(
                "mod-calendar.moments.quiet",
                &[("title", title(e).as_str())],
            ),
            ms(e.occ.end),
        ));
    }
    plan.wake = wakes.into_iter().find(|t| *t > now);
    plan
}

/// The handles the job sends its plan through.
pub struct Ends {
    pub ambient: AmbientHandle,
    pub quiet: QuietHandle,
    pub texts: Texts,
}

/// `job:moments` (no gate: it runs while the mod is on): sends the plan and sleeps to its next boundary, a feed's
/// refresh or midnight. It has nothing to do — and says so — while both `ambient` and `quiet` are off or no calendar
/// is set.
pub async fn job(shared: Arc<Shared>, ends: Arc<Ends>, job: JobCtx) {
    let mut settings = job.settings().clone();
    let mut last = Plan::default();
    loop {
        let cfg = Config::read(&settings, &shared.home);
        let wanted = !cfg.is_empty() && (cfg.ambient || cfg.quiet != Quiet::Off);
        job.set_active(wanted);
        let mut next = Plan::default();
        if wanted {
            shared.fetch_due(&cfg).await;
            let (_, _, zone, _, entries) = shared.collect(&cfg).await;
            let now = (shared.clock)();
            let hhmm = |t: i64| {
                jiff::Timestamp::from_second(t)
                    .map(|ts| ts.to_zoned(zone.clone()).strftime("%H:%M").to_string())
                    .unwrap_or_default()
            };
            next = plan(&entries, now, &cfg, &ends.texts, &hhmm);
        }
        if next.ambient != last.ambient {
            match &next.ambient {
                Some(a) => ends.ambient.show(a.clone()),
                None => ends.ambient.clear(),
            }
        }
        if next.quiet != last.quiet {
            match &next.quiet {
                Some((label, until)) => ends.quiet.hold(label.clone(), Some(*until)),
                None => ends.quiet.release(),
            }
        }
        let now = (shared.clock)();
        // While it has work, at most a quarter of an hour: a file edited while no view watches it is seen then.
        let mut wake = now + shared.until_midnight();
        if wanted {
            wake = wake.min(now + LOOK_AGAIN_S);
        }
        if let Some(w) = next.wake {
            wake = wake.min(w);
        }
        if let Some(due) = wanted.then(|| shared.next_due(&cfg)).flatten() {
            wake = wake.min(due);
        }
        last = next;
        tokio::select! {
            () = tokio::time::sleep(Duration::from_secs(u64::try_from((wake - now).max(1)).unwrap_or(1))) => {}
            () = shared.job_wake.notified() => {}
            changed = settings.changed() => {
                if !changed {
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expand::Occ;

    fn entry(title: &str, start: i64, end: i64, free: bool, all_day: bool) -> Entry {
        Entry {
            occ: Occ {
                uid: title.into(),
                title: title.into(),
                location: None,
                description: None,
                start,
                end,
                all_day,
                free,
            },
            calendar: "Work".into(),
            color: None,
        }
    }

    fn cfg(quiet: Quiet) -> Config {
        Config {
            sources: vec![],
            khal: true,
            refresh_s: 1800,
            peek: false,
            peek_s: 600,
            ambient: true,
            ambient_s: 600,
            quiet,
        }
    }

    fn tx() -> Texts {
        Texts::load(&kurashi_mod_kit::texts::i18n_root(), "en", TEXTS)
    }

    fn hhmm(t: i64) -> String {
        format!("t{t}")
    }

    const T: i64 = 1_800_000_000;

    #[test]
    fn an_event_soon_fills_towards_its_start_then_flashes_then_runs_through() {
        let e = [entry("Standup", T, T + 900, false, false)];
        let c = cfg(Quiet::Off);
        assert_eq!(
            plan(&e, T - 601, &c, &tx(), &hhmm).ambient,
            None,
            "too early"
        );
        assert_eq!(plan(&e, T - 601, &c, &tx(), &hhmm).wake, Some(T - 600));
        let soon = plan(&e, T - 300, &c, &tx(), &hhmm).ambient.unwrap();
        assert_eq!(soon.level, AmbientLevel::Schedule);
        assert_eq!(soon.role, AmbientRole::Tertiary);
        assert_eq!(
            (soon.start_ms, soon.end_ms),
            (Some(ms(T - 600)), Some(ms(T)))
        );
        assert_eq!(soon.label, format!("Standup at t{T}"));
        let now = plan(&e, T + 1, &c, &tx(), &hhmm);
        let a = now.ambient.unwrap();
        assert_eq!(a.level, AmbientLevel::Alert);
        assert!(a.pulse);
        assert_eq!(now.wake, Some(T + START_ALERT_S));
        let during = plan(&e, T + 60, &c, &tx(), &hhmm).ambient.unwrap();
        assert_eq!(during.level, AmbientLevel::Schedule);
        assert_eq!(during.role, AmbientRole::Secondary);
        assert_eq!(
            (during.start_ms, during.end_ms),
            (Some(ms(T)), Some(ms(T + 900)))
        );
        assert_eq!(
            plan(&e, T + 900, &c, &tx(), &hhmm),
            Plan::default(),
            "over: nothing, nothing to wait for"
        );
    }

    #[test]
    fn quiet_busy_skips_free_events_and_all_day_never_holds() {
        let e = [
            entry("Focus slot", T, T + 3600, true, false),
            entry("Holiday", T - 3600, T + 86_400, false, true),
        ];
        assert_eq!(
            plan(&e, T + 10, &cfg(Quiet::Busy), &tx(), &hhmm).quiet,
            None
        );
        let all = plan(&e, T + 10, &cfg(Quiet::All), &tx(), &hhmm)
            .quiet
            .unwrap();
        assert_eq!(all, ("In Focus slot".into(), ms(T + 3600)));
        let meeting = [entry("1:1", T, T + 1800, false, false)];
        assert!(
            plan(&meeting, T + 10, &cfg(Quiet::Busy), &tx(), &hhmm)
                .quiet
                .is_some()
        );
        assert!(
            plan(&meeting, T + 10, &cfg(Quiet::Off), &tx(), &hhmm)
                .quiet
                .is_none()
        );
    }

    #[test]
    fn back_to_back_the_event_that_just_began_speaks_and_ambient_off_keeps_the_edge_clear() {
        let e = [
            entry("A", T - 1800, T + 60, false, false),
            entry("B", T, T + 1800, false, false),
        ];
        let a = plan(&e, T + 5, &cfg(Quiet::Off), &tx(), &hhmm)
            .ambient
            .unwrap();
        assert_eq!(a.label, "B now");
        let mut c = cfg(Quiet::Busy);
        c.ambient = false;
        let p = plan(&e, T + 30, &c, &tx(), &hhmm);
        assert!(p.ambient.is_none());
        assert_eq!(
            p.quiet.unwrap().1,
            ms(T + 1800),
            "held until the last running event ends"
        );
    }
}
