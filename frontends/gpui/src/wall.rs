//! The type wall (W121.1, KURASHI_SHOWCASE): everything the launcher can offer set as running type over the whole
//! output. What the words match grows and comes to the front, the rest is set small behind it, and all of it travels.
//!
//! Type is shaped once per word and weight, and drawn from pieces: a glyph is rasterised at one of twelve sizes, as in a
//! type case, and the piece nearest to the size of the moment is scaled on the GPU. At rest every word stands at a size of
//! the case, so its pieces are drawn one to one. Pieces that are missing are made a few in each frame; until then the
//! nearest one stands in, so neither a key nor a frame waits for them.
//! (A letter's drawing is a sprite in the window's atlas, one for each piece; a frame only gives it a matrix.)

use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    App, Bounds, Font, FontId, FontWeight, GlyphId, Hsla, Pixels, Point, SharedString, Size, TextRun,
    TransformationMatrix, Window, fill, point, px, size,
};

use crate::{icons, look::Look};

/// The sizes of the case, in pixels of a word's em.
const BODIES: [f32; 12] = [12.0, 14.0, 17.0, 21.0, 26.0, 33.0, 42.0, 54.0, 70.0, 92.0, 120.0, 156.0];
/// Its weights.
const CUTS: [f32; 5] = [300.0, 400.0, 500.0, 650.0, 800.0];
/// Units of an em in an outline.
const EM: f32 = 1000.0;
/// What a frame may spend on new pieces, and as much again on shaping. Only the making counts: a deadline from the frame's
/// start would pass before the last words are reached, and they would ask for a frame for good.
const SPEND: Duration = Duration::from_micros(3500);

struct Letter {
    font: FontId,
    id: GlyphId,
    /// In ems from the word's start.
    x: f32,
}

struct Shape {
    letters: Vec<Letter>,
    width: f32,
}

/// A piece of type: where its tile lies from the letter's origin, in device pixels.
#[derive(Clone)]
struct Piece {
    path: SharedString,
    at: [f32; 2],
    size: [f32; 2],
}

#[derive(Default)]
struct Case {
    font: Option<Font>,
    shapes: HashMap<(SharedString, u8), Rc<Shape>>,
}

/// None: a glyph without a shape, a space.
type Pieces = HashMap<(FontId, GlyphId, u16), Option<Piece>>;

/// What is left of SPEND in this frame. The first thing is always made, so each frame brings the case further.
struct Budget(Duration);

impl Budget {
    fn left(&self) -> bool {
        !self.0.is_zero()
    }

    fn spend<T>(&mut self, make: impl FnOnce() -> T) -> T {
        let began = Instant::now();
        let made = make();
        self.0 = self.0.saturating_sub(began.elapsed());
        made
    }
}

thread_local!(static CASE: RefCell<Case> = RefCell::default());

/// The box of a glyph at `em` device pixels: left, top, width and height in whole pixels, one of air around it.
fn frame_of(d: &[swash::zeno::Command], em: f32) -> Option<[f32; 4]> {
    use swash::zeno::Command::{Close, CurveTo, LineTo, MoveTo, QuadTo};
    // (a curve lies inside its control points)
    let points = d.iter().flat_map(|c| match *c {
        MoveTo(p) | LineTo(p) => [p; 3],
        QuadTo(a, p) => [a, p, p],
        CurveTo(a, b, p) => [a, b, p],
        Close => [swash::zeno::Point::new(f32::NAN, f32::NAN); 3],
    });
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for p in points {
        // (NaN is neither the smaller nor the larger)
        b = [b[0].min(p.x), b[1].min(-p.y), b[2].max(p.x), b[3].max(-p.y)];
    }
    if b[0] >= b[2] || b[1] >= b[3] {
        return None;
    }
    let k = em / EM;
    let (left, top) = ((b[0] * k).floor() - 1.0, (b[1] * k).floor() - 1.0);
    let (right, bottom) = ((b[2] * k).ceil() + 1.0, (b[3] * k).ceil() + 1.0);
    Some([left, top, right - left, bottom - top])
}

/// `<font>/<glyph>/<em in device pixels>` as a picture.
pub fn svg(piece: &str) -> Option<String> {
    let mut parts = piece.split('/').map(|n| n.parse::<u32>());
    let (font, glyph, em) = (parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()? as f32);
    let d = gpui_renderer_wgpu::outline(FontId(font as usize), GlyphId(glyph), EM)?;
    let k = EM / em;
    let [x, y, w, h] = frame_of(&d, em)?.map(|v| v * k);
    let d = icons::trace(d.into_iter());
    Some(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {w} {h}"><path d="{d}"/></svg>"#))
}

impl Case {
    fn shape(&mut self, text: &SharedString, cut: u8, window: &Window) -> Rc<Shape> {
        let key = (text.clone(), cut);
        if let Some(shape) = self.shapes.get(&key) {
            return shape.clone();
        }
        let mut font = self.font.clone().unwrap_or_default();
        font.weight = FontWeight(CUTS[cut as usize]);
        let run = TextRun {
            len: text.len(),
            font,
            color: Hsla::default(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window.text_system().layout_line(text.clone(), px(100.0), &[run], None);
        let mut letters = Vec::new();
        for run in &line.runs {
            for glyph in run.glyphs.iter().filter(|g| !g.is_emoji) {
                letters.push(Letter { font: run.font_id, id: glyph.id, x: f32::from(glyph.position.x) / 100.0 });
            }
        }
        let shape = Rc::new(Shape { letters, width: f32::from(line.width) / 100.0 });
        self.shapes.insert(key, shape.clone());
        shape
    }
}

/// What a word is on its way to.
const X: usize = 0;
/// Its baseline.
const Y: usize = 1;
const BODY: usize = 2;
/// An index into CUTS, with what lies between two.
const CUT: usize = 3;
/// From the quiet ink to the full one.
const INK: usize = 4;
const SHOW: usize = 5;
/// The block of the chosen word.
const BLOCK: usize = 6;
type State = [f32; 7];
/// When a channel has arrived.
const NEAR: State = [0.05, 0.05, 0.02, 0.01, 0.01, 0.01, 0.01];

struct Word {
    text: SharedString,
    now: State,
    speed: State,
    goal: State,
    /// Of its way: the found lead, the rest follows.
    pace: f32,
    moving: bool,
    line: u32,
    /// In ems at the goal's cut.
    width: f32,
}

/// One entry as the launcher gives it: a key that stays the entry's, and the words to set.
pub struct Entry {
    pub key: String,
    pub text: SharedString,
}

#[derive(Default)]
pub struct Wall {
    words: HashMap<String, Word>,
    /// What lies in this window's atlas: another window has one of its own, and its letters are made anew.
    pieces: Pieces,
    /// The words of the wall in their order, by key.
    order: Vec<String>,
    found: usize,
    at: Option<usize>,
    area: Size<Pixels>,
    last: Option<Instant>,
    placed: bool,
    /// Entries the output has no room for.
    pub left_out: usize,
    log: Vec<Frame>,
}

/// A frame for the log, in milliseconds.
struct Frame {
    paint: f32,
    /// Of it, how long this thread stood in line for a processor: that is a busy machine, not the wall.
    line: f32,
    /// Since the frame before.
    every: f32,
    glyphs: usize,
}

/// How long this thread has waited for a processor so far, in milliseconds.
fn waited() -> f64 {
    let stat = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    stat.split(' ').nth(1).and_then(|ns| ns.parse::<f64>().ok()).map_or(0.0, |ns| ns / 1e6)
}

/// Where a word goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    x: f32,
    y: f32,
    body: usize,
    cut: u8,
    line: u32,
}

fn lead(body: f32) -> f32 {
    body * 1.04 + 5.0
}

/// The size and the weight of the `n`th that is found, `less` sizes down.
fn tier(n: usize, less: usize) -> (usize, u8) {
    let (body, cut) = match n {
        0 => (11, 4),
        1..=2 => (9, 3),
        3..=6 => (8, 3),
        7..=14 => (7, 2),
        15..=30 => (6, 2),
        _ => (4, 1),
    };
    (usize::saturating_sub(body, less).max(1), cut)
}

/// Sets words of these widths (in ems, by cut) in justified lines: the first `found` by rank, the rest in the largest
/// size that lets all of them stand. What has no place at the smallest is left out.
pub fn set(widths: &dyn Fn(usize, u8) -> f32, n: usize, found: usize, area: [f32; 2]) -> Vec<Option<Place>> {
    let mut best = Vec::new();
    for less in 0..8 {
        for rest in (0..=tier(found.saturating_sub(1), less).0.min(4)).rev() {
            let (mut places, spare) = flow(widths, n, found, area, less, rest);
            if let Some(spare) = spare {
                // A page is set to its foot: what is left over goes between the lines.
                let lines = places.last().copied().flatten().map_or(0, |p| p.line);
                let more = (spare / lines.max(1) as f32).min(10.0);
                for place in places.iter_mut().flatten() {
                    place.y += more * place.line as f32;
                }
                return places;
            }
            best = places;
        }
    }
    best
}

/// Those lines, and the height that is left under them; None when it was not enough.
fn flow(
    widths: &dyn Fn(usize, u8) -> f32,
    n: usize,
    found: usize,
    [wide, tall]: [f32; 2],
    less: usize,
    rest: usize,
) -> (Vec<Option<Place>>, Option<f32>) {
    let mut places: Vec<Option<Place>> = Vec::with_capacity(n);
    let (mut start, mut line, mut top) = (0, 0, 0.0);
    while start < n {
        // One line: as many as go in, its height the first one's (they come in falling sizes).
        let (mut x, mut end, mut most) = (0.0, start, 0.0_f32);
        while end < n {
            let (mut body, cut) = if end < found { tier(end, less) } else { (rest, 0) };
            let width = widths(end, cut);
            while body > 0 && width * BODIES[body] > wide {
                body -= 1;
            }
            let em = BODIES[body];
            if end > start && x + width * em > wide {
                break;
            }
            places.push(Some(Place { x, y: 0.0, body, cut, line }));
            x += width * em + em * 0.5;
            most = most.max(em);
            end += 1;
        }
        if top + lead(most) > tall {
            places.truncate(start);
            places.resize(n, None);
            return (places, None);
        }
        // Ragged where the words are too few to fill it.
        let used = places[end - 1].map_or(0.0, |p| x - BODIES[p.body] * 0.5);
        let gaps = end - start - 1;
        let spare =
            if end < n && gaps > 0 && wide - used < wide * 0.22 { (wide - used) / gaps as f32 } else { 0.0 };
        for (i, place) in places[start..end].iter_mut().flatten().enumerate() {
            place.x += spare * i as f32;
            place.y = top + most * 0.82 + 2.0;
        }
        top += lead(most);
        start = end;
        line += 1;
    }
    (places, Some(tall - top))
}

/// A critically damped spring over `dt` seconds: it keeps the speed the value has when the goal changes.
fn spring(now: &mut f32, speed: &mut f32, goal: f32, rate: f32, dt: f32) {
    let d = *now - goal;
    let c = (*speed + rate * d) * dt;
    let e = (-rate * dt).exp();
    *now = goal + (d + c) * e;
    *speed = (*speed - rate * c) * e;
}

fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    let m = |a: f32, b: f32| a + (b - a) * t.clamp(0.0, 1.0);
    gpui::Rgba { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: m(a.a, b.a) }.into()
}

impl Wall {
    /// The entries in their order; the first `found` are what the words match. `at` is the chosen one.
    pub fn fill(&mut self, entries: Vec<Entry>, found: usize) {
        self.order.clear();
        for entry in entries {
            self.words.entry(entry.key.clone()).or_insert_with(|| Word {
                text: entry.text,
                now: [0.0; 7],
                speed: [0.0; 7],
                goal: [0.0; 7],
                pace: 1.0,
                moving: false,
                line: 0,
                width: 0.0,
            });
            self.order.push(entry.key);
        }
        self.found = found;
        self.placed = false;
    }

    pub fn choose(&mut self, at: Option<usize>) {
        if self.at != at {
            self.at = at;
            self.placed = false;
        }
    }

    fn word(&self, i: usize) -> Option<&Word> {
        self.words.get(self.order.get(i)?)
    }

    /// The word above or below the chosen one.
    pub fn beside(&self, at: usize, down: bool) -> Option<usize> {
        let from = self.word(at)?;
        let line = if down { from.line + 1 } else { from.line.checked_sub(1)? };
        let middle = |w: &Word| w.goal[X] + w.width * w.goal[BODY] / 2.0;
        let x = middle(from);
        let far = |i: &usize| self.word(*i).map_or(f32::MAX, |w| (middle(w) - x).abs());
        (0..self.order.len())
            .filter(|i| self.word(*i).is_some_and(|w| w.line == line && w.goal[SHOW] > 0.0))
            .min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    fn rect(state: &State, width: f32) -> Bounds<Pixels> {
        let em = state[BODY];
        let origin = point(px(state[X] - em * 0.1), px(state[Y] - em * 0.84));
        Bounds::new(origin, size(px((width + 0.2) * em), px(em * 1.06)))
    }

    /// The word under a place of the wall, as it stands now.
    pub fn under(&self, at: Point<Pixels>) -> Option<usize> {
        (0..self.order.len())
            .find(|i| self.word(*i).is_some_and(|w| w.now[SHOW] > 0.5 && Self::rect(&w.now, w.width).contains(&at)))
    }

    /// Where a word will stand, for what reads the screen.
    pub fn stand(&self, i: usize) -> Option<Bounds<Pixels>> {
        self.word(i).filter(|w| w.goal[SHOW] > 0.0).map(|w| Self::rect(&w.goal, w.width))
    }

    fn place(&mut self, case: &mut Case, window: &Window) {
        let mut budget = Budget(SPEND);
        let area = [f32::from(self.area.width), f32::from(self.area.height)];
        let mut whole = true;
        // A word without its shape yet counts as wide as its letters are on average.
        let mut widths: Vec<[f32; CUTS.len()]> = Vec::with_capacity(self.order.len());
        for (i, key) in self.order.iter().enumerate() {
            let text = &self.words[key].text;
            let mut of = [0.0; CUTS.len()];
            let cut = if i < self.found { tier(i, 0).1 } else { 0 };
            let known = case.shapes.contains_key(&(text.clone(), cut));
            of[cut as usize] = if known {
                case.shape(text, cut, window).width
            } else if budget.left() {
                budget.spend(|| case.shape(text, cut, window).width)
            } else {
                whole = false;
                text.chars().count() as f32 * 0.55
            };
            widths.push(of);
        }
        let places = set(&|i, cut| widths[i][cut as usize], self.order.len(), self.found, area);
        self.left_out = places.iter().filter(|p| p.is_none()).count();
        for word in self.words.values_mut() {
            word.goal[SHOW] = 0.0;
            word.goal[BLOCK] = 0.0;
        }
        for (i, place) in places.into_iter().enumerate() {
            let (Some(place), Some(word)) = (place, self.words.get_mut(&self.order[i])) else { continue };
            let found = i < self.found;
            word.width = widths[i][place.cut as usize];
            word.line = place.line;
            let on = self.at == Some(i);
            word.goal = [
                place.x.round(),
                place.y.round(),
                BODIES[place.body],
                place.cut as f32,
                if found { 1.0 } else { 0.0 },
                1.0,
                if on { 1.0 } else { 0.0 },
            ];
            // (a little apart from each other, the same each time)
            word.pace = if found { 1.2 } else { 0.72 + 0.24 * ((i * 37 % 64) as f32 / 64.0) };
            if word.now[SHOW] <= 0.0 {
                // It comes up from just below where it goes.
                word.now = word.goal;
                word.now[Y] += BODIES[place.body] * 0.7 + 10.0;
                word.now[SHOW] = 0.0;
                word.speed = [0.0; 7];
            }
        }
        for word in self.words.values_mut() {
            word.moving = word.goal != word.now;
        }
        self.placed = whole;
    }

    /// Paints the wall as it is now; true while there is more to come. `rate` is the look's: None sets it without motion.
    /// Without `travel` (reduced motion) nothing moves over the output: what has a new place fades in there.
    pub fn paint(
        &mut self,
        bounds: Bounds<Pixels>,
        rate: Option<f32>,
        travel: bool,
        l: &Look,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let began = Instant::now();
        let logged = log::log_enabled!(log::Level::Debug).then(waited);
        let dt = self.last.map_or(0.0, |last| (began - last).as_secs_f32());
        self.last = Some(began);
        let mut more = false;
        let mut glyphs = 0;
        CASE.with_borrow_mut(|case| {
            if case.font.as_ref() != Some(&l.font) {
                *case = Case { font: Some(l.font.clone()), ..Default::default() };
                self.pieces.clear();
                self.placed = false;
            }
            if self.area != bounds.size {
                self.area = bounds.size;
                self.placed = false;
            }
            if !self.placed {
                self.place(case, window);
                more |= !self.placed;
            }
            let mut budget = Budget(SPEND);
            for word in self.words.values_mut().filter(|w| w.moving) {
                let Some(rate) = rate else {
                    word.now = word.goal;
                    word.moving = false;
                    continue;
                };
                if !travel && word.now[..INK] != word.goal[..INK] {
                    word.now[..INK].copy_from_slice(&word.goal[..INK]);
                    word.speed = [0.0; 7];
                    word.now[SHOW] = 0.0;
                }
                // (a stalled frame does not make it jump)
                let dt = dt.min(0.05);
                let mut there = true;
                for i in 0..word.now.len() {
                    let rate = if i >= INK { rate * 1.4 } else { rate * word.pace };
                    spring(&mut word.now[i], &mut word.speed[i], word.goal[i], rate, dt);
                    there &= (word.now[i] - word.goal[i]).abs() < NEAR[i] && word.speed[i].abs() < NEAR[i] * 20.0;
                }
                if there {
                    word.now = word.goal;
                    word.speed = [0.0; 7];
                    word.moving = false;
                }
                more |= word.moving;
            }
            self.words.retain(|_, w| w.moving || w.goal[SHOW] > 0.0 || w.now[SHOW] > 0.0);
            window.paint_layer(|window| {
                let block = l.fg;
                let paper = l.surface;
                for word in self.words.values().filter(|w| w.now[SHOW] > 0.01) {
                    if word.now[BLOCK] > 0.01 {
                        let rect = Self::rect(&word.now, word.width) + bounds.origin;
                        window.paint_quad(fill(rect, block.opacity(word.now[BLOCK].min(1.0) * word.now[SHOW])));
                    }
                }
                // (what is found first: its pieces are made before those of the rest)
                let stay = self.order.iter().filter_map(|key| self.words.get(key)).filter(|w| w.goal[SHOW] > 0.0);
                let leave = self.words.values().filter(|w| w.goal[SHOW] <= 0.0);
                for word in stay.chain(leave).filter(|w| w.now[SHOW] > 0.01) {
                    let ink = mix(mix(l.dim, l.fg, word.now[INK]), paper, word.now[BLOCK]).opacity(word.now[SHOW]);
                    more |=
                        case.word(word, &mut self.pieces, bounds.origin, ink, &mut budget, &mut glyphs, window, cx);
                }
            });
        });
        if let Some(waited) = logged {
            self.measure(began, waited, dt, glyphs, more);
        }
        if !more {
            self.last = None;
        }
        more
    }

    /// The numbers of a run of frames, in the log once it is over.
    fn measure(&mut self, began: Instant, before: f64, dt: f32, glyphs: usize, more: bool) {
        let took = began.elapsed().as_secs_f32() * 1000.0;
        let line = (waited() - before) as f32;
        self.log.push(Frame { paint: took, line, every: dt * 1000.0, glyphs });
        if more {
            return;
        }
        let run = std::mem::take(&mut self.log);
        let of = |mut v: Vec<f32>, p: f32| {
            v.sort_by(f32::total_cmp);
            v.get(((v.len() as f32 * p).ceil() as usize).max(1) - 1).copied().unwrap_or(0.0)
        };
        let both = |v: Vec<f32>| format!("p50 {:.2} p99 {:.2} ms", of(v.clone(), 0.5), of(v, 0.99));
        log::debug!(
            "wall: {} glyphs of {} words, {} frames, {} of them late; paint {}, with the wait for a processor {}; interval {}; {} pieces",
            run.iter().map(|r| r.glyphs).max().unwrap_or(0),
            self.words.len(),
            run.len(),
            // (at 60 Hz: a frame of the output went by without one of ours)
            run.iter().filter(|r| r.every > 25.0).count(),
            both(run.iter().map(|r| (r.paint - r.line).max(0.0)).collect()),
            both(run.iter().map(|r| r.paint).collect()),
            both(run.iter().skip(1).map(|r| r.every).collect()),
            self.pieces.len(),
        );
    }
}

impl Case {
    /// Draws a word; true when a piece of its size is still to be made.
    #[allow(clippy::too_many_arguments)]
    fn word(
        &mut self,
        word: &Word,
        pieces: &mut Pieces,
        origin: Point<Pixels>,
        ink: Hsla,
        budget: &mut Budget,
        glyphs: &mut usize,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let scale = window.scale_factor();
        let em = word.now[BODY] * scale;
        if em < 1.0 {
            return false;
        }
        let mut wants = false;
        let mut shape = |cut: u8, wants: &mut bool| {
            if self.shapes.contains_key(&(word.text.clone(), cut)) {
                return Some(self.shape(&word.text, cut, window));
            }
            if budget.left() {
                return Some(budget.spend(|| self.shape(&word.text, cut, window)));
            }
            *wants = true;
            None
        };
        let cut = word.now[CUT].clamp(0.0, (CUTS.len() - 1) as f32);
        let (low, high) = (cut.floor() as u8, cut.ceil() as u8);
        let (low, high) = (shape(low, &mut wants), if high == low { None } else { shape(high, &mut wants) });
        let Some(from) = low.as_ref().or(high.as_ref()) else { return true };
        let to = high.as_ref().filter(|h| h.letters.len() == from.letters.len()).unwrap_or(from);
        let part = cut.fract();
        let near = if part < 0.5 { from } else { to };
        // The sizes of the case are of the output's pixels.
        let ratio = |body: f32| (body * scale / em).ln().abs();
        let body = (0..BODIES.len()).min_by(|a, b| ratio(BODIES[*a]).total_cmp(&ratio(BODIES[*b]))).unwrap_or(0);
        let (x, y) = ((f32::from(origin.x) + word.now[X]) * scale, (f32::from(origin.y) + word.now[Y]) * scale);
        for (i, letter) in near.letters.iter().enumerate() {
            let along = from.letters[i].x + (to.letters[i].x - from.letters[i].x) * part;
            let mut at = x + along * em;
            if !word.moving {
                // (half a pixel is one of the tile's)
                at = (at * 2.0).round() / 2.0;
            }
            let own = (letter.font, letter.id);
            let mut found = pieces.get(&(own.0, own.1, piece_em(body, scale)));
            // (the tile is drawn in paint_svg below, so that counts too)
            let made = (found.is_none() && budget.left()).then(Instant::now);
            if made.is_some() {
                let em = piece_em(body, scale);
                let piece = gpui_renderer_wgpu::outline(own.0, own.1, EM).and_then(|d| frame_of(&d, em as f32));
                let piece = piece.map(|[x, y, w, h]| Piece {
                    path: format!("type/{}/{}/{em}", own.0.0, own.1.0).into(),
                    at: [x, y],
                    size: [w, h],
                });
                pieces.insert((own.0, own.1, em), piece);
                found = pieces.get(&(own.0, own.1, em));
            }
            let mut size_of = piece_em(body, scale);
            if found.is_none() {
                wants = true;
                // The nearest size that is there stands in, or one of another weight.
                let cuts = (0..CUTS.len() as u8).filter_map(|cut| self.shapes.get(&(word.text.clone(), cut)));
                let kin = cuts.filter(|s| s.letters.len() == near.letters.len()).map(|s| &s.letters[i]);
                'search: for (font, id) in std::iter::once(own).chain(kin.map(|k| (k.font, k.id))) {
                    for off in 0..BODIES.len() {
                        for other in [body + off, body.wrapping_sub(off)].into_iter().filter(|b| *b < BODIES.len())
                        {
                            let em = piece_em(other, scale);
                            if let Some(piece) = pieces.get(&(font, id, em)) {
                                (found, size_of) = (Some(piece), em);
                                break 'search;
                            }
                        }
                    }
                }
            }
            let Some(Some(piece)) = found else { continue };
            let k = em / size_of as f32;
            let tile = Bounds::new(Point::default(), size(px(piece.size[0] / scale), px(piece.size[1] / scale)));
            let placed = TransformationMatrix {
                rotation_scale: [[k, 0.0], [0.0, k]],
                translation: [at + piece.at[0] * k, y + piece.at[1] * k],
            };
            if let Err(error) = window.paint_svg(tile, piece.path.clone(), None, placed, ink, cx) {
                log::warn!("a letter of the wall: {error:#}");
            }
            if let Some(began) = made {
                budget.0 = budget.0.saturating_sub(began.elapsed());
            }
            *glyphs += 1;
        }
        wants
    }
}

fn piece_em(body: usize, scale: f32) -> u16 {
    (BODIES[body] * scale).round() as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: [f32; 2] = [1800.0, 860.0];

    #[test]
    fn what_is_found_leads_and_everything_stands() {
        let widths = |i: usize, _: u8| 3.0 + (i % 7) as f32;
        let places = set(&widths, 400, 12, AREA);
        assert!(places.iter().all(Option::is_some), "all have a place");
        let body = |i: usize| places[i].map(|p| p.body).unwrap_or(0);
        assert!(body(0) > body(1) && body(1) > body(20));
        for pair in places.windows(2) {
            let (a, b) = (pair[0].expect("placed"), pair[1].expect("placed"));
            assert!(b.line > a.line || b.x > a.x, "in reading order");
        }
        for (i, place) in places.iter().flatten().enumerate() {
            assert!(place.x + widths(i, 0) * BODIES[place.body] <= AREA[0] + 0.5 && place.y < AREA[1]);
        }
    }

    #[test]
    fn what_has_no_room_is_left_out_from_the_end() {
        let places = set(&|_, _| 12.0, 9000, 0, AREA);
        let stand = places.iter().take_while(|p| p.is_some()).count();
        assert!(stand > 500 && places[stand..].iter().all(Option::is_none));
    }

    #[test]
    fn a_budget_counts_only_what_is_made() {
        let mut budget = Budget(Duration::from_millis(2));
        std::thread::sleep(Duration::from_millis(3));
        assert!(budget.left(), "a slow frame leaves room for what is missing");
        budget.spend(|| std::thread::sleep(Duration::from_millis(3)));
        assert!(!budget.left());
    }

    #[test]
    fn a_spring_arrives_and_keeps_its_speed() {
        let (mut now, mut speed) = (0.0, 0.0);
        for _ in 0..12 {
            spring(&mut now, &mut speed, 100.0, 16.0, 1.0 / 60.0);
        }
        let before = speed;
        assert!(now > 50.0 && speed > 0.0);
        spring(&mut now, &mut speed, 40.0, 16.0, 0.001);
        assert!((speed - before).abs() < 40.0, "a new goal bends the way, it does not break it");
        for _ in 0..90 {
            spring(&mut now, &mut speed, 40.0, 16.0, 1.0 / 60.0);
        }
        assert!((now - 40.0).abs() < 0.01);
    }
}
