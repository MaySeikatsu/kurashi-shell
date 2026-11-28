//! A card's HTML as blocks the shell draws itself (docs/ux/anki.md "Card formatting"). Qt's RichText has no `<ruby>`, and a
//! card is the user's HTML and CSS: so the daemon reads it into a small, safe list — paragraphs of styled runs (a run may
//! carry a reading: ruby), images from the collection's media folder, rules, sounds and the type-in box — and the views
//! never see HTML. Scripts, styles, frames, event handlers and every remote address are dropped. The note type's own
//! colours are left to the theme; a colour inside a field carries meaning (pitch accent, gender) and is kept as one of the
//! theme's four data colours by its hue.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Map, Value, json};

/// How a run is drawn. `size` is a step: -1 small, 0 the card's size, 1–3 larger. `color` and `hl` are data colours 1–4
/// (0: none).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub b: bool,
    pub i: bool,
    pub u: bool,
    pub small: bool,
    pub size: i8,
    pub color: u8,
    pub hl: u8,
    pub cloze: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub t: String,
    /// The reading over `t` (ruby); empty for none.
    pub r: String,
    pub st: Style,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    P {
        align: char,
        runs: Vec<Run>,
    },
    Img(String),
    Hr,
    /// The side's `n`-th sound and its file name in the media folder.
    Sound {
        n: usize,
        file: String,
    },
    /// `[[type:…]]`: the box the answer is typed into.
    Type,
    /// Something left out, said in words (an i18n key).
    Note(&'static str),
}

pub const REMOTE_IMAGE: &str = "mod-anki.card.remote_image";
pub const MISSING_IMAGE: &str = "mod-anki.card.missing_image";

/// Where the HTML comes from and what it may reach.
#[derive(Clone, Debug, Default)]
pub struct Ctx<'a> {
    /// The collection's media folder: images and sounds are files there, nothing else.
    pub media: Option<&'a Path>,
    /// The note type's CSS (`cardsInfo.css`).
    pub css: &'a str,
    /// The side's sounds in order, for Anki's `[anki:play:q:N]` marks.
    pub sounds: &'a [String],
    /// Raw field text: `漢字[かんじ]` is ruby (Anki's furigana notation).
    pub brackets: bool,
}

/// A note type's styling, read as far as the shell uses it: the card's alignment and base size, and the rules of single
/// classes (`.expression { font-size: 48px; color: … }`).
#[derive(Clone, Debug, Default)]
struct Css {
    align: Option<char>,
    base_px: f32,
    classes: BTreeMap<String, Vec<(String, String)>>,
}

fn parse_css(css: &str) -> Css {
    let mut out = Css {
        base_px: 20.0,
        ..Css::default()
    };
    let text = strip_comments(css);
    let mut rest = text.as_str();
    while let Some(open) = rest.find('{') {
        let selectors = &rest[..open];
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        let decls = parse_decls(&rest[open + 1..open + close]);
        rest = &rest[open + close + 1..];
        // An at-rule's own block (`@media … { .x { … } }`) is skipped as a whole: its first inner rule is read as
        // ordinary, which is close enough for a card.
        for sel in selectors.split(',') {
            let sel = sel
                .trim()
                .trim_start_matches(|c: char| c == '@' || c.is_alphanumeric());
            let sel = sel.trim();
            if sel == ".card" {
                for (k, v) in &decls {
                    match k.as_str() {
                        "text-align" => out.align = align_of(v),
                        "font-size" => {
                            if let Some(px) = font_px(v, 20.0) {
                                out.base_px = px;
                            }
                        }
                        _ => {}
                    }
                }
            } else if let Some(class) = sel.strip_prefix('.')
                && !class.is_empty()
                && class
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
            {
                out.classes
                    .entry(class.to_string())
                    .or_default()
                    .extend(decls.iter().cloned());
            }
        }
    }
    out
}

fn strip_comments(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        match rest[i + 2..].find("*/") {
            Some(j) => rest = &rest[i + 2 + j + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

fn parse_decls(s: &str) -> Vec<(String, String)> {
    s.split(';')
        .filter_map(|d| {
            let (k, v) = d.split_once(':')?;
            let v = v.trim().trim_end_matches("!important").trim();
            Some((k.trim().to_ascii_lowercase(), v.to_string()))
        })
        .collect()
}

fn align_of(v: &str) -> Option<char> {
    match v.trim().to_ascii_lowercase().as_str() {
        "left" | "start" | "justify" => Some('l'),
        "right" | "end" => Some('r'),
        "center" | "centre" => Some('c'),
        _ => None,
    }
}

/// A CSS font size in px; `parent` for relative units.
fn font_px(v: &str, parent: f32) -> Option<f32> {
    let v = v.trim().to_ascii_lowercase();
    let num = |suffix: &str| {
        v.strip_suffix(suffix)
            .and_then(|n| n.trim().parse::<f32>().ok())
    };
    if let Some(n) = num("px") {
        return Some(n);
    }
    if let Some(n) = num("rem") {
        return Some(n * 16.0);
    }
    if let Some(n) = num("em") {
        return Some(n * parent);
    }
    if let Some(n) = num("%") {
        return Some(n / 100.0 * parent);
    }
    if let Some(n) = num("pt") {
        return Some(n * 4.0 / 3.0);
    }
    Some(match v.as_str() {
        "xx-small" | "x-small" | "small" => parent * 0.8,
        "smaller" => parent * 0.83,
        "medium" => parent,
        "large" | "larger" => parent * 1.2,
        "x-large" => parent * 1.5,
        "xx-large" => parent * 2.0,
        "xxx-large" => parent * 3.0,
        _ => return None,
    })
}

/// A size step from a size relative to the card's.
fn step_of(ratio: f32) -> i8 {
    if ratio < 0.86 {
        -1
    } else if ratio < 1.12 {
        0
    } else if ratio < 1.45 {
        1
    } else if ratio < 1.9 {
        2
    } else {
        3
    }
}

/// A colour as one of the theme's data colours (1 cool, 2 green, 3 warm, 4 red) by hue; 0 for a grey, a black or a white
/// (the theme's ink is right for those).
pub fn data_color(v: &str) -> u8 {
    let v = v.trim().to_ascii_lowercase();
    if let Some(n) = named_color(&v) {
        return n;
    }
    let Some((r, g, b)) = rgb_of(&v) else {
        return 0;
    };
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d < 0.08 || l < 0.1 || l > 0.94 {
        return 0;
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    if s < 0.22 {
        return 0;
    }
    let h = if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    hue_index(h)
}

fn hue_index(h: f32) -> u8 {
    if !(18.0..335.0).contains(&h) {
        4
    } else if h < 70.0 {
        3
    } else if h < 170.0 {
        2
    } else {
        1
    }
}

fn named_color(v: &str) -> Option<u8> {
    Some(match v {
        "red" | "crimson" | "firebrick" | "darkred" | "maroon" | "pink" | "deeppink"
        | "hotpink" | "tomato" | "orangered" => 4,
        "orange" | "darkorange" | "gold" | "yellow" | "coral" | "brown" | "chocolate"
        | "goldenrod" => 3,
        "green" | "lime" | "darkgreen" | "olive" | "seagreen" | "forestgreen" | "limegreen"
        | "teal" => 2,
        "blue" | "navy" | "royalblue" | "dodgerblue" | "steelblue" | "skyblue" | "cyan"
        | "aqua" | "purple" | "violet" | "magenta" | "fuchsia" | "indigo" | "darkblue"
        | "mediumblue" | "slateblue" => 1,
        "black" | "white" | "gray" | "grey" | "silver" | "darkgray" | "darkgrey" | "lightgray"
        | "lightgrey" | "inherit" | "initial" | "currentcolor" | "transparent" => 0,
        _ => return None,
    })
}

fn rgb_of(v: &str) -> Option<(u8, u8, u8)> {
    if let Some(hex) = v.strip_prefix('#') {
        let hex: String = hex.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
        let n = |s: &str| u8::from_str_radix(s, 16).ok();
        return match hex.len() {
            3 | 4 => {
                let d: Vec<String> = hex.chars().take(3).map(|c| format!("{c}{c}")).collect();
                Some((n(&d[0])?, n(&d[1])?, n(&d[2])?))
            }
            6 | 8 => Some((n(&hex[0..2])?, n(&hex[2..4])?, n(&hex[4..6])?)),
            _ => None,
        };
    }
    let inner = v
        .strip_prefix("rgba(")
        .or_else(|| v.strip_prefix("rgb("))?
        .trim_end_matches(')');
    let parts: Vec<u8> = inner
        .split([',', ' ', '/'])
        .filter(|p| !p.is_empty())
        .take(3)
        .filter_map(|p| {
            p.trim()
                .parse::<f32>()
                .ok()
                .map(|f| f.clamp(0.0, 255.0) as u8)
        })
        .collect();
    (parts.len() == 3).then(|| (parts[0], parts[1], parts[2]))
}

/// What an element's style and class say for a run.
fn apply_decls(st: &mut Style, align: &mut Option<char>, decls: &[(String, String)], base_px: f32) {
    for (k, v) in decls {
        let lv = v.to_ascii_lowercase();
        match k.as_str() {
            "color" => st.color = data_color(v),
            "background-color" | "background" => {
                st.hl = data_color(v.split_whitespace().next().unwrap_or(""))
            }
            "font-weight" => {
                st.b = lv == "bold" || lv == "bolder" || lv.parse::<u32>().is_ok_and(|n| n >= 600)
            }
            "font-style" => st.i = lv == "italic" || lv == "oblique",
            "text-decoration" | "text-decoration-line" => st.u = lv.contains("underline"),
            "font-size" => {
                if let Some(px) = font_px(v, base_px) {
                    st.size = step_of(px / base_px);
                }
            }
            "text-align" => {
                if let Some(a) = align_of(v) {
                    *align = Some(a);
                }
            }
            _ => {}
        }
    }
}

const SKIP: [&str; 16] = [
    "script", "style", "iframe", "object", "embed", "head", "title", "noscript", "svg", "math",
    "template", "audio", "video", "canvas", "select", "textarea",
];
const BLOCK: [&str; 24] = [
    "div",
    "p",
    "br",
    "li",
    "ul",
    "ol",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "tr",
    "table",
    "blockquote",
    "center",
    "section",
    "article",
    "header",
    "footer",
    "dl",
    "dt",
    "dd",
    "pre",
];

struct Tag {
    name: String,
    close: bool,
    attrs: BTreeMap<String, String>,
}

fn parse_tag(inner: &str) -> Tag {
    let inner = inner.trim().trim_end_matches('/');
    let (close, inner) = match inner.strip_prefix('/') {
        Some(r) => (true, r.trim_start()),
        None => (false, inner),
    };
    let name_end = inner
        .find(|c: char| c.is_whitespace())
        .unwrap_or(inner.len());
    let name = inner[..name_end].to_ascii_lowercase();
    let mut attrs = BTreeMap::new();
    let mut rest = inner[name_end..].trim_start();
    while !rest.is_empty() {
        let key_end = rest
            .find(|c: char| c == '=' || c.is_whitespace())
            .unwrap_or(rest.len());
        let key = rest[..key_end].to_ascii_lowercase();
        rest = rest[key_end..].trim_start();
        let mut value = String::new();
        if let Some(r) = rest.strip_prefix('=') {
            let r = r.trim_start();
            if let Some(q) = r.chars().next().filter(|c| *c == '"' || *c == '\'') {
                let body = &r[1..];
                let end = body.find(q).unwrap_or(body.len());
                value = body[..end].to_string();
                rest = body.get(end + 1..).unwrap_or("").trim_start();
            } else {
                let end = r.find(|c: char| c.is_whitespace()).unwrap_or(r.len());
                value = r[..end].to_string();
                rest = r[end..].trim_start();
            }
        }
        if !key.is_empty() {
            attrs.insert(key, decode_entities(&value));
        }
    }
    Tag { name, close, attrs }
}

/// `&amp;`, `&lt;`, `&nbsp;`, `&#12354;`, `&#x3042;` and the few others a card uses.
pub fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let end = tail.find(';').filter(|e| *e <= 10);
        let decoded = end.and_then(|e| {
            let name = &tail[1..e];
            let ch = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" | "#39" => Some('\''),
                "nbsp" => Some('\u{a0}'),
                "ensp" | "emsp" | "thinsp" => Some(' '),
                "ndash" => Some('–'),
                "mdash" => Some('—'),
                "hellip" => Some('…'),
                "middot" => Some('·'),
                _ => name
                    .strip_prefix("#x")
                    .or_else(|| name.strip_prefix("#X"))
                    .and_then(|h| u32::from_str_radix(h, 16).ok())
                    .or_else(|| name.strip_prefix('#').and_then(|d| d.parse().ok()))
                    .and_then(char::from_u32),
            };
            ch.map(|c| (c, e))
        });
        match decoded {
            Some((c, e)) => {
                out.push(c);
                rest = &tail[e + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

struct Builder<'a> {
    ctx: &'a Ctx<'a>,
    css: Css,
    blocks: Vec<Block>,
    runs: Vec<Run>,
    align: char,
    /// Open inline elements: tag, the style inside it, the alignment it set.
    stack: Vec<(String, Style, Option<char>)>,
    /// Inside `<ruby>`: the base so far and the reading so far.
    ruby: Option<(String, String)>,
    in_rt: bool,
    in_rp: bool,
    last_space: bool,
}

impl<'a> Builder<'a> {
    fn style(&self) -> Style {
        self.stack.last().map(|s| s.1.clone()).unwrap_or_default()
    }

    fn block_align(&self) -> char {
        self.stack
            .iter()
            .rev()
            .find_map(|s| s.2)
            .unwrap_or(self.align)
    }

    fn flush(&mut self) {
        // A paragraph's trailing space goes.
        if let Some(last) = self.runs.last_mut()
            && last.r.is_empty()
        {
            let trimmed = last.t.trim_end().len();
            last.t.truncate(trimmed);
        }
        let runs: Vec<Run> = std::mem::take(&mut self.runs)
            .into_iter()
            .filter(|r| !r.t.is_empty())
            .collect();
        if !runs.is_empty() {
            self.blocks.push(Block::P {
                align: self.block_align(),
                runs,
            });
        }
        self.last_space = true;
    }

    fn push_run(&mut self, t: &str, r: &str) {
        if t.is_empty() {
            return;
        }
        let st = self.style();
        if r.is_empty()
            && let Some(last) = self.runs.last_mut()
            && last.r.is_empty()
            && last.st == st
        {
            last.t.push_str(t);
            return;
        }
        self.runs.push(Run {
            t: t.to_string(),
            r: r.to_string(),
            st,
        });
    }

    /// Text between tags: whitespace collapsed, sounds and the type-in box taken out, furigana brackets read in raw fields.
    fn text(&mut self, raw: &str) {
        if self.in_rp {
            return;
        }
        let decoded = decode_entities(raw);
        let mut collapsed = String::with_capacity(decoded.len());
        for c in decoded.chars() {
            if c.is_whitespace() && c != '\u{a0}' {
                if !self.last_space {
                    collapsed.push(' ');
                    self.last_space = true;
                }
            } else {
                collapsed.push(if c == '\u{a0}' { ' ' } else { c });
                self.last_space = false;
            }
        }
        if let Some((base, reading)) = self.ruby.as_mut() {
            if self.in_rt {
                reading.push_str(collapsed.trim());
            } else {
                base.push_str(&collapsed);
            }
            return;
        }
        self.marks(&collapsed);
    }

    fn marks(&mut self, text: &str) {
        let mut rest = text;
        while !rest.is_empty() {
            let next = [
                rest.find("[sound:"),
                rest.find("[anki:play:"),
                rest.find("[[type:"),
            ]
            .into_iter()
            .flatten()
            .min();
            let Some(at) = next else {
                self.plain(rest);
                return;
            };
            self.plain(&rest[..at]);
            let tail = &rest[at..];
            let Some(end) = tail.find(']') else {
                self.plain(tail);
                return;
            };
            if let Some(file) = tail[..end].strip_prefix("[sound:") {
                self.flush();
                let n = self
                    .blocks
                    .iter()
                    .filter(|b| matches!(b, Block::Sound { .. }))
                    .count();
                self.blocks.push(Block::Sound {
                    n,
                    file: file.to_string(),
                });
                rest = &tail[end + 1..];
            } else if let Some(mark) = tail[..end].strip_prefix("[anki:play:") {
                self.flush();
                let n: usize = mark
                    .rsplit(':')
                    .next()
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0);
                if let Some(file) = self.ctx.sounds.get(n) {
                    self.blocks.push(Block::Sound {
                        n,
                        file: file.clone(),
                    });
                }
                rest = &tail[end + 1..];
            } else {
                // `[[type:Field]]`: the box, then whatever follows its closing `]]`.
                self.flush();
                self.blocks.push(Block::Type);
                rest = tail[end..].strip_prefix("]]").unwrap_or(&tail[end + 1..]);
            }
        }
    }

    /// Text with Anki's furigana brackets read when this is a raw field: ` 漢字[かんじ]` (a space before ends the word
    /// before it, as Anki's own filter).
    fn plain(&mut self, text: &str) {
        if !self.ctx.brackets || !text.contains('[') {
            self.push_run(text, "");
            return;
        }
        let mut rest = text;
        while let Some(open) = rest.find('[') {
            let Some(close) = rest[open..].find(']').map(|c| open + c) else {
                break;
            };
            let before = &rest[..open];
            let base_start = before.rfind([' ', '>']).map(|i| i + 1).unwrap_or(0);
            let base = &before[base_start..];
            let reading = &rest[open + 1..close];
            if base.is_empty() || reading.is_empty() {
                self.push_run(&rest[..=close], "");
            } else {
                // The space that delimits the word is not drawn.
                let lead = before[..base_start]
                    .strip_suffix(' ')
                    .unwrap_or(&before[..base_start]);
                self.push_run(lead, "");
                self.push_run(base, reading);
            }
            rest = &rest[close + 1..];
        }
        self.push_run(rest, "");
    }

    fn open_inline(&mut self, tag: &Tag) {
        let mut st = self.style();
        let mut align = None;
        match tag.name.as_str() {
            "b" | "strong" => st.b = true,
            "i" | "em" | "cite" | "var" => st.i = true,
            "u" | "ins" => st.u = true,
            "sub" | "sup" | "small" => st.small = true,
            "big" => st.size = st.size.max(1),
            "mark" => st.hl = 3,
            "h1" => {
                st.size = 3;
                st.b = true;
            }
            "h2" => {
                st.size = 2;
                st.b = true;
            }
            "h3" | "h4" => {
                st.size = 1;
                st.b = true;
            }
            "center" => align = Some('c'),
            "font" => {
                if let Some(c) = tag.attrs.get("color") {
                    st.color = data_color(c);
                }
                if let Some(s) = tag
                    .attrs
                    .get("size")
                    .and_then(|s| s.trim().parse::<i8>().ok())
                {
                    st.size = (s - 3).clamp(-1, 3);
                }
            }
            _ => {}
        }
        if let Some(a) = tag.attrs.get("align").and_then(|a| align_of(a)) {
            align = Some(a);
        }
        if let Some(classes) = tag.attrs.get("class") {
            for class in classes.split_whitespace() {
                if class == "cloze" {
                    st.cloze = true;
                }
                if let Some(decls) = self.css.classes.get(class).cloned() {
                    apply_decls(&mut st, &mut align, &decls, self.css.base_px);
                }
            }
        }
        if let Some(style) = tag.attrs.get("style") {
            apply_decls(&mut st, &mut align, &parse_decls(style), self.css.base_px);
        }
        self.stack.push((tag.name.clone(), st, align));
    }

    fn close_inline(&mut self, name: &str) {
        if let Some(pos) = self.stack.iter().rposition(|(n, ..)| n == name) {
            self.stack.truncate(pos);
        }
    }

    fn image(&mut self, tag: &Tag) {
        let Some(src) = tag.attrs.get("src").map(|s| s.trim().to_string()) else {
            return;
        };
        self.flush();
        if src.contains("://") || src.starts_with("//") || src.starts_with("data:") {
            self.blocks.push(Block::Note(REMOTE_IMAGE));
            return;
        }
        let name = percent_decode(&src);
        let safe = !name.is_empty() && !name.contains('/') && !name.starts_with('.');
        match self.ctx.media.map(|m| m.join(&name)) {
            Some(path) if safe && path.is_file() => self.blocks.push(Block::Img(format!(
                "file://{}",
                percent_encode_path(&path.to_string_lossy())
            ))),
            _ => self.blocks.push(Block::Note(MISSING_IMAGE)),
        }
    }

    fn tag(&mut self, tag: Tag) {
        let name = tag.name.as_str();
        match (name, tag.close) {
            ("ruby", false) => {
                self.ruby = Some((String::new(), String::new()));
            }
            ("ruby", true) => {
                if let Some((base, reading)) = self.ruby.take() {
                    self.push_run(base.trim(), reading.trim());
                }
                self.in_rt = false;
                self.in_rp = false;
            }
            ("rt", open) if self.ruby.is_some() => {
                self.in_rt = !open;
                if open {
                    // `</rt>`: one base and its reading are done; the next pair begins (`漢<rt>かん</rt>字<rt>じ</rt>`).
                    if let Some((base, reading)) = self.ruby.as_mut() {
                        let (b, r) = (std::mem::take(base), std::mem::take(reading));
                        self.push_run(b.trim(), r.trim());
                    }
                }
            }
            ("rp", close) => self.in_rp = !close,
            ("rb", _) => {}
            ("hr", _) => {
                self.flush();
                self.blocks.push(Block::Hr);
            }
            ("img", false) => self.image(&tag),
            ("li", false) => {
                self.flush();
                self.open_inline(&tag);
                self.push_run("• ", "");
                self.last_space = true;
            }
            ("td" | "th", false) => {
                if !self.runs.is_empty() {
                    self.push_run(" · ", "");
                    self.last_space = true;
                }
            }
            (n, close) if BLOCK.contains(&n) => {
                self.flush();
                if n != "br" {
                    if close {
                        self.close_inline(n);
                    } else {
                        self.open_inline(&tag);
                    }
                }
            }
            (_, false) => self.open_inline(&tag),
            (n, true) => self.close_inline(n),
        }
    }
}

/// `%E7%8C%AB.jpg` → `猫.jpg` (Anki writes some names encoded).
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(b) = u8::from_str_radix(
                std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("zz"),
                16,
            )
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

/// A path as a `file://` URL's path: what a URL cannot carry as it is, encoded.
fn percent_encode_path(p: &str) -> String {
    let mut out = String::with_capacity(p.len());
    for c in p.chars() {
        match c {
            ' ' => out.push_str("%20"),
            '#' => out.push_str("%23"),
            '?' => out.push_str("%3F"),
            '%' => out.push_str("%25"),
            _ => out.push(c),
        }
    }
    out
}

/// The card's HTML as blocks.
pub fn blocks(html: &str, ctx: &Ctx) -> Vec<Block> {
    let css = parse_css(ctx.css);
    let mut b = Builder {
        ctx,
        align: css.align.unwrap_or('c'),
        css,
        blocks: Vec::new(),
        runs: Vec::new(),
        stack: Vec::new(),
        ruby: None,
        in_rt: false,
        in_rp: false,
        last_space: true,
    };
    let mut rest = html;
    while !rest.is_empty() {
        let Some(lt) = rest.find('<') else {
            b.text(rest);
            break;
        };
        if lt > 0 {
            b.text(&rest[..lt]);
        }
        rest = &rest[lt..];
        if let Some(body) = rest.strip_prefix("<!--") {
            rest = body.find("-->").map(|e| &body[e + 3..]).unwrap_or("");
            continue;
        }
        let Some(gt) = tag_end(rest) else {
            // A lone `<` is text.
            b.text("<");
            rest = &rest[1..];
            continue;
        };
        let tag = parse_tag(&rest[1..gt]);
        rest = &rest[gt + 1..];
        if tag.name.is_empty() || tag.name.starts_with('!') || tag.name.starts_with('?') {
            continue;
        }
        if !tag.close && SKIP.contains(&tag.name.as_str()) {
            let close = format!("</{}", tag.name);
            rest = find_ci(rest, &close)
                .and_then(|i| rest[i..].find('>').map(|j| &rest[i + j + 1..]))
                .unwrap_or("");
            continue;
        }
        b.tag(tag);
    }
    if let Some((base, reading)) = b.ruby.take() {
        b.push_run(base.trim(), reading.trim());
    }
    b.flush();
    b.blocks
}

/// The end of a tag that starts at 0 (`<`), quotes respected.
fn tag_end(s: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in s.char_indices().skip(1) {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '>') => return Some(i),
            (None, '<') => return None,
            _ => {}
        }
    }
    None
}

fn find_ci(hay: &str, needle: &str) -> Option<usize> {
    hay.to_ascii_lowercase().find(&needle.to_ascii_lowercase())
}

/// A field or a card as plain text: tags gone, entities decoded, furigana brackets read (the base kept), sounds and
/// the type-in mark out. For search rows, the duplicate check and the type-in's expected answer.
pub fn plain(html: &str) -> String {
    let ctx = Ctx {
        brackets: true,
        ..Ctx::default()
    };
    let mut out = String::new();
    for b in blocks(html, &ctx) {
        if let Block::P { runs, .. } = b {
            if !out.is_empty() {
                out.push(' ');
            }
            for r in runs {
                out.push_str(&r.t);
            }
        }
    }
    out.trim().to_string()
}

/// The readings of a raw field (`日本語[にほんご]` → `にほんご`), joined: what the launcher matches kana against.
pub fn reading(html: &str) -> String {
    let ctx = Ctx {
        brackets: true,
        ..Ctx::default()
    };
    let mut out = String::new();
    for b in blocks(html, &ctx) {
        if let Block::P { runs, .. } = b {
            for r in runs {
                out.push_str(if r.r.is_empty() { &r.t } else { &r.r });
            }
        }
    }
    out
}

fn run_json(r: &Run) -> Value {
    let mut m = Map::new();
    m.insert("t".into(), json!(r.t));
    if !r.r.is_empty() {
        m.insert("r".into(), json!(r.r));
    }
    let st = &r.st;
    for (k, on) in [
        ("b", st.b),
        ("i", st.i),
        ("u", st.u),
        ("sm", st.small),
        ("cz", st.cloze),
    ] {
        if on {
            m.insert(k.into(), json!(true));
        }
    }
    if st.size != 0 {
        m.insert("s".into(), json!(st.size));
    }
    if st.color != 0 {
        m.insert("c".into(), json!(st.color));
    }
    if st.hl != 0 {
        m.insert("hl".into(), json!(st.hl));
    }
    Value::Object(m)
}

/// The blocks as the documents carry them (fixtures `snap_mod_anki*.json`): `{k: p, a, runs, ruby?}` · `{k: img, src}` ·
/// `{k: hr}` · `{k: sound, n, file}` · `{k: type}` · `{k: note, key}`.
pub fn to_json(blocks: &[Block]) -> Value {
    Value::Array(
        blocks
            .iter()
            .map(|b| match b {
                Block::P { align, runs } => {
                    let mut m = json!({"k": "p", "a": align.to_string(), "runs": runs.iter().map(run_json).collect::<Vec<_>>()});
                    if runs.iter().any(|r| !r.r.is_empty()) {
                        m["ruby"] = json!(true);
                    }
                    m
                }
                Block::Img(src) => json!({"k": "img", "src": src}),
                Block::Hr => json!({"k": "hr"}),
                Block::Sound { n, file } => json!({"k": "sound", "n": n, "file": file}),
                Block::Type => json!({"k": "type"}),
                Block::Note(key) => json!({"k": "note", "key": key}),
            })
            .collect(),
    )
}

/// The sounds a template side plays, in order: the `[sound:…]` of each field it shows, in the order it names them
/// (`{{Audio}}`, `{{furigana:Reading}}`…); `{{FrontSide}}` stands for `front`. Anki's `[anki:play:q:N]` counts the same
/// way.
pub fn template_sounds(
    template: &str,
    fields: &BTreeMap<String, String>,
    front: &[String],
) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find("{{") {
        let Some(close) = rest[open..].find("}}") else {
            break;
        };
        let inner = rest[open + 2..open + close].trim();
        rest = &rest[open + close + 2..];
        if inner.starts_with(['#', '^', '/']) {
            continue;
        }
        let name = inner.rsplit(':').next().unwrap_or(inner).trim();
        if name == "FrontSide" {
            out.extend(front.iter().cloned());
            continue;
        }
        if let Some(value) = fields.get(name) {
            out.extend(sounds_in(value));
        }
    }
    out
}

/// The `[sound:…]` files of a field, in order.
pub fn sounds_in(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("[sound:") {
        let tail = &rest[i + 7..];
        let Some(end) = tail.find(']') else {
            break;
        };
        out.push(tail[..end].to_string());
        rest = &tail[end + 1..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(html: &str) -> Vec<Block> {
        blocks(html, &Ctx::default())
    }

    fn runs(b: &Block) -> &[Run] {
        match b {
            Block::P { runs, .. } => runs,
            other => panic!("not a paragraph: {other:?}"),
        }
    }

    #[test]
    fn anki_furigana_html_is_ruby_over_its_base() {
        let b = p(
            "<ruby><rb>日本語</rb><rt>にほんご</rt></ruby>を<ruby><rb>勉強</rb><rt>べんきょう</rt></ruby>する",
        );
        assert_eq!(b.len(), 1);
        let r = runs(&b[0]);
        assert_eq!((r[0].t.as_str(), r[0].r.as_str()), ("日本語", "にほんご"));
        assert_eq!((r[1].t.as_str(), r[1].r.as_str()), ("を", ""));
        assert_eq!((r[2].t.as_str(), r[2].r.as_str()), ("勉強", "べんきょう"));
        assert_eq!(r[3].t, "する");
        assert_eq!(to_json(&b)[0]["ruby"], json!(true));
    }

    #[test]
    fn ruby_with_rp_and_several_pairs_reads_each_pair() {
        let b =
            p("<ruby>漢<rp>(</rp><rt>かん</rt><rp>)</rp>字<rp>(</rp><rt>じ</rt><rp>)</rp></ruby>");
        let r = runs(&b[0]);
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].t.as_str(), r[0].r.as_str()), ("漢", "かん"));
        assert_eq!((r[1].t.as_str(), r[1].r.as_str()), ("字", "じ"));
    }

    #[test]
    fn bracket_furigana_in_a_raw_field() {
        let ctx = Ctx {
            brackets: true,
            ..Ctx::default()
        };
        let b = blocks("私[わたし]は 日本語[にほんご]を 話[はな]す", &ctx);
        let r = runs(&b[0]);
        let pairs: Vec<(&str, &str)> = r.iter().map(|r| (r.t.as_str(), r.r.as_str())).collect();
        assert_eq!(
            pairs,
            vec![
                ("私", "わたし"),
                ("は", ""),
                ("日本語", "にほんご"),
                ("を", ""),
                ("話", "はな"),
                ("す", "")
            ]
        );
        assert_eq!(plain("私[わたし]は 日本語[にほんご]"), "私は日本語");
        assert_eq!(reading("日本語[にほんご]を"), "にほんごを");
    }

    #[test]
    fn scripts_styles_and_remote_images_never_get_through() {
        let b = p(
            "<style>.card{color:red}</style><script>alert(1)</script>Hi<img src=\"https://evil.example/x.png\"><iframe src=x>no</iframe>",
        );
        assert_eq!(runs(&b[0])[0].t, "Hi");
        assert_eq!(b[1], Block::Note(REMOTE_IMAGE));
        assert_eq!(b.len(), 2);
    }

    #[test]
    fn a_media_image_is_a_file_url_and_a_name_that_climbs_out_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("猫 1.jpg"), b"x").unwrap();
        let ctx = Ctx {
            media: Some(dir.path()),
            ..Ctx::default()
        };
        let b = blocks(
            "<img src=\"猫 1.jpg\"><img src=\"../secret.jpg\"><img src='gone.png'>",
            &ctx,
        );
        match &b[0] {
            Block::Img(src) => assert!(
                src.starts_with("file://") && src.ends_with("%201.jpg"),
                "{src}"
            ),
            other => panic!("{other:?}"),
        }
        assert_eq!(b[1], Block::Note(MISSING_IMAGE));
        assert_eq!(b[2], Block::Note(MISSING_IMAGE));
    }

    #[test]
    fn cloze_bold_colour_and_size_survive_as_style() {
        let css = ".card { font-size: 20px; text-align: left; } .big { font-size: 40px; } .accent { color: #d22; }";
        let ctx = Ctx {
            css,
            ..Ctx::default()
        };
        let b = blocks(
            "<span class=big>猫</span> is <b>a</b> <span class=cloze>[...]</span> <font color=\"blue\">x</font> <span class=accent>y</span>",
            &ctx,
        );
        let Block::P { align, runs } = &b[0] else {
            panic!()
        };
        assert_eq!(*align, 'l');
        assert_eq!(runs[0].st.size, 3);
        assert!(runs.iter().any(|r| r.t == "a" && r.st.b));
        assert!(runs.iter().any(|r| r.t == "[...]" && r.st.cloze));
        assert!(runs.iter().any(|r| r.t == "x" && r.st.color == 1));
        assert!(runs.iter().any(|r| r.t == "y" && r.st.color == 4));
    }

    #[test]
    fn the_answer_rule_sounds_and_the_type_box_are_blocks() {
        let sounds = vec!["neko.mp3".to_string()];
        let ctx = Ctx {
            sounds: &sounds,
            ..Ctx::default()
        };
        let b = blocks(
            "猫[anki:play:a:0]<hr id=answer>cat [sound:x.mp3]<br>[[type:Back]]",
            &ctx,
        );
        assert_eq!(runs(&b[0])[0].t, "猫");
        assert_eq!(
            b[1],
            Block::Sound {
                n: 0,
                file: "neko.mp3".into()
            }
        );
        assert_eq!(b[2], Block::Hr);
        assert_eq!(runs(&b[3])[0].t, "cat");
        assert!(matches!(&b[4], Block::Sound { file, .. } if file == "x.mp3"));
        assert_eq!(b[5], Block::Type);
    }

    #[test]
    fn whitespace_collapses_and_entities_decode() {
        let b = p("  a&nbsp;&amp;\n\n   b &#x3042;&#12354; &lt;i&gt; ");
        assert_eq!(runs(&b[0])[0].t, "a & b ああ <i>");
        assert_eq!(decode_entities("&unknown; &"), "&unknown; &");
    }

    #[test]
    fn colours_map_by_hue_and_greys_keep_the_ink() {
        assert_eq!(data_color("#ff0000"), 4);
        assert_eq!(data_color("rgb(255, 140, 0)"), 3);
        assert_eq!(data_color("#2a2"), 2);
        assert_eq!(data_color("#1e6fd9"), 1);
        assert_eq!(data_color("#777"), 0);
        assert_eq!(data_color("black"), 0);
        assert_eq!(data_color("nonsense"), 0);
    }

    #[test]
    fn the_sounds_of_a_side_follow_the_template() {
        let fields: BTreeMap<String, String> = [
            ("Word".to_string(), "猫[sound:neko.mp3]".to_string()),
            ("Meaning".to_string(), "cat [sound:cat.mp3]".to_string()),
        ]
        .into();
        let front = template_sounds("{{Word}}", &fields, &[]);
        assert_eq!(front, vec!["neko.mp3"]);
        let back = template_sounds(
            "{{FrontSide}}<hr id=answer>{{#Meaning}}{{text:Meaning}}{{/Meaning}}",
            &fields,
            &front,
        );
        assert_eq!(back, vec!["neko.mp3", "cat.mp3"]);
    }

    #[test]
    fn lists_and_tables_read_as_lines() {
        let b = p("<ul><li>one</li><li>two</li></ul><table><tr><td>a</td><td>b</td></tr></table>");
        assert_eq!(runs(&b[0])[0].t, "• one");
        assert_eq!(runs(&b[1])[0].t, "• two");
        let row: String = runs(&b[2]).iter().map(|r| r.t.clone()).collect();
        assert_eq!(row, "a · b");
    }
}
