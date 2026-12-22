//! What a box looks like and how it is laid out, set by chained calls.

use std::sync::Arc;

use taffy::prelude::{LengthPercentage, LengthPercentageAuto, TaffyAuto};

use crate::{
    app::App,
    geometry::*,
    text::{FontFallbacks, FontFeatures},
};

#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct SharedString(Arc<str>);

impl SharedString {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl std::ops::Deref for SharedString {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}
impl AsRef<str> for SharedString {
    fn as_ref(&self) -> &str {
        &self.0
    }
}
impl std::borrow::Borrow<str> for SharedString {
    fn borrow(&self) -> &str {
        &self.0
    }
}
impl serde::Serialize for SharedString {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self)
    }
}
impl std::fmt::Display for SharedString {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl From<&str> for SharedString {
    fn from(s: &str) -> Self {
        SharedString(s.into())
    }
}
impl From<String> for SharedString {
    fn from(s: String) -> Self {
        SharedString(s.into())
    }
}
impl From<&String> for SharedString {
    fn from(s: &String) -> Self {
        SharedString(s.as_str().into())
    }
}
impl From<&SharedString> for SharedString {
    fn from(s: &SharedString) -> Self {
        s.clone()
    }
}
impl From<std::borrow::Cow<'_, str>> for SharedString {
    fn from(s: std::borrow::Cow<'_, str>) -> Self {
        SharedString(s.into())
    }
}
impl From<SharedString> for String {
    fn from(s: SharedString) -> Self {
        s.0.to_string()
    }
}
impl PartialEq<str> for SharedString {
    fn eq(&self, other: &str) -> bool {
        &*self.0 == other
    }
}
impl PartialEq<&str> for SharedString {
    fn eq(&self, other: &&str) -> bool {
        &*self.0 == *other
    }
}
impl PartialEq<String> for SharedString {
    fn eq(&self, other: &String) -> bool {
        *self.0 == **other
    }
}
impl PartialEq<SharedString> for &str {
    fn eq(&self, other: &SharedString) -> bool {
        **self == *other.0
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FontWeight(pub f32);

impl FontWeight {
    pub const NORMAL: Self = FontWeight(400.0);
    pub const MEDIUM: Self = FontWeight(500.0);
    pub const SEMIBOLD: Self = FontWeight(600.0);
    pub const BOLD: Self = FontWeight(700.0);
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum FontStyle {
    #[default]
    Normal,
    Italic,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Font {
    pub family: SharedString,
    pub features: FontFeatures,
    pub fallbacks: Option<FontFallbacks>,
    pub weight: FontWeight,
    pub style: FontStyle,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BoxShadow {
    pub color: Hsla,
    pub offset: Point<Pixels>,
    pub blur_radius: Pixels,
    pub spread_radius: Pixels,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CursorStyle {
    Arrow,
    PointingHand,
    IBeam,
    Crosshair,
    Grab,
    Grabbing,
    ResizeColumn,
    ResizeRow,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ObjectFit {
    Fill,
    #[default]
    Contain,
    Cover,
}

/// The text style a box hands down to what is in it.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    pub color: Hsla,
    pub font: Font,
    pub size: f32,
    pub line_height: f32,
    pub align: TextAlign,
    pub nowrap: bool,
    pub ellipsis: bool,
    pub clamp: Option<usize>,
    pub underline: bool,
    pub strike: bool,
}

impl Default for TextStyle {
    fn default() -> Self {
        TextStyle {
            color: black(),
            font: Font {
                family: "sans-serif".into(),
                features: FontFeatures::default(),
                fallbacks: None,
                weight: FontWeight::NORMAL,
                style: FontStyle::Normal,
            },
            size: 14.0,
            line_height: 0.0,
            align: TextAlign::Left,
            nowrap: false,
            ellipsis: false,
            clamp: None,
            underline: false,
            strike: false,
        }
    }
}

impl TextStyle {
    pub fn line(&self) -> f32 {
        if self.line_height > 0.0 { self.line_height } else { (self.size * 1.5).round() }
    }
}

/// What of the text style a box changes.
#[derive(Clone, Default)]
pub struct TextChange {
    color: Option<Hsla>,
    family: Option<SharedString>,
    features: Option<FontFeatures>,
    fallbacks: Option<Option<FontFallbacks>>,
    weight: Option<FontWeight>,
    italic: Option<FontStyle>,
    size: Option<f32>,
    line_height: Option<f32>,
    align: Option<TextAlign>,
    nowrap: Option<bool>,
    ellipsis: Option<bool>,
    clamp: Option<usize>,
    underline: Option<bool>,
    strike: Option<bool>,
}

impl TextChange {
    pub(crate) fn over(&self, base: &TextStyle) -> TextStyle {
        let mut t = base.clone();
        macro_rules! take {
            ($($from:ident => $($to:ident).+),*) => {$(if let Some(v) = self.$from.clone() { t.$($to).+ = v; })*};
        }
        take!(color => color, family => font.family, features => font.features, fallbacks => font.fallbacks,
            weight => font.weight, italic => font.style, size => size, line_height => line_height, align => align,
            nowrap => nowrap, ellipsis => ellipsis, underline => underline, strike => strike);
        if self.clamp.is_some() {
            t.clamp = self.clamp;
        }
        t
    }
}

#[derive(Clone)]
pub struct Style {
    pub(crate) lay: taffy::Style,
    pub(crate) text: Option<Box<TextChange>>,
    pub(crate) bg: Option<Background>,
    pub(crate) border: Option<Hsla>,
    /// top, right, bottom, left
    pub(crate) widths: [f32; 4],
    pub(crate) radii: Corners,
    pub(crate) shadows: Vec<BoxShadow>,
    pub(crate) opacity: Option<f32>,
    pub(crate) hidden: bool,
    pub(crate) cursor: Option<CursorStyle>,
    pub(crate) clip: (bool, bool),
}

/// A change of a style under the pointer, while pressed, with the keyboard on it: a function of the style itself.
pub type StyleRefinement = Style;

impl Default for Style {
    fn default() -> Self {
        Style {
            lay: taffy::Style { display: taffy::Display::Block, ..Default::default() },
            text: None,
            bg: None,
            border: None,
            widths: [0.0; 4],
            radii: Corners::default(),
            shadows: Vec::new(),
            opacity: None,
            hidden: false,
            cursor: None,
            clip: (false, false),
        }
    }
}

impl Styled for Style {
    fn style(&mut self) -> &mut Style {
        self
    }
}

fn whole(l: Length) -> taffy::Dimension {
    match l {
        Length::Auto => taffy::Dimension::AUTO,
        Length::Definite(DefiniteLength::Absolute(v)) => taffy::Dimension::length(v.0),
        Length::Definite(DefiniteLength::Fraction(v)) => taffy::Dimension::percent(v),
    }
}
fn maybe(l: Length) -> LengthPercentageAuto {
    match l {
        Length::Auto => LengthPercentageAuto::AUTO,
        Length::Definite(DefiniteLength::Absolute(v)) => LengthPercentageAuto::length(v.0),
        Length::Definite(DefiniteLength::Fraction(v)) => LengthPercentageAuto::percent(v),
    }
}
fn fixed(l: DefiniteLength) -> LengthPercentage {
    match l {
        DefiniteLength::Absolute(v) => LengthPercentage::length(v.0),
        DefiniteLength::Fraction(v) => LengthPercentage::percent(v),
    }
}

const FULL: Length = Length::Definite(DefiniteLength::Fraction(1.0));

macro_rules! lengths {
    ($($name:ident($ty:ty) $conv:ident [$($($path:ident).+),+];)*) => {$(
        fn $name(mut self, v: impl Into<$ty>) -> Self {
            let v = $conv(v.into());
            let s = self.style();
            $(s.lay.$($path).+ = v;)+
            self
        }
    )*};
}
macro_rules! lay {
    ($($name:ident { $($($path:ident).+ = $v:expr),+ })*) => {$(
        fn $name(mut self) -> Self {
            let s = self.style();
            $(s.lay.$($path).+ = $v;)+
            self
        }
    )*};
}
macro_rules! text {
    ($($name:ident { $($field:ident = $v:expr),+ })*) => {$(
        fn $name(mut self) -> Self {
            let t = self.style().text.get_or_insert_default();
            $(t.$field = Some($v);)+
            self
        }
    )*};
}
macro_rules! borders {
    ($($name:ident($v:expr) [$($side:ident),+];)*) => {$(
        fn $name(self) -> Self {
            self.edges($v, &[$(Side::$side),+])
        }
    )*};
}

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

pub trait Styled: Sized {
    fn style(&mut self) -> &mut Style;

    /// Its share of the room that is left, against its siblings'.
    fn grow(mut self, share: f32) -> Self {
        self.style().lay.flex_grow = share;
        self
    }

    lengths! {
        w(Length) whole [size.width];
        h(Length) whole [size.height];
        size(Length) whole [size.width, size.height];
        min_w(Length) maybe [min_size.width];
        min_h(Length) maybe [min_size.height];
        max_w(Length) maybe [max_size.width];
        max_h(Length) maybe [max_size.height];
        flex_basis(Length) whole [flex_basis];
        top(Length) maybe [inset.top];
        right(Length) maybe [inset.right];
        bottom(Length) maybe [inset.bottom];
        left(Length) maybe [inset.left];
        inset(Length) maybe [inset.top, inset.right, inset.bottom, inset.left];
        m(Length) maybe [margin.top, margin.right, margin.bottom, margin.left];
        mx(Length) maybe [margin.right, margin.left];
        my(Length) maybe [margin.top, margin.bottom];
        mt(Length) maybe [margin.top];
        mr(Length) maybe [margin.right];
        mb(Length) maybe [margin.bottom];
        ml(Length) maybe [margin.left];
        p(DefiniteLength) fixed [padding.top, padding.right, padding.bottom, padding.left];
        px(DefiniteLength) fixed [padding.right, padding.left];
        py(DefiniteLength) fixed [padding.top, padding.bottom];
        pt(DefiniteLength) fixed [padding.top];
        pr(DefiniteLength) fixed [padding.right];
        pb(DefiniteLength) fixed [padding.bottom];
        pl(DefiniteLength) fixed [padding.left];
        gap(DefiniteLength) fixed [gap.width, gap.height];
        gap_x(DefiniteLength) fixed [gap.width];
        gap_y(DefiniteLength) fixed [gap.height];
    }

    lay! {
        w_full { size.width = whole(FULL) }
        h_full { size.height = whole(FULL) }
        size_full { size.width = whole(FULL), size.height = whole(FULL) }
        w_auto { size.width = whole(Length::Auto) }
        h_auto { size.height = whole(Length::Auto) }
        size_0 { size.width = taffy::Dimension::length(0.0), size.height = taffy::Dimension::length(0.0) }
        min_w_0 { min_size.width = LengthPercentageAuto::length(0.0) }
        min_h_0 { min_size.height = LengthPercentageAuto::length(0.0) }
        min_w_full { min_size.width = maybe(FULL) }
        max_w_full { max_size.width = maybe(FULL) }
        max_h_full { max_size.height = maybe(FULL) }
        top_0 { inset.top = maybe(Pixels(0.0).into()) }
        right_0 { inset.right = maybe(Pixels(0.0).into()) }
        bottom_0 { inset.bottom = maybe(Pixels(0.0).into()) }
        left_0 { inset.left = maybe(Pixels(0.0).into()) }
        absolute { position = taffy::Position::Absolute }
        relative { position = taffy::Position::Relative }
        flex { display = taffy::Display::Flex }
        block { display = taffy::Display::Block }
        flex_row { flex_direction = taffy::FlexDirection::Row }
        flex_col { flex_direction = taffy::FlexDirection::Column }
        flex_wrap { flex_wrap = taffy::FlexWrap::Wrap }
        flex_1 { flex_grow = 1.0, flex_shrink = 1.0, flex_basis = taffy::Dimension::percent(0.0) }
        flex_auto { flex_grow = 1.0, flex_shrink = 1.0, flex_basis = taffy::Dimension::AUTO }
        flex_none { flex_grow = 0.0, flex_shrink = 0.0 }
        flex_grow { flex_grow = 1.0 }
        flex_shrink { flex_shrink = 1.0 }
        flex_shrink_0 { flex_shrink = 0.0 }
        items_start { align_items = taffy::AlignItems::FLEX_START }
        items_center { align_items = taffy::AlignItems::CENTER }
        items_end { align_items = taffy::AlignItems::FLEX_END }
        items_baseline { align_items = taffy::AlignItems::BASELINE }
        items_stretch { align_items = taffy::AlignItems::STRETCH }
        self_start { align_self = Some(taffy::AlignSelf::FLEX_START) }
        self_center { align_self = Some(taffy::AlignSelf::CENTER) }
        self_end { align_self = Some(taffy::AlignSelf::FLEX_END) }
        justify_start { justify_content = taffy::JustifyContent::FLEX_START }
        justify_center { justify_content = taffy::JustifyContent::CENTER }
        justify_end { justify_content = taffy::JustifyContent::FLEX_END }
        justify_between { justify_content = taffy::JustifyContent::SPACE_BETWEEN }
        justify_around { justify_content = taffy::JustifyContent::SPACE_AROUND }
        content_start { align_content = taffy::AlignContent::FLEX_START }
    }

    text! {
        text_left { align = TextAlign::Left }
        text_center { align = TextAlign::Center }
        text_right { align = TextAlign::Right }
        whitespace_nowrap { nowrap = true }
        whitespace_normal { nowrap = false }
        italic { italic = FontStyle::Italic }
        underline { underline = true }
        line_through { strike = true }
    }

    borders! {
        border_1(Pixels(1.0)) [Top, Right, Bottom, Left];
        border_2(Pixels(2.0)) [Top, Right, Bottom, Left];
        border_t_1(Pixels(1.0)) [Top];
        border_r_1(Pixels(1.0)) [Right];
        border_b_1(Pixels(1.0)) [Bottom];
        border_l_1(Pixels(1.0)) [Left];
        border_b_2(Pixels(2.0)) [Bottom];
    }

    fn edges(mut self, width: Pixels, sides: &[Side]) -> Self {
        let v = LengthPercentage::length(width.0);
        let style = self.style();
        sides.iter().for_each(|side| style.widths[*side as usize] = width.0);
        let b = &mut style.lay.border;
        for side in sides {
            match side {
                Side::Top => b.top = v,
                Side::Right => b.right = v,
                Side::Bottom => b.bottom = v,
                Side::Left => b.left = v,
            }
        }
        self
    }
    fn border(self, v: impl Into<Pixels>) -> Self {
        self.edges(v.into(), &[Side::Top, Side::Right, Side::Bottom, Side::Left])
    }
    fn border_t(self, v: impl Into<Pixels>) -> Self {
        self.edges(v.into(), &[Side::Top])
    }
    fn border_b(self, v: impl Into<Pixels>) -> Self {
        self.edges(v.into(), &[Side::Bottom])
    }
    fn border_l(self, v: impl Into<Pixels>) -> Self {
        self.edges(v.into(), &[Side::Left])
    }
    fn border_r(self, v: impl Into<Pixels>) -> Self {
        self.edges(v.into(), &[Side::Right])
    }
    fn border_color(mut self, c: impl Into<Hsla>) -> Self {
        self.style().border = Some(c.into());
        self
    }
    fn inset_0(self) -> Self {
        self.inset(Pixels(0.0))
    }
    fn aspect_ratio(mut self, ratio: f32) -> Self {
        self.style().lay.aspect_ratio = Some(ratio);
        self
    }
    fn overflow_hidden(mut self) -> Self {
        let s = self.style();
        s.clip = (true, true);
        s.lay.overflow = taffy::Point { x: taffy::Overflow::Hidden, y: taffy::Overflow::Hidden };
        self
    }
    fn overflow_x_hidden(mut self) -> Self {
        let s = self.style();
        s.clip.0 = true;
        s.lay.overflow.x = taffy::Overflow::Hidden;
        self
    }
    fn overflow_y_hidden(mut self) -> Self {
        let s = self.style();
        s.clip.1 = true;
        s.lay.overflow.y = taffy::Overflow::Hidden;
        self
    }
    /// One line that ends in an ellipsis where it has no room.
    fn truncate(self) -> Self {
        let mut el = self.overflow_hidden().whitespace_nowrap();
        el.style().text.get_or_insert_default().ellipsis = Some(true);
        el
    }
    fn text_ellipsis(mut self) -> Self {
        self.style().text.get_or_insert_default().ellipsis = Some(true);
        self
    }
    fn line_clamp(self, lines: usize) -> Self {
        let mut el = self.overflow_hidden();
        let t = el.style().text.get_or_insert_default();
        t.clamp = Some(lines);
        t.ellipsis = Some(true);
        el
    }
    fn rounded(mut self, r: impl Into<Pixels>) -> Self {
        self.style().radii = r.into().into();
        self
    }
    fn rounded_t(mut self, r: impl Into<Pixels>) -> Self {
        let r = r.into();
        let c = &mut self.style().radii;
        (c.top_left, c.top_right) = (r, r);
        self
    }
    fn rounded_b(mut self, r: impl Into<Pixels>) -> Self {
        let r = r.into();
        let c = &mut self.style().radii;
        (c.bottom_left, c.bottom_right) = (r, r);
        self
    }
    fn rounded_tl(mut self, r: impl Into<Pixels>) -> Self {
        self.style().radii.top_left = r.into();
        self
    }
    fn rounded_tr(mut self, r: impl Into<Pixels>) -> Self {
        self.style().radii.top_right = r.into();
        self
    }
    fn rounded_bl(mut self, r: impl Into<Pixels>) -> Self {
        self.style().radii.bottom_left = r.into();
        self
    }
    fn rounded_br(mut self, r: impl Into<Pixels>) -> Self {
        self.style().radii.bottom_right = r.into();
        self
    }
    fn bg(mut self, fill: impl Into<Background>) -> Self {
        self.style().bg = Some(fill.into());
        self
    }
    fn shadow(mut self, shadows: Vec<BoxShadow>) -> Self {
        self.style().shadows = shadows;
        self
    }
    fn opacity(mut self, o: f32) -> Self {
        self.style().opacity = Some(o);
        self
    }
    fn invisible(mut self) -> Self {
        self.style().hidden = true;
        self
    }
    fn cursor(mut self, c: CursorStyle) -> Self {
        self.style().cursor = Some(c);
        self
    }
    fn cursor_pointer(self) -> Self {
        self.cursor(CursorStyle::PointingHand)
    }
    fn cursor_default(self) -> Self {
        self.cursor(CursorStyle::Arrow)
    }
    fn cursor_text(self) -> Self {
        self.cursor(CursorStyle::IBeam)
    }
    fn cursor_crosshair(self) -> Self {
        self.cursor(CursorStyle::Crosshair)
    }
    fn text_color(mut self, c: impl Into<Hsla>) -> Self {
        self.style().text.get_or_insert_default().color = Some(c.into());
        self
    }
    fn text_size(mut self, s: impl Into<Pixels>) -> Self {
        self.style().text.get_or_insert_default().size = Some(s.into().0);
        self
    }
    fn line_height(mut self, h: impl Into<Pixels>) -> Self {
        self.style().text.get_or_insert_default().line_height = Some(h.into().0);
        self
    }
    fn font_weight(mut self, w: FontWeight) -> Self {
        self.style().text.get_or_insert_default().weight = Some(w);
        self
    }
    fn font_family(mut self, family: impl Into<SharedString>) -> Self {
        self.style().text.get_or_insert_default().family = Some(family.into());
        self
    }
    fn font_features(mut self, features: FontFeatures) -> Self {
        self.style().text.get_or_insert_default().features = Some(features);
        self
    }
    fn font(mut self, font: Font) -> Self {
        let t = self.style().text.get_or_insert_default();
        t.family = Some(font.family);
        t.features = Some(font.features);
        t.fallbacks = Some(font.fallbacks);
        t.weight = Some(font.weight);
        t.italic = Some(font.style);
        self
    }
}

/// Chaining over a condition.
pub trait FluentBuilder: Sized {
    fn map<U>(self, f: impl FnOnce(Self) -> U) -> U {
        f(self)
    }
    fn when(self, on: bool, f: impl FnOnce(Self) -> Self) -> Self {
        if on { f(self) } else { self }
    }
    fn when_some<T>(self, v: Option<T>, f: impl FnOnce(Self, T) -> Self) -> Self {
        match v {
            Some(v) => f(self, v),
            None => self,
        }
    }
}

/// The names of the installed families, for a look that lists some to choose from.
pub struct TextSystem;

impl TextSystem {
    pub fn all_font_names(&self) -> Vec<String> {
        crate::text::families()
    }
}

impl App {
    pub fn text_system(&self) -> TextSystem {
        TextSystem
    }
}
