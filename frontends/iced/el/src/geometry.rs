//! Lengths, places and colours.

use std::{
    iter::Sum,
    ops::{Add, AddAssign, Div, Mul, Neg, Rem, Sub, SubAssign},
};

/// A logical pixel.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Pixels(pub f32);

pub const fn px(v: f32) -> Pixels {
    Pixels(v)
}

impl std::fmt::Debug for Pixels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}px", self.0)
    }
}

impl Eq for Pixels {}
impl PartialOrd for Pixels {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Pixels {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl Pixels {
    pub const ZERO: Pixels = Pixels(0.0);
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
}

macro_rules! ops {
    ($($tr:ident $f:ident $op:tt),*) => {$(
        impl $tr for Pixels {
            type Output = Pixels;
            fn $f(self, o: Pixels) -> Pixels {
                Pixels(self.0 $op o.0)
            }
        }
    )*};
}
ops!(Add add +, Sub sub -, Rem rem %);

impl Neg for Pixels {
    type Output = Pixels;
    fn neg(self) -> Pixels {
        Pixels(-self.0)
    }
}
impl Mul<f32> for Pixels {
    type Output = Pixels;
    fn mul(self, o: f32) -> Pixels {
        Pixels(self.0 * o)
    }
}
impl Mul<Pixels> for f32 {
    type Output = Pixels;
    fn mul(self, o: Pixels) -> Pixels {
        Pixels(self * o.0)
    }
}
impl Div<f32> for Pixels {
    type Output = Pixels;
    fn div(self, o: f32) -> Pixels {
        Pixels(self.0 / o)
    }
}
impl Div for Pixels {
    type Output = f32;
    fn div(self, o: Pixels) -> f32 {
        self.0 / o.0
    }
}
impl AddAssign for Pixels {
    fn add_assign(&mut self, o: Pixels) {
        self.0 += o.0;
    }
}
impl SubAssign for Pixels {
    fn sub_assign(&mut self, o: Pixels) {
        self.0 -= o.0;
    }
}
impl Sum for Pixels {
    fn sum<I: Iterator<Item = Pixels>>(iter: I) -> Self {
        Pixels(iter.map(|p| p.0).sum())
    }
}
impl From<f32> for Pixels {
    fn from(v: f32) -> Self {
        Pixels(v)
    }
}
impl From<Pixels> for f32 {
    fn from(v: Pixels) -> f32 {
        v.0
    }
}
impl From<Pixels> for f64 {
    fn from(v: Pixels) -> f64 {
        v.0 as f64
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Point<T = Pixels> {
    pub x: T,
    pub y: T,
}

pub const fn point<T>(x: T, y: T) -> Point<T> {
    Point { x, y }
}

impl<T: Add<Output = T>> Add for Point<T> {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        point(self.x + o.x, self.y + o.y)
    }
}
impl<T: Sub<Output = T>> Sub for Point<T> {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        point(self.x - o.x, self.y - o.y)
    }
}
impl<T: Neg<Output = T>> Neg for Point<T> {
    type Output = Self;
    fn neg(self) -> Self {
        point(-self.x, -self.y)
    }
}
impl Mul<f32> for Point<Pixels> {
    type Output = Self;
    fn mul(self, o: f32) -> Self {
        point(self.x * o, self.y * o)
    }
}
impl Point<Pixels> {
    pub fn magnitude(&self) -> f64 {
        (self.x.0 as f64).hypot(self.y.0 as f64)
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Size<T = Pixels> {
    pub width: T,
    pub height: T,
}

pub const fn size<T>(width: T, height: T) -> Size<T> {
    Size { width, height }
}

impl<T: Copy> Size<T> {
    pub fn map<U>(&self, f: impl Fn(T) -> U) -> Size<U> {
        size(f(self.width), f(self.height))
    }
}
impl Size<Pixels> {
    pub fn min(&self, o: &Self) -> Self {
        size(self.width.min(o.width), self.height.min(o.height))
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Bounds<T = Pixels> {
    pub origin: Point<T>,
    pub size: Size<T>,
}

impl Bounds<Pixels> {
    pub const fn new(origin: Point<Pixels>, size: Size<Pixels>) -> Self {
        Bounds { origin, size }
    }
    pub fn from_corners(a: Point<Pixels>, b: Point<Pixels>) -> Self {
        Bounds { origin: a, size: size(b.x - a.x, b.y - a.y) }
    }
    pub fn centered_at(c: Point<Pixels>, s: Size<Pixels>) -> Self {
        Bounds { origin: point(c.x - s.width / 2.0, c.y - s.height / 2.0), size: s }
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
    pub fn center(&self) -> Point<Pixels> {
        point(self.origin.x + self.size.width / 2.0, self.origin.y + self.size.height / 2.0)
    }
    pub fn top_right(&self) -> Point<Pixels> {
        point(self.right(), self.top())
    }
    pub fn bottom_left(&self) -> Point<Pixels> {
        point(self.left(), self.bottom())
    }
    pub fn bottom_right(&self) -> Point<Pixels> {
        point(self.right(), self.bottom())
    }
    pub fn contains(&self, p: &Point<Pixels>) -> bool {
        p.x >= self.left() && p.x < self.right() && p.y >= self.top() && p.y < self.bottom()
    }
    pub fn is_empty(&self) -> bool {
        self.size.width.0 <= 0.0 || self.size.height.0 <= 0.0
    }
    pub fn intersect(&self, o: &Self) -> Self {
        let a = point(self.left().max(o.left()), self.top().max(o.top()));
        let b = point(self.right().min(o.right()).max(a.x), self.bottom().min(o.bottom()).max(a.y));
        Bounds::from_corners(a, b)
    }
    pub fn intersects(&self, o: &Self) -> bool {
        !self.intersect(o).is_empty()
    }
    pub fn dilate(&self, by: Pixels) -> Self {
        Bounds {
            origin: point(self.origin.x - by, self.origin.y - by),
            size: size(self.size.width + by * 2.0, self.size.height + by * 2.0),
        }
    }
    pub(crate) fn iced(&self) -> iced_core::Rectangle {
        iced_core::Rectangle {
            x: self.origin.x.0,
            y: self.origin.y.0,
            width: self.size.width.0.max(0.0),
            height: self.size.height.0.max(0.0),
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Corners {
    pub top_left: Pixels,
    pub top_right: Pixels,
    pub bottom_right: Pixels,
    pub bottom_left: Pixels,
}

impl From<Pixels> for Corners {
    fn from(r: Pixels) -> Self {
        Corners { top_left: r, top_right: r, bottom_right: r, bottom_left: r }
    }
}

/// A length on its own or a share of the parent's.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum DefiniteLength {
    Absolute(Pixels),
    Fraction(f32),
}

pub const fn relative(share: f32) -> DefiniteLength {
    DefiniteLength::Fraction(share)
}

impl From<Pixels> for DefiniteLength {
    fn from(v: Pixels) -> Self {
        DefiniteLength::Absolute(v)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Length {
    Definite(DefiniteLength),
    Auto,
}

impl From<Pixels> for Length {
    fn from(v: Pixels) -> Self {
        Length::Definite(v.into())
    }
}
impl From<DefiniteLength> for Length {
    fn from(v: DefiniteLength) -> Self {
        Length::Definite(v)
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

pub fn rgb(hex: u32) -> Rgba {
    let at = |shift: u32| (hex >> shift & 255) as f32 / 255.0;
    Rgba { r: at(16), g: at(8), b: at(0), a: 1.0 }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Hsla {
    pub h: f32,
    pub s: f32,
    pub l: f32,
    pub a: f32,
}

pub const fn hsla(h: f32, s: f32, l: f32, a: f32) -> Hsla {
    Hsla { h, s, l, a }
}
pub const fn black() -> Hsla {
    hsla(0.0, 0.0, 0.0, 1.0)
}
pub const fn white() -> Hsla {
    hsla(0.0, 0.0, 1.0, 1.0)
}

impl From<Rgba> for Hsla {
    fn from(c: Rgba) -> Self {
        let (max, min) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
        let (l, d) = ((max + min) / 2.0, max - min);
        if d < 1e-6 {
            return hsla(0.0, 0.0, l, c.a);
        }
        let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
        let h = if max == c.r {
            ((c.g - c.b) / d).rem_euclid(6.0)
        } else if max == c.g {
            (c.b - c.r) / d + 2.0
        } else {
            (c.r - c.g) / d + 4.0
        };
        hsla(h / 6.0, s, l, c.a)
    }
}

/// `#rrggbb` or `#rrggbbaa`.
impl TryFrom<&str> for Rgba {
    type Error = ();
    fn try_from(text: &str) -> Result<Self, ()> {
        let hex = text.trim().strip_prefix('#').ok_or(())?;
        let all = u32::from_str_radix(hex, 16).map_err(|_| ())?;
        let (rgb, a) = match hex.len() {
            6 => (all, 255),
            8 => (all >> 8, all & 255),
            _ => return Err(()),
        };
        let of = |shift: u32| ((rgb >> shift) & 255) as f32 / 255.0;
        Ok(Rgba { r: of(16), g: of(8), b: of(0), a: a as f32 / 255.0 })
    }
}

impl From<Hsla> for Rgba {
    fn from(c: Hsla) -> Self {
        let chroma = (1.0 - (2.0 * c.l - 1.0).abs()) * c.s;
        let h = c.h.rem_euclid(1.0) * 6.0;
        let x = chroma * (1.0 - (h % 2.0 - 1.0).abs());
        let (r, g, b) = match h as i32 {
            0 => (chroma, x, 0.0),
            1 => (x, chroma, 0.0),
            2 => (0.0, chroma, x),
            3 => (0.0, x, chroma),
            4 => (x, 0.0, chroma),
            _ => (chroma, 0.0, x),
        };
        let m = c.l - chroma / 2.0;
        Rgba { r: r + m, g: g + m, b: b + m, a: c.a }
    }
}

impl Hsla {
    pub fn to_rgb(self) -> Rgba {
        self.into()
    }
    /// The same colour, its alpha times this.
    pub fn opacity(self, by: f32) -> Hsla {
        Hsla { a: (self.a * by).clamp(0.0, 1.0), ..self }
    }
    pub fn alpha(self, a: f32) -> Hsla {
        Hsla { a, ..self }
    }
    pub fn is_transparent(&self) -> bool {
        self.a <= 0.0
    }
    /// Another colour laid over this one.
    pub fn blend(self, over: Hsla) -> Hsla {
        if over.a >= 1.0 {
            return over;
        }
        if over.a <= 0.0 {
            return self;
        }
        let (a, b) = (self.to_rgb(), over.to_rgb());
        let alpha = b.a + a.a * (1.0 - b.a);
        let mix = |x: f32, y: f32| (y * b.a + x * a.a * (1.0 - b.a)) / alpha;
        Rgba { r: mix(a.r, b.r), g: mix(a.g, b.g), b: mix(a.b, b.b), a: alpha }.into()
    }
    pub(crate) fn iced(self) -> iced_core::Color {
        let c = self.to_rgb();
        iced_core::Color {
            r: c.r.clamp(0.0, 1.0),
            g: c.g.clamp(0.0, 1.0),
            b: c.b.clamp(0.0, 1.0),
            a: c.a.clamp(0.0, 1.0),
        }
    }
}

/// What a box or a path is filled with.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Background {
    Solid(Hsla),
    Linear { angle: f32, stops: [LinearColorStop; 2] },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LinearColorStop {
    pub color: Hsla,
    pub percentage: f32,
}

pub fn linear_color_stop(color: impl Into<Hsla>, percentage: f32) -> LinearColorStop {
    LinearColorStop { color: color.into(), percentage }
}

/// `angle` as in CSS: 0 runs to the top, 90 to the right.
pub fn linear_gradient(angle: f32, from: LinearColorStop, to: LinearColorStop) -> Background {
    Background::Linear { angle, stops: [from, to] }
}

impl From<Hsla> for Background {
    fn from(c: Hsla) -> Self {
        Background::Solid(c)
    }
}
impl From<Rgba> for Background {
    fn from(c: Rgba) -> Self {
        Background::Solid(c.into())
    }
}

impl Background {
    pub fn opacity(self, by: f32) -> Self {
        match self {
            Background::Solid(c) => Background::Solid(c.opacity(by)),
            Background::Linear { angle, stops } => Background::Linear {
                angle,
                stops: stops.map(|s| LinearColorStop { color: s.color.opacity(by), ..s }),
            },
        }
    }
    pub(crate) fn clear(&self) -> bool {
        match self {
            Background::Solid(c) => c.is_transparent(),
            Background::Linear { stops, .. } => stops.iter().all(|s| s.color.is_transparent()),
        }
    }
    pub(crate) fn iced(&self) -> iced_core::Background {
        match self {
            Background::Solid(c) => iced_core::Background::Color(c.iced()),
            Background::Linear { angle, stops } => {
                let mut line = iced_core::gradient::Linear::new(iced_core::Radians(angle.to_radians()));
                for stop in stops {
                    line = line.add_stop(stop.percentage.clamp(0.0, 1.0), stop.color.iced());
                }
                iced_core::Background::Gradient(iced_core::Gradient::Linear(line))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_comes_back_from_hsl() {
        for hex in [0xc9404b, 0x7fb069, 0x5b7fa6, 0x000000, 0xffffff, 0x808080] {
            let (was, now) = (rgb(hex), Hsla::from(rgb(hex)).to_rgb());
            for (a, b) in [(was.r, now.r), (was.g, now.g), (was.b, now.b)] {
                assert!((a - b).abs() < 0.002, "{hex:06x}: {was:?} {now:?}");
            }
        }
    }

    #[test]
    fn a_colour_over_another() {
        let mixed = black().blend(white().opacity(0.5)).to_rgb();
        assert!((mixed.r - 0.5).abs() < 0.01 && mixed.a == 1.0);
    }

    #[test]
    fn bounds_meet() {
        let a = Bounds::new(point(px(0.0), px(0.0)), size(px(10.0), px(10.0)));
        let b = Bounds::new(point(px(5.0), px(5.0)), size(px(10.0), px(10.0)));
        assert_eq!(a.intersect(&b), Bounds::new(point(px(5.0), px(5.0)), size(px(5.0), px(5.0))));
        assert!(!a.intersects(&Bounds::new(point(px(10.0), px(0.0)), size(px(1.0), px(1.0)))));
    }
}
