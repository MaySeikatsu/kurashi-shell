//! Starting a user's app from a mod (I59, I630): the way the launcher starts an app — in a systemd user scope of its own
//! when `systemd-run` is there, in its own process group, without the daemon's `KURASHI_*` variables, the standard
//! streams closed — so it outlives a daemon restart and is not counted as part of the shell. The child is reaped on a
//! thread of its own, so a closed app leaves no zombie behind the daemon. Sysmon's "Open in btop" and the Anki the anki
//! mod starts go through it.

use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

/// Whether `program` is an executable file on `PATH`.
pub fn on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|dir| executable(&dir.join(program)))
    })
}

/// Whether `path` is a file with an execute bit.
pub fn executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// What [`spawn_app`] adds to a start: the scope's unit name (`systemd-run --unit`; none: systemd names it) and
/// variables set for the app.
#[derive(Debug, Default, Clone)]
pub struct App {
    pub unit: Option<String>,
    pub env: Vec<(String, String)>,
}

/// Starts `program` with `args` as a user's app (see the module). `on_exit` runs on the reaper thread when the process
/// ends. Returns its PID: with `systemd-run --scope` the scope executes the app in that same process, so it is the app's.
pub fn spawn_app(
    program: &str,
    args: &[&str],
    app: &App,
    on_exit: impl FnOnce() + Send + 'static,
) -> io::Result<u32> {
    use std::os::unix::process::CommandExt;
    let mut cmd = if on_path("systemd-run") {
        let mut c = Command::new("systemd-run");
        c.args(["--user", "--scope", "--quiet", "--collect"]);
        if let Some(unit) = &app.unit {
            c.arg("--unit").arg(unit);
        }
        c.args(["--", program]).args(args);
        c
    } else {
        let mut c = Command::new(program);
        c.args(args);
        c
    };
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().starts_with("KURASHI_") {
            cmd.env_remove(&k);
        }
    }
    cmd.envs(app.env.iter().map(|(k, v)| (k, v)));
    cmd.process_group(0);
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let pid = child.id();
    std::thread::Builder::new()
        .name("app-reaper".into())
        .spawn(move || {
            let _ = child.wait();
            on_exit();
        })?;
    Ok(pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_executable_on_path_is_found_and_a_plain_file_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("tool");
        std::fs::write(&bin, "#!/bin/sh\n").unwrap();
        assert!(
            !executable(&bin),
            "a file without the execute bit is not a program"
        );
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(executable(&bin));
        assert!(!executable(&dir.path().join("missing")));
    }
}
