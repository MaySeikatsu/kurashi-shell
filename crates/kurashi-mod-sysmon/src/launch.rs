//! Starting btop in a terminal: "Open in btop", the escape hatch of the bar's menu (docs/ux/sysmon.md). The
//! terminal is a Settings choice from a fixed list, and the manifest declares an `exec:` capability for each
//! program that may run, so a name outside the list is refused and never run. A program that is not on PATH
//! is a reason the menu shows ("btop is not installed"), not a click that does nothing.

use std::io;

use kurashi_mod_kit::launch;

/// The terminals Settings offers, and the arguments that run btop in each.
pub const TERMINALS: [(&str, &[&str]); 4] = [
    ("foot", &["-e", "btop"]),
    ("alacritty", &["-e", "btop"]),
    ("kitty", &["btop"]),
    ("xterm", &["-e", "btop"]),
];

/// Looks programs up and starts them. The daemon uses [`Spawn`]; tests record instead, so they never start
/// a terminal.
pub trait Launcher: Send + Sync {
    /// Whether `program` is an executable file on PATH.
    fn on_path(&self, program: &str) -> bool;
    /// Starts `program` with `args`, detached from the daemon's standard streams.
    fn spawn(&self, program: &str, args: &[&str]) -> io::Result<()>;
}

/// The live launcher: the kit's PATH lookup and app start (I59, I630: a scope of its own, its own process group,
/// without the daemon's `KURASHI_*` variables, so it outlives a daemon restart and is not counted as part of the shell).
pub struct Spawn;

impl Launcher for Spawn {
    fn on_path(&self, program: &str) -> bool {
        launch::on_path(program)
    }

    fn spawn(&self, program: &str, args: &[&str]) -> io::Result<()> {
        launch::spawn_app(program, args, &launch::App::default(), || {}).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_terminal_offered_runs_btop() {
        for (name, args) in TERMINALS {
            assert!(!name.is_empty());
            assert!(args.contains(&"btop"), "{name} must start btop");
        }
    }
}
