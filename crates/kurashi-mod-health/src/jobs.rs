//! The mod's two background jobs (K168; `ModCtx::background`, no setting gate: they idle without a wakeup while
//! nothing of theirs is on).
//!
//! `live`: live heart rate while it is wanted (switched on, or desk hours with the session in use): a beat a second
//! from the source, minute averages for the break watch, the trace for the views. Off: it waits for a switch, a
//! setting or the next desk-hours edge, and nothing else (Ma).
//!
//! `watch`: the scene (idle, lock, do not disturb, the night light; the calendar and the weather only while a nudge
//! needs them), the morning brief on the first return of the day, the break, walk and wind-down nudges with their
//! notifications and buttons, the breath's end, and what the shell observes for the patterns (calendar time, late use)
//! when the data is real. A minute tick runs only while a nudge is on or late use is being observed.

use std::sync::Arc;
use std::time::Duration;

use kurashi_mod_api::{Call, Follow, JobCtx};
use kurashi_mod_kit::notify::{Notice, Signal};
use serde_json::{Value, json};

use crate::nudges::{self, BreakSignal, Scene};
use crate::settings::Cfg;
use crate::shared::{Breath, Shared, pattern};

/// The documents and actions the jobs use (the manifest's `uses`).
#[derive(Clone)]
pub struct Uses {
    pub idle: Follow,
    pub lock: Follow,
    pub notes: Follow,
    pub night: Follow,
    /// `svc.workspaces`: only its `sharing` (K169) counts here; its other changes do not wake the job.
    pub workspaces: Follow,
    pub calendar: Follow,
    pub weather: Follow,
    /// I654: `mod.timer`, for a Pomodoro break that counts as the break (followed only while breaks are on).
    pub timer_doc: Follow,
    pub timer: Call,
    pub nightlight: Call,
}

fn minute_now(s: &Shared) -> u16 {
    s.clock.minute_of(s.clock.now_ms())
}

fn in_hours(cfg: &Cfg, minute: u16) -> bool {
    (cfg.live_hours.0..cfg.live_hours.1).contains(&minute)
}

/// Live heart rate.
pub async fn live(s: Arc<Shared>, job: JobCtx) {
    let mut settings = job.settings().clone();
    loop {
        let cfg = Cfg::read(&settings);
        let minute = minute_now(&s);
        let (wanted, demo) = {
            let mut g = s.lock();
            g.live.by_hours =
                cfg.live_auto && in_hours(&cfg, minute) && g.scene.active && !g.scene.locked;
            if !g.live.wanted() && g.live.state != "off" {
                g.live.stop();
                drop(g);
                s.live_changed();
                s.changed();
                g = s.lock();
            }
            (g.live.wanted(), g.demo)
        };
        job.set_active(wanted);
        if wanted && demo {
            let now = s.clock.now_ms();
            let calm = {
                let g = s.lock();
                g.breath.as_ref().map_or(0.0, |b| {
                    ((now - b.started_ms) as f64 / b.length_ms().max(1) as f64).clamp(0.0, 1.0)
                })
            };
            let hr = crate::demo::live_hr(&s.clock, now, calm);
            let first = s.lock().live.state != "on";
            s.lock().live.beat(now, hr);
            s.live_changed();
            if first {
                s.changed();
            }
            tokio::select! {
                () = tokio::time::sleep(Duration::from_secs(1)) => {}
                () = s.live_wake.notified() => {}
                changed = settings.changed() => if !changed { return },
            }
            continue;
        }
        if wanted {
            // A real sensor is the integration still to come: say so instead of listening to nothing.
            let changed = {
                let mut g = s.lock();
                let was = g.live.state.clone();
                g.live.state = "pending".into();
                was != "pending"
            };
            if changed {
                s.live_changed();
            }
        }
        // Off (or pending): wait for a switch, a setting, or the next edge of desk hours.
        let edge = if cfg.live_auto {
            let next = if minute < cfg.live_hours.0 {
                cfg.live_hours.0 - minute
            } else if minute < cfg.live_hours.1 {
                cfg.live_hours.1 - minute
            } else {
                1440 - minute + cfg.live_hours.0
            };
            Some(Duration::from_secs(next as u64 * 60))
        } else {
            None
        };
        tokio::select! {
            () = async { match edge { Some(d) => tokio::time::sleep(d).await, None => std::future::pending().await } } => {}
            () = s.live_wake.notified() => {}
            changed = settings.changed() => if !changed { return },
        }
    }
}

/// A document's data now; while it is not there yet (a service that starts with this subscriber), up to `wait_ms` for
/// it to come.
async fn peek(f: &Follow, wait_ms: u64) -> (Value, tokio::sync::watch::Receiver<Value>) {
    let mut rx = f.watch();
    if rx.borrow()["available"] != true {
        let _ = tokio::time::timeout(Duration::from_millis(wait_ms), async {
            while rx.changed().await.is_ok() {
                if rx.borrow()["available"] == true {
                    break;
                }
            }
        })
        .await;
    }
    let v = rx.borrow().clone();
    (v, rx)
}

/// Today's calendar time (non all-day events), (from, to) ms, from `mod.calendar`.
fn busy_today(cal: &Value, today: &str) -> Vec<(i64, i64)> {
    cal["days"][today]
        .as_array()
        .map(|list| {
            list.iter()
                .filter(|e| e["all_day"] != true)
                .filter_map(|e| Some((e["start"].as_i64()? * 1000, e["end"].as_i64()? * 1000)))
                .collect()
        })
        .unwrap_or_default()
}

/// Minutes covered by `busy` (overlaps once).
fn busy_minutes(busy: &[(i64, i64)]) -> u16 {
    let mut list = busy.to_vec();
    list.sort();
    let (mut total, mut end) = (0i64, i64::MIN);
    for (a, b) in list {
        let a = a.max(end);
        if b > a {
            total += b - a;
            end = b;
        }
    }
    (total / 60_000).clamp(0, 1440) as u16
}

/// Until which minute of today the next hours stay dry and light (`pop` under 30 %, daytime): `Some(None)` when the
/// sky is wet now, `None` without weather.
fn dry_until(weather: &Value) -> Option<Option<u16>> {
    if weather["available"] != true {
        return None;
    }
    let hours = weather["hours"].as_array()?;
    let mut until = None;
    for h in hours {
        let wet = h["pop"].as_f64().is_some_and(|p| p >= 30.0) || h["is_day"] == false;
        let t = h["t"].as_str()?;
        let minute = crate::settings::minute(t.get(11..16)?)?;
        if wet {
            break;
        }
        until = Some(minute + 60);
    }
    Some(until)
}

/// Raises the island face for the most pressing nudge, or clears it.
pub fn update_face(s: &Shared) {
    let Some(face) = &s.face else { return };
    let g = s.lock();
    let level = if g.breath.is_some() {
        80
    } else if g.brk.as_ref().is_some_and(|b| b.wait_until_ms.is_none()) {
        70
    } else if g.brief.as_ref().is_some_and(|b| b["due"] == true) {
        60
    } else if g.walk.is_some() || g.winddown.is_some() {
        50
    } else {
        0
    };
    drop(g);
    if level > 0 {
        face.raise(level)
    } else {
        face.clear()
    }
}

/// Starts a breath (`health.breath.start`, a break's button).
pub fn start_breath(s: &Shared, name: &str, rounds: u32) -> bool {
    let Some(phases) = pattern(name) else {
        return false;
    };
    {
        let mut g = s.lock();
        let hr_from = (g.live.state == "on").then_some(g.live.hr);
        g.breath = Some(Breath {
            pattern: name.into(),
            phases,
            rounds: rounds.clamp(1, 20),
            started_ms: s.clock.now_ms(),
            hr_from,
        });
    }
    s.live_wake.notify_one();
    // The watch job ends the breath on time: it must hear of it.
    s.sync_wake.notify_one();
    s.live_changed();
    update_face(s);
    true
}

/// Ends the breath (its time is up, or the user stopped it), keeping before and after.
pub fn end_breath(s: &Shared) {
    {
        let mut g = s.lock();
        if let Some(b) = g.breath.take() {
            let hr_to = (g.live.state == "on").then_some(g.live.hr);
            g.breath_last = Some((b.hr_from, hr_to, s.clock.now_ms()));
        }
    }
    s.live_changed();
    update_face(s);
}

/// The morning brief's content: last night, HRV, the Body Battery, the weather now, the first event of the day.
pub fn brief_now(s: &Shared, weather: &Value, cal: &Value) -> Value {
    let g = s.lock();
    let today = s.clock.today();
    let day = g.history.get(today);
    let mut b = json!({"due": true, "date": s.today_str()});
    if let Some(d) = day {
        if let Some(sl) = &d.sleep {
            b["sleep"] = json!({"score": sl.score, "band": crate::insights::sleep_band(sl.score), "asleep_min": sl.asleep()});
            let prev: Vec<&crate::model::Day> = g
                .history
                .range(
                    today - chrono::Duration::days(14),
                    today - chrono::Duration::days(1),
                )
                .map(|(_, x)| x)
                .collect();
            if let Some(n) = crate::insights::sleep_notes(d, &prev).into_iter().nth(1) {
                b["note"] = n;
            }
        }
        if let Some(h) = &d.hrv {
            b["hrv"] = json!({"status": h.status, "last": h.last_night});
        }
        if let Some((_, v)) = d.body_battery.last() {
            b["battery"] = json!({"v": v, "band": crate::insights::battery_band(*v)});
        }
    }
    if weather["available"] == true {
        b["weather"] = json!({"temp": weather["now"]["temp"], "code": weather["now"]["code"], "units": weather["units"]});
    }
    let now = s.clock.now_ms();
    if let Some(e) = cal["days"][s.today_str()].as_array().and_then(|l| {
        l.iter()
            .find(|e| e["all_day"] != true && e["end"].as_i64().is_some_and(|t| t * 1000 > now))
    }) {
        b["event"] =
            json!({"title": e["title"], "start_ms": e["start"].as_i64().map(|t| t * 1000)});
    }
    b
}

fn notice(s: &Shared, kind: &str, args: &[(&str, &str)], buttons: &[&str]) -> Notice {
    let t = |k: &str| s.texts.t(k, args);
    Notice {
        app: t("mod-health.name"),
        summary: t(&format!("mod-health.notice.{kind}.title")),
        body: t(&format!("mod-health.notice.{kind}.body")),
        actions: buttons
            .iter()
            .map(|b| (b.to_string(), t(&format!("mod-health.notice.{kind}.{b}"))))
            .collect(),
        sound: false,
    }
}

/// The scene, the brief, the nudges and the observations.
pub async fn watch(s: Arc<Shared>, job: JobCtx, uses: Uses) {
    let mut settings = job.settings().clone();
    let mut idle = uses.idle.watch();
    let mut lock = uses.lock.watch();
    let mut notes = uses.notes.watch();
    let mut night = uses.night.watch();
    let mut workspaces = uses.workspaces.watch();
    let sharing_of = |w: &Value| w.get("sharing").and_then(Value::as_bool);
    let mut signals = s.notifier.signals();
    let mut calendar: Option<tokio::sync::watch::Receiver<Value>> = None;
    let mut weather: Option<tokio::sync::watch::Receiver<Value>> = None;
    let mut timer_doc: Option<tokio::sync::watch::Receiver<Value>> = None;
    let mut was_locked = lock.borrow()["locked"] == true;
    // When the session stopped being in use (ms), for "the first return after a long idle".
    let mut away_since: Option<i64> = None;
    let mut last_late_minute: Option<i64> = None;
    loop {
        let cfg = Cfg::read(&settings);
        let now = s.clock.now_ms();
        let minute = minute_now(&s);
        let today = s.today_str();
        let locked = lock.borrow()["locked"] == true;
        let stage = idle.borrow()["stage"]
            .as_str()
            .unwrap_or("active")
            .to_string();
        let active = stage == "active" && !locked;
        let returned = (was_locked && !locked)
            || (active && away_since.is_some_and(|t| now - t >= 3 * 3_600_000));
        was_locked = locked;
        if active {
            away_since = None;
        } else if away_since.is_none() {
            away_since = Some(now);
        }
        let video = idle.borrow()["inhibitors"]
            .as_array()
            .is_some_and(|l| !l.is_empty());
        let dnd = notes.borrow()["dnd"] == true;
        let warm = night.borrow()["enabled"] == true;
        let sharing = sharing_of(&workspaces.borrow());
        // Privacy while sharing (Tier 1): the figures hide while the screen is shared, unless the user hid them.
        let hide_changed = {
            let mut g = s.lock();
            let before = (g.hidden, g.sharing_known);
            g.sharing_known = sharing.is_some();
            if g.hidden != Some("manual") {
                g.hidden = (cfg.hide_when_sharing && sharing == Some(true)).then_some("sharing");
            }
            before != (g.hidden, g.sharing_known)
        };
        if hide_changed {
            s.live_changed();
        }
        let demo = s.lock().demo;

        // The calendar while a nudge or the observation needs it (the day's hours), the weather in the walk's window.
        let want_cal =
            (cfg.breaks || cfg.walk || cfg.brief || !demo) && (6 * 60..21 * 60).contains(&minute);
        if want_cal && calendar.is_none() {
            calendar = Some(peek(&uses.calendar, 1500).await.1);
        } else if !want_cal {
            calendar = None;
        }
        let want_weather =
            (cfg.walk && (13 * 60 + 45..17 * 60 + 30).contains(&minute)) || (cfg.brief && returned);
        if want_weather && weather.is_none() {
            weather = Some(peek(&uses.weather, 3000).await.1);
        } else if !want_weather {
            weather = None;
        }
        let cal = calendar
            .as_ref()
            .map_or(Value::Null, |r| r.borrow().clone());
        let sky = weather.as_ref().map_or(Value::Null, |r| r.borrow().clone());
        let busy = if demo {
            let start = s.clock.at(s.clock.today(), 0);
            crate::demo::meetings(s.clock.today())
                .into_iter()
                .map(|(a, b)| (start + a as i64 * 60_000, start + b as i64 * 60_000))
                .collect()
        } else {
            busy_today(&cal, &today)
        };
        let day_end = s.clock.at(s.clock.today(), 18 * 60);
        {
            let mut g = s.lock();
            g.scene = Scene {
                dnd,
                locked,
                active,
                video,
                event_until_ms: busy
                    .iter()
                    .find(|(a, b)| *a <= now && now < *b)
                    .map(|p| p.1),
                next_free_ms: nudges::next_free(&busy, now, 10 * 60_000, day_end),
                warm_light: warm,
            };
            g.busy = busy.clone();
            // What the shell observes for the patterns, when the data is real.
            if !demo && cal["available"] == true {
                let m = busy_minutes(&busy);
                g.history
                    .observe(s.clock.today(), |c| c.meeting_min = Some(m));
            }
            if !demo && active && !(4 * 60..23 * 60 + 30).contains(&minute) {
                let this_minute = now / 60_000;
                if last_late_minute != Some(this_minute) {
                    last_late_minute = Some(this_minute);
                    let evening = if minute < 4 * 60 {
                        s.clock.today() - chrono::Duration::days(1)
                    } else {
                        s.clock.today()
                    };
                    g.history.observe(evening, |c| {
                        c.late_use_min = Some(c.late_use_min.unwrap_or(0) + 1)
                    });
                }
            }
        }

        // Fresh figures for the nudges (the service does this too while a view is up).
        let nudging = cfg.breaks || cfg.walk || cfg.winddown || cfg.brief;
        if nudging && s.sync_due(&cfg) {
            s.sync(&cfg).await;
        }

        // The breath ends on time.
        let breath_over = s
            .lock()
            .breath
            .as_ref()
            .is_some_and(|b| now >= b.started_ms + b.length_ms());
        if breath_over {
            end_breath(&s);
        }

        // The morning brief.
        if nudges::brief_due(&cfg, minute, &today, returned, &s.lock().mem) {
            let wx = match &weather {
                Some(r) => r.borrow().clone(),
                None => Value::Null,
            };
            let b = brief_now(&s, &wx, &cal);
            {
                let mut g = s.lock();
                g.brief = Some(b);
                g.mem.brief_date = today.clone();
            }
            s.save_memory();
            s.live_changed();
        }

        // I654 (W110): a Pomodoro break the timer runs is the break this asks for — counted as taken, so the cooldown
        // starts again and no reminder comes on top of it. The timer's document is followed only while breaks are on.
        if cfg.breaks {
            let rx = timer_doc.get_or_insert_with(|| uses.timer_doc.watch());
            if nudges::pomodoro_break(&rx.borrow()) {
                let moved = {
                    let mut g = s.lock();
                    let moved = now - g.mem.break_last_ms >= 60_000;
                    if moved {
                        g.mem.break_last_ms = now;
                    }
                    moved
                };
                if moved {
                    s.save_memory();
                }
            }
        } else {
            timer_doc = None;
        }

        // The break.
        let due = {
            let g = s.lock();
            let day = g.history.get(s.clock.today());
            let live: Vec<(i64, u16)> = g.live.minutes.iter().copied().collect();
            nudges::break_due(
                &cfg,
                now,
                &today,
                day,
                s.clock.at(s.clock.today(), 0),
                &live,
                &g.mem,
                &g.scene,
            )
        };
        let fire = {
            let mut g = s.lock();
            let prev = g.brk.clone();
            let mut next = due;
            // A break owed at the end of a meeting comes when the meeting ends (within half an hour), though the
            // window after it is calmer: that is the moment it was for.
            if next.is_none()
                && let Some(p) = &prev
                && let Some(until) = p.wait_until_ms
                && now >= until
                && now - until < 30 * 60_000
                && cfg.breaks
                && !g.scene.quiet()
                && g.scene.event_until_ms.is_none()
                && g.mem.break_off_date != today
                && now >= g.mem.break_snoozed_until_ms
            {
                next = Some(nudges::Break {
                    wait_until_ms: None,
                    ..p.clone()
                });
            }
            // A reminder that went out stays until it is answered, or for half an hour.
            if g.brk_shown && now - g.mem.break_last_ms > 30 * 60_000 {
                g.brk_shown = false;
                g.brk_notice = None;
                next = None;
            } else if next.is_none() && g.brk_shown {
                next = prev.filter(|b| b.wait_until_ms.is_none());
            }
            g.brk = next.clone();
            next.as_ref().is_some_and(|b| b.wait_until_ms.is_none()) && !g.brk_shown
        };
        let due = s.lock().brk.clone();
        if fire && let Some(b) = &due {
            let (kind, value) = match b.signal {
                BreakSignal::Stress { avg } => ("break_stress", avg),
                BreakSignal::HeartRate { avg, .. } => ("break_hr", avg),
            };
            let mins = ((now - b.since_ms) / 60_000).to_string();
            let v = value.to_string();
            let n = notice(
                &s,
                kind,
                &[("minutes", &mins), ("value", &v)],
                &["breathe", "pause", "later", "off"],
            );
            let id = s.notifier.show(n).await;
            {
                let mut g = s.lock();
                g.brk_notice = id;
                g.brk_shown = true;
                g.mem.break_last_ms = now;
            }
            s.save_memory();
        }

        // The walk.
        let walk = {
            let g = s.lock();
            let day = g.history.get(s.clock.today());
            let dry = dry_until(&sky);
            nudges::walk_due(&cfg, minute, &today, day, dry, &g.mem, &g.scene)
                .then(|| (day.and_then(|d| d.steps).unwrap_or(0), dry.flatten()))
        };
        if let Some((steps, dry)) = walk {
            let st = steps.to_string();
            let until = dry.map(crate::insights::hm).unwrap_or_default();
            let kind = if dry.is_some() { "walk_dry" } else { "walk" };
            let id = s
                .notifier
                .show(notice(
                    &s,
                    kind,
                    &[("steps", &st), ("until", &until)],
                    &["go", "dismiss"],
                ))
                .await;
            {
                let mut g = s.lock();
                g.walk = Some((steps, dry));
                g.walk_notice = id;
                g.mem.walk_date = today.clone();
            }
            s.save_memory();
        }

        // The wind-down.
        let wind = {
            let g = s.lock();
            let last = g
                .history
                .get(s.clock.today())
                .and_then(|d| d.sleep.as_ref().map(|x| x.score));
            nudges::winddown_due(&cfg, minute, &today, last, &g.mem, &g.scene)
        };
        if let Some(lead) = wind {
            let bed = crate::insights::hm(cfg.bedtime);
            let l = lead.to_string();
            let buttons: &[&str] = if warm {
                &["dismiss"]
            } else {
                &["warm", "dismiss"]
            };
            let kind = if lead > 30 {
                "winddown_early"
            } else {
                "winddown"
            };
            let id = s
                .notifier
                .show(notice(
                    &s,
                    kind,
                    &[("bedtime", &bed), ("lead", &l)],
                    buttons,
                ))
                .await;
            {
                let mut g = s.lock();
                g.winddown = Some(lead);
                g.winddown_notice = id;
                g.mem.winddown_date = today.clone();
            }
            s.save_memory();
        }
        // A walk or wind-down that is past its moment goes.
        {
            let mut g = s.lock();
            if g.walk.is_some() && minute >= 17 * 60 + 30 {
                g.walk = None;
            }
            if g.winddown.is_some() && minute >= cfg.bedtime {
                g.winddown = None;
            }
        }
        if let Err(e) = s.lock().history.flush() {
            tracing::warn!(error = %e, "health history not written");
        }
        s.live_changed();
        update_face(&s);

        // Ma: a minute tick only while a nudge is on, live heart rate's desk hours are, a breath runs, or late use is
        // observed; otherwise only the scene's changes wake this job.
        let breath_end = s
            .lock()
            .breath
            .as_ref()
            .map(|b| b.started_ms + b.length_ms());
        let tick = nudging || cfg.live_auto || !demo;
        let sleep_ms = match breath_end {
            Some(end) => (end - now).clamp(200, 60_000) as u64,
            None if tick => 60_000 - (now.rem_euclid(60_000)) as u64,
            None => u64::MAX,
        };
        job.set_active(nudging);
        let deadline = (sleep_ms != u64::MAX)
            .then(|| tokio::time::Instant::now() + Duration::from_millis(sleep_ms));
        loop {
            tokio::select! {
                () = async { match deadline { Some(d) => tokio::time::sleep_until(d).await, None => std::future::pending().await } } => break,
                r = idle.changed() => if r.is_err() { return } else { break },
                r = lock.changed() => if r.is_err() { return } else { break },
                r = notes.changed() => if r.is_err() { return } else { break },
                r = night.changed() => if r.is_err() { return } else { break },
                // A window opening or a workspace switching changes this document too: only sharing wakes the job.
                r = workspaces.changed() => {
                    if r.is_err() {
                        return;
                    }
                    if sharing_of(&workspaces.borrow()) != sharing {
                        break;
                    }
                }
                changed = settings.changed() => if !changed { return } else { break },
                Some(sig) = signals.recv() => {
                    on_signal(&s, &uses, sig).await;
                    break;
                }
                () = s.sync_wake.notified() => break,
            }
        }
    }
}

/// A notification's button or its close. A close (the toast ran out, the user swiped it) is not an answer: the
/// reminder stays on the Island until it is answered or its time passes.
async fn on_signal(s: &Shared, uses: &Uses, sig: Signal) {
    let (id, key) = match sig {
        Signal::Invoked { id, key } => (id, Some(key)),
        Signal::Closed { id } => (id, None),
    };
    let (is_break, is_walk, is_wind) = {
        let g = s.lock();
        (
            g.brk_notice == Some(id),
            g.walk_notice == Some(id),
            g.winddown_notice == Some(id),
        )
    };
    let Some(key) = key else {
        let mut g = s.lock();
        let g = &mut *g;
        for n in [
            &mut g.brk_notice,
            &mut g.walk_notice,
            &mut g.winddown_notice,
        ] {
            if *n == Some(id) {
                *n = None;
            }
        }
        return;
    };
    if is_break {
        answer_break(s, &uses.timer, &key).await;
    } else if is_walk {
        answer_walk(s, &uses.timer, key == "go").await;
    } else if is_wind {
        answer_winddown(s, &uses.nightlight, key == "warm").await;
    }
}

/// The break is answered (a notification button, the Island's card, `health.break.*`): `breathe`, `pause` (the timer
/// mod's 5 min "Break", when it is on), `later` (an hour), `off` (not today), anything else dismisses it.
pub async fn answer_break(s: &Shared, timer: &Call, key: &str) {
    match key {
        "breathe" => {
            start_breath(s, "even", 6);
        }
        "pause" => {
            let label = s.texts.t("mod-health.timer.break", &[]);
            if let Err(e) = timer.call(json!({"minutes": 5, "label": label})).await {
                tracing::info!(error = %e, "health: no timer for the break");
            }
        }
        "later" => snooze(s, 60),
        "off" => {
            let today = s.today_str();
            s.lock().mem.break_off_date = today;
            s.save_memory();
        }
        _ => {}
    }
    {
        let mut g = s.lock();
        g.brk = None;
        g.brk_notice = None;
        g.brk_shown = false;
    }
    s.live_changed();
    update_face(s);
}

/// The walk is answered: `go` starts the timer mod's 15 min "Walk".
pub async fn answer_walk(s: &Shared, timer: &Call, go: bool) {
    if go {
        let label = s.texts.t("mod-health.timer.walk", &[]);
        let _ = timer.call(json!({"minutes": 15, "label": label})).await;
    }
    {
        let mut g = s.lock();
        g.walk = None;
        g.walk_notice = None;
    }
    s.live_changed();
    update_face(s);
}

/// The wind-down is answered: `warm` turns the night light on.
pub async fn answer_winddown(s: &Shared, nightlight: &Call, warm: bool) {
    if warm {
        let _ = nightlight.call(json!({"on": true})).await;
    }
    {
        let mut g = s.lock();
        g.winddown = None;
        g.winddown_notice = None;
    }
    s.live_changed();
    update_face(s);
}

/// The break comes back in `minutes`, not before.
pub fn snooze(s: &Shared, minutes: i64) {
    {
        let mut g = s.lock();
        g.mem.break_snoozed_until_ms = s.clock.now_ms() + minutes * 60_000;
        g.brk = None;
        g.brk_notice = None;
        g.brk_shown = false;
    }
    s.save_memory();
    s.live_changed();
    update_face(s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_time_counts_overlaps_once() {
        assert_eq!(
            busy_minutes(&[
                (0, 3_600_000),
                (1_800_000, 5_400_000),
                (7_200_000, 7_800_000)
            ]),
            100
        );
    }

    #[test]
    fn the_calendar_day_gives_its_timed_events_in_ms() {
        let cal = json!({"days": {"2026-11-26": [
            {"title": "a", "start": 100, "end": 200, "all_day": false},
            {"title": "holiday", "start": 0, "end": 86400, "all_day": true}
        ]}});
        assert_eq!(busy_today(&cal, "2026-11-26"), [(100_000, 200_000)]);
    }
}
