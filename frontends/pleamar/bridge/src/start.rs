//! Becomes pleamar, with a home of its own: nothing it writes reaches the user's.

use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use kurashi_client::{Client, Event, Options};

use crate::conf;

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The scene's springs, from a daemon that answers soon; one that does not leaves the defaults, and the bridge corrects them.
fn first_conf(dir: &std::path::Path) -> std::io::Result<()> {
    let (tx, rx) = channel();
    let options = Options { name: "frontend-pleamar".into(), ..Default::default() };
    let client = Client::start(options, move |event| {
        if matches!(event, Event::Doc(_)) {
            let _ = tx.send(());
        }
    });
    let _held = client.watch("theme");
    let until = Instant::now() + Duration::from_millis(1500);
    let mut theme = None;
    while theme.is_none() {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() || rx.recv_timeout(left).is_err() {
            break;
        }
        theme = client.doc("theme");
    }
    conf::write(dir, theme).map(|_| ())
}

fn prepare(scene: &str) -> Result<(Command, PathBuf), String> {
    let say = |what: &str| format!("{what} is not set");
    let scenes = var("KURASHI_PLEAMAR_SCENES").ok_or(say("KURASHI_PLEAMAR_SCENES"))?;
    let run = var("XDG_RUNTIME_DIR").ok_or(say("XDG_RUNTIME_DIR"))?.join("kurashi-pleamar");
    let user = var("HOME").ok_or(say("HOME"))?;
    let state = var("XDG_STATE_HOME").unwrap_or(user.join(".local/state")).join("kurashi/pleamar");
    for dir in [&run, &run.join("sockets"), &state] {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    // The springs of the last time stand until the bridge finds others: they seldom are, and the scene is read once.
    if !conf::path(&state).exists() {
        first_conf(&state).map_err(|e| format!("{}: {e}", state.display()))?;
    }
    // How long its lists became, which it keeps itself; at first what a usual shell needs.
    let rows = state.join(format!("rows-{scene}"));
    if !rows.exists() {
        let _ = std::fs::copy(scenes.join(format!("rows-{scene}")), &rows);
    }
    let pleamar = var("KURASHI_PLEAMAR_BIN").unwrap_or("pleamar".into());
    let mut cmd = Command::new(pleamar);
    // The scene's logic starts this program by its name.
    if let Some(own) = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_path_buf())) {
        let rest = std::env::var_os("PATH").unwrap_or_default();
        if let Ok(path) = std::env::join_paths(std::iter::once(own).chain(std::env::split_paths(&rest))) {
            cmd.env("PATH", path);
        }
    }
    cmd.env("KURASHI_USER_HOME", &user)
        .env("KURASHI_USER_DATA", var("XDG_DATA_HOME").unwrap_or(user.join(".local/share")))
        .env("KURASHI_PLEAMAR_RUN", &state)
        .env("KURASHI_PLEAMAR_SCENE", scene)
        .env("HOME", &state)
        .env("XDG_CONFIG_HOME", state.join("config"))
        .env("XDG_DATA_HOME", state.join("data"))
        .env("XDG_STATE_HOME", state.join("state"))
        .env("XDG_CACHE_HOME", state.join("cache"))
        .env("PLEAMAR_SOCKETS", run.join("sockets"))
        // It writes no agent skills, asks no portal, and does not look whether its own program changed.
        .env("PLEAMAR_NO_SKILL_REFRESH", "1")
        .env("PLEAMAR_NO_PORTAL", "1")
        .env("PLEAMAR_NO_RELAUNCH", "1")
        .env("PLEAMAR_NAMESPACE", if scene == "shell" { "kurashi" } else { "kurashi-settings" })
        // What a scene let go of goes back to the system at once, and in small pages: a fifth of its memory.
        .env("MIMALLOC_PURGE_DELAY", "0")
        .env("MIMALLOC_ALLOW_THP", "0")
        .env("PLEAMAR_ROWS_CUT", "0")
        .env("PLEAMAR_ROWS_FILE", rows)
        .arg("--lib")
        .arg(state.join("lib"));
    if var("KURASHI_PLEAMAR_SAY").is_none() {
        // Its command socket could set the fact that holds the lock screen up.
        cmd.env("PLEAMAR_NO_SOCKET", "1");
    }
    Ok((cmd, scenes.join(format!("{scene}.plm"))))
}

pub fn run(scene: &str, page: Option<&str>) -> Result<(), String> {
    let (mut cmd, file) = prepare(scene)?;
    if let Some(page) = page {
        cmd.env("KURASHI_SETTINGS_PAGE", page);
    }
    let why = cmd.args(["--no-hud", "--stall", "0", "--scene"]).arg(file).exec();
    Err(format!("pleamar: {why}"))
}

/// Compiles both scenes and their logic, without a screen.
pub fn check() -> Result<(), String> {
    for scene in ["shell", "settings"] {
        let (mut cmd, file) = prepare(scene)?;
        let status = cmd.arg("--check").arg(file).status().map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!("{scene}: {status}"));
        }
    }
    Ok(())
}
