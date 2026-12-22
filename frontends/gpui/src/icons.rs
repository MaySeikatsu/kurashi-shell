//! The icon font as vectors. gpui 0.3 sets no font axes, and the shell's icons need two of them (fill and stroke), so a
//! name's ligature is shaped here, its outline taken at the axes the theme asks for, and handed to gpui as an SVG: it is
//! rasterised once per size and lives in the atlas like any other.

use std::{borrow::Cow, collections::HashMap, fmt::Write, path::PathBuf, sync::Mutex};

use gpui::{AssetSource, Hsla, SharedString, Styled, Svg, px, svg};
use memmap2::Mmap;
use swash::{
    FontRef,
    scale::ScaleContext,
    shape::ShapeContext,
    zeno::{Command, PathData},
};

use crate::look::Look;

const EM: f32 = 960.0;

/// Font files by family, spaces taken out: `KurashiSymbolsRounded`, `MaterialSymbolsRounded`.
static FONTS: Mutex<Option<HashMap<String, Option<&'static Mmap>>>> = Mutex::new(None);
static KNOWN: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

fn font_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("KURASHI_ICON_FONTS")
        .map(PathBuf::from)
        .into_iter()
        .collect();
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    dirs.push(
        std::env::var_os("XDG_DATA_HOME")
            .map_or(home.join(".local/share"), PathBuf::from)
            .join("fonts"),
    );
    let data =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    dirs.extend(data.split(':').map(|d| PathBuf::from(d).join("fonts")));
    if let Some(user) = std::env::var_os("USER") {
        dirs.push(
            PathBuf::from("/etc/profiles/per-user")
                .join(user)
                .join("share/fonts"),
        );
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
            } else if name
                .strip_prefix(family)
                .is_some_and(|rest| rest.starts_with(['.', '[']))
            {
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
    *fonts
        .get_or_insert_default()
        .entry(family.clone())
        .or_insert_with(|| find(&family))
}

fn draw(family: &str, name: &str, fill: f32, weight: f32) -> Option<String> {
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
    let outline = scales
        .builder(font)
        .size(EM)
        .variations(&axes)
        .build()
        .scale_outline(glyph)?;
    let mut d = String::new();
    for command in outline.path().commands() {
        let _ = match command {
            Command::MoveTo(p) => write!(d, "M{:.1} {:.1}", p.x, -p.y),
            Command::LineTo(p) => write!(d, "L{:.1} {:.1}", p.x, -p.y),
            Command::QuadTo(c, p) => write!(d, "Q{:.1} {:.1} {:.1} {:.1}", c.x, -c.y, p.x, -p.y),
            Command::CurveTo(a, b, p) => {
                write!(
                    d,
                    "C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}",
                    a.x, -a.y, b.x, -b.y, p.x, -p.y
                )
            }
            Command::Close => write!(d, "Z"),
        };
    }
    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 -960 960 960"><path d="{d}"/></svg>"#
    ))
}

/// `icon/<family>/<fill>/<weight>/<name>.svg`
pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let mut parts = path.split('/');
        let (Some("icon"), Some(family), Some(fill), Some(weight), Some(name)) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            return Ok(None);
        };
        let name = name.trim_end_matches(".svg");
        let svg = draw(
            family,
            name,
            fill.parse().unwrap_or(0.0),
            weight.parse().unwrap_or(400.0),
        );
        Ok(svg.map(|svg| Cow::Owned(svg.into_bytes())))
    }

    fn list(&self, _: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

fn has(family: &str, name: &str) -> bool {
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    *known
        .get_or_insert_default()
        .entry(format!("{family}/{name}"))
        .or_insert_with(|| draw(family, name, 0.0, 400.0).is_some())
}

/// An icon by its Material Symbols name, in the theme's cut. A name the shell's subset lacks comes from the full family,
/// and one neither has is a dot: never letters (Shōjiki).
pub fn icon(name: &str, size: f32, color: Hsla, filled: bool, look: &Look) -> Svg {
    let family = look.t.text("font.icons", "Kurashi Symbols Rounded");
    let fallback = look
        .t
        .text("font.icons_fallback", "Material Symbols Rounded");
    let (family, name) = [
        (family, name),
        (fallback, name),
        (family, "circle"),
        (fallback, "circle"),
    ]
    .into_iter()
    .find(|(family, name)| !family.is_empty() && has(family, name))
    .unwrap_or((family, "circle"));
    let fill = (filled || look.t.num("icon.fill", 0.0) > 0.0) as u8;
    let weight = look.t.num("icon.weight", 400.0) as u32;
    let size = (size * look.t.num("icon.scale", 1.0)).round();
    svg()
        .path(format!("icon/{family}/{fill}/{weight}/{name}.svg"))
        .size(px(size))
        .flex_none()
        .text_color(color)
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
        let empty = draw(family, "home", 0.0, 400.0).expect("home");
        let full = draw(family, "home", 1.0, 400.0).expect("home, filled");
        assert!(empty.contains("<path d=\"M"));
        assert_ne!(empty, full, "the fill axis is applied");
        assert!(draw(family, "no_such_icon_at_all", 0.0, 400.0).is_none());
    }
}
