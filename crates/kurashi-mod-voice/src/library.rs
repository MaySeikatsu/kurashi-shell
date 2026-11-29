//! The voice memos (docs/ux/voice.md "The recorder"): a WAV and a sidecar per recording in
//! `$XDG_DATA_HOME/kurashi/voice/recordings` — the folder 0700, every file 0600. The sidecar holds the title, the date,
//! the duration, the waveform's bars and the transcript. A WAV without a sidecar (a recording cut short by a crash) is
//! taken in again with its header repaired.

use std::path::{Path, PathBuf};

use chrono::{Local, TimeZone};
use kurashi_mod_kit::history::{make_private_dir, write_private};
use serde_json::{Value, json};

use crate::audio::{self, PEAKS};

#[derive(Debug, Clone, PartialEq)]
pub struct Recording {
    pub id: String,
    /// Empty until the user names it: the views show the date and time.
    pub title: String,
    pub created_ms: i64,
    pub duration_ms: u64,
    pub peaks: Vec<u8>,
    pub transcript: String,
    pub bytes: u64,
}

impl Recording {
    fn to_json(&self) -> Value {
        json!({
            "id": self.id, "title": self.title, "created_ms": self.created_ms, "duration_ms": self.duration_ms,
            "peaks": self.peaks, "transcript": self.transcript,
        })
    }

    fn from_json(v: &Value, bytes: u64) -> Option<Self> {
        Some(Self {
            id: v["id"].as_str()?.to_string(),
            title: v["title"].as_str().unwrap_or_default().to_string(),
            created_ms: v["created_ms"].as_i64().unwrap_or(0),
            duration_ms: v["duration_ms"].as_u64().unwrap_or(0),
            peaks: v["peaks"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|p| p.as_u64().map(|p| p.min(100) as u8))
                        .collect()
                })
                .unwrap_or_default(),
            transcript: v["transcript"].as_str().unwrap_or_default().to_string(),
            bytes,
        })
    }
}

pub struct Library {
    dir: PathBuf,
    pub list: Vec<Recording>,
}

/// A safe id: what this mod makes (`20261129-143012`, `-2` on a clash), never a path.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

impl Library {
    pub fn open(dir: PathBuf) -> Self {
        let mut lib = Self {
            dir,
            list: Vec::new(),
        };
        lib.load();
        lib
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn load(&mut self) {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return;
        };
        let mut list = Vec::new();
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "wav") {
                continue;
            }
            let Some(id) = p.file_stem().and_then(|s| s.to_str()).map(str::to_string) else {
                continue;
            };
            if !valid_id(&id) {
                continue;
            }
            let bytes = crate::models::size(&p);
            let meta = std::fs::read_to_string(self.meta(&id))
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .and_then(|v| Recording::from_json(&v, bytes));
            let rec = match meta {
                Some(r) => r,
                None => match self.recover(&id, &p) {
                    Some(r) => r,
                    None => continue,
                },
            };
            list.push(rec);
        }
        list.sort_by(|a, b| b.created_ms.cmp(&a.created_ms).then(b.id.cmp(&a.id)));
        self.list = list;
    }

    /// A WAV left without its sidecar: the header repaired, the waveform and length read, the file's time as its date.
    fn recover(&self, id: &str, wav: &Path) -> Option<Recording> {
        let _ = audio::repair(wav);
        let pcm = audio::read_wav_file(wav)?;
        let created_ms = std::fs::metadata(wav)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis() as i64);
        let rec = Recording {
            id: id.into(),
            title: String::new(),
            created_ms,
            duration_ms: audio::ms_of(pcm.len()),
            peaks: audio::bars(&audio::raw_peaks(&pcm), PEAKS),
            transcript: String::new(),
            bytes: crate::models::size(wav),
        };
        let _ = self.save(&rec);
        Some(rec)
    }

    pub fn wav(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.wav"))
    }

    fn meta(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    /// The folder, private, made when the first recording starts.
    pub fn ensure_dir(&self) -> std::io::Result<()> {
        make_private_dir(&self.dir)
    }

    /// A fresh id for a recording started at `now_ms` (local time).
    pub fn new_id(&self, now_ms: i64) -> String {
        let base = Local.timestamp_millis_opt(now_ms).single().map_or_else(
            || "recording".into(),
            |t| t.format("%Y%m%d-%H%M%S").to_string(),
        );
        let mut id = base.clone();
        let mut n = 2;
        while self.wav(&id).exists() || self.list.iter().any(|r| r.id == id) {
            id = format!("{base}-{n}");
            n += 1;
        }
        id
    }

    pub fn get(&self, id: &str) -> Option<&Recording> {
        self.list.iter().find(|r| r.id == id)
    }

    pub fn save(&self, rec: &Recording) -> std::io::Result<()> {
        write_private(&self.meta(&rec.id), rec.to_json().to_string().as_bytes())
    }

    /// A finished recording, newest first.
    pub fn add(&mut self, mut rec: Recording) -> std::io::Result<()> {
        rec.bytes = crate::models::size(&self.wav(&rec.id));
        self.save(&rec)?;
        self.list.retain(|r| r.id != rec.id);
        let at = self
            .list
            .iter()
            .position(|r| r.created_ms <= rec.created_ms)
            .unwrap_or(self.list.len());
        self.list.insert(at, rec);
        Ok(())
    }

    fn change(&mut self, id: &str, f: impl FnOnce(&mut Recording)) -> Option<Recording> {
        let r = self.list.iter_mut().find(|r| r.id == id)?;
        f(r);
        let r = r.clone();
        self.save(&r).ok()?;
        Some(r)
    }

    pub fn rename(&mut self, id: &str, title: &str) -> Option<Recording> {
        let t: String = title.trim().chars().take(120).collect();
        self.change(id, |r| r.title = t)
    }

    pub fn set_transcript(&mut self, id: &str, text: &str) -> Option<Recording> {
        self.change(id, |r| r.transcript = text.trim().to_string())
    }

    /// Keeps `[start_ms, end_ms)` of the recording; its waveform and length follow. The transcript is dropped (it
    /// speaks for audio that may be gone).
    pub fn trim(
        &mut self,
        id: &str,
        start_ms: u64,
        end_ms: u64,
    ) -> Result<Recording, &'static str> {
        let path = self.wav(id);
        let pcm = audio::read_wav_file(&path).ok_or("mod-voice.error.recording_gone")?;
        let a = audio::samples_of(start_ms).min(pcm.len());
        let b = audio::samples_of(end_ms).min(pcm.len());
        if b <= a + audio::samples_of(200) {
            return Err("mod-voice.error.trim_short");
        }
        let kept = &pcm[a..b];
        let mut w = audio::WavWriter::create(&path.with_extension("trim"))
            .map_err(|_| "mod-voice.error.disk")?;
        w.write(kept).map_err(|_| "mod-voice.error.disk")?;
        w.finish().map_err(|_| "mod-voice.error.disk")?;
        std::fs::rename(path.with_extension("trim"), &path).map_err(|_| "mod-voice.error.disk")?;
        let peaks = audio::bars(&audio::raw_peaks(kept), PEAKS);
        let dur = audio::ms_of(kept.len());
        let bytes = crate::models::size(&path);
        self.change(id, |r| {
            r.duration_ms = dur;
            r.peaks = peaks;
            r.transcript.clear();
            r.bytes = bytes;
        })
        .ok_or("mod-voice.error.disk")
    }

    pub fn delete(&mut self, id: &str) -> bool {
        let had = self.list.iter().any(|r| r.id == id);
        let _ = std::fs::remove_file(self.wav(id));
        let _ = std::fs::remove_file(self.meta(id));
        self.list.retain(|r| r.id != id);
        had
    }

    /// Recordings older than `keep_days` go (0 keeps them all); the ids removed.
    pub fn retain(&mut self, keep_days: u64, now_ms: i64) -> Vec<String> {
        if keep_days == 0 {
            return Vec::new();
        }
        let cut = now_ms - (keep_days as i64) * 86_400_000;
        let old: Vec<String> = self
            .list
            .iter()
            .filter(|r| r.created_ms < cut)
            .map(|r| r.id.clone())
            .collect();
        for id in &old {
            self.delete(id);
        }
        old
    }

    pub fn total_bytes(&self) -> u64 {
        self.list.iter().map(|r| r.bytes).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn record(lib: &mut Library, id: &str, ms: u64, created: i64) {
        lib.ensure_dir().unwrap();
        let mut w = audio::WavWriter::create(&lib.wav(id)).unwrap();
        w.write(&vec![4000i16; audio::samples_of(ms)]).unwrap();
        w.finish().unwrap();
        lib.add(Recording {
            id: id.into(),
            title: String::new(),
            created_ms: created,
            duration_ms: ms,
            peaks: vec![50; PEAKS],
            transcript: String::new(),
            bytes: 0,
        })
        .unwrap();
    }

    #[test]
    fn a_library_is_private_and_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("recordings");
        let mut lib = Library::open(root.clone());
        record(&mut lib, "a", 1000, 1);
        record(&mut lib, "b", 2000, 2);
        assert_eq!(
            std::fs::metadata(&root).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(
            std::fs::metadata(lib.wav("a"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        assert_eq!(
            std::fs::metadata(root.join("a.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        lib.rename("a", "  Groceries  ").unwrap();
        lib.set_transcript("a", "milk, eggs").unwrap();
        let again = Library::open(root);
        assert_eq!(
            again.list.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            vec!["b", "a"]
        );
        let a = again.get("a").unwrap();
        assert_eq!(
            (a.title.as_str(), a.transcript.as_str(), a.duration_ms),
            ("Groceries", "milk, eggs", 1000)
        );
        assert!(a.bytes > 0);
    }

    #[test]
    fn trim_delete_retain() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::open(dir.path().join("r"));
        record(&mut lib, "a", 3000, 1_000);
        lib.set_transcript("a", "x").unwrap();
        let r = lib.trim("a", 500, 2000).unwrap();
        assert_eq!(r.duration_ms, 1500);
        assert!(r.transcript.is_empty());
        assert_eq!(
            audio::read_wav_file(&lib.wav("a")).unwrap().len(),
            audio::samples_of(1500)
        );
        assert_eq!(lib.trim("a", 0, 100), Err("mod-voice.error.trim_short"));
        record(&mut lib, "old", 500, 0);
        record(&mut lib, "new", 500, 10 * 86_400_000);
        assert_eq!(
            lib.retain(5, 10 * 86_400_000),
            vec!["a".to_string(), "old".to_string()]
        );
        assert!(!lib.wav("old").exists());
        assert!(lib.delete("new"));
        assert!(lib.list.is_empty());
    }

    #[test]
    fn an_orphan_wav_is_taken_in() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("r");
        let lib = Library::open(root.clone());
        lib.ensure_dir().unwrap();
        let mut w = audio::WavWriter::create(&lib.wav("crash")).unwrap();
        w.write(&vec![9000i16; audio::samples_of(700)]).unwrap();
        // No finish: the header says 0, as after a crash.
        drop(w);
        let lib = Library::open(root);
        let r = lib.get("crash").unwrap();
        assert_eq!(r.duration_ms, 700);
        assert_eq!(r.peaks.len(), PEAKS);
        assert!(valid_id("20261129-101010-2") && !valid_id("../x") && !valid_id(""));
    }
}
