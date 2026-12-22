//! Text: shaped with cosmic-text, the shaper iced draws with, and handed to its renderer as raw buffers. iced's own paragraphs
//! have no font features, only nine weights, and no ellipsis.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    hash::{Hash, Hasher},
    ops::Range,
    sync::Arc,
};

use iced_graphics::text::cosmic_text::{
    Align, Attrs, Buffer, Family, FeatureTag, FontFeatures as CosmicFeatures, Metrics, Shaping, Style as Slant,
    Weight, Wrap,
};
use rustc_hash::FxHasher;

use crate::{
    fonts::{SystemFonts, emoji},
    geometry::*,
    style::{Font, FontStyle, FontWeight, SharedString, TextAlign, TextStyle},
};

const ELLIPSIS: &str = "…";

/// OpenType features by their tag.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct FontFeatures(pub Arc<Vec<(String, u32)>>);

/// Families to look in for what the first one lacks.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct FontFallbacks(Arc<Vec<String>>);

impl FontFallbacks {
    pub fn from_fonts(families: Vec<String>) -> Self {
        FontFallbacks(Arc::new(families))
    }
}

/// A stretch of a text that looks otherwise.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct HighlightStyle {
    pub color: Option<Hsla>,
    pub font_weight: Option<FontWeight>,
    pub font_style: Option<FontStyle>,
    pub background_color: Option<Hsla>,
    pub underline: bool,
}

pub(crate) type Marks = Vec<(Range<usize>, HighlightStyle)>;

/// Text laid out: its lines, and what lies under and along them.
pub struct Shaped {
    pub(crate) buffer: Arc<Buffer>,
    width: f32,
    lines: usize,
    line_height: f32,
    /// Its lines already stand where the style wants them in its width.
    pub(crate) aligned: bool,
    /// Grounds behind the glyphs, and lines through or under them (their colour, or the text's).
    pub(crate) grounds: Vec<(Bounds, Hsla)>,
    pub(crate) rules: Vec<(Bounds, Option<Hsla>)>,
}

impl Shaped {
    pub fn width(&self) -> Pixels {
        px(self.width)
    }
    pub fn size(&self) -> Size {
        size(px(self.width.ceil()), px(self.lines as f32 * self.line_height))
    }

    /// Where a byte of a one-line text begins.
    pub fn x_for_index(&self, at: usize) -> Pixels {
        for run in self.buffer.layout_runs().take(1) {
            for g in run.glyphs {
                if g.end > at {
                    // (inside a cluster of several bytes: its share)
                    let part = at.saturating_sub(g.start) as f32 / (g.end - g.start).max(1) as f32;
                    return px(g.x + g.w * part);
                }
            }
        }
        px(self.width)
    }

    /// The byte of a one-line text whose beginning is nearest to a place.
    pub fn closest_index_for_x(&self, x: Pixels) -> usize {
        let mut end = 0;
        for run in self.buffer.layout_runs().take(1) {
            for g in run.glyphs {
                if x.0 < g.x + g.w / 2.0 {
                    return g.start;
                }
                end = g.end;
            }
        }
        end
    }
}

struct Fonts {
    system: Option<SystemFonts>,
    /// A family that was asked for, and the one that is drawn.
    known: HashMap<SharedString, Arc<str>>,
    asked: HashSet<char>,
    shaped: HashMap<u64, (Arc<Shaped>, u64)>,
    turn: u64,
}

thread_local! {
    static FONTS: RefCell<Fonts> = RefCell::new(Fonts {
        system: SystemFonts::open(),
        known: HashMap::new(),
        asked: HashSet::new(),
        shaped: HashMap::new(),
        turn: 0,
    });
}

/// Makes iced's font database without the fonts of the system: fontdb would open every file there is. They come from
/// fontconfig when they are asked for. Call it first, while there is no other thread.
pub fn init() {
    if FONTS.with_borrow(|f| f.system.is_none()) {
        return;
    }
    const FILE: &str = "FONTCONFIG_FILE";
    let was = std::env::var_os(FILE);
    let empty = std::env::temp_dir().join(format!("kurashi-no-fonts-{}.conf", std::process::id()));
    let none = "<?xml version=\"1.0\"?><fontconfig><dir>/var/empty</dir></fontconfig>";
    if std::fs::write(&empty, none).is_err() {
        return;
    }
    // SAFETY: the caller's word that nothing else runs yet.
    unsafe { std::env::set_var(FILE, &empty) };
    let _ = iced_graphics::text::font_system();
    // SAFETY: as above.
    unsafe {
        match was {
            Some(was) => std::env::set_var(FILE, was),
            None => std::env::remove_var(FILE),
        }
    }
    let _ = std::fs::remove_file(empty);
}

pub(crate) fn families() -> Vec<String> {
    FONTS.with_borrow(|f| f.system.as_ref().map(SystemFonts::families).unwrap_or_default())
}

impl Fonts {
    /// The family's faces are in the database from here on; one that is not installed gives fontconfig's choice.
    fn family(&mut self, name: &SharedString, db: &mut iced_graphics::text::cosmic_text::FontSystem) -> Arc<str> {
        if let Some(known) = self.known.get(name) {
            return known.clone();
        }
        let Some(system) = &self.system else { return name.as_str().into() };
        let mut drawn = system.named(name);
        let mut faces = system.faces(&drawn);
        if faces.is_empty() {
            drawn = system.named("sans-serif");
            faces = system.faces(&drawn);
        }
        let drawn: Arc<str> = drawn.into();
        let there = self.known.values().any(|k| *k == drawn);
        self.known.insert(name.clone(), drawn.clone());
        if !there {
            log::debug!("fonts: {name} is {drawn}, {} faces", faces.len());
            for face in faces {
                db.db_mut().push_face_info(face);
            }
        }
        drawn
    }

    fn lay(
        &mut self,
        text: &str,
        t: &TextStyle,
        marks: &Marks,
        width: Option<f32>,
        align: Option<Align>,
    ) -> Shaped {
        let mut system = iced_graphics::text::font_system().write().unwrap_or_else(|e| e.into_inner());
        let system = system.raw();
        let family = self.family(&t.font.family, system);
        for other in t.font.fallbacks.iter().flat_map(|f| f.0.iter()) {
            self.family(&other.into(), system);
        }
        let pictures = text.chars().any(emoji).then(|| self.family(&"emoji".into(), system));
        let mut features = CosmicFeatures::new();
        for (tag, on) in t.font.features.0.iter() {
            if let Ok(tag) = <&[u8; 4]>::try_from(tag.as_bytes()) {
                features.set(FeatureTag::new(tag), *on);
            }
        }
        let attrs = |mark: Option<&HighlightStyle>, picture: bool| {
            let weight = mark.and_then(|m| m.font_weight).unwrap_or(t.font.weight).0;
            let slant = mark.and_then(|m| m.font_style).unwrap_or(t.font.style);
            let name = pictures.as_deref().filter(|_| picture).unwrap_or(&family);
            let attrs = Attrs::new()
                .family(Family::Name(name))
                .weight(Weight(weight.round().clamp(1.0, 1000.0) as u16))
                .style(if slant == FontStyle::Italic { Slant::Italic } else { Slant::Normal })
                .font_features(features.clone());
            match mark.and_then(|m| m.color) {
                Some(c) => attrs.color(iced_graphics::text::to_color(c.iced())),
                None => attrs,
            }
        };
        // Runs of one look, cut where pictures begin and end.
        let mut spans: Vec<(&str, Attrs)> = Vec::new();
        let mut cuts: Vec<usize> = marks.iter().flat_map(|(r, _)| [r.start, r.end]).collect();
        if pictures.is_some() {
            let mut was = false;
            for (i, c) in text.char_indices() {
                // (joiners and variants stay with the picture before them)
                let is = emoji(c) || was && matches!(c, '\u{200d}' | '\u{fe0f}');
                if is != was {
                    cuts.push(i);
                }
                was = is;
            }
        }
        cuts.push(text.len());
        cuts.sort_unstable();
        let mut from = 0;
        for to in cuts {
            if to > from && to <= text.len() {
                let mark = marks.iter().find(|(r, _)| r.start <= from && from < r.end).map(|(_, m)| m);
                let part = &text[from..to];
                spans.push((part, attrs(mark, pictures.is_some() && part.starts_with(emoji))));
                from = to;
            }
        }
        let line_height = t.line();
        let mut buffer = Buffer::new(system, Metrics::new(t.size.max(1.0), line_height));
        buffer.set_size(system, width, None);
        buffer.set_wrap(system, if t.nowrap || width.is_none() { Wrap::None } else { Wrap::WordOrGlyph });
        for again in [true, false] {
            buffer.set_rich_text(system, spans.iter().cloned(), &attrs(None, false), Shaping::Advanced, align);
            if !again || self.system.is_none() {
                break;
            }
            // A character no loaded font has brings its font in.
            let mut lacks: Vec<char> = Vec::new();
            for run in buffer.layout_runs() {
                for g in run.glyphs.iter().filter(|g| g.glyph_id == 0) {
                    lacks.extend(run.text[g.start..].chars().next().filter(|c| !c.is_control()));
                }
            }
            let before = self.known.len();
            for c in lacks {
                if self.asked.insert(c)
                    && let Some(name) = self.system.as_ref().and_then(|s| s.family_for(c))
                {
                    self.family(&name.into(), system);
                }
            }
            if self.known.len() == before {
                break;
            }
        }
        let (mut wide, mut lines) = (0.0_f32, 0);
        let (mut grounds, mut rules) = (Vec::new(), Vec::new());
        let mut offsets = Vec::new();
        let mut at = 0;
        for line in &buffer.lines {
            offsets.push(at);
            at += line.text().len() + line.ending().as_str().len();
        }
        let plain = !t.underline && !t.strike && marks.is_empty();
        for run in buffer.layout_runs() {
            wide = wide.max(run.line_w);
            lines += 1;
            if plain {
                continue;
            }
            let mut rule = |from: f32, to: f32, y: f32, color| {
                rules.push((Bounds::new(point(px(from), px(y)), size(px(to - from), px(1.0))), color));
            };
            let end = run.glyphs.last().map_or(0.0, |g| g.x + g.w);
            if t.underline {
                rule(0.0, end, run.line_y + 2.0, None);
            }
            if t.strike {
                rule(0.0, end, run.line_y - t.size * 0.3, None);
            }
            for (range, mark) in marks {
                let inside = |g: &&iced_graphics::text::cosmic_text::LayoutGlyph| {
                    range.contains(&(offsets[run.line_i] + g.start))
                };
                let Some(first) = run.glyphs.iter().find(inside) else { continue };
                let Some(last) = run.glyphs.iter().rev().find(inside) else { continue };
                let (a, b) = (first.x, last.x + last.w);
                if mark.underline {
                    rule(a, b, run.line_y + 2.0, mark.color);
                }
                if let Some(color) = mark.background_color {
                    let place = Bounds::new(point(px(a), px(run.line_top)), size(px(b - a), px(run.line_height)));
                    grounds.push((place, color));
                }
            }
        }
        Shaped {
            buffer: Arc::new(buffer),
            width: wide,
            lines: lines.max(1),
            line_height,
            aligned: align.is_some(),
            grounds,
            rules,
        }
    }

    fn get(
        &mut self,
        text: &str,
        t: &TextStyle,
        marks: &Marks,
        width: Option<f32>,
        align: Option<Align>,
    ) -> Arc<Shaped> {
        let mut h = FxHasher::default();
        text.hash(&mut h);
        let f: &Font = &t.font;
        (&f.family, &f.features, &f.fallbacks, f.weight.0.to_bits(), f.style).hash(&mut h);
        (t.size.to_bits(), t.line_height.to_bits(), t.nowrap, t.underline, t.strike).hash(&mut h);
        (width.map(f32::to_bits), align.map(|a| a as u8)).hash(&mut h);
        for (range, m) in marks {
            range.hash(&mut h);
            (format!("{m:?}")).hash(&mut h);
        }
        let key = h.finish();
        if let Some((shaped, used)) = self.shaped.get_mut(&key) {
            *used = self.turn;
            return shaped.clone();
        }
        let shaped = Arc::new(self.lay(text, t, marks, width, align));
        self.shaped.insert(key, (shaped.clone(), self.turn));
        shaped
    }

    /// The text within a width: wrapped or on one line, cut with an ellipsis where the style says so.
    fn fit(&mut self, text: &str, t: &TextStyle, marks: &Marks, width: Option<f32>) -> Arc<Shaped> {
        let natural = self.get(text, t, marks, None, None);
        let Some(width) = width else { return natural };
        // (a rounded layout may be a hair narrower than the text)
        let most = if t.nowrap { Some(1) } else { t.clamp };
        let alone = natural.lines == 1 || t.align == TextAlign::Left;
        if alone && natural.width <= width + 0.6 && most.is_none_or(|n| natural.lines <= n) {
            return natural;
        }
        if t.nowrap && !t.ellipsis {
            return natural;
        }
        let align = match t.align {
            TextAlign::Left => None,
            TextAlign::Center => Some(Align::Center),
            TextAlign::Right => Some(Align::Right),
        };
        let (lines, room) = (most.unwrap_or(usize::MAX), width.max(1.0));
        let laid = if t.nowrap { natural } else { self.get(text, t, marks, Some(room), align) };
        if !(t.ellipsis || t.clamp.is_some()) || laid.lines <= lines && laid.width <= room + 0.6 {
            return laid;
        }
        let dots = self.get(ELLIPSIS, t, &Vec::new(), None, None).width;
        let mut cut = 0;
        let mut start = 0;
        let mut offsets = Vec::new();
        for line in &laid.buffer.lines {
            offsets.push(start);
            start += line.text().len() + line.ending().as_str().len();
        }
        if let Some(run) = laid.buffer.layout_runs().take(lines).last() {
            let from = run.glyphs.first().map_or(0.0, |g| g.x);
            cut = offsets[run.line_i] + run.glyphs.first().map_or(0, |g| g.start);
            for g in run.glyphs {
                if g.x + g.w - from + dots > room {
                    break;
                }
                cut = offsets[run.line_i] + g.end;
            }
        }
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        let short = format!("{}{ELLIPSIS}", text[..cut].trim_end());
        let marks = marks
            .iter()
            .filter(|(r, _)| r.start < cut)
            .map(|(r, m)| (r.start..r.end.min(cut), *m))
            .collect::<Marks>();
        self.get(&short, t, &marks, (!t.nowrap).then_some(room), if t.nowrap { None } else { align })
    }
}

/// Text laid out for a width, or as long as it is.
pub(crate) fn shape(text: &str, t: &TextStyle, marks: &Marks, width: Option<f32>) -> Arc<Shaped> {
    FONTS.with_borrow_mut(|f| f.fit(text, t, marks, width))
}

/// One line as it is, for a text field; the marked part is underlined.
pub fn line(text: &str, t: &TextStyle, marked: Option<Range<usize>>) -> Arc<Shaped> {
    let marks = marked.map(|r| (r, HighlightStyle { underline: true, ..Default::default() })).into_iter().collect();
    FONTS.with_borrow_mut(|f| f.get(text, &TextStyle { nowrap: true, ..t.clone() }, &marks, None, None))
}

/// A window has drawn: lines no window has asked for in a while are forgotten.
pub(crate) fn turn() {
    FONTS.with_borrow_mut(|f| {
        f.turn += 1;
        if f.turn.is_multiple_of(64) {
            let old = f.turn.saturating_sub(256);
            f.shaped.retain(|_, (_, used)| *used > old);
            f.shaped.shrink_to_fit();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style() -> TextStyle {
        TextStyle { size: 14.0, line_height: 20.0, ..Default::default() }
    }

    #[test]
    fn text_wraps_and_is_cut() {
        if SystemFonts::open().is_none() {
            eprintln!("skipped: no fontconfig here");
            return;
        }
        let long = "a rather long sentence that has no room on one line";
        let all = shape(long, &style(), &Vec::new(), None);
        assert_eq!(all.lines, 1);
        let wrapped = shape(long, &style(), &Vec::new(), Some(100.0));
        assert!(wrapped.lines > 1 && wrapped.width <= 100.0);
        let one = TextStyle { nowrap: true, ellipsis: true, ..style() };
        let cut = shape(long, &one, &Vec::new(), Some(100.0));
        assert!(cut.lines == 1 && cut.width <= 100.0 && cut.buffer.lines[0].text().ends_with(ELLIPSIS));
        let two = TextStyle { clamp: Some(2), ellipsis: true, ..style() };
        let cut = shape(long, &two, &Vec::new(), Some(100.0));
        assert!(cut.lines == 2 && cut.buffer.lines[0].text().ends_with(ELLIPSIS));
    }

    #[test]
    fn a_place_on_a_line_is_a_byte_of_it() {
        if SystemFonts::open().is_none() {
            return;
        }
        let shaped = line("暮らし ok", &style(), None);
        let after = shaped.x_for_index(3);
        assert!(after.0 > 0.0);
        assert_eq!(shaped.closest_index_for_x(after), 3);
        assert_eq!(shaped.closest_index_for_x(px(10_000.0)), "暮らし ok".len());
    }
}
