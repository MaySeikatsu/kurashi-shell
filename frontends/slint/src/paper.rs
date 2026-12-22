//! Electronic paper: a pass over the finished pixels, between the renderer and the compositor, that prints a window in the
//! four greys of a sheet (the showcase "Shinbun"). Slint's software renderer draws into memory of ours, so every pixel can
//! still be another one here.
//!
//! - One of the four inks stays as it is. What is a tone between two of them is printed in dots of both, by a matrix fixed to
//!   the window's device pixels: a part drawn again joins what stands round it without a seam.
//! - A pixel at an edge (text, lines, icons) takes the nearest ink and no dots, and never the faint one, so small type
//!   stays sharp and can be read.
//! - The sheet remembers what it shows. Only what differs is refreshed, and says so with one short inversion.

use std::{rc::Rc, sync::LazyLock, time::Duration};

use slint::platform::software_renderer::PremultipliedRgbaColor as Pixel;

/// Left, top, width, height, in device pixels.
pub type Rect = (i32, i32, i32, i32);

/// Nothing is printed here: what lies under the window shows.
const CLEAR: u8 = 4;
/// Not known yet; it differs from everything.
const NEW: u8 = 15;

/// How far apart the darkest and the lightest neighbour of a pixel at an edge are.
const EDGE: u8 = 36;

/// How long after an inversion the next may come: well under three a second, over all windows.
pub const CALM: Duration = Duration::from_millis(450);
/// How long an inversion stands.
pub const FLASH: Duration = Duration::from_millis(70);

#[derive(Debug, Clone)]
pub struct Inks {
    /// From the darkest to the lightest, as the buffer has them.
    colors: [Pixel; 4],
    luma: [u8; 4],
    /// The paper, and the ink that is a ground on it and none to write with: too close to the paper to be read.
    paper: u8,
    faint: u8,
    /// How much of the lighter neighbour a tone takes, by its grey: dots mix as light does, not as numbers.
    mix: Box<[(u8, u8)]>,
}

impl PartialEq for Inks {
    fn eq(&self, other: &Self) -> bool {
        self.colors.map(rgba) == other.colors.map(rgba)
    }
}

fn rgba(p: Pixel) -> [u8; 4] {
    [p.red, p.green, p.blue, p.alpha]
}

impl Inks {
    /// The paper, a faint ground on it, and two inks to write with.
    pub fn new(mut of: [[u8; 3]; 4]) -> Self {
        let [paper, faint, ..] = of;
        of.sort_by_key(|c| luma(c[0], c[1], c[2]));
        let place = |ink: [u8; 3]| of.iter().position(|c| *c == ink).unwrap_or(0) as u8;
        let (paper, faint) = (place(paper), place(faint));
        let grey = of.map(|c| luma(c[0], c[1], c[2]));
        let light = |v: u8| (v as f32 / 255.0).powf(2.2);
        let mix = (0..=255u8)
            .map(|v| {
                let at = (0..3).rfind(|i| v >= grey[*i]).unwrap_or(0);
                let (lo, hi) = (light(grey[at]), light(grey[at + 1]));
                let share = if hi > lo { ((light(v) - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.0 };
                // (a tone next to an ink is that ink: a few lost dots under a word help nobody)
                let dots = (share * 64.0).round() as u8;
                (at as u8, if dots <= 3 { 0 } else if dots >= 61 { 64 } else { dots })
            })
            .collect();
        Inks {
            colors: of.map(|[red, green, blue]| Pixel { red, green, blue, alpha: 255 }),
            luma: grey,
            paper,
            faint,
            mix,
        }
    }

    fn nearest(&self, grey: u8, but: u8) -> u8 {
        (0..4).filter(|i| *i != but).min_by_key(|i| self.luma[*i as usize].abs_diff(grey)).unwrap_or(0)
    }

    /// The ink of a pixel at an edge, by the darkest and the lightest one beside it: what is written there, or the ground.
    fn edge(&self, grey: u8, low: u8, high: u8) -> u8 {
        let off = |v: u8| v.abs_diff(self.luma[self.paper as usize]);
        let (near, far) = if off(low) < off(high) { (low, high) } else { (high, low) };
        let on_faint = self.nearest(near, 4) == self.faint;
        let (ground, other) = if on_faint { (self.faint, self.paper) } else { (self.paper, self.faint) };
        let ink = self.nearest(grey, other);
        let from = |v: u8| v.abs_diff(self.luma[ground as usize]) as u32;
        if ink == ground && from(grey) * 100 > from(far) * 36 {
            // A thin stroke, or faint writing, would be gone (an 8 is a 3 then): it takes the lightest ink that can be read.
            let inks = (0..4).filter(|i| *i != self.paper && *i != self.faint);
            return inks.min_by_key(|i| off(self.luma[*i as usize])).unwrap_or(ink);
        }
        ink
    }

    /// A tone between inks, as the dot that falls on this pixel.
    fn dot(&self, grey: u8, x: usize, y: usize) -> u8 {
        let (at, share) = self.mix[grey as usize];
        at + (share > MATRIX[y & 7][x & 7]) as u8
    }
}

/// Bayer's 8×8, 0 to 63.
const MATRIX: [[u8; 8]; 8] = {
    let mut all = [[0; 8]; 8];
    let mut y = 0;
    while y < 8 {
        let mut x = 0;
        while x < 8 {
            let (mut v, mut bit) = (0, 0);
            while bit < 3 {
                let (a, b) = ((x >> bit) & 1, (y >> bit) & 1);
                v |= ((a ^ b) << 1 | b) << (2 * (2 - bit));
                bit += 1;
            }
            all[y][x] = v as u8;
            x += 1;
        }
        y += 1;
    }
    all
};

pub fn luma(r: u8, g: u8, b: u8) -> u8 {
    ((r as u32 * 54 + g as u32 * 183 + b as u32 * 19 + 128) >> 8) as u8
}

/// What one change took.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Change {
    pub pixels: u64,
    pub ms: f32,
}

/// One window's sheet.
pub struct Sheet {
    size: (usize, usize),
    inks: Rc<Inks>,
    /// Where the renderer draws; it keeps the last frame, so only what is new is drawn. Given up at rest.
    page: Vec<Pixel>,
    /// What is printed, four bits a pixel.
    held: Vec<u8>,
    /// What stands inverted now.
    pub inverted: Vec<Rect>,
}

impl Sheet {
    pub fn new(size: (u32, u32), inks: Rc<Inks>) -> Self {
        let size = (size.0 as usize, size.1 as usize);
        let held = vec![NEW | NEW << 4; (size.0 * size.1).div_ceil(2)];
        Sheet { size, inks, page: Vec::new(), held, inverted: Vec::new() }
    }

    pub fn is_of(&self, size: (u32, u32), inks: &Rc<Inks>) -> bool {
        self.size == (size.0 as usize, size.1 as usize) && Rc::ptr_eq(&self.inks, inks)
    }

    /// The renderer's pixels, and whether they have to be drawn whole.
    pub fn page(&mut self) -> (&mut [Pixel], bool) {
        let whole = self.page.is_empty();
        if whole {
            self.page = vec![Pixel { red: 0, green: 0, blue: 0, alpha: 0 }; self.size.0 * self.size.1];
        }
        (&mut self.page, whole)
    }

    pub fn rest(&mut self) {
        self.page = Vec::new();
    }

    fn at(&self, i: usize) -> u8 {
        self.held[i / 2] >> (4 * (i & 1)) & 15
    }

    fn put(&mut self, i: usize, v: u8) {
        let shift = 4 * (i & 1);
        let of = &mut self.held[i / 2];
        *of = *of & !(15 << shift) | v << shift;
    }

    /// Prints what the renderer drew: gives the rectangles in which the sheet differs from before, and how many of its
    /// pixels do.
    pub fn print(&mut self, drawn: &[Rect]) -> (Vec<Rect>, u64) {
        let (w, h) = (self.size.0 as i32, self.size.1 as i32);
        let mut changed = Vec::new();
        let mut count = 0;
        for &(x, y, dw, dh) in drawn {
            // (a neighbour's edge may lie in what was drawn)
            let (x0, y0) = ((x - 1).max(0), (y - 1).max(0));
            let (x1, y1) = ((x + dw + 1).min(w), (y + dh + 1).min(h));
            let mut found = (i32::MAX, i32::MAX, 0, 0);
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = y as usize * self.size.0 + x as usize;
                    let ink = self.ink(x as usize, y as usize);
                    let was = self.at(i);
                    if ink != was {
                        self.put(i, ink);
                        count += (was != NEW || ink != CLEAR) as u64;
                        found = (found.0.min(x), found.1.min(y), found.2.max(x + 1), found.3.max(y + 1));
                    }
                }
            }
            if found.2 > 0 {
                changed.push((found.0, found.1, found.2 - found.0, found.3 - found.1));
            }
        }
        (changed, count)
    }

    fn ink(&self, x: usize, y: usize) -> u8 {
        let (w, inks) = (self.size.0, &*self.inks);
        let p = self.page[y * w + x];
        if p.alpha == 0 {
            return CLEAR;
        }
        if p.alpha == 255
            && let Some(at) = inks.colors.iter().position(|c| rgba(*c) == rgba(p))
        {
            return at as u8;
        }
        let (mut low, mut high, mut thin, mut thick) = (255u8, 0u8, 255u8, 0u8);
        for ny in y.saturating_sub(1)..(y + 2).min(self.size.1) {
            for n in &self.page[ny * w + x.saturating_sub(1)..ny * w + (x + 2).min(w)] {
                let v = grey(n);
                (low, high) = (low.min(v), high.max(v));
                (thin, thick) = (thin.min(n.alpha), thick.max(n.alpha));
            }
        }
        // Shadows and what is let through are dots with the desktop between them; a round corner is cut.
        let covered = match p.alpha {
            255 => true,
            a if thick - thin > 2 * EDGE => a >= 128,
            a => a >> 2 > MATRIX[y & 7][x & 7],
        };
        if !covered {
            return CLEAR;
        }
        let v = grey(&p);
        if high - low > EDGE { inks.edge(v, low, high) } else { inks.dot(v, x, y) }
    }

    /// Copies a part of what is printed into a frame.
    pub fn show(&self, (x, y, w, h): Rect, frame: &mut [Pixel]) {
        let inks = &*self.inks;
        for y in y as usize..(y + h) as usize {
            let line = y * self.size.0 + x as usize;
            for (i, pixel) in (line..).zip(&mut frame[line..line + w as usize]) {
                *pixel = match self.at(i) {
                    ink @ 0..4 => inks.colors[ink as usize],
                    _ => Pixel { red: 0, green: 0, blue: 0, alpha: 0 },
                };
            }
        }
        for &(ix, iy, iw, ih) in &self.inverted {
            let (x0, y0) = (ix.max(x), iy.max(y));
            let (x1, y1) = ((ix + iw).min(x + w), (iy + ih).min(y + h));
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = y as usize * self.size.0 + x as usize;
                    if let ink @ 0..4 = self.at(i) {
                        frame[i] = inks.colors[3 - ink as usize];
                    }
                }
            }
        }
    }
}

/// Dots that grow, on a screen at 45 degrees: how a newspaper prints a photograph. From 0 to 63.
static SCREEN: LazyLock<[[u8; 8]; 8]> = LazyLock::new(|| {
    let wave = |v: usize| (v as f32 * std::f32::consts::TAU / 8.0).cos();
    let mut order: Vec<(usize, usize)> = (0..64).map(|i| (i % 8, i / 8)).collect();
    order.sort_by(|a, b| {
        let of = |(x, y): &(usize, usize)| wave(x + y) + wave(x + 8 - y);
        of(a).total_cmp(&of(b))
    });
    let mut all = [[0; 8]; 8];
    order.iter().enumerate().for_each(|(rank, (x, y))| all[*y][*x] = rank as u8);
    all
});

/// Prints a photograph in dots of two inks. The screen belongs to the picture, so that it does not crawl when the picture
/// moves; both are inks of the paper, which then leaves them alone.
pub fn photograph(pixels: &mut [slint::Rgba8Pixel], width: usize, inks: &Inks) {
    let grey = |p: &slint::Rgba8Pixel| luma(p.r, p.g, p.b);
    let mut count = [0usize; 256];
    pixels.iter().filter(|p| p.a == 255).for_each(|p| count[grey(p) as usize] += 1);
    let all: usize = count.iter().sum();
    // (the darkest and the lightest hundredth are ink and paper: a print has little contrast to give away)
    let reach = |mut of: Box<dyn Iterator<Item = usize>>| {
        let mut sum = 0;
        of.find(|v| {
            sum += count[*v];
            sum * 100 > all
        })
    };
    let (low, high) = (reach(Box::new(0..256)).unwrap_or(0), reach(Box::new((0..256).rev())).unwrap_or(255));
    let span = high.saturating_sub(low).max(48) as f32;
    let [dark, light] = [inks.colors[0], inks.colors[3]];
    for (i, p) in pixels.iter_mut().enumerate() {
        if p.a < 128 {
            *p = Default::default();
            continue;
        }
        let v = ((grey(p) as f32 - low as f32) / span).clamp(0.0, 1.0).powf(1.6);
        let c = if v * 64.0 > SCREEN[i / width % 8][i % width % 8] as f32 + 0.5 { light } else { dark };
        *p = slint::Rgba8Pixel { r: c.red, g: c.green, b: c.blue, a: 255 };
    }
}

/// The grey of a pixel without what lies under it.
fn grey(p: &Pixel) -> u8 {
    let v = luma(p.red, p.green, p.blue);
    match p.alpha {
        0 | 255 => v,
        a => (v as u32 * 255 / a as u32).min(255) as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inks() -> Rc<Inks> {
        Rc::new(Inks::new([[245, 243, 235], [190, 187, 178], [90, 88, 84], [20, 20, 18]]))
    }

    fn solid(v: u8) -> Pixel {
        Pixel { red: v, green: v, blue: v, alpha: 255 }
    }

    /// The tone of a field as light, printed.
    fn printed(v: u8) -> f32 {
        let inks = inks();
        let mut sheet = Sheet::new((16, 16), inks.clone());
        sheet.page().0.fill(solid(v));
        sheet.print(&[(0, 0, 16, 16)]);
        let light = |v: u8| (v as f32 / 255.0).powf(2.2);
        (0..256).map(|i| light(inks.luma[sheet.at(i) as usize])).sum::<f32>() / 256.0
    }

    #[test]
    fn dots_give_the_tone_they_stand_for() {
        for v in [40, 90, 120, 160, 210, 230] {
            let wanted = (v as f32 / 255.0).powf(2.2);
            assert!((printed(v) - wanted).abs() < 0.025, "{v}: {} for {wanted}", printed(v));
        }
    }

    #[test]
    fn an_ink_stays_solid() {
        let inks = inks();
        for (i, color) in inks.colors.iter().enumerate() {
            let mut sheet = Sheet::new((8, 8), inks.clone());
            sheet.page().0.fill(*color);
            sheet.print(&[(0, 0, 8, 8)]);
            assert!((0..64).all(|at| sheet.at(at) == i as u8));
        }
    }

    #[test]
    fn a_part_drawn_again_leaves_no_seam() {
        let inks = inks();
        let tone = |i: usize| solid(60 + (i % 32 * 5) as u8);
        let mut whole = Sheet::new((32, 32), inks.clone());
        whole.page().0.iter_mut().enumerate().for_each(|(i, p)| *p = tone(i));
        whole.print(&[(0, 0, 32, 32)]);
        let mut parts = Sheet::new((32, 32), inks.clone());
        parts.page().0.fill(solid(200));
        parts.print(&[(0, 0, 32, 32)]);
        for part in [(0, 0, 13, 32), (13, 0, 19, 11), (13, 11, 19, 21)] {
            let (x, y, w, h) = part;
            let page = parts.page().0;
            for (i, p) in page.iter_mut().enumerate() {
                if (x..x + w).contains(&(i as i32 % 32)) && (y..y + h).contains(&(i as i32 / 32)) {
                    *p = tone(i);
                }
            }
            parts.print(&[part]);
        }
        assert!(whole.held == parts.held);
    }

    #[test]
    fn only_what_differs_is_refreshed() {
        let inks = inks();
        let mut sheet = Sheet::new((32, 32), inks.clone());
        sheet.page().0.fill(solid(245));
        assert_eq!(sheet.print(&[(0, 0, 32, 32)]), (vec![(0, 0, 32, 32)], 1024));
        assert_eq!(sheet.print(&[(0, 0, 32, 32)]), (vec![], 0));
        sheet.page().0[5 * 32 + 7] = inks.colors[0];
        assert_eq!(sheet.print(&[(0, 0, 32, 32)]), (vec![(7, 5, 1, 1)], 1));
        sheet.inverted = vec![(7, 5, 2, 1)];
        let mut frame = vec![solid(1); 1024];
        sheet.show((0, 5, 32, 1), &mut frame);
        assert_eq!([frame[5 * 32 + 7], frame[5 * 32 + 6]].map(rgba), [inks.colors[3], inks.colors[3]].map(rgba));
        assert_eq!(rgba(frame[0]), rgba(solid(1)));
    }

    #[test]
    fn a_photograph_is_two_inks_and_keeps_its_tones() {
        let inks = inks();
        let mut pixels: Vec<_> = (0..64 * 64)
            .map(|i| {
                let v = (i % 64 * 4) as u8;
                slint::Rgba8Pixel { r: v, g: v, b: v, a: 255 }
            })
            .collect();
        photograph(&mut pixels, 64, &inks);
        let light = inks.colors[3].red;
        assert!(pixels.iter().all(|p| p.r == light || p.r == inks.colors[0].red));
        let share =
            |from: usize| pixels.iter().enumerate().filter(|(i, p)| i % 64 / 16 == from && p.r == light).count();
        assert!(share(0) < share(1) && share(1) < share(2) && share(2) < share(3));
    }

    #[test]
    fn faint_writing_can_be_read() {
        let inks = inks();
        let mut sheet = Sheet::new((9, 9), inks.clone());
        let page = sheet.page().0;
        page.fill(solid(245));
        (0..9).for_each(|y| page[y * 9 + 4] = solid(185));
        sheet.print(&[(0, 0, 9, 9)]);
        assert_eq!([3, 4, 5].map(|x| sheet.at(4 * 9 + x)), [3, 1, 3]);
        // (the thin side of an 8)
        sheet.page().0[4 * 9 + 5] = solid(218);
        sheet.print(&[(0, 0, 9, 9)]);
        assert_eq!(sheet.at(4 * 9 + 5), 1);
    }

    #[test]
    fn type_has_no_dots() {
        let inks = inks();
        let mut sheet = Sheet::new((9, 9), inks.clone());
        let page = sheet.page().0;
        page.fill(solid(245));
        // (a stem with its smoothed side)
        for y in 0..9 {
            page[y * 9 + 4] = solid(20);
            page[y * 9 + 5] = solid(150);
        }
        sheet.print(&[(0, 0, 9, 9)]);
        let row: Vec<_> = (0..9).map(|x| sheet.at(x)).collect();
        assert!((1..9).all(|y| (0..9).all(|x| sheet.at(y * 9 + x) == row[x])), "{row:?}");
        assert_eq!((row[4], row[3]), (0, 3));
    }
}
