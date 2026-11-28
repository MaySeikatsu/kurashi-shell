//! The mod's state, shared by its job (which counts), its document's service (which shows) and its actions: the
//! history, the counter, the scene, what is hidden or paused, the reminders. One lock; nothing in it waits.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use chrono::NaiveDate;
use kurashi_mod_kit::history::{Months, make_private_dir, parse_date, write_private};
use kurashi_mod_kit::notify::Notifier;
use kurashi_mod_kit::texts::Texts;
use serde_json::{Value, json};
use tokio::sync::{Notify, watch};

use crate::clock::Clock;
use crate::count::{Counter, Credit, Marks, Scene};
use crate::model::Day;
use crate::settings::Cfg;

/// While counting, the history is written at most this often (and whenever a stretch of use ends).
pub const SAVE_EVERY_MS: i64 = 5 * 60_000;
/// "15 more minutes" on a limit's reminder.
pub const MORE_MS: u64 = 15 * 60_000;
/// The daily limit's key among the limits said.
pub const DAY_KEY: &str = "*day";

/// What the views were asked to show (an action opened the panel on a tab).
#[derive(Clone, Debug, Default)]
pub struct View {
    pub tab: String,
    pub date: Option<String>,
    pub seq: u64,
}

pub struct State {
    pub history: Months<Day>,
    pub counter: Counter,
    pub scene: Scene,
    /// The idle policy's first timeout (ms), taken back when the session goes idle on its own.
    pub idle_back_ms: u64,
    /// The idle policy can tell use from absence (`svc.idle.enabled`, no `reason`).
    pub idle_known: bool,
    /// `svc.workspaces` answers (the apps can be told).
    pub apps_known: bool,
    pub sharing: Option<bool>,
    /// `manual` (the user hid the names) or `sharing` (K169).
    pub hidden: Option<&'static str>,
    pub paused: bool,
    pub last_save_ms: i64,
    /// The reason key when the history could not be written.
    pub history_error: Option<String>,
    /// A limit's key → the ms of use after which it is said again ("15 more minutes").
    pub more: std::collections::BTreeMap<String, u64>,
    /// Notification id → the limit it said.
    pub notices: std::collections::BTreeMap<u32, String>,
    pub view: View,
    pub boot_ms: Option<i64>,
    pub session_ms: Option<i64>,
}

pub struct Shared {
    pub clock: Clock,
    pub texts: Texts,
    pub notifier: Arc<dyn Notifier>,
    /// The small state file (`paused`, `hidden` by hand) that outlives a restart.
    state_file: PathBuf,
    pub export_to: Option<PathBuf>,
    state: Mutex<State>,
    version: watch::Sender<u64>,
    /// An action changed the scene (pause): the job steps at once.
    pub nudge: Notify,
}

fn date_str(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

impl Shared {
    pub fn new(
        clock: Clock,
        history: Months<Day>,
        state_file: PathBuf,
        texts: Texts,
        notifier: Arc<dyn Notifier>,
        uptime: (Option<i64>, Option<i64>),
    ) -> Self {
        let kept: Value = std::fs::read(&state_file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(Value::Null);
        let state = State {
            history,
            counter: Counter::default(),
            scene: Scene::default(),
            idle_back_ms: 0,
            idle_known: true,
            apps_known: true,
            sharing: None,
            hidden: (kept["hidden"] == true).then_some("manual"),
            paused: kept["paused"] == true,
            last_save_ms: 0,
            history_error: None,
            more: Default::default(),
            notices: Default::default(),
            view: View {
                tab: "day".into(),
                ..View::default()
            },
            boot_ms: uptime.0,
            session_ms: uptime.1,
        };
        Shared {
            clock,
            texts,
            notifier,
            state_file,
            export_to: None,
            state: Mutex::new(state),
            version: watch::channel(0).0,
            nudge: Notify::new(),
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.version.subscribe()
    }

    /// Something a view shows changed.
    pub fn changed(&self) {
        self.version.send_modify(|v| *v += 1);
    }

    /// Writes `paused` and the manual hide (the only state besides the history).
    pub fn keep_state(&self) {
        let (paused, manual) = {
            let g = self.lock();
            (g.paused, g.hidden == Some("manual"))
        };
        let bytes =
            serde_json::to_vec(&json!({"paused": paused, "hidden": manual})).unwrap_or_default();
        if let Some(dir) = self.state_file.parent() {
            let _ = make_private_dir(dir);
        }
        if let Err(e) = write_private(&self.state_file, &bytes) {
            tracing::warn!(error = %e, "screen time state not written");
        }
    }

    /// One step of the counter with the scene in `g`, its credits put in the history.
    pub fn step(&self, g: &mut State) {
        let mut credits = Vec::new();
        let scene = g.scene.clone();
        let back = g.idle_back_ms;
        let marks = g.counter.step(&self.clock, &scene, back, &mut credits);
        self.apply(g, &credits, &marks);
    }

    fn apply(&self, g: &mut State, credits: &[Credit], marks: &Marks) {
        let fresh = |d: NaiveDate| move || Day::new(&date_str(d));
        if let Some(at) = marks.unlock_at {
            let d = self.clock.date_of(at);
            g.history.update(d, fresh(d), |day| day.unlocks += 1);
        }
        if let Some(at) = marks.pickup_at {
            let d = self.clock.date_of(at);
            g.history.update(d, fresh(d), |day| day.pickups += 1);
        }
        for c in credits.iter().filter(|c| c.back) {
            // Back from the end, hour by hour.
            let (mut end, mut left) = (c.end_ms, c.ms as i64);
            while left > 0 {
                let from = self.clock.hour_start(end - 1).max(end - left);
                let (d, hour) = (self.clock.date_of(end - 1), self.clock.hour_of(end - 1));
                let ms = (end - from) as u64;
                g.history.update(d, fresh(d), |day| {
                    day.take(&c.owner, c.awake, hour, ms, end)
                });
                left -= end - from;
                end = from;
            }
        }
        for c in credits.iter().filter(|c| !c.back) {
            // Split at the local hours (and so the days) the piece crosses.
            let mut start = c.end_ms - c.ms as i64;
            while start < c.end_ms {
                let end = self.clock.next_hour(start).min(c.end_ms);
                let d = self.clock.date_of(start);
                let hour = self.clock.hour_of(start);
                let session = g.counter.session_ms;
                g.history.update(d, fresh(d), |day| {
                    // A session that crossed midnight is the new day's first pickup.
                    if day.first_ms.is_none() && day.pickups == 0 {
                        day.pickups = 1;
                    }
                    day.add(&c.owner, c.awake, hour, (end - start) as u64, end);
                    day.longest_ms = day.longest_ms.max(session);
                });
                start = end;
            }
        }
    }

    /// The day `d` as the history has it, with the stretch being counted added up to now (the views' "today").
    pub fn day_now(&self, g: &State, d: NaiveDate) -> Day {
        let mut day = g
            .history
            .get(d)
            .cloned()
            .unwrap_or_else(|| Day::new(&date_str(d)));
        if let Some((owner, since)) = g.counter.open() {
            let now = self.clock.now_ms();
            let mut start = since.max(self.clock.midnight(d));
            while start < now && self.clock.date_of(start) == d {
                let end = self.clock.next_hour(start).min(now);
                day.add(
                    owner,
                    g.scene.awake,
                    self.clock.hour_of(start),
                    (end - start) as u64,
                    end,
                );
                start = end;
            }
        }
        day
    }

    /// Writes the history when it changed, and keeps it to `keep_days`.
    pub fn save(&self, g: &mut State, cfg: &Cfg) {
        g.history.retain(cfg.keep_days, self.clock.today());
        if !g.history.pending() {
            return;
        }
        g.last_save_ms = self.clock.now_ms();
        match g.history.flush() {
            Ok(()) => g.history_error = None,
            Err(e) => {
                tracing::warn!(error = %e, "screen time history not written");
                g.history_error = Some("mod-screentime.error.history".into());
            }
        }
    }

    pub fn today(&self) -> NaiveDate {
        self.clock.today()
    }

    pub fn parse(&self, date: &str) -> Option<NaiveDate> {
        parse_date(date)
    }
}
