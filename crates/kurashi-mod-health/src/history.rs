//! The local history (K168, the user's choice of 2026-11-26): every day a source delivered, kept so trends, the week and
//! the patterns reach back further than one API request does. One JSON file per month under the mod's data folder
//! (`$XDG_DATA_HOME/kurashi/health/history/2026-11.json`), the folder 0700 and the files 0600: health data stays the
//! user's. The demo's days live in a folder of their own (`history-demo/`), so made-up data never mixes with real.
//! Written only after a fetch changed something, never on a timer of its own (Ma). The store is the mod kit's
//! (`kurashi_mod_kit::history`, K153: shared with screen time); what is the health mod's own is here.

use std::path::PathBuf;

use chrono::{Duration, NaiveDate};
use kurashi_mod_kit::history::Months;
pub use kurashi_mod_kit::history::{make_private_dir, write_private};

use crate::model::{Context, Day};

/// The days a source delivered, and what the mod observed on them.
pub struct History(Months<Day>);

impl Default for History {
    fn default() -> Self {
        History(Months::memory())
    }
}

pub fn parse(date: &str) -> Option<NaiveDate> {
    kurashi_mod_kit::history::parse_date(date)
}

/// `$XDG_DATA_HOME/kurashi/health` (else `~/.local/share/kurashi/health`).
pub fn default_dir() -> PathBuf {
    kurashi_mod_kit::history::data_dir("health")
}

impl History {
    /// A history kept in memory only (the tests).
    pub fn memory() -> Self {
        Self::default()
    }

    /// The history in `dir`: every month file there. A file that does not parse is set aside (`.bad`) with a log line.
    pub fn open(dir: PathBuf) -> Self {
        History(Months::open(dir, |d: &Day| parse(&d.date)))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn first(&self) -> Option<NaiveDate> {
        self.0.first()
    }

    pub fn get(&self, d: NaiveDate) -> Option<&Day> {
        self.0.get(d)
    }

    /// The days from `from` to `to`, both included, that the history has.
    pub fn range(
        &self,
        from: NaiveDate,
        to: NaiveDate,
    ) -> impl DoubleEndedIterator<Item = (&NaiveDate, &Day)> {
        self.0.range(from, to)
    }

    /// A source's record. What the mod observed itself (`context`) stays when the source has nothing for it.
    pub fn put(&mut self, mut day: Day) -> bool {
        let Some(date) = parse(&day.date) else {
            return false;
        };
        if let Some(old) = self.0.get(date) {
            day.context.meeting_min = day.context.meeting_min.or(old.context.meeting_min);
            day.context.late_use_min = day.context.late_use_min.or(old.context.late_use_min);
        }
        self.0.insert(date, day)
    }

    /// Changes what the mod observed on `d` (a day the history has no record of gets an empty one).
    pub fn observe(&mut self, d: NaiveDate, f: impl FnOnce(&mut Context)) {
        let fresh = || Day {
            date: d.format("%Y-%m-%d").to_string(),
            ..Default::default()
        };
        self.0.update(d, fresh, |day| f(&mut day.context));
    }

    /// The days from `from` to `to` that a source still owes: absent, or delivered while they were still running.
    pub fn wanting(&self, from: NaiveDate, to: NaiveDate) -> Vec<NaiveDate> {
        let mut out = Vec::new();
        let mut d = to;
        while d >= from {
            if !self.0.get(d).is_some_and(|x| x.complete && x.synced_ms > 0) {
                out.push(d);
            }
            d -= Duration::days(1);
        }
        out
    }

    /// Drops the days before `today - keep_days` (0 keeps everything).
    pub fn retain(&mut self, keep_days: u32, today: NaiveDate) {
        self.0.retain(keep_days, today);
    }

    /// Writes the months that changed.
    pub fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }

    /// Forgets everything: the days and the folder (the action "Forget all data").
    pub fn forget(&mut self) -> std::io::Result<()> {
        self.0.forget()
    }

    /// The daily figures as CSV, one row per day (the export: the data is the user's).
    pub fn csv(&self) -> String {
        let mut out = String::from(
            "date,resting_hr,steps,stress_avg,stress_max,body_battery_end,sleep_score,sleep_min,hrv_ms,hrv_status,vo2max,spo2,respiration,activities,meeting_min,late_use_min\n",
        );
        let opt = |v: Option<String>| v.unwrap_or_default();
        for d in self.0.values() {
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                d.date,
                opt(d.resting_hr.map(|v| v.to_string())),
                opt(d.steps.map(|v| v.to_string())),
                opt(d.stress_avg.map(|v| v.to_string())),
                opt(d.stress_max.map(|v| v.to_string())),
                opt(d.body_battery.last().map(|p| p.1.to_string())),
                opt(d.sleep.as_ref().map(|s| s.score.to_string())),
                opt(d.sleep.as_ref().map(|s| s.asleep().to_string())),
                opt(d.hrv.as_ref().map(|h| h.last_night.to_string())),
                opt(d.hrv.as_ref().map(|h| h.status.clone())),
                opt(d.vo2max_x10.map(|v| format!("{:.1}", v as f32 / 10.0))),
                opt(d.spo2.map(|v| v.to_string())),
                opt(d.respiration_x10.map(|v| format!("{:.1}", v as f32 / 10.0))),
                d.activities.len(),
                opt(d.context.meeting_min.map(|v| v.to_string())),
                opt(d.context.late_use_min.map(|v| v.to_string())),
            ));
        }
        out
    }

    /// Every record as JSON (the full export).
    pub fn json(&self) -> String {
        serde_json::to_string_pretty(&self.0.values().collect::<Vec<_>>()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(date: &str, complete: bool) -> Day {
        Day {
            date: date.into(),
            synced_ms: 1,
            complete,
            resting_hr: Some(52),
            ..Default::default()
        }
    }

    #[test]
    fn months_round_trip_private_and_a_context_survives_a_new_record() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history");
        let mut h = History::open(path.clone());
        assert!(h.put(day("2026-10-31", true)));
        assert!(h.put(day("2026-11-01", false)));
        h.observe(parse("2026-11-01").unwrap(), |c| c.meeting_min = Some(240));
        h.flush().unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(path.join("2026-11.json"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o700
            );
        }
        let mut again = History::open(path.clone());
        assert_eq!(again.len(), 2);
        // The source's newer record keeps what the mod observed.
        again.put(day("2026-11-01", true));
        assert_eq!(
            again
                .get(parse("2026-11-01").unwrap())
                .unwrap()
                .context
                .meeting_min,
            Some(240)
        );
        assert!(
            !again.put(again.get(parse("2026-11-01").unwrap()).unwrap().clone()),
            "the same record changes nothing"
        );
        assert_eq!(
            again.wanting(parse("2026-10-30").unwrap(), parse("2026-11-01").unwrap()),
            [parse("2026-10-30").unwrap()]
        );
        again.forget().unwrap();
        assert!(!path.exists() && again.is_empty());
    }

    #[test]
    fn retention_drops_old_days_and_the_csv_has_a_row_each() {
        let mut h = History::memory();
        for d in ["2025-01-01", "2026-11-20", "2026-11-21"] {
            h.put(day(d, true));
        }
        h.retain(30, parse("2026-11-26").unwrap());
        assert_eq!(h.len(), 2);
        assert_eq!(h.csv().lines().count(), 3);
    }
}
