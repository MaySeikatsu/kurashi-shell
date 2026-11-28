//! What the services, the jobs and the actions share (K168): the clock, the source in use, the history, live heart
//! rate, the breathing exercise, the nudges' state and the scene. Two versions tell the services when to publish:
//! `version` for `mod.health` (the figures; changes after a sync or a setting), `live` for `mod.health.live` (live heart
//! rate, the nudges, the breath; changes up to once a second while live heart rate runs).

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use chrono::{Duration, NaiveDate};
use kurashi_mod_api::FaceHandle;
use kurashi_mod_kit::notify::Notifier;
use kurashi_mod_kit::texts::Texts;
use serde_json::Value;
use tokio::sync::{Notify, watch};

use crate::garmin::Garmin;
use crate::history::{self, History};
use crate::nudges::{Break, Memory, Scene};
use crate::settings::Cfg;
use crate::source;
use crate::time::Clock;

/// How many live beats the trace keeps (one a second).
pub const BEATS: usize = 60;
/// How many minute averages of live heart rate the break watch keeps.
pub const LIVE_MINUTES: usize = 180;
/// Live heart rate older than this reads as lost.
pub const LIVE_LOST_MS: i64 = 10_000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    /// The user switched it on (the quick tile, the action).
    pub manual: bool,
    /// Desk hours switched it on.
    pub by_hours: bool,
    /// `off`, `listening`, `on`, `lost`, `pending` (the source is not built yet).
    pub state: String,
    pub hr: u16,
    pub at_ms: i64,
    pub beats: VecDeque<u16>,
    /// Minute averages, (minute start ms, bpm), oldest first.
    pub minutes: VecDeque<(i64, u16)>,
    /// The minute being averaged: (start ms, sum, count).
    pub acc: Option<(i64, u32, u32)>,
}

impl Live {
    pub fn wanted(&self) -> bool {
        self.manual || self.by_hours
    }

    /// One beat at `ms`.
    pub fn beat(&mut self, ms: i64, hr: u16) {
        self.hr = hr;
        self.at_ms = ms;
        self.state = "on".into();
        self.beats.push_back(hr);
        while self.beats.len() > BEATS {
            self.beats.pop_front();
        }
        let minute = ms - ms.rem_euclid(60_000);
        match &mut self.acc {
            Some((m, sum, n)) if *m == minute => {
                *sum += hr as u32;
                *n += 1;
            }
            other => {
                if let Some((m, sum, n)) = other.take()
                    && n > 0
                {
                    self.minutes.push_back((m, (sum / n) as u16));
                    while self.minutes.len() > LIVE_MINUTES {
                        self.minutes.pop_front();
                    }
                }
                *other = Some((minute, hr as u32, 1));
            }
        }
    }

    pub fn stop(&mut self) {
        self.state = "off".into();
        self.beats.clear();
        self.acc = None;
    }
}

/// A breathing exercise (Tier 2): the pattern's phases in seconds (in, hold, out, hold), how many rounds, when it
/// started and the heart rate it started with.
#[derive(Clone, Debug, PartialEq)]
pub struct Breath {
    pub pattern: String,
    pub phases: [u8; 4],
    pub rounds: u32,
    pub started_ms: i64,
    pub hr_from: Option<u16>,
}

impl Breath {
    pub fn length_ms(&self) -> i64 {
        self.phases.iter().map(|&s| s as i64).sum::<i64>() * 1000 * self.rounds as i64
    }
}

/// The patterns a breath can follow: box (4-4-4-4), 4-7-8 and a slow even breath (~5.5 a minute).
pub fn pattern(name: &str) -> Option<[u8; 4]> {
    match name {
        "box" => Some([4, 4, 4, 4]),
        "478" => Some([4, 7, 8, 0]),
        "even" => Some([5, 0, 6, 0]),
        _ => None,
    }
}

#[derive(Default)]
pub struct Inner {
    pub source_id: String,
    pub demo: bool,
    pub history: History,
    /// The source's last refusal (an i18n key), `None` after a good fetch.
    pub source_error: Option<String>,
    pub last_sync_ms: i64,
    /// Days the backfill still has to fetch.
    pub backfill_left: usize,
    pub live: Live,
    pub breath: Option<Breath>,
    /// The last finished breath: heart rate before and after, and when it ended.
    pub breath_last: Option<(Option<u16>, Option<u16>, i64)>,
    pub brk: Option<Break>,
    pub brk_notice: Option<u32>,
    /// A reminder for the current break went out (it stays on the Island until answered).
    pub brk_shown: bool,
    pub walk: Option<(u32, Option<u16>)>,
    pub walk_notice: Option<u32>,
    pub winddown: Option<u16>,
    pub winddown_notice: Option<u32>,
    pub brief: Option<Value>,
    pub mem: Memory,
    pub scene: Scene,
    /// Calendar time today, (from, to) ms, as the calendar mod had it at the last look.
    pub busy: Vec<(i64, i64)>,
    /// Why the figures are hidden now: `manual`, `sharing`; `None` when they show.
    pub hidden: Option<&'static str>,
    /// The compositor says whether the screen is shared (niri); `false` where it cannot (K169).
    pub sharing_known: bool,
    /// The tab a `health.show` asked the panel to open on, and the activity it selected.
    pub view: (String, String),
    /// Garmin's key: whether one is in the keyring (`None` until asked), and the last test of the connection (when, and
    /// the refusal's i18n key or `None` for a good one).
    pub garmin_key: Option<bool>,
    pub garmin_test: Option<(i64, Option<String>)>,
}

pub struct Shared {
    pub clock: Clock,
    pub data_dir: PathBuf,
    pub state_file: PathBuf,
    pub texts: Texts,
    pub notifier: Arc<dyn Notifier>,
    pub face: Option<FaceHandle>,
    /// Garmin's Personal API (the `garmin` source).
    pub garmin: Garmin,
    /// Where an export goes instead of the user's Downloads (the tests).
    pub export_to: Option<PathBuf>,
    inner: Mutex<Inner>,
    version: watch::Sender<u64>,
    live_version: watch::Sender<u64>,
    /// Wakes the live job when live heart rate is switched.
    pub live_wake: Notify,
    /// Wakes the sync when an action asks for a fetch now.
    pub sync_wake: Notify,
}

impl Shared {
    pub fn new(
        clock: Clock,
        data_dir: PathBuf,
        state_file: PathBuf,
        texts: Texts,
        notifier: Arc<dyn Notifier>,
        face: Option<FaceHandle>,
        garmin: Garmin,
    ) -> Self {
        let mem = std::fs::read(&state_file)
            .ok()
            .and_then(|b| serde_json::from_slice::<Memory>(&b).ok())
            .unwrap_or_default();
        Self {
            clock,
            data_dir,
            state_file,
            texts,
            notifier,
            face,
            garmin,
            export_to: None,
            inner: Mutex::new(Inner {
                mem,
                live: Live {
                    state: "off".into(),
                    ..Live::default()
                },
                ..Inner::default()
            }),
            version: watch::channel(0).0,
            live_version: watch::channel(0).0,
            live_wake: Notify::new(),
            sync_wake: Notify::new(),
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().expect("health state")
    }

    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.version.subscribe()
    }

    pub fn subscribe_live(&self) -> watch::Receiver<u64> {
        self.live_version.subscribe()
    }

    /// `mod.health` changed.
    pub fn changed(&self) {
        self.version.send_modify(|v| *v += 1);
        self.live_version.send_modify(|v| *v += 1);
    }

    /// `mod.health.live` changed.
    pub fn live_changed(&self) {
        self.live_version.send_modify(|v| *v += 1);
    }

    /// The history of the source `cfg` names, opened on first use and again when the source changes (the demo's days
    /// live apart from real ones).
    fn ensure_source(&self, cfg: &Cfg) {
        let mut g = self.lock();
        if g.source_id == cfg.source {
            return;
        }
        let src = source::by_id(&cfg.source, &self.clock, &self.garmin);
        let dir = self.data_dir.join(if src.demo() {
            "history-demo"
        } else {
            "history"
        });
        g.history = History::open(dir);
        g.source_id = cfg.source.clone();
        g.demo = src.demo();
        g.source_error = None;
        g.last_sync_ms = 0;
    }

    /// Whether a fetch is due: never fetched, or `refresh` passed.
    pub fn sync_due(&self, cfg: &Cfg) -> bool {
        self.ensure_source(cfg);
        let g = self.lock();
        g.last_sync_ms == 0
            || self.clock.now_ms() - g.last_sync_ms >= cfg.refresh_min as i64 * 60_000
    }

    /// When the next fetch is due (ms).
    pub fn next_sync_ms(&self, cfg: &Cfg) -> i64 {
        self.lock().last_sync_ms + cfg.refresh_min as i64 * 60_000
    }

    /// Fetches today and yesterday (until it is complete), then as much of the backfill as the source's pace allows
    /// in one go: everything for a source with no pace (the demo), one day otherwise (the job comes back for the rest).
    pub async fn sync(&self, cfg: &Cfg) {
        self.ensure_source(cfg);
        let src = source::by_id(&cfg.source, &self.clock, &self.garmin);
        let today = self.clock.today();
        let mut error = None;
        let mut fetched = Vec::new();
        for d in [today, today - Duration::days(1)] {
            let wanted = d == today || !self.lock().history.get(d).is_some_and(|x| x.complete);
            if !wanted {
                continue;
            }
            match src.fetch(d).await {
                Ok(Some(day)) => fetched.push(day),
                Ok(None) => {}
                Err(e) => {
                    error = Some(e);
                    break;
                }
            }
        }
        if error.is_none() {
            let from = today - Duration::days(cfg.backfill_days as i64);
            let wanting = self.lock().history.wanting(from, today - Duration::days(2));
            let take = if src.pace_ms() == 0 { wanting.len() } else { 1 };
            for d in wanting.iter().take(take) {
                match src.fetch(*d).await {
                    Ok(Some(day)) => fetched.push(day),
                    Ok(None) => {}
                    Err(e) => {
                        error = Some(e);
                        break;
                    }
                }
            }
        }
        {
            let mut g = self.lock();
            for day in fetched {
                g.history.put(day);
            }
            g.history.retain(cfg.keep_days, today);
            let from = today - Duration::days(cfg.backfill_days as i64);
            g.backfill_left = g.history.wanting(from, today - Duration::days(2)).len();
            if error.is_some() {
                g.backfill_left = 0;
            }
            if src.id() == "garmin" {
                // The fetch says whether a key is there; the panel offers to add one when it is not.
                g.garmin_key = match error.as_deref() {
                    Some(crate::garmin::NO_KEY) => Some(false),
                    None => Some(true),
                    Some(_) => g.garmin_key,
                };
            }
            g.source_error = error;
            g.last_sync_ms = self.clock.now_ms();
            if let Err(e) = g.history.flush() {
                tracing::warn!(error = %e, "health history not written");
            }
        }
        self.changed();
    }

    /// The pause before the next backfill step, while days are still wanted.
    pub fn backfill_pace(&self, cfg: &Cfg) -> Option<u64> {
        let left = self.lock().backfill_left;
        let pace = source::by_id(&cfg.source, &self.clock, &self.garmin).pace_ms();
        (left > 0 && pace > 0).then_some(pace)
    }

    pub fn save_memory(&self) {
        let mem = self.lock().mem.clone();
        if let Some(dir) = self.state_file.parent() {
            let _ = history::make_private_dir(dir);
        }
        if let Ok(bytes) = serde_json::to_vec(&mem)
            && let Err(e) = history::write_private(&self.state_file, &bytes)
        {
            tracing::warn!(error = %e, "health state not written");
        }
    }

    pub fn today(&self) -> NaiveDate {
        self.clock.today()
    }

    pub fn today_str(&self) -> String {
        self.clock.today().format("%Y-%m-%d").to_string()
    }
}
