//! The real edges (`io.rs`): child programs, each started for one turn and ended with it (the K-draft in
//! docs/ux/voice.md). `pw-record` holds the microphone only while its child lives (`kill_on_drop`: a cancelled turn kills
//! it); `whisper-cli` runs once per turn on the turn's WAV; `piper` feeds `pw-cat`; `wtype` and `wl-copy` deliver text;
//! a download goes over ureq on a blocking thread. Every program is named by its file name and declared in the manifest
//! (`exec:<name>`).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use kurashi_mod_api::BoxFuture;
use kurashi_mod_kit::secret::{self, ApiKey, Env, KeySource, Secrets};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;
use tokio::sync::{mpsc, oneshot, watch};

use crate::audio::{self, LEVEL_SAMPLES, RATE};
use crate::io::{
    Abort, Capture, Delivery, Fail, Fetch, Mic, Playback, Programs, Recognizer, Speakers,
    SttRequest, Synth, Typist,
};

fn spawn_err(program: &str, e: &std::io::Error) -> Fail {
    if e.kind() == std::io::ErrorKind::NotFound {
        Fail::new("mod-voice.error.no_program", program)
    } else {
        Fail::new("mod-voice.error.program", format!("{program}: {e}"))
    }
}

/// Reads raw s16le from `out` into blocks of [`LEVEL_SAMPLES`] until it ends; `keep` lives (and dies) with the task.
fn pump<R, K>(mut out: R, keep: K) -> Capture
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
    K: Send + 'static,
{
    let (tx, rx) = mpsc::channel(256);
    let task = tokio::spawn(async move {
        let _keep = keep;
        let block = LEVEL_SAMPLES * 2;
        let mut carry: Vec<u8> = Vec::with_capacity(block * 2);
        let mut buf = vec![0u8; block];
        loop {
            let n = match out.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            carry.extend_from_slice(&buf[..n]);
            while carry.len() >= block {
                let rest = carry.split_off(block);
                let chunk = std::mem::replace(&mut carry, rest);
                if tx.send(audio::samples(&chunk)).await.is_err() {
                    return;
                }
            }
        }
        if carry.len() >= 2 {
            let _ = tx.send(audio::samples(&carry)).await;
        }
    });
    Capture {
        blocks: rx,
        guard: Box::new(Abort(task)),
    }
}

/// The microphone through PipeWire's `pw-record` (16 kHz mono s16, raw on stdout), listed as "Kurashi voice".
pub struct PwRecord;

impl Mic for PwRecord {
    fn open(&self) -> Result<Capture, Fail> {
        let mut child = Command::new("pw-record")
            .args([
                "--raw",
                "--rate",
                &RATE.to_string(),
                "--channels",
                "1",
                "--format",
                "s16",
            ])
            .args([
                "--media-category",
                "Capture",
                "--media-role",
                "Communication",
            ])
            .args([
                "-P",
                "{ application.name = \"Kurashi voice\" node.description = \"Kurashi voice\" }",
                "-",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| spawn_err("pw-record", &e))?;
        let out = child
            .stdout
            .take()
            .ok_or_else(|| Fail::new("mod-voice.error.program", "pw-record"))?;
        Ok(pump(out, child))
    }
}

/// whisper.cpp's `whisper-cli`, one run per turn.
pub struct WhisperCli;

impl Recognizer for WhisperCli {
    fn transcribe(&self, req: SttRequest) -> BoxFuture<Result<String, Fail>> {
        Box::pin(async move {
            if !req.model.is_file() {
                return Err(Fail::new(
                    "mod-voice.error.no_model",
                    req.model.display().to_string(),
                ));
            }
            let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
            let mut cmd = Command::new("whisper-cli");
            cmd.arg("-m")
                .arg(&req.model)
                .arg("-f")
                .arg(&req.wav)
                .args([
                    "-l",
                    if req.language.is_empty() {
                        "auto"
                    } else {
                        &req.language
                    },
                ])
                .args(["-nt", "-np", "-t", &threads.to_string()]);
            if !req.prompt.trim().is_empty() {
                cmd.args(["--prompt", req.prompt.trim()]);
            }
            let out = cmd
                .stdin(Stdio::null())
                .kill_on_drop(true)
                .output()
                .await
                .map_err(|e| spawn_err("whisper-cli", &e))?;
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr);
                let last = err
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or_default();
                return Err(Fail::new("mod-voice.error.recognizer", last.trim()));
            }
            Ok(join_lines(&String::from_utf8_lossy(&out.stdout)))
        })
    }
}

/// whisper's lines as one text; its markers for silence ("[BLANK_AUDIO]", "(music)") are not words.
pub fn join_lines(out: &str) -> String {
    let mut words = Vec::new();
    for l in out.lines() {
        let t = l.trim();
        if t.is_empty()
            || (t.starts_with('[') && t.ends_with(']'))
            || (t.starts_with('(') && t.ends_with(')'))
        {
            continue;
        }
        words.push(t);
    }
    words.join(" ").trim().to_string()
}

/// An OpenAI-compatible `/audio/transcriptions` (opt-in, docs/ux/voice.md "Cloud"). The URL, the model and the key's
/// source ride in the request's settings, which the engine sets per turn.
pub struct CloudStt {
    pub secrets: Arc<dyn Secrets>,
    pub env: Env,
    pub settings: Arc<std::sync::Mutex<CloudCfg>>,
}

#[derive(Debug, Clone, Default)]
pub struct CloudCfg {
    pub url: String,
    pub model: String,
    pub key: Option<KeySource>,
}

impl Recognizer for CloudStt {
    fn transcribe(&self, req: SttRequest) -> BoxFuture<Result<String, Fail>> {
        let cfg = self.settings.lock().unwrap().clone();
        let (secrets, env) = (self.secrets.clone(), self.env.clone());
        Box::pin(async move {
            let key = match &cfg.key {
                Some(k) => secret::lookup(k, secrets.as_ref(), &env)
                    .await
                    .map_err(|e| Fail::new("mod-voice.error.cloud_key", e.code()))?,
                None => None,
            };
            let wav = std::fs::read(&req.wav)
                .map_err(|e| Fail::new("mod-voice.error.program", e.to_string()))?;
            tokio::task::spawn_blocking(move || cloud_call(&cfg, key.as_ref(), &req, wav))
                .await
                .map_err(|e| Fail::new("mod-voice.error.cloud", e.to_string()))?
        })
    }
}

fn cloud_call(
    cfg: &CloudCfg,
    key: Option<&ApiKey>,
    req: &SttRequest,
    wav: Vec<u8>,
) -> Result<String, Fail> {
    let boundary = format!(
        "kurashi{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    );
    let mut body = Vec::new();
    let mut field = |name: &str, value: &str| {
        let _ = write!(
            body,
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        );
    };
    field(
        "model",
        if cfg.model.is_empty() {
            "whisper-1"
        } else {
            &cfg.model
        },
    );
    field("response_format", "json");
    if !req.language.is_empty() && req.language != "auto" {
        field("language", &req.language);
    }
    if !req.prompt.trim().is_empty() {
        field("prompt", req.prompt.trim());
    }
    let _ = write!(
        body,
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"turn.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
    );
    body.extend_from_slice(&wav);
    let _ = write!(body, "\r\n--{boundary}--\r\n");
    let agent = agent(Duration::from_secs(120));
    let url = format!("{}/audio/transcriptions", cfg.url.trim_end_matches('/'));
    let mut r = agent.post(&url);
    if let Some(k) = key {
        r = r.header("Authorization", format!("Bearer {}", k.expose()));
    }
    let mut resp = r
        .content_type(format!("multipart/form-data; boundary={boundary}"))
        .send(&body[..])
        .map_err(|e| Fail::new("mod-voice.error.offline", e.to_string()))?;
    let code = resp.status().as_u16();
    let mut text = String::new();
    let _ = resp
        .body_mut()
        .as_reader()
        .take(1 << 20)
        .read_to_string(&mut text);
    if !(200..300).contains(&code) {
        let detail = key.map_or(text.clone(), |k| k.redact(&text));
        return Err(Fail::new(
            "mod-voice.error.cloud",
            format!("{code}: {}", detail.chars().take(200).collect::<String>()),
        ));
    }
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|_| Fail::new("mod-voice.error.cloud", "answer"))?;
    Ok(v["text"].as_str().unwrap_or_default().trim().to_string())
}

fn agent(body: Duration) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_body(Some(body))
        .user_agent(format!(
            "kurashi-mod-voice/{} (kurashi-shell)",
            env!("CARGO_PKG_VERSION")
        ))
        .build();
    ureq::Agent::new_with_config(config)
}

/// `wtype` for typing, `wl-copy` for the clipboard.
pub struct Wtype;

async fn feed(program: &str, args: &[&str], input: &str) -> Result<(), Fail> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| spawn_err(program, &e))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes()).await;
    }
    let out = tokio::time::timeout(Duration::from_secs(30), child.wait_with_output())
        .await
        .map_err(|_| Fail::new("mod-voice.error.program", format!("{program}: timeout")))?
        .map_err(|e| spawn_err(program, &e))?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(Fail::new(
        "mod-voice.error.typing",
        format!("{program}: {}", err.lines().next().unwrap_or_default()),
    ))
}

impl Typist for Wtype {
    fn deliver(&self, how: Delivery, text: String) -> BoxFuture<Result<(), Fail>> {
        Box::pin(async move {
            match how {
                Delivery::Type => feed("wtype", &["-"], &text).await,
                Delivery::Copy => feed("wl-copy", &[], &text).await,
                Delivery::Paste { terminal } => {
                    feed("wl-copy", &[], &text).await?;
                    let keys: &[&str] = if terminal {
                        &[
                            "-M", "ctrl", "-M", "shift", "-k", "v", "-m", "shift", "-m", "ctrl",
                        ]
                    } else {
                        &["-M", "ctrl", "-k", "v", "-m", "ctrl"]
                    };
                    feed("wtype", keys, "").await
                }
            }
        })
    }
}

/// The speakers through `pw-cat --playback` (raw s16 mono at the stream's rate on its stdin).
pub struct PwCat;

impl Speakers for PwCat {
    fn open(&self, rate: u32) -> Result<Playback, Fail> {
        let mut child = Command::new("pw-cat")
            .args([
                "--playback",
                "--raw",
                "--rate",
                &rate.to_string(),
                "--channels",
                "1",
                "--format",
                "s16",
            ])
            .args([
                "--media-role",
                "Communication",
                "-P",
                "{ application.name = \"Kurashi voice\" }",
                "-",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| spawn_err("pw-cat", &e))?;
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| Fail::new("mod-voice.error.program", "pw-cat"))?;
        let (tx, mut rx) = mpsc::channel::<Vec<i16>>(8);
        let (done_tx, done) = oneshot::channel();
        let task = tokio::spawn(async move {
            while let Some(block) = rx.recv().await {
                if stdin.write_all(&audio::bytes(&block)).await.is_err() {
                    break;
                }
            }
            drop(stdin);
            let _ = child.wait().await;
            let _ = done_tx.send(());
        });
        Ok(Playback {
            tx,
            done,
            guard: Box::new(Abort(task)),
        })
    }
}

/// Piper's raw speech on its stdout (the text on its stdin).
pub struct Piper;

impl Synth for Piper {
    fn speak(&self, text: String, voice: PathBuf) -> Result<(u32, Capture), Fail> {
        if !voice.is_file() {
            return Err(Fail::new(
                "mod-voice.error.no_voice",
                voice.display().to_string(),
            ));
        }
        let rate = crate::models::voice_rate(&voice);
        let mut child = Command::new("piper")
            .arg("-m")
            .arg(&voice)
            .arg("--output-raw")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| spawn_err("piper", &e))?;
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| Fail::new("mod-voice.error.program", "piper"))?;
        let out = child
            .stdout
            .take()
            .ok_or_else(|| Fail::new("mod-voice.error.program", "piper"))?;
        let writer = tokio::spawn(async move {
            let _ = stdin.write_all(text.as_bytes()).await;
            let _ = stdin.write_all(b"\n").await;
        });
        Ok((rate, pump(out, (child, Abort(writer)))))
    }
}

/// A download over ureq, resumed from `<dest>.part`, renamed into place when whole; the folder 0700, the file 0600.
pub struct Download;

impl Fetch for Download {
    fn fetch(
        &self,
        url: String,
        dest: PathBuf,
        progress: watch::Sender<(u64, u64)>,
    ) -> BoxFuture<Result<(), Fail>> {
        Box::pin(async move {
            tokio::task::spawn_blocking(move || download(&url, &dest, &progress))
                .await
                .map_err(|e| Fail::new("mod-voice.error.fetch", e.to_string()))?
        })
    }
}

fn download(url: &str, dest: &Path, progress: &watch::Sender<(u64, u64)>) -> Result<(), Fail> {
    use std::os::unix::fs::OpenOptionsExt;
    let dir = dest
        .parent()
        .ok_or_else(|| Fail::new("mod-voice.error.fetch", "folder"))?;
    kurashi_mod_kit::history::make_private_dir(dir)
        .map_err(|e| Fail::new("mod-voice.error.disk", e.to_string()))?;
    let mut part = dest.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let have = crate::models::size(&part);
    let agent = agent(Duration::from_secs(3600));
    let mut req = agent.get(url);
    if have > 0 {
        req = req.header("Range", format!("bytes={have}-"));
    }
    let mut resp = req
        .call()
        .map_err(|e| Fail::new("mod-voice.error.offline", e.to_string()))?;
    let code = resp.status().as_u16();
    let resumed = code == 206;
    if !(200..300).contains(&code) {
        return Err(Fail::new("mod-voice.error.fetch", format!("HTTP {code}")));
    }
    let len = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    let start = if resumed { have } else { 0 };
    let total = start + len;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(resumed)
        .truncate(!resumed)
        .mode(0o600)
        .open(&part)
        .map_err(|e| Fail::new("mod-voice.error.disk", e.to_string()))?;
    let mut reader = resp.body_mut().as_reader();
    let mut buf = vec![0u8; 256 * 1024];
    let mut got = start;
    let _ = progress.send((got, total));
    loop {
        if progress.is_closed() {
            // Cancelled: the part stays for a later resume.
            return Err(Fail::new("mod-voice.error.cancelled", ""));
        }
        let n = reader
            .read(&mut buf)
            .map_err(|e| Fail::new("mod-voice.error.offline", e.to_string()))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| Fail::new("mod-voice.error.disk", e.to_string()))?;
        got += n as u64;
        let _ = progress.send((got, total));
    }
    file.sync_all()
        .map_err(|e| Fail::new("mod-voice.error.disk", e.to_string()))?;
    if total > 0 && got < total {
        return Err(Fail::new(
            "mod-voice.error.offline",
            format!("{got}/{total}"),
        ));
    }
    std::fs::rename(&part, dest).map_err(|e| Fail::new("mod-voice.error.disk", e.to_string()))
}

/// The daemon's `PATH`.
pub struct OnPath;

impl Programs for OnPath {
    fn has(&self, name: &str) -> bool {
        use std::os::unix::fs::PermissionsExt;
        std::env::var_os("PATH").is_some_and(|p| {
            std::env::split_paths(&p).any(|d| {
                std::fs::metadata(d.join(name))
                    .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whisper_markers_are_not_words() {
        assert_eq!(
            join_lines(" Hello there.\n[BLANK_AUDIO]\n (music)\n How are you?\n"),
            "Hello there. How are you?"
        );
        assert_eq!(join_lines("[BLANK_AUDIO]\n"), "");
    }

    #[tokio::test]
    async fn a_pump_cuts_blocks_and_ends_with_its_input() {
        let bytes: Vec<u8> = (0..(LEVEL_SAMPLES * 2 + 10))
            .flat_map(|i| (i as i16).to_le_bytes())
            .collect();
        let mut cap = pump(std::io::Cursor::new(bytes), ());
        assert_eq!(cap.blocks.recv().await.unwrap().len(), LEVEL_SAMPLES);
        assert_eq!(cap.blocks.recv().await.unwrap().len(), LEVEL_SAMPLES);
        assert_eq!(cap.blocks.recv().await.unwrap().len(), 10);
        assert!(cap.blocks.recv().await.is_none());
    }
}
