//! A mod's private record by day (K168, K153: the health mod's store, shared with screen time): one JSON file per month
//! under the mod's data folder (`$XDG_DATA_HOME/kurashi/<mod>/history/2026-11.json`), the folder 0700 and the files 0600
//! — what a mod observes about the user stays the user's. A record is any serde type with a date; the store keeps the
//! days in memory, marks the months a change touched, and writes only those, only when the mod says so (Ma: no timer of
//! its own).

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chrono::{Datelike, Duration, Months as Month, NaiveDate};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// `$XDG_DATA_HOME/kurashi/<id>` (else `~/.local/share/kurashi/<id>`): a native mod's data folder.
pub fn data_dir(id: &str) -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        })
        .join("kurashi")
        .join(id)
}

/// `"2026-11-28"` as a date.
pub fn parse_date(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()
}

/// The days of a record, a month to a file.
pub struct Months<T> {
    dir: Option<PathBuf>,
    days: BTreeMap<NaiveDate, T>,
    dirty: BTreeSet<(i32, u32)>,
}

impl<T> Default for Months<T> {
    fn default() -> Self {
        Self {
            dir: None,
            days: BTreeMap::new(),
            dirty: BTreeSet::new(),
        }
    }
}

impl<T: Serialize + DeserializeOwned + PartialEq + Clone> Months<T> {
    /// Kept in memory only (the tests).
    pub fn memory() -> Self {
        Self::default()
    }

    /// Every month file in `dir`, each record placed on the date `date_of` reads from it. A file that does not parse is
    /// set aside as `.json.bad` with a log line; the others load.
    pub fn open(dir: PathBuf, date_of: impl Fn(&T) -> Option<NaiveDate>) -> Self {
        let mut days = BTreeMap::new();
        for path in std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
        {
            let bytes = match std::fs::read(&path) {
                Ok(b) => b,
                Err(e) => {
                    tracing::warn!(file = %path.display(), error = %e, "history file cannot be read");
                    continue;
                }
            };
            match serde_json::from_slice::<Vec<T>>(&bytes) {
                Ok(list) => days.extend(list.into_iter().filter_map(|r| Some((date_of(&r)?, r)))),
                Err(e) => {
                    tracing::warn!(file = %path.display(), error = %e, "history file does not parse; set aside");
                    let _ = std::fs::rename(&path, path.with_extension("json.bad"));
                }
            }
        }
        Self {
            dir: Some(dir),
            days,
            dirty: BTreeSet::new(),
        }
    }

    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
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

    pub fn get(&self, d: NaiveDate) -> Option<&T> {
        self.days.get(&d)
    }

    /// The days from `from` to `to`, both included, that the record has.
    pub fn range(
        &self,
        from: NaiveDate,
        to: NaiveDate,
    ) -> impl DoubleEndedIterator<Item = (&NaiveDate, &T)> {
        self.days.range(from..=to)
    }

    pub fn values(&self) -> impl DoubleEndedIterator<Item = &T> {
        self.days.values()
    }

    fn touch(&mut self, d: NaiveDate) {
        self.dirty.insert((d.year(), d.month()));
    }

    /// Puts `record` on `d`; false when it was already there as it is.
    pub fn insert(&mut self, d: NaiveDate, record: T) -> bool {
        if self.days.get(&d) == Some(&record) {
            return false;
        }
        self.days.insert(d, record);
        self.touch(d);
        true
    }

    /// Changes the record of `d` (`fresh` makes one where there is none); its month is written at the next flush only
    /// when `change` changed something. Returns what `change` returns.
    pub fn update<R>(
        &mut self,
        d: NaiveDate,
        fresh: impl FnOnce() -> T,
        change: impl FnOnce(&mut T) -> R,
    ) -> R {
        let had = self.days.contains_key(&d);
        let rec = self.days.entry(d).or_insert_with(fresh);
        let before = rec.clone();
        let out = change(rec);
        if !had || *rec != before {
            self.touch(d);
        }
        out
    }

    /// Changes every record (a forget of one part): the months whose records changed are written at the next flush.
    pub fn update_all(&mut self, mut change: impl FnMut(&mut T)) {
        let mut touched = Vec::new();
        for (d, rec) in self.days.iter_mut() {
            let before = rec.clone();
            change(rec);
            if *rec != before {
                touched.push(*d);
            }
        }
        for d in touched {
            self.touch(d);
        }
    }

    /// Drops the days before `today - keep_days` (0 keeps everything).
    pub fn retain(&mut self, keep_days: u32, today: NaiveDate) {
        if keep_days == 0 {
            return;
        }
        let cut = today - Duration::days(i64::from(keep_days));
        let keep = self.days.split_off(&cut);
        let gone = std::mem::replace(&mut self.days, keep);
        for d in gone.into_keys() {
            self.touch(d);
        }
    }

    /// Whether a change waits to be written.
    pub fn pending(&self) -> bool {
        !self.dirty.is_empty()
    }

    /// Writes the months that changed (a month left empty loses its file).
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
            let start = NaiveDate::from_ymd_opt(y, m, 1).unwrap_or_default();
            let month: Vec<&T> = self
                .days
                .range(start..start + Month::new(1))
                .map(|(_, r)| r)
                .collect();
            let file = dir.join(format!("{y:04}-{m:02}.json"));
            if month.is_empty() {
                let _ = std::fs::remove_file(&file);
            } else {
                let bytes = serde_json::to_vec(&month).map_err(io::Error::other)?;
                write_private(&file, &bytes)?;
            }
        }
        Ok(())
    }

    /// Forgets everything: the days in memory and the folder on disk.
    pub fn forget(&mut self) -> io::Result<()> {
        self.days.clear();
        self.dirty.clear();
        match self.dir.as_ref().map(std::fs::remove_dir_all) {
            Some(Err(e)) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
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
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut f = options.open(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(tmp, path)
}

/// The user's Downloads folder (`XDG_DOWNLOAD_DIR`, else `~/Downloads`) when it exists, else their home: where an
/// export the user asked for lands.
pub fn downloads() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    [
        std::env::var_os("XDG_DOWNLOAD_DIR").map(PathBuf::from),
        Some(home.join("Downloads")),
    ]
    .into_iter()
    .flatten()
    .find(|p| p.is_dir())
    .unwrap_or(home)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
    struct Rec {
        date: String,
        n: u32,
    }

    fn date_of(r: &Rec) -> Option<NaiveDate> {
        parse_date(&r.date)
    }

    fn rec(date: &str, n: u32) -> Rec {
        Rec {
            date: date.into(),
            n,
        }
    }

    #[test]
    fn months_are_written_private_only_when_changed_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history");
        let mut h: Months<Rec> = Months::open(path.clone(), date_of);
        let d = parse_date("2026-11-01").unwrap();
        assert!(h.insert(d, rec("2026-11-01", 1)));
        assert!(
            !h.insert(d, rec("2026-11-01", 1)),
            "the same record changes nothing"
        );
        h.update(
            parse_date("2026-10-31").unwrap(),
            || rec("2026-10-31", 0),
            |r| r.n += 2,
        );
        h.flush().unwrap();
        assert!(!h.pending());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&path.join("2026-11.json")), 0o600);
            assert_eq!(mode(&path), 0o700);
        }
        h.update(d, Rec::default, |r| r.n = r.n.max(1));
        assert!(!h.pending(), "a change that changes nothing marks nothing");
        let again: Months<Rec> = Months::open(path.clone(), date_of);
        assert_eq!(again.len(), 2);
        assert_eq!(again.get(parse_date("2026-10-31").unwrap()).unwrap().n, 2);
        std::fs::write(path.join("2026-09.json"), b"not json").unwrap();
        let mut bad: Months<Rec> = Months::open(path.clone(), date_of);
        assert_eq!(bad.len(), 2, "a broken month is set aside");
        assert!(path.join("2026-09.json.bad").exists());
        bad.forget().unwrap();
        assert!(!path.exists() && bad.is_empty());
    }

    #[test]
    fn retention_drops_old_days_and_their_month_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut h: Months<Rec> = Months::open(dir.path().join("h"), date_of);
        for d in ["2025-01-01", "2026-11-20", "2026-11-21"] {
            h.insert(parse_date(d).unwrap(), rec(d, 1));
        }
        h.flush().unwrap();
        h.retain(30, parse_date("2026-11-26").unwrap());
        h.flush().unwrap();
        assert_eq!(h.len(), 2);
        assert!(!dir.path().join("h/2025-01.json").exists());
        h.update_all(|r| r.n = 5);
        assert!(h.pending());
        assert!(h.values().all(|r| r.n == 5));
    }
}
