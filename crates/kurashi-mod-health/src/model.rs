//! What a source delivers and the history keeps: one record per local day (K168). A day carries the figures of that day
//! (its stress, body battery, heart rate and steps as 15-minute series), the night that ended that morning (sleep, HRV),
//! the activities that started that day, and what the shell itself saw that day (meeting time, late use of the PC).
//! Times are epoch milliseconds; a series' point is (minute of the local day, value).

use serde::{Deserialize, Serialize};

/// One point of a day series: the minute of the local day (0..1440) it starts, and its value.
pub type Point = (u16, u16);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Day {
    /// `YYYY-MM-DD`, the local date.
    pub date: String,
    /// When the source delivered this record (ms). A day still running is delivered again later.
    pub synced_ms: i64,
    /// The data the record covers runs up to here (ms): the watch's last sync for today, the day's end for a past day.
    pub until_ms: i64,
    /// A past day the source delivered after it ended: it will not change any more.
    pub complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resting_hr: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hr_max: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps_goal: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stress_avg: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stress_max: Option<u16>,
    /// Stress (0–100), 15-minute averages; a minute the watch did not rate (activity, off the wrist) is left out.
    #[serde(default)]
    pub stress: Vec<Point>,
    /// Body Battery (0–100) at each quarter hour.
    #[serde(default)]
    pub body_battery: Vec<Point>,
    /// Heart rate (bpm), 15-minute averages.
    #[serde(default)]
    pub hr: Vec<Point>,
    /// Cumulative steps at each quarter hour.
    #[serde(default)]
    pub steps_series: Vec<(u16, u32)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spo2: Option<u16>,
    /// Breaths per minute, tenths (`142` = 14.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub respiration_x10: Option<u16>,
    /// The night that ended this morning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sleep: Option<Sleep>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hrv: Option<Hrv>,
    /// VO2 max, tenths (`512` = 51.2), as the watch last estimated it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vo2max_x10: Option<u16>,
    /// The watch's word for the training load (`productive`, `maintaining`, `recovery`, `unproductive`, `detraining`,
    /// `peaking`, `overreaching`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub training_status: Option<String>,
    /// Hours of recovery the watch asked for after the day's last activity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_h: Option<u16>,
    #[serde(default)]
    pub activities: Vec<Activity>,
    /// What the shell saw that day (kept by the mod, never by the source).
    #[serde(default)]
    pub context: Context,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sleep {
    pub start_ms: i64,
    pub end_ms: i64,
    /// Garmin's sleep score, 0–100.
    pub score: u16,
    pub stages: Vec<Stage>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stage {
    /// `deep`, `light`, `rem` or `awake`.
    pub kind: String,
    pub from_ms: i64,
    pub to_ms: i64,
}

impl Sleep {
    pub fn minutes(&self) -> u32 {
        (((self.end_ms - self.start_ms) / 60_000).max(0)) as u32
    }

    /// Minutes asleep in `kind`.
    pub fn in_stage(&self, kind: &str) -> u32 {
        self.stages
            .iter()
            .filter(|s| s.kind == kind)
            .map(|s| ((s.to_ms - s.from_ms) / 60_000).max(0) as u32)
            .sum()
    }

    /// Minutes asleep: the night without its awake stretches.
    pub fn asleep(&self) -> u32 {
        self.minutes().saturating_sub(self.in_stage("awake"))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Hrv {
    /// Average of last night (ms).
    pub last_night: u16,
    /// Seven-night average (ms).
    pub week_avg: u16,
    /// The user's usual range (ms).
    pub low: u16,
    pub high: u16,
    /// `balanced`, `unbalanced`, `low` or `poor`.
    pub status: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Activity {
    pub id: String,
    /// `run`, `walk`, `ride`, `strength`, `yoga`.
    pub kind: String,
    pub start_ms: i64,
    pub duration_s: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance_m: Option<u32>,
    pub avg_hr: u16,
    pub max_hr: u16,
    pub calories: u16,
    /// Aerobic training effect, tenths (`32` = 3.2).
    pub effect_x10: u16,
    /// The route, normalised to the unit square (north up), at most ~120 points; empty indoors.
    #[serde(default)]
    pub route: Vec<[f32; 2]>,
    /// Heart rate along the activity, evenly spaced (at most 120 values).
    #[serde(default)]
    pub hr: Vec<u16>,
    /// Kilometre splits: seconds per km and average HR of each.
    #[serde(default)]
    pub splits: Vec<Split>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Split {
    pub pace_s: u16,
    pub hr: u16,
}

/// What the shell saw on a day, for the patterns (K168): minutes in calendar events, and minutes the session was in use
/// after 23:30 that evening. `None` = not observed (the mod was off, or the calendar mod was), never zero by default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Context {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meeting_min: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub late_use_min: Option<u16>,
}

impl Day {
    /// The last value of a day series, and the minute it is from.
    pub fn last(series: &[Point]) -> Option<Point> {
        series.last().copied()
    }
}
