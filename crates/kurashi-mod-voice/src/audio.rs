//! Audio as the mod handles it: 16 kHz mono signed 16-bit PCM (whisper's rate, and enough for a voice memo), a WAV
//! around it, the level a view draws, the peaks a waveform draws, and the silence that ends a turn.

use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// The rate everything is captured, kept and recognised at.
pub const RATE: u32 = 16_000;
/// Samples per level report: 1/15 s, the rate the views get a level at while the microphone is live.
pub const LEVEL_SAMPLES: usize = (RATE / 15) as usize;
/// Samples per raw peak of a recording (0.1 s); the sidecar keeps [`PEAKS`] of them, merged.
pub const PEAK_SAMPLES: usize = (RATE / 10) as usize;
/// The waveform's bars in a recording's sidecar.
pub const PEAKS: usize = 64;
const HEADER: usize = 44;

/// Milliseconds of `samples` at [`RATE`].
pub fn ms_of(samples: usize) -> u64 {
    samples as u64 * 1000 / u64::from(RATE)
}

/// Samples of `ms` at [`RATE`].
pub fn samples_of(ms: u64) -> usize {
    usize::try_from(ms * u64::from(RATE) / 1000).unwrap_or(usize::MAX)
}

/// Little-endian bytes into samples (a trailing odd byte is dropped).
pub fn samples(bytes: &[u8]) -> Vec<i16> {
    bytes
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect()
}

pub fn bytes(samples: &[i16]) -> Vec<u8> {
    samples.iter().flat_map(|s| s.to_le_bytes()).collect()
}

/// The level of a block, 0..1: its RMS on a log scale from -60 dBFS (0) to -6 dBFS (1), so a voice at a normal distance
/// fills most of it and the room's hum stays near the floor.
pub fn level(block: &[i16]) -> f32 {
    if block.is_empty() {
        return 0.0;
    }
    let sum: f64 = block.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    let rms = (sum / block.len() as f64).sqrt() / 32768.0;
    if rms <= 0.0 {
        return 0.0;
    }
    let db = 20.0 * rms.log10();
    ((db + 60.0) / 54.0).clamp(0.0, 1.0) as f32
}

/// The peak of a block, 0..1 (a waveform's bar).
pub fn peak(block: &[i16]) -> f32 {
    block
        .iter()
        .map(|&s| (i32::from(s)).unsigned_abs())
        .max()
        .map_or(0.0, |p| (p as f32 / 32768.0).min(1.0))
}

/// `raw` peaks merged into `n` bars (each the largest it covers), as whole percent.
pub fn bars(raw: &[f32], n: usize) -> Vec<u8> {
    if raw.is_empty() || n == 0 {
        return Vec::new();
    }
    (0..n)
        .map(|i| {
            let a = i * raw.len() / n;
            let b = ((i + 1) * raw.len() / n).max(a + 1).min(raw.len());
            let p = raw[a..b].iter().copied().fold(0.0f32, f32::max);
            // A square root lifts the quiet parts, as Voice Memos draws them.
            (p.sqrt() * 100.0).round().clamp(0.0, 100.0) as u8
        })
        .collect()
}

/// The raw peaks of a whole signal (one per [`PEAK_SAMPLES`]).
pub fn raw_peaks(pcm: &[i16]) -> Vec<f32> {
    pcm.chunks(PEAK_SAMPLES).map(peak).collect()
}

/// Speech and the silence after it, from the level of each block (Win+H's "stops after a pause"): a turn that heard
/// speech ends after `after_ms` of quiet.
#[derive(Debug, Clone, Default)]
pub struct Silence {
    spoke_ms: u64,
    quiet_ms: u64,
}

/// The level above which a block counts as speech.
pub const SPEECH: f32 = 0.42;

impl Silence {
    /// One block of `ms` at `level`; true when the turn should end.
    pub fn block(&mut self, level: f32, ms: u64, after_ms: u64) -> bool {
        if level >= SPEECH {
            self.spoke_ms += ms;
            self.quiet_ms = 0;
        } else {
            self.quiet_ms += ms;
        }
        after_ms > 0 && self.heard() && self.quiet_ms >= after_ms
    }

    /// Whether anything like speech was heard (a quarter second of it).
    pub fn heard(&self) -> bool {
        self.spoke_ms >= 250
    }
}

fn header(data_len: u32) -> [u8; HEADER] {
    let mut h = [0u8; HEADER];
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&(36 + data_len).to_le_bytes());
    h[8..12].copy_from_slice(b"WAVE");
    h[12..16].copy_from_slice(b"fmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM
    h[22..24].copy_from_slice(&1u16.to_le_bytes()); // mono
    h[24..28].copy_from_slice(&RATE.to_le_bytes());
    h[28..32].copy_from_slice(&(RATE * 2).to_le_bytes());
    h[32..34].copy_from_slice(&2u16.to_le_bytes());
    h[34..36].copy_from_slice(&16u16.to_le_bytes());
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&data_len.to_le_bytes());
    h
}

/// A whole WAV of `pcm`.
pub fn wav(pcm: &[i16]) -> Vec<u8> {
    let data = bytes(pcm);
    let mut out = header(u32::try_from(data.len()).unwrap_or(u32::MAX)).to_vec();
    out.extend_from_slice(&data);
    out
}

/// The samples of a WAV this mod wrote (or any 16-bit mono PCM WAV): the `data` chunk found by walking the chunks.
pub fn read_wav(bytes: &[u8]) -> Option<Vec<i16>> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let len = u32::from_le_bytes([bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]])
            as usize;
        let body = at + 8;
        if id == b"data" {
            let end = body.saturating_add(len).min(bytes.len());
            return Some(samples(&bytes[body..end]));
        }
        at = body + len + (len & 1);
    }
    None
}

pub fn read_wav_file(path: &Path) -> Option<Vec<i16>> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    read_wav(&buf)
}

/// A WAV written as the samples come (the recorder): the header is fixed at [`WavWriter::finish`], and a file left
/// unfinished by a crash still reads (its sizes say 0; [`read_wav`] takes what is there… once fixed by `repair`).
pub struct WavWriter {
    file: std::fs::File,
    len: u64,
}

impl WavWriter {
    /// A new file at `path`, private (0600).
    pub fn create(path: &Path) -> io::Result<Self> {
        let mut file = private_file(path)?;
        file.write_all(&header(0))?;
        Ok(Self { file, len: 0 })
    }

    pub fn write(&mut self, pcm: &[i16]) -> io::Result<()> {
        let b = bytes(pcm);
        self.file.write_all(&b)?;
        self.len += b.len() as u64;
        Ok(())
    }

    pub fn samples(&self) -> usize {
        usize::try_from(self.len / 2).unwrap_or(usize::MAX)
    }

    /// The header's sizes set; the file flushed.
    pub fn finish(mut self) -> io::Result<()> {
        let len = u32::try_from(self.len).unwrap_or(u32::MAX);
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&header(len))?;
        self.file.sync_all()
    }
}

/// A file only the user reads (0600), created or truncated.
pub fn private_file(path: &Path) -> io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    let f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .read(true)
        .mode(0o600)
        .open(path)?;
    // An existing file keeps its mode through `open`: set it.
    use std::os::unix::fs::PermissionsExt;
    f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    Ok(f)
}

/// The header of a WAV left unfinished (sizes 0) set from the file's length.
pub fn repair(path: &Path) -> io::Result<()> {
    let len = std::fs::metadata(path)?.len();
    if len < HEADER as u64 {
        return Ok(());
    }
    let data = u32::try_from(len - HEADER as u64).unwrap_or(u32::MAX);
    let mut f = std::fs::OpenOptions::new().write(true).open(path)?;
    f.write_all(&header(data))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(ms: u64, amp: i16) -> Vec<i16> {
        (0..samples_of(ms))
            .map(|i| {
                let t = i as f32 / RATE as f32;
                (f32::from(amp) * (t * 440.0 * std::f32::consts::TAU).sin()) as i16
            })
            .collect()
    }

    #[test]
    fn a_wav_reads_back() {
        let pcm = tone(250, 8000);
        assert_eq!(read_wav(&wav(&pcm)).unwrap(), pcm);
        assert_eq!(ms_of(pcm.len()), 250);
    }

    #[test]
    fn levels_follow_loudness() {
        assert_eq!(level(&[0; 100]), 0.0);
        let quiet = level(&tone(100, 30));
        let loud = level(&tone(100, 12000));
        assert!(quiet < SPEECH && loud > SPEECH, "{quiet} {loud}");
        assert!(loud <= 1.0);
    }

    #[test]
    fn bars_merge_peaks() {
        let raw = vec![0.0, 0.25, 1.0, 0.0];
        assert_eq!(bars(&raw, 2), vec![50, 100]);
        assert_eq!(bars(&raw, 4).len(), 4);
        assert!(bars(&[], 4).is_empty());
    }

    #[test]
    fn silence_ends_a_turn_only_after_speech() {
        let mut s = Silence::default();
        for _ in 0..30 {
            assert!(
                !s.block(0.0, 67, 1500),
                "quiet before any speech never ends the turn"
            );
        }
        for _ in 0..5 {
            assert!(!s.block(0.8, 67, 1500));
        }
        assert!(s.heard());
        let mut ended = false;
        for _ in 0..30 {
            ended |= s.block(0.1, 67, 1500);
        }
        assert!(ended);
        let mut off = Silence::default();
        off.block(0.9, 1000, 0);
        assert!(!off.block(0.0, 10_000, 0), "auto stop off");
    }

    #[test]
    fn the_writer_fixes_its_header() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.wav");
        let mut w = WavWriter::create(&p).unwrap();
        w.write(&tone(100, 5000)).unwrap();
        w.write(&tone(100, 5000)).unwrap();
        assert_eq!(w.samples(), samples_of(200));
        w.finish().unwrap();
        assert_eq!(read_wav_file(&p).unwrap().len(), samples_of(200));
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&p).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}
