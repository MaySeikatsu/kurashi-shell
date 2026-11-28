//! Starting Anki and playing a card's sound (docs/ux/anki.md "Running Anki", "Audio"). Anki is the user's app, not a
//! part of the shell: it is started the way the launcher starts an app — a systemd user scope of its own when
//! `systemd-run` is there, its own process group, without the daemon's `KURASHI_*` variables — so it outlives a daemon
//! restart and closes the way Anki closes (AnkiConnect's `guiExitAnki`, which lets Anki sync on close). A sound is played
//! by `mpv` from the collection's media folder, one at a time: a new one stops the last. Behind a trait for the tests.
//! (Sysmon's `launch.rs` starts its monitor the same way; one shared helper in the mod kit is CONTRACT-CHANGE row 823.)

use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;

pub trait Launch: Send + Sync {
    /// Whether `program` is a file on `PATH` that may be run.
    fn on_path(&self, program: &str) -> bool;
    /// Starts Anki, hidden (`QT_QPA_PLATFORM=offscreen`) or on a screen.
    fn anki(&self, hidden: bool) -> io::Result<()>;
    /// Plays `files` one after another, stopping whatever plays now; an empty list only stops.
    fn play(&self, files: Vec<PathBuf>) -> io::Result<()>;
}

/// The real one.
#[derive(Default)]
pub struct System {
    player: Mutex<Option<tokio::process::Child>>,
}

pub const ANKI: &str = "anki";
pub const PLAYER: &str = "mpv";

impl Launch for System {
    fn on_path(&self, program: &str) -> bool {
        std::env::var_os("PATH").is_some_and(|paths| {
            std::env::split_paths(&paths).any(|dir| executable(&dir.join(program)))
        })
    }

    fn anki(&self, hidden: bool) -> io::Result<()> {
        use std::os::unix::process::CommandExt;
        let mut cmd = if self.on_path("systemd-run") {
            let mut c = std::process::Command::new("systemd-run");
            c.args(["--user", "--scope", "--quiet", "--collect", "--unit"])
                .arg(format!("app-kurashi-anki-{}", std::process::id()))
                .args(["--", ANKI]);
            c
        } else {
            std::process::Command::new(ANKI)
        };
        for (k, _) in std::env::vars_os() {
            if k.to_string_lossy().starts_with("KURASHI_") {
                cmd.env_remove(&k);
            }
        }
        if hidden {
            cmd.env("QT_QPA_PLATFORM", "offscreen");
        }
        cmd.process_group(0);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let child = cmd.spawn()?;
        // Reaped on a thread of its own, so a closed Anki leaves no zombie behind the daemon.
        std::thread::Builder::new()
            .name("anki-reaper".into())
            .spawn(move || drop(child.wait_with_output()))
            .map(drop)
    }

    fn play(&self, files: Vec<PathBuf>) -> io::Result<()> {
        let mut slot = self.player.lock().unwrap();
        if let Some(mut old) = slot.take() {
            let _ = old.start_kill();
        }
        if files.is_empty() {
            return Ok(());
        }
        let child = tokio::process::Command::new(PLAYER)
            .args(["--no-video", "--really-quiet", "--no-config", "--"])
            .args(files)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()?;
        *slot = Some(child);
        Ok(())
    }
}

fn executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}
