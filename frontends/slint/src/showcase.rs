//! The showcase "Shinbun" (KURASHI_SHOWCASE=<dir>): the shell on electronic paper. It is a switch: without it nothing here
//! runs. The look and the palette are files the daemon reads; what is here is what no token can say.

use std::{cell::RefCell, sync::OnceLock};

use slint::SharedString;

use crate::{app, look::Look, paper::Inks, pictures, platform};

/// The namespace of the line that says what a change cost; its own frames are not counted.
pub const COLOPHON: &str = "kurashi-colophon";

pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("KURASHI_SHOWCASE").is_some_and(|dir| std::path::Path::new(&dir).is_dir()))
}

thread_local! {
    static FACE: RefCell<SharedString> = RefCell::default();
}

/// Gives the paper the four inks of the palette in effect, whatever palette that is.
pub fn dress(l: &Look, still: bool) {
    let ink = |c: crate::units::Ink| [c.r, c.g, c.b].map(|v| (v * 255.0).round() as u8);
    let inks = Inks::new([ink(l.surface), ink(l.highest), ink(l.dim), ink(l.fg)]);
    FACE.set(display(l));
    pictures::printed(inks.clone());
    if platform::paper(inks, still) {
        app::refresh_all();
    }
}

/// The face of large type, while the showcase is on.
pub fn face(size: f32) -> Option<SharedString> {
    (on() && size >= 16.0).then(|| FACE.with_borrow(|f| f.clone())).filter(|f| !f.is_empty())
}

/// The look's face for large type.
pub fn display(l: &Look) -> SharedString {
    let of = l.t.text("font.title", "");
    let first = of.split(',').next().unwrap_or("").trim().trim_matches('"');
    if first.is_empty() { l.family.clone() } else { first.into() }
}

/// What the last change cost, as this process measured it.
#[derive(Debug, Clone, PartialEq)]
pub struct Cost {
    /// The window it was in.
    pub name: String,
    pub pixels: u64,
    pub of: u64,
    pub ms: f32,
    /// Megabytes, its share of what is shared with others included.
    pub memory: Option<f32>,
    /// The first graphics library that is loaded here.
    pub driver: Option<String>,
}

pub fn cost() -> Option<Cost> {
    let (name, of, change) = platform::last_change()?;
    let own = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default();
    let maps = std::fs::read_to_string("/proc/self/maps").unwrap_or_default();
    Some(Cost {
        name: name.trim_start_matches("kurashi-").to_owned(),
        pixels: change.pixels,
        of,
        ms: change.ms,
        memory: pss(&own),
        driver: driver(&maps),
    })
}

fn pss(rollup: &str) -> Option<f32> {
    let line = rollup.lines().find(|l| l.starts_with("Pss:"))?;
    Some(line.split_whitespace().nth(1)?.parse::<f32>().ok()? * 1.024 / 1000.0)
}

fn driver(maps: &str) -> Option<String> {
    const OF: [&str; 7] = ["libvulkan", "libGL", "libEGL", "libgallium", "libnvidia", "_dri.so", "libgbm"];
    let files = maps.lines().filter_map(|l| l.rsplit('/').next());
    files.filter(|f| OF.iter().any(|of| f.contains(of))).map(str::to_owned).next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_are_the_kernels() {
        assert_eq!(pss("00400000-7ffd [rollup]\nRss:  900 kB\nPss:    20000 kB\n"), Some(20.48));
        let maps = "7f00-7f01 r-xp 0 0:0 1 /nix/store/x/lib/libwayland-client.so.0\n";
        assert_eq!(driver(maps), None);
        let with = format!("{maps}7f02-7f03 r-xp 0 0:0 2 /nix/store/y/lib/libEGL_nvidia.so.0\n");
        assert_eq!(driver(&with).as_deref(), Some("libEGL_nvidia.so.0"));
    }
}
