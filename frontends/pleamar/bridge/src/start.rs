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

/// How long a first start waits for the daemon's theme. Nothing can be shown without one, and the springs that come after it
/// would have the scene read again (B177). On a busy machine the daemon took twelve seconds.
const FIRST_THEME: Duration = Duration::from_secs(60);

/// The scene's springs, from the daemon; if there is none, the defaults, and the bridge corrects them.
fn first_conf(dir: &std::path::Path, patience: Duration) -> std::io::Result<()> {
    let (tx, rx) = channel();
    let options = Options { name: "frontend-pleamar".into(), ..Default::default() };
    let client = Client::start(options, move |event| {
        if matches!(event, Event::Doc(_)) {
            let _ = tx.send(());
        }
    });
    let _held = client.watch("theme");
    let until = Instant::now() + patience;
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

/// pleamar asks `fc-match` how letters are hinted before it lays out the first one. In a new home there is no font cache, and
/// every font of the system is read for that answer: five to eleven seconds of shapes without words (B177). So a first start
/// takes fontconfig's own default, and the cache is made once the shell stands, for the starts after it.
fn first_hinting(cmd: &mut Command, cache: &std::path::Path) {
    if var("PLEAMAR_FONT_HINTING").is_some() || cache.join("fontconfig").exists() {
        return;
    }
    cmd.env("PLEAMAR_FONT_HINTING", "slight");
    // (through a shell that ends at once: this process becomes pleamar, which would not reap it)
    let _ = Command::new("sh")
        .args(["-c", "(sleep 20; exec nice -n 19 fc-match sans-serif) >/dev/null 2>&1 </dev/null &"])
        .env("XDG_CACHE_HOME", cache)
        .status();
}

fn prepare(scene: &str, showcase: bool, patience: Duration) -> Result<(Command, PathBuf), String> {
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
        first_conf(&state, patience).map_err(|e| format!("{}: {e}", state.display()))?;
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
    // The showcase is a scene of its own beside the shell's: without the switch nothing of it is read.
    let file = if showcase { "shio" } else { scene };
    Ok((cmd, scenes.join(format!("{file}.plm"))))
}

pub fn run(scene: &str, page: Option<&str>) -> Result<(), String> {
    let (mut cmd, file) = prepare(scene, scene == "shell" && var("KURASHI_SHOWCASE").is_some(), FIRST_THEME)?;
    if let Some(page) = page {
        cmd.env("KURASHI_SETTINGS_PAGE", page);
    }
    let cache = cmd.get_envs().find(|(k, _)| *k == "XDG_CACHE_HOME").and_then(|(_, v)| v).map(PathBuf::from);
    if let Some(cache) = cache {
        first_hinting(&mut cmd, &cache);
    }
    let why = cmd.args(["--no-hud", "--stall", "0", "--scene"]).arg(file).exec();
    Err(format!("pleamar: {why}"))
}

/// Compiles the scenes and their logic, without a screen.
pub fn check() -> Result<(), String> {
    for (scene, showcase) in [("shell", false), ("shell", true), ("settings", false)] {
        let (mut cmd, file) = prepare(scene, showcase, Duration::ZERO)?;
        let status = cmd.arg("--check").arg(file).status().map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!("{scene}{}: {status}", if showcase { " (showcase)" } else { "" }));
        }
    }
    Ok(())
}
