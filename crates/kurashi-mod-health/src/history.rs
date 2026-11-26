//! The local history (K168, the user's choice of 2026-11-26): every day a source delivered, kept so trends, the week and
//! the patterns reach back further than one API request does. One JSON file per month under the mod's data folder
//! (`$XDG_DATA_HOME/kurashi/health/history/2026-11.json`), the folder 0700 and the files 0600: health data stays the
//! user's. The demo's days live in a folder of their own (`history-demo/`), so made-up data never mixes with real.
//! Written only after a fetch changed something, never on a timer of its own (Ma).

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chrono::{Datelike, Duration, NaiveDate};

use crate::model::{Context, Day};

#[derive(Default)]
pub struct History {
    dir: Option<PathBuf>,
    days: BTreeMap<NaiveDate, Day>,
    dirty: BTreeSet<(i32, u32)>,
}

pub fn parse(date: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()
}

/// `$XDG_DATA_HOME/kurashi/health` (else `~/.local/share/kurashi/health`).
pub fn default_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    base.join("kurashi").join("health")
}

impl History {
    /// A history kept in memory only (the tests).
    pub fn memory() -> Self {
        Self::default()
    }

    /// The history in `dir`: every month file there. A file that does not parse is set aside (`.bad`) with a log line.
    pub fn open(dir: PathBuf) -> Self {
        let mut days = BTreeMap::new();
        if let Ok(list) = std::fs::read_dir(&dir) {
            for entry in list.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("json") {
                    continue;
                }
                match std::fs::read(&path).map(|b| serde_json::from_slice::<Vec<Day>>(&b)) {
                    Ok(Ok(list)) => {
                        for d in list {
                            if let Some(date) = parse(&d.date) {
                                days.insert(date, d);
                            }
                        }
                    }
                    Ok(Err(e)) => {
                        tracing::warn!(file = %path.display(), error = %e, "health history file does not parse; set aside");
                        let _ = std::fs::rename(&path, path.with_extension("json.bad"));
                    }
                    Err(e) => {
                        tracing::warn!(file = %path.display(), error = %e, "health history file cannot be read")
                    }
                }
            }
        }
        Self {
            dir: Some(dir),
            days,
            dirty: BTreeSet::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.days.len()
    }

    pub fn is_empty(&self) -> bool {
        self.days.is_empty()
    }

    pub fn first(&self) -> Option<NaiveDate> {
        self.days.keys().next().copied()
    }

    pub fn get(&self, d: NaiveDate) -> Option<&Day> {
        self.days.get(&d)
    }

    /// The days from `from` to `to`, both included, that the history has.
    pub fn range(
        &self,
        from: NaiveDate,
        to: NaiveDate,
    ) -> impl DoubleEndedIterator<Item = (&NaiveDate, &Day)> {
        self.days.range(from..=to)
    }

    /// A source's record. What the mod observed itself (`context`) stays when the source has nothing for it.
    pub fn put(&mut self, mut day: Day) -> bool {
        let Some(date) = parse(&day.date) else {
            return false;
        };
        if let Some(old) = self.days.get(&date) {
            day.context.meeting_min = day.context.meeting_min.or(old.context.meeting_min);
            day.context.late_use_min = day.context.late_use_min.or(old.context.late_use_min);
            if *old == day {
                return false;
            }
        }
        self.days.insert(date, day);
        self.dirty.insert((date.year(), date.month()));
        true
    }

    /// Changes what the mod observed on `d` (a day the history has no record of gets an empty one).
    pub fn observe(&mut self, d: NaiveDate, f: impl FnOnce(&mut Context)) {
        let day = self.days.entry(d).or_insert_with(|| Day {
            date: d.format("%Y-%m-%d").to_string(),
            ..Default::default()
        });
        let before = day.context.clone();
        f(&mut day.context);
        if day.context != before {
            self.dirty.insert((d.year(), d.month()));
        }
    }

    /// The days from `from` to `to` that a source still owes: absent, or delivered while they were still running.
    pub fn wanting(&self, from: NaiveDate, to: NaiveDate) -> Vec<NaiveDate> {
        let mut out = Vec::new();
        let mut d = to;
        while d >= from {
            if !self
                .days
                .get(&d)
                .is_some_and(|x| x.complete && x.synced_ms > 0)
            {
                out.push(d);
            }
            d -= Duration::days(1);
        }
        out
    }

    /// Drops the days before `today - keep_days` (0 keeps everything).
    pub fn retain(&mut self, keep_days: u32, today: NaiveDate) {
        if keep_days == 0 {
            return;
        }
        let cut = today - Duration::days(keep_days as i64);
        let gone: Vec<NaiveDate> = self.days.range(..cut).map(|(d, _)| *d).collect();
        for d in gone {
            self.days.remove(&d);
            self.dirty.insert((d.year(), d.month()));
        }
    }

    /// Writes the months that changed.
    pub fn flush(&mut self) -> io::Result<()> {
        let Some(dir) = self.dir.clone() else {
            self.dirty.clear();
            return Ok(());
        };
        if self.dirty.is_empty() {
            return Ok(());
        }
        make_private_dir(&dir)?;
        for (y, m) in std::mem::take(&mut self.dirty) {
            let from = NaiveDate::from_ymd_opt(y, m, 1).unwrap_or_default();
            let to = from + chrono::Months::new(1);
            let list: Vec<&Day> = self.days.range(from..to).map(|(_, d)| d).collect();
            let path = dir.join(format!("{y:04}-{m:02}.json"));
            if list.is_empty() {
                let _ = std::fs::remove_file(&path);
                continue;
            }
            write_private(&path, &serde_json::to_vec(&list).map_err(io::Error::other)?)?;
        }
        Ok(())
    }

    /// Forgets everything: the days and the folder (the action "Forget all data").
    pub fn forget(&mut self) -> io::Result<()> {
        self.days.clear();
        self.dirty.clear();
        if let Some(dir) = &self.dir {
            match std::fs::remove_dir_all(dir) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        Ok(())
    }

    /// The daily figures as CSV, one row per day (the export: the data is the user's).
    pub fn csv(&self) -> String {
        let mut out = String::from(
            "date,resting_hr,steps,stress_avg,stress_max,body_battery_end,sleep_score,sleep_min,hrv_ms,hrv_status,vo2max,spo2,respiration,activities,meeting_min,late_use_min\n",
        );
        let opt = |v: Option<String>| v.unwrap_or_default();
        for d in self.days.values() {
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
        serde_json::to_string_pretty(&self.days.values().collect::<Vec<_>>()).unwrap_or_default()
    }
}

/// A folder only the user can open.
pub fn make_private_dir(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Writes `bytes` to `path` atomically (a temporary file, then a rename), readable by the user only.
pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    {
        let mut f = std::fs::OpenOptions::new();
        f.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            f.mode(0o600);
        }
        let mut f = f.open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(tmp, path)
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
