//! The icon font. The shell's icons need two axes of it (fill and stroke) and Slint's text sets none, so a name's ligature is
//! shaped here and its outline filled at the axes the theme asks for. What comes out is a shape; Slint gives it its colour.

use std::{collections::HashMap, path::PathBuf, sync::Mutex};

use memmap2::Mmap;
use swash::{
    FontRef,
    scale::ScaleContext,
    shape::ShapeContext,
    zeno::{Command, PathData},
};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

use crate::{
    el::{Div, LeafKind, ObjectFit, picture},
    look::Look,
    pictures::Source,
    units::{Ink, px},
};

const EM: f32 = 960.0;

/// Font files by family, spaces taken out: `KurashiSymbolsRounded`, `MaterialSymbolsRounded`.
static FONTS: Mutex<Option<HashMap<String, Option<&'static Mmap>>>> = Mutex::new(None);
static KNOWN: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

fn font_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("KURASHI_ICON_FONTS").map(PathBuf::from).into_iter().collect();
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    dirs.push(std::env::var_os("XDG_DATA_HOME").map_or(home.join(".local/share"), PathBuf::from).join("fonts"));
    let data = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    dirs.extend(data.split(':').map(|d| PathBuf::from(d).join("fonts")));
    if let Some(user) = std::env::var_os("USER") {
        dirs.push(PathBuf::from("/etc/profiles/per-user").join(user).join("share/fonts"));
    }
    dirs.push(home.join(".nix-profile/share/fonts"));
    dirs.push("/run/current-system/sw/share/fonts".into());
    dirs
}

fn find(family: &str) -> Option<&'static Mmap> {
    fn walk(dir: &PathBuf, family: &str, depth: u8) -> Option<PathBuf> {
        let mut below = Vec::new();
        for entry in std::fs::read_dir(dir).ok()?.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if path.is_dir() {
                below.push(path);
            } else if name.strip_prefix(family).is_some_and(|rest| rest.starts_with(['.', '['])) {
                return Some(path);
            }
        }
        (depth > 0).then(|| below.iter().find_map(|d| walk(d, family, depth - 1)))?
    }
    let path = font_dirs().iter().find_map(|dir| walk(dir, family, 3))?;
    let file = std::fs::File::open(&path).ok()?;
    // SAFETY: a font file in the store or a font directory; it is only read, and nothing here writes it.
    let map = unsafe { Mmap::map(&file) }.ok()?;
    Some(Box::leak(Box::new(map)))
}

fn font(family: &str) -> Option<&'static Mmap> {
    let family: String = family.chars().filter(|c| !c.is_whitespace()).collect();
    let mut fonts = FONTS.lock().unwrap_or_else(|e| e.into_inner());
    *fonts.get_or_insert_default().entry(family.clone()).or_insert_with(|| find(&family))
}

/// Whether a font file of this family is installed.
pub fn there(family: &str) -> bool {
    font(family).is_some()
}

fn outline(family: &str, name: &str, fill: f32, weight: f32) -> Option<tiny_skia::Path> {
    let font = FontRef::from_index(font(family)?, 0)?;
    let axes = [("FILL", fill), ("wght", weight), ("opsz", 24.0)];
    let mut glyphs = Vec::new();
    let mut shapes = ShapeContext::new();
    let mut shaper = shapes
        .builder(font)
        .script(swash::text::Script::Latin)
        .size(EM)
        .features(&[("liga", 1), ("rlig", 1), ("clig", 1)])
        .variations(&axes)
        .build();
    shaper.add_str(name);
    shaper.shape_with(|cluster| glyphs.extend(cluster.glyphs.iter().map(|g| g.id)));
    // A name the font has is one ligature; one it lacks is a glyph per letter.
    let [glyph] = glyphs[..] else { return None };
    if glyph == 0 {
        return None;
    }
    let mut scales = ScaleContext::new();
    let outline = scales.builder(font).size(EM).variations(&axes).build().scale_outline(glyph)?;
    let mut path = PathBuilder::new();
    for command in outline.path().commands() {
        match command {
            Command::MoveTo(p) => path.move_to(p.x, -p.y),
            Command::LineTo(p) => path.line_to(p.x, -p.y),
            Command::QuadTo(c, p) => path.quad_to(c.x, -c.y, p.x, -p.y),
            Command::CurveTo(a, b, p) => path.cubic_to(a.x, -a.y, b.x, -b.y, p.x, -p.y),
            Command::Close => path.close(),
        }
    }
    path.finish()
}

/// The shape of a name in white, `side` pixels square.
pub fn draw(family: &str, name: &str, fill: bool, weight: u32, side: u32) -> Option<Pixmap> {
    let path = outline(family, name, fill as u8 as f32, weight as f32)?;
    let mut map = Pixmap::new(side, side)?;
    let by = side as f32 / EM;
    let mut paint = Paint { anti_alias: true, ..Default::default() };
    paint.set_color(tiny_skia::Color::WHITE);
    map.fill_path(&path, &paint, FillRule::Winding, Transform::from_translate(0.0, EM).post_scale(by, by), None);
    Some(map)
}

fn has(family: &str, name: &str) -> bool {
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    *known
        .get_or_insert_default()
        .entry(format!("{family}/{name}"))
        .or_insert_with(|| outline(family, name, 0.0, 400.0).is_some())
}

/// An icon by its Material Symbols name, in the theme's cut. A name the shell's subset lacks comes from the full family,
/// and one neither has is a dot: never letters (Shōjiki).
pub fn icon(name: &str, size: f32, color: Ink, filled: bool, look: &Look) -> Div {
    let family = look.t.text("font.icons", "Kurashi Symbols Rounded");
    let fallback = look.t.text("font.icons_fallback", "Material Symbols Rounded");
    let (family, name) = [(family, name), (fallback, name), (family, "circle"), (fallback, "circle")]
        .into_iter()
        .find(|(family, name)| !family.is_empty() && has(family, name))
        .unwrap_or((family, "circle"));
    let fill = filled || look.t.num("icon.fill", 0.0) > 0.0;
    let weight = look.t.num("icon.weight", 400.0) as u32;
    let size = (size * look.t.num("icon.scale", 1.0)).round();
    let mut el = picture(Source::Icon(family.into(), name.into(), fill, weight)).size(px(size)).flex_none();
    if let Some(LeafKind::Picture { tint, fit, .. }) = &mut el.leaf {
        (*tint, *fit) = (Some(color), ObjectFit::Contain);
    }
    el
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_shape_and_an_unknown_one_is_none() {
        let family = "Material Symbols Rounded";
        if font(family).is_none() {
            eprintln!("skipped: no {family} here");
            return;
        }
        let empty = draw(family, "home", false, 400, 48).expect("home");
        let full = draw(family, "home", true, 400, 48).expect("home, filled");
        assert!(empty.data().iter().any(|b| *b > 200));
        assert_ne!(empty.data(), full.data(), "the fill axis is applied");
        assert!(draw(family, "no_such_icon_at_all", false, 400, 48).is_none());
    }
}
