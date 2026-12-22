//! Lengths, places and colours of the views, in the window's own pixels.

use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

use kurashi_client::Rgba;

#[derive(Debug, Clone, Copy, Default, PartialEq, PartialOrd)]
pub struct Pixels(pub f32);

pub const fn px(v: f32) -> Pixels {
    Pixels(v)
}

impl Pixels {
    pub fn max(self, other: Self) -> Self {
        Pixels(self.0.max(other.0))
    }
    pub fn min(self, other: Self) -> Self {
        Pixels(self.0.min(other.0))
    }
    pub fn abs(self) -> Self {
        Pixels(self.0.abs())
    }
    pub fn round(self) -> Self {
        Pixels(self.0.round())
    }
    pub fn floor(self) -> Self {
        Pixels(self.0.floor())
    }
    pub fn ceil(self) -> Self {
        Pixels(self.0.ceil())
    }
    pub fn clamp(self, low: Self, high: Self) -> Self {
        Pixels(self.0.max(low.0).min(high.0))
    }
}

impl From<Pixels> for f32 {
    fn from(p: Pixels) -> f32 {
        p.0
    }
}
impl From<f32> for Pixels {
    fn from(p: f32) -> Pixels {
        Pixels(p)
    }
}
impl Add for Pixels {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Pixels(self.0 + o.0)
    }
}
impl Sub for Pixels {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Pixels(self.0 - o.0)
    }
}
impl Neg for Pixels {
    type Output = Self;
    fn neg(self) -> Self {
        Pixels(-self.0)
    }
}
impl Mul<f32> for Pixels {
    type Output = Self;
    fn mul(self, o: f32) -> Self {
        Pixels(self.0 * o)
    }
}
impl Div<f32> for Pixels {
    type Output = Self;
    fn div(self, o: f32) -> Self {
        Pixels(self.0 / o)
    }
}
impl Div for Pixels {
    type Output = f32;
    fn div(self, o: Self) -> f32 {
        self.0 / o.0
    }
}
impl AddAssign for Pixels {
    fn add_assign(&mut self, o: Self) {
        self.0 += o.0;
    }
}
impl SubAssign for Pixels {
    fn sub_assign(&mut self, o: Self) {
        self.0 -= o.0;
    }
}
impl std::iter::Sum for Pixels {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        Pixels(iter.map(|p| p.0).sum())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Point<T> {
    pub x: T,
    pub y: T,
}

pub const fn point<T>(x: T, y: T) -> Point<T> {
    Point { x, y }
}

impl Add for Point<Pixels> {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        point(self.x + o.x, self.y + o.y)
    }
}
impl Sub for Point<Pixels> {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        point(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f32> for Point<Pixels> {
    type Output = Self;
    fn mul(self, o: f32) -> Self {
        point(self.x * o, self.y * o)
    }
}

impl Point<Pixels> {
    /// How far it is from the origin.
    pub fn magnitude(self) -> f64 {
        (self.x.0 as f64).hypot(self.y.0 as f64)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Size<T> {
    pub width: T,
    pub height: T,
}

pub const fn size<T>(width: T, height: T) -> Size<T> {
    Size { width, height }
}

impl<T> Size<T> {
    pub fn map<U>(self, f: impl Fn(T) -> U) -> Size<U> {
        size(f(self.width), f(self.height))
    }
}

impl Size<Pixels> {
    pub fn min(&self, o: &Self) -> Self {
        size(self.width.min(o.width), self.height.min(o.height))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Bounds<T> {
    pub origin: Point<T>,
    pub size: Size<T>,
}

impl Bounds<Pixels> {
    pub const fn new(origin: Point<Pixels>, size: Size<Pixels>) -> Self {
        Bounds { origin, size }
    }
    pub fn centered_at(at: Point<Pixels>, s: Size<Pixels>) -> Self {
        Bounds::new(point(at.x - s.width / 2.0, at.y - s.height / 2.0), s)
    }
    pub fn from_corners(a: Point<Pixels>, b: Point<Pixels>) -> Self {
        Bounds::new(a, size(b.x - a.x, b.y - a.y))
    }
    pub fn left(&self) -> Pixels {
        self.origin.x
    }
    pub fn top(&self) -> Pixels {
        self.origin.y
    }
    pub fn right(&self) -> Pixels {
        self.origin.x + self.size.width
    }
    pub fn bottom(&self) -> Pixels {
        self.origin.y + self.size.height
    }
    pub fn bottom_right(&self) -> Point<Pixels> {
        point(self.right(), self.bottom())
    }
    pub fn bottom_left(&self) -> Point<Pixels> {
        point(self.left(), self.bottom())
    }
    pub fn center(&self) -> Point<Pixels> {
        point(self.left() + self.size.width / 2.0, self.top() + self.size.height / 2.0)
    }
    pub fn contains(&self, p: &Point<Pixels>) -> bool {
        p.x >= self.left() && p.x < self.right() && p.y >= self.top() && p.y < self.bottom()
    }
}

/// A colour, not premultiplied.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Ink {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

pub const fn ink(r: f32, g: f32, b: f32, a: f32) -> Ink {
    Ink { r, g, b, a }
}

pub const fn rgb(hex: u32) -> Ink {
    ink((hex >> 16 & 255) as f32 / 255.0, (hex >> 8 & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0, 1.0)
}

pub const fn black() -> Ink {
    ink(0.0, 0.0, 0.0, 1.0)
}

pub const fn white() -> Ink {
    ink(1.0, 1.0, 1.0, 1.0)
}

impl From<Rgba> for Ink {
    fn from(c: Rgba) -> Self {
        ink(c.r, c.g, c.b, c.a)
    }
}

impl Ink {
    /// The same with its alpha times `by`.
    pub fn opacity(self, by: f32) -> Self {
        Ink { a: self.a * by.clamp(0.0, 1.0), ..self }
    }

    /// `over` laid on this colour.
    pub fn blend(self, over: Ink) -> Self {
        let a = over.a + self.a * (1.0 - over.a);
        if a <= 0.0 {
            return Ink::default();
        }
        let mix = |under: f32, top: f32| (top * over.a + under * self.a * (1.0 - over.a)) / a;
        ink(mix(self.r, over.r), mix(self.g, over.g), mix(self.b, over.b), a)
    }

    /// Hue, saturation and lightness, each 0 to 1.
    pub fn hsl(self) -> (f32, f32, f32) {
        let (r, g, b) = (self.r, self.g, self.b);
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        let (light, d) = ((most + least) / 2.0, most - least);
        if d <= f32::EPSILON {
            return (0.0, 0.0, light);
        }
        let s = d / (1.0 - (2.0 * light - 1.0).abs()).max(f32::EPSILON);
        let h = if most == r {
            ((g - b) / d).rem_euclid(6.0)
        } else if most == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        (h / 6.0, s.min(1.0), light)
    }

    pub fn from_hsl(h: f32, s: f32, light: f32) -> Self {
        let a = s * light.min(1.0 - light);
        let part = |n: f32| {
            let k = (n + h * 12.0).rem_euclid(12.0);
            light - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
        };
        ink(part(0.0), part(8.0), part(4.0), 1.0)
    }

    pub fn bytes(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    pub fn slint(self) -> slint::Color {
        let [r, g, b, a] = self.bytes();
        slint::Color::from_argb_u8(a, r, g, b)
    }

    pub fn skia(self) -> tiny_skia::Color {
        let c = |v: f32| v.clamp(0.0, 1.0);
        tiny_skia::Color::from_rgba(c(self.r), c(self.g), c(self.b), c(self.a)).unwrap_or(tiny_skia::Color::TRANSPARENT)
    }
}

/// What fills a shape: one colour, or a run of them.
#[derive(Debug, Clone, PartialEq)]
pub enum Fill {
    Solid(Ink),
    /// The direction in degrees (180: from the top down), and the colours at their places.
    Linear(f32, Vec<(Ink, f32)>),
}

impl Default for Fill {
    fn default() -> Self {
        Fill::Solid(Ink::default())
    }
}

impl From<Ink> for Fill {
    fn from(c: Ink) -> Self {
        Fill::Solid(c)
    }
}

pub fn linear_color_stop(color: impl Into<Ink>, at: f32) -> (Ink, f32) {
    (color.into(), at)
}

pub fn linear_gradient(angle: f32, from: (Ink, f32), to: (Ink, f32)) -> Fill {
    Fill::Linear(angle, vec![from, to])
}

impl Fill {
    pub fn is_clear(&self) -> bool {
        match self {
            Fill::Solid(c) => c.a <= 0.0,
            Fill::Linear(_, stops) => stops.iter().all(|s| s.0.a <= 0.0),
        }
    }

    pub fn slint(&self) -> slint::Brush {
        match self {
            Fill::Solid(c) => slint::Brush::SolidColor(c.slint()),
            Fill::Linear(angle, stops) => {
                slint::Brush::LinearGradient(slint::private_unstable_api::re_exports::LinearGradientBrush::new(
                    *angle,
                    stops.iter().map(|(color, position)| {
                        slint::private_unstable_api::re_exports::GradientStop { color: color.slint(), position: *position }
                    }),
                ))
            }
        }
    }
}

/// A length that may be a share of the parent's.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Length {
    #[default]
    Auto,
    Px(f32),
    Share(f32),
}

pub const fn relative(share: f32) -> Length {
    Length::Share(share)
}

impl From<Pixels> for Length {
    fn from(p: Pixels) -> Self {
        Length::Px(p.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_laid_over_another_covers_it_by_its_alpha() {
        assert_eq!(white().blend(black()), black());
        let half = white().blend(black().opacity(0.5));
        assert!((half.r - 0.5).abs() < 1e-6 && half.a == 1.0);
        assert_eq!(Ink::default().blend(black().opacity(0.5)).a, 0.5);
    }

    #[test]
    fn a_colour_comes_back_from_its_hue() {
        for hex in [0xc9404b, 0x4e3038, 0x00ff80, 0x808080] {
            let (h, s, l) = rgb(hex).hsl();
            assert_eq!(Ink::from_hsl(h, s, l).bytes(), rgb(hex).bytes());
        }
    }
}
