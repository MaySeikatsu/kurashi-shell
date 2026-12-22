//! Kurashi's shell in GPUI: a thin view over the daemon's documents (W120.1). What it draws, what it lacks and why:
//! PARITY.md; what was found out about gpui on the way: NOTES.md.

mod ambient;
mod apps;
mod bar;
mod blur;
mod cards;
mod controls;
mod decor;
mod desk;
mod dock;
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
mod peek;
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
mod ui;
mod wall;
mod windows;

use gpui::{App, QuitMode};

/// `kurashi-gpui`: the shell. `kurashi-gpui settings`: Settings, a process of its own that ends with its window; the
/// setting or the page to open on comes as the daemon gives it (`KURASHI_SETTINGS_KEY`, `KURASHI_SETTINGS_PAGE`).
/// The Vulkan drivers of the GPUs that are there, and no others: the loader keeps every one it finds in memory, and those
/// that draw in software or for another maker's card bring LLVM with them. An unknown maker leaves the choice to it.
fn only_our_drivers() {
    const SELECT: &str = "VK_LOADER_DRIVERS_SELECT";
    let cards = std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten();
    let makers: Option<Vec<&str>> = cards
        .filter(|card| card.file_name().to_string_lossy().starts_with("renderD"))
        .map(|card| {
            let driver = std::fs::read_link(card.path().join("device/driver")).ok()?;
            match driver.file_name()?.to_str()? {
                "nvidia" => Some("*nvidia*"),
                "nouveau" => Some("*nouveau*"),
                "amdgpu" | "radeon" => Some("*radeon*,*amd*"),
                "i915" | "xe" => Some("*intel*"),
                _ => None,
            }
        })
        .collect();
    if let Some(makers) = makers.filter(|m| !m.is_empty() && std::env::var_os(SELECT).is_none()) {
        // SAFETY: the first thing main does; there is no other thread, and the shell starts no programs that inherit it.
        unsafe { std::env::set_var(SELECT, makers.join(",")) };
    }
}

fn main() {
    only_our_drivers();
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("warn,wgpu_hal::vulkan::instance=error,kurashi_gpui=info"),
    )
    .init();
    let kit = std::env::args().any(|arg| arg == "--kit");
    let settings = std::env::args().nth(1).as_deref() == Some("settings");
    gpui_platform::application()
        .with_assets(icons::Icons)
        // (a shell without a window, between two outputs, is still the shell)
        .with_quit_mode(if settings { QuitMode::LastWindowClosed } else { QuitMode::Explicit })
        .run(move |cx: &mut App| {
            store::start(cx);
            local::start(cx);
            if settings { settings::start(cx) } else { windows::start(kit, cx) }
        });
}
