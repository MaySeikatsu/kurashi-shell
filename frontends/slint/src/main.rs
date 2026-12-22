//! Kurashi's shell in Slint: a thin view over the daemon's documents (W120.5). What it draws, what it lacks and why: PARITY.md;
//! what was found out about Slint on the way: NOTES.md.

use kurashi_slint_tree::{Kit, Leaf, Skin, Surface};

mod a11y;
mod ambient;
mod app;
mod apps;
mod bar;
mod blur;
mod cards;
mod controls;
mod decor;
mod desk;
mod dock;
mod el;
mod field;
mod fit;
mod frame;
mod gallery;
mod icons;
mod island;
mod keys;
mod kit;
mod launcher;
mod local;
mod lock;
mod look;
mod menu;
mod mods;
mod modules;
mod motion;
mod notes;
mod osd;
mod paint;
mod paper;
mod peek;
mod pictures;
mod platform;
mod polkit;
mod quick;
mod records;
mod reveal;
mod schema;
mod settings;
mod showcase;
mod sidebar;
mod stage;
mod store;
mod tree;
mod ui;
mod units;
mod windows;

/// `kurashi-slint`: the shell. `kurashi-slint settings`: Settings, a process of its own that ends with its window; the
/// setting or the page to open on comes as the daemon gives it (`KURASHI_SETTINGS_KEY`, `KURASHI_SETTINGS_PAGE`).
/// `kurashi-slint --kit`: every control on one surface.
fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn,kurashi_slint=info")).init();
    let kit = std::env::args().any(|arg| arg == "--kit");
    let settings = std::env::args().nth(1).as_deref() == Some("settings");
    let done = platform::run(move || {
        app::start(move |cx| {
            store::start(cx);
            local::start(cx);
            if settings { settings::start(cx) } else { windows::start(kit, cx) }
        })
    });
    if let Err(error) = done {
        log::error!("{error}");
        std::process::exit(1);
    }
}
