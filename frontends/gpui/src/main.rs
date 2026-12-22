//! Kurashi's shell in GPUI: a thin view over the daemon's documents (W120.1). What it draws, what it lacks and why:
//! PARITY.md; what was found out about gpui on the way: NOTES.md.

mod apps;
mod bar;
mod blur;
mod cards;
mod controls;
mod decor;
mod desk;
mod dock;
mod field;
mod frame;
mod gallery;
mod icons;
mod island;
mod keys;
mod kit;
mod launcher;
mod local;
mod look;
mod menu;
mod mods;
mod modules;
mod motion;
mod notes;
mod osd;
mod quick;
mod reveal;
mod schema;
mod sidebar;
mod stage;
mod store;
mod ui;
mod windows;

use gpui::{App, QuitMode};

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn,kurashi_gpui=info")).init();
    let kit = std::env::args().any(|arg| arg == "--kit");
    gpui_platform::application()
        .with_assets(icons::Icons)
        // (a shell without a window, between two outputs, is still the shell)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx: &mut App| {
            store::start(cx);
            local::start(cx);
            windows::start(kit, cx);
        });
}
