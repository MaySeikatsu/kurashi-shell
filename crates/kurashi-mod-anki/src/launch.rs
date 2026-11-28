//! Starting and closing Anki, and playing a card's sound (docs/ux/anki.md "Running Anki", "Audio"). Anki is the user's
//! app, not a part of the shell: it is started the way the launcher starts an app — a systemd user scope of its own when
//! `systemd-run` is there, its own process group, without the daemon's `KURASHI_*` variables — so it outlives a daemon
//! restart. The Anki started here is remembered by its PID (`systemd-run --scope` executes Anki in its own process, so
//! the PID is Anki's) and closed by it: SIGTERM is Anki's own close (`AnkiQt.onUnixSignal`: the profile is unloaded and
//! synced), measured with Anki 26.09; AnkiConnect's `guiExitAnki` never fires there (its `QTimer` is collected before it
//! runs). An Anki the user opened has another PID and is never signalled. A sound is played by `mpv` from the
//! collection's media folder, one at a time: a new one stops the last. Behind a trait for the tests. (Sysmon's
//! `launch.rs` starts its monitor the same way; one shared helper in the mod kit is CONTRACT-CHANGE row 823.)

use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub trait Launch: Send + Sync {
    /// Whether `program` is a file on `PATH` that may be run.
    fn on_path(&self, program: &str) -> bool;
    /// Whether Anki has never run for this user: its base folder has no `prefs21.db`. Such a start asks for the
    /// language in a dialog before it opens a profile, so a hidden one would wait for ever.
    fn first_run(&self) -> bool;
    /// Starts Anki, hidden (`QT_QPA_PLATFORM=offscreen`) or on a screen, and remembers it.
    fn anki(&self, hidden: bool) -> io::Result<()>;
    /// Whether the Anki started here still runs.
    fn running(&self) -> bool;
    /// The PID of the Anki started here while it runs (kept in the mod's state file across a daemon restart).
    fn pid(&self) -> Option<u32> {
        None
    }
    /// Takes the Anki of `pid` back as the one started here (after a daemon restart), when that process still runs
    /// and is an Anki; `false` otherwise.
    fn adopt(&self, _pid: u32) -> bool {
        false
    }
    /// Asks the Anki started here to close (SIGTERM, Anki's own close); `false` when none runs. `force`: SIGKILL, for
    /// a hidden Anki that never answered (it is waiting on a dialog no one can see, with no collection open).
    fn close(&self, force: bool) -> bool;
    /// Plays `files` one after another, stopping whatever plays now; an empty list only stops.
    fn play(&self, files: Vec<PathBuf>) -> io::Result<()>;
}

/// The Anki started here: its PID, and whether it still runs (cleared by its reaper thread).
struct Started {
    pid: u32,
    alive: Arc<AtomicBool>,
    /// Taken back after a daemon restart (not this daemon's child).
    adopted: bool,
}

/// Whether `pid` runs Anki (its command line names Anki's program: `.anki-wrapped`, `anki`), so a PID the system gave
/// to another process since is never signalled.
fn is_anki(pid: u32) -> bool {
    std::fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|c| {
        c.split(|b| *b == 0).take(3).any(|arg| {
            String::from_utf8_lossy(arg)
                .rsplit('/')
                .next()
                .is_some_and(|n| n.contains("anki"))
        })
    })
}

/// The real one.
#[derive(Default)]
pub struct System {
    player: Mutex<Option<tokio::process::Child>>,
    anki: Mutex<Option<Started>>,
}

pub const ANKI: &str = "anki";
pub const PLAYER: &str = "mpv";

/// Anki's base folder as Anki finds it (aqt/profiles.py `_default_base`): `$ANKI_BASE`, else
/// `$XDG_DATA_HOME/Anki2`, else `~/.local/share/Anki2`.
pub fn base_folder() -> Option<PathBuf> {
    let var = |k: &str| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    var("ANKI_BASE")
        .or_else(|| var("XDG_DATA_HOME").map(|d| d.join("Anki2")))
        .or_else(|| var("HOME").map(|h| h.join(".local/share/Anki2")))
}

impl Launch for System {
    fn on_path(&self, program: &str) -> bool {
        std::env::var_os("PATH").is_some_and(|paths| {
            std::env::split_paths(&paths).any(|dir| executable(&dir.join(program)))
        })
    }

    fn first_run(&self) -> bool {
        base_folder()
            .is_some_and(|b| !b.join("prefs21.db").exists() && !b.join("prefs.db").exists())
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
        let mut child = cmd.spawn()?;
        let alive = Arc::new(AtomicBool::new(true));
        *self.anki.lock().unwrap() = Some(Started {
            pid: child.id(),
            alive: alive.clone(),
            adopted: false,
        });
        // Reaped on a thread of its own, so a closed Anki leaves no zombie behind the daemon.
        std::thread::Builder::new()
            .name("anki-reaper".into())
            .spawn(move || {
                let _ = child.wait();
                alive.store(false, Ordering::SeqCst);
            })
            .map(drop)
    }

    fn running(&self) -> bool {
        self.anki.lock().unwrap().as_ref().is_some_and(|s| {
            // An adopted Anki is not our child: no reaper clears it, so its process is looked at.
            if s.adopted && !is_anki(s.pid) {
                s.alive.store(false, Ordering::SeqCst);
            }
            s.alive.load(Ordering::SeqCst)
        })
    }

    fn pid(&self) -> Option<u32> {
        self.running()
            .then(|| self.anki.lock().unwrap().as_ref().map(|s| s.pid))
            .flatten()
    }

    fn adopt(&self, pid: u32) -> bool {
        if self.running() || !is_anki(pid) {
            return false;
        }
        *self.anki.lock().unwrap() = Some(Started {
            pid,
            alive: Arc::new(AtomicBool::new(true)),
            adopted: true,
        });
        true
    }

    fn close(&self, force: bool) -> bool {
        use rustix::process::{Pid, Signal, kill_process, kill_process_group};
        let slot = self.anki.lock().unwrap();
        let Some(s) = slot.as_ref().filter(|s| s.alive.load(Ordering::SeqCst)) else {
            return false;
        };
        let Some(pid) = i32::try_from(s.pid).ok().and_then(Pid::from_raw) else {
            return false;
        };
        if force {
            // Its whole process group (it leads one): Anki's own idle mpv goes with it instead of staying behind.
            kill_process_group(pid, Signal::KILL).is_ok()
        } else {
            kill_process(pid, Signal::TERM).is_ok()
        }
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
