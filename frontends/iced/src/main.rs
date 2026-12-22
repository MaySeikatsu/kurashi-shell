//! Kurashi's shell on iced: a thin view over the daemon's documents (W120.4). What it draws, what it lacks and why:
//! PARITY.md; what was found out about iced on the way: NOTES.md.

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
mod ink;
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
mod sidebar;
mod stage;
mod store;
mod ui;
mod windows;

use el::App;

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

/// `kurashi-iced`: the shell. `kurashi-iced settings`: Settings, a process of its own that ends with its window; the
/// setting or the page to open on comes as the daemon gives it (`KURASHI_SETTINGS_KEY`, `KURASHI_SETTINGS_PAGE`).
fn main() {
    only_our_drivers();
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("warn,wgpu_hal::vulkan::instance=error,kurashi_iced=info"),
    )
    .init();
    let kit = std::env::args().any(|arg| arg == "--kit");
    let settings = std::env::args().nth(1).as_deref() == Some("settings");
    let run =
        el::application().with_assets(icons::Icons).quit_with_last_window(settings).run(move |cx: &mut App| {
            store::start(cx);
            local::start(cx);
            if settings { settings::start(cx) } else { windows::start(kit, cx) }
        });
    if let Err(error) = run {
        log::error!("{error}");
        std::process::exit(1);
    }
}
