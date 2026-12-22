//! What a view hands back: elements in elements, with their place, their look and what they answer to. `tree` turns them
//! into the models Slint shows.

use std::{
    cell::{Cell, RefCell},
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    rc::Rc,
    sync::Arc,
};

use crate::{pictures::Source, platform::Press};
pub use slint::SharedString;
pub use crate::{app::*, paint::*, platform::{Anchor, KeyboardInteractivity, Layer, Role as Surface}, units::*};

/// What tells one element from its siblings from one build to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ElementId(pub u64);

pub fn hashed(v: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    v.hash(&mut hasher);
    hasher.finish()
}

macro_rules! ids {
    ($($t:ty),*) => {$(impl From<$t> for ElementId { fn from(v: $t) -> Self { ElementId(hashed(v)) } })*};
}
ids!(&str, String, SharedString, &String, &SharedString, usize, u64, i32);

impl<A: Hash, B: Hash> From<(A, B)> for ElementId {
    fn from(v: (A, B)) -> Self {
        ElementId(hashed(v))
    }
}
impl<A: Hash, B: Hash, C: Hash> From<(A, B, C)> for ElementId {
    fn from(v: (A, B, C)) -> Self {
        ElementId(hashed(v))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Other,
}

#[derive(Debug, Clone, Copy)]
pub struct MouseEvent {
    /// In the window.
    pub position: Point<Pixels>,
    pub button: MouseButton,
}

pub type MouseDownEvent = MouseEvent;
pub type MouseUpEvent = MouseEvent;
pub type MouseMoveEvent = MouseEvent;

#[derive(Debug, Clone, Copy)]
pub struct ClickEvent {
    pub at: Point<Pixels>,
    pub count: usize,
    /// By the keyboard, or by an assistive program.
    pub key: bool,
}

impl ClickEvent {
    pub fn position(&self) -> Point<Pixels> {
        self.at
    }
    pub fn click_count(&self) -> usize {
        self.count
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ScrollEvent {
    /// How far the content goes: up is more than 0.
    pub delta: Point<Pixels>,
}

#[derive(Debug, Clone)]
pub struct KeyDownEvent {
    pub keystroke: Press,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Button = 1,
    Switch = 2,
    CheckBox = 3,
    ListItem = 4,
    Tab = 5,
    TabList = 6,
    Image = 7,
    Group = 8,
    Dialog = 9,
    Status = 10,
    Canvas = 11,
    ListBox = 12,
    ListBoxOption = 13,
    Tooltip = 14,
    Application = 15,
    Navigation = 16,
    Alert = 17,
    ComboBox = 18,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    pub color: Ink,
    pub offset: Point<Pixels>,
    pub blur: f32,
    pub spread: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextStyle {
    pub size: Option<f32>,
    pub line: Option<f32>,
    pub color: Option<Ink>,
    pub weight: Option<i32>,
    pub italic: Option<bool>,
    pub family: Option<SharedString>,
    pub align: Option<i32>,
    pub strike: Option<bool>,
    pub under: Option<bool>,
}

impl TextStyle {
    /// This one, and what it leaves open from `under`.
    pub fn over(self, under: &TextStyle) -> TextStyle {
        TextStyle {
            size: self.size.or(under.size),
            line: self.line.or(under.line.filter(|_| self.size.is_none())),
            color: self.color.or(under.color),
            weight: self.weight.or(under.weight),
            italic: self.italic.or(under.italic),
            family: self.family.or_else(|| under.family.clone()),
            align: self.align.or(under.align),
            strike: self.strike.or(under.strike),
            under: self.under.or(under.under),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Lay {
    /// Children under each other, each as wide as the element.
    #[default]
    Block,
    Row,
    Column,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Scroll {
    #[default]
    None,
    Down,
    Across,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ObjectFit {
    #[default]
    Contain,
    Cover,
}

/// Where a list is, and where it shall go.
#[derive(Clone, Default)]
pub struct ScrollHandle(Rc<ScrollState>);

#[derive(Default)]
struct ScrollState {
    at: Cell<Point<Pixels>>,
    room: Cell<Point<Pixels>>,
    want: Cell<Option<f32>>,
    bounds: Cell<Bounds<Pixels>>,
}

impl ScrollHandle {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn moved(&self, at: Point<Pixels>, room: Point<Pixels>) {
        self.0.at.set(at);
        self.0.room.set(room);
    }

    /// As far as it is scrolled: 0 at the start, less the further it is.
    pub fn offset(&self) -> Point<Pixels> {
        let at = self.0.at.get();
        Point { x: -at.x, y: -at.y }
    }

    pub fn max_offset(&self) -> Point<Pixels> {
        self.0.room.get()
    }

    pub fn set_offset(&self, to: Point<Pixels>) {
        let v = f32::from(if f32::from(to.x) != 0.0 { to.x } else { to.y });
        self.0.want.set(Some(-v));
    }

    pub fn scroll_to_bottom(&self) {
        self.0.want.set(Some(1e6));
    }

    pub fn stands(&self, at: Bounds<Pixels>) {
        self.0.bounds.set(at);
    }

    /// Where it stands in the window.
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.0.bounds.get()
    }

    /// Brings what stands at `to` in the window into view; what is seen whole stays.
    pub fn bring(&self, to: Bounds<Pixels>) {
        let view = self.bounds();
        if to.top() >= view.top() && to.bottom() <= view.bottom() {
            return;
        }
        let by = if to.top() < view.top() { to.top() - view.top() } else { to.bottom() - view.bottom() };
        let at = self.0.at.get().y + by;
        self.0.want.set(Some(at.max(px(0.0)).min(self.0.room.get().y).0));
    }

    /// Where it was sent, once. The fraction makes the same place a new wish.
    pub fn wish(&self) -> Option<f32> {
        self.0.want.take()
    }
}

pub type Click = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
pub type Mouse = Rc<dyn Fn(&MouseEvent, &mut Window, &mut App)>;
pub type Stand = Rc<dyn Fn(Bounds<Pixels>, &mut Window, &mut App)>;
pub type KeyFn = Rc<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;
pub type LevelFn = Rc<dyn Fn(f32, bool, &mut Window, &mut App)>;
pub type Paint = Rc<dyn Fn(Bounds<Pixels>, &mut Painter)>;

#[derive(Default, Clone)]
pub struct Answers {
    pub click: Vec<Click>,
    pub down: Vec<(Option<MouseButton>, Mouse)>,
    pub up: Vec<(Option<MouseButton>, Mouse)>,
    pub moves: Vec<(Option<MouseButton>, Mouse)>,
    #[allow(clippy::type_complexity)]
    pub hover: Vec<Rc<dyn Fn(&bool, &mut Window, &mut App)>>,
    #[allow(clippy::type_complexity)]
    pub wheel: Vec<Rc<dyn Fn(&ScrollEvent, &mut Window, &mut App)>>,
    pub stands: Vec<Stand>,
    #[allow(clippy::type_complexity)]
    pub edited: Vec<Rc<dyn Fn(&SharedString, &mut Window, &mut App)>>,
    #[allow(clippy::type_complexity)]
    pub entered: Vec<Rc<dyn Fn(&mut Window, &mut App)>>,
    pub level: Vec<LevelFn>,
    pub keys: Vec<(bool, KeyFn)>,
}

impl Answers {
    pub fn pointer(&self) -> bool {
        !(self.click.is_empty()
            && self.down.is_empty()
            && self.up.is_empty()
            && self.moves.is_empty()
            && self.hover.is_empty()
            && self.wheel.is_empty())
    }
}

#[derive(Clone)]
pub enum LeafKind {
    Text(SharedString),
    Picture { source: Source, tint: Option<Ink>, fit: ObjectFit },
    Canvas(Paint),
    Field { text: SharedString, hint: SharedString, handle: FocusHandle, lines: i32, secret: bool, off: bool },
    Level { value: f32, height: f32, track: Ink, fill: Ink, knob: Ink, off: bool },
}

type Lazy = Rc<dyn Fn(&mut Window, &mut App) -> Div>;

#[derive(Clone)]
pub enum Kid {
    El(Div),
    /// A view inside a view: built when its place in the tree is reached.
    View(Lazy),
}

/// An element.
#[derive(Clone, Default)]
pub struct Div {
    pub lay: Lay,
    pub wrap: bool,
    pub gap: (f32, f32),
    /// top, right, bottom, left
    pub pad: [f32; 4],
    pub margin: [f32; 4],
    pub justify: i32,
    pub items: i32,
    pub own: i32,
    pub w: Length,
    pub h: Length,
    pub min: (Option<f32>, Option<f32>),
    pub max: (Option<f32>, Option<f32>),
    pub grow: bool,
    /// How much of the room it takes beside others that grow.
    pub share: Option<f32>,
    pub none: bool,
    pub free: bool,
    pub inset: [Option<f32>; 4],
    pub bg: Option<Fill>,
    pub hover: Option<Box<Div>>,
    pub active: Option<Box<Div>>,
    pub border: [f32; 4],
    pub border_color: Option<Ink>,
    pub radius: f32,
    pub shadow: Vec<Shadow>,
    pub opacity: Option<f32>,
    pub clip: bool,
    pub scroll: Scroll,
    pub scrolls: Option<ScrollHandle>,
    pub text: TextStyle,
    pub lines: Option<usize>,
    pub whole: bool,
    pub cursor: i32,
    pub id: Option<ElementId>,
    pub tab: bool,
    pub focus: Option<FocusHandle>,
    pub role: Option<Role>,
    pub name: SharedString,
    pub on: bool,
    pub answers: Answers,
    pub leaf: Option<LeafKind>,
    pub kids: Vec<Kid>,
}

pub type AnyElement = Div;
pub type Stateful<T> = T;
pub struct Empty;

pub fn div() -> Div {
    Div::default()
}

pub trait IntoElement {
    fn into_any_element(self) -> Div;

    fn into_kid(self) -> Kid
    where
        Self: Sized,
    {
        Kid::El(self.into_any_element())
    }
}

impl IntoElement for Div {
    fn into_any_element(self) -> Div {
        self
    }
}

impl IntoElement for Empty {
    fn into_any_element(self) -> Div {
        div()
    }
}

impl IntoElement for SharedString {
    fn into_any_element(self) -> Div {
        Div { leaf: Some(LeafKind::Text(self)), ..Default::default() }
    }
}

impl IntoElement for &str {
    fn into_any_element(self) -> Div {
        SharedString::from(self).into_any_element()
    }
}

impl IntoElement for String {
    fn into_any_element(self) -> Div {
        SharedString::from(self).into_any_element()
    }
}

impl<V: Render> IntoElement for Entity<V> {
    fn into_any_element(self) -> Div {
        div().size_full().child(self)
    }

    fn into_kid(self) -> Kid {
        Kid::View(Rc::new(move |window, cx| {
            self.update(cx, |view, cx| {
                let el = view.render(window, cx);
                el.into_any_element()
            })
        }))
    }
}

/// A picture from a file.
pub fn img(path: Arc<std::path::Path>) -> Div {
    picture(Source::File(path))
}

pub fn picture(source: Source) -> Div {
    Div { leaf: Some(LeafKind::Picture { source, tint: None, fit: ObjectFit::Contain }), ..Default::default() }
}

/// Something drawn by hand. It is drawn again when what it draws, or its size, is another.
pub fn canvas(paint: impl Fn(Bounds<Pixels>, &mut Painter) + 'static) -> Div {
    Div { leaf: Some(LeafKind::Canvas(Rc::new(paint))), ..Default::default() }
}

macro_rules! lengths {
    ($($name:ident $w:ident $h:ident;)*) => {$(
        pub fn $name(mut self, v: impl Into<Length>) -> Self {
            let v = v.into();
            lengths!(@ self $w w v);
            lengths!(@ self $h h v);
            self
        }
    )*};
    (@ $self:ident yes $f:ident $v:ident) => { $self.$f = $v; };
    (@ $self:ident no $f:ident $v:ident) => {};
}

macro_rules! sides {
    ($($name:ident $field:ident [$($i:expr),*];)*) => {$(
        pub fn $name(mut self, v: Pixels) -> Self {
            $(self.$field[$i] = v.0;)*
            self
        }
    )*};
}

macro_rules! insets {
    ($($name:ident $zero:ident $i:expr;)*) => {$(
        pub fn $name(mut self, v: impl Into<Length>) -> Self {
            // (a share only where it is a half: what is centred by hand)
            self.inset[$i] = Some(match v.into() { Length::Px(v) => v, _ => 0.0 });
            self
        }
        pub fn $zero(self) -> Self {
            self.$name(px(0.0))
        }
    )*};
}

macro_rules! flags {
    ($($name:ident $field:ident = $v:expr;)*) => {$(
        pub fn $name(mut self) -> Self {
            self.$field = $v;
            self
        }
    )*};
}

impl Div {
    lengths! { w yes no; h no yes; size yes yes; }

    sides! {
        p pad [0, 1, 2, 3];
        px pad [1, 3];
        py pad [0, 2];
        pt pad [0];
        pr pad [1];
        pb pad [2];
        pl pad [3];
        mt margin [0];
        mr margin [1];
        mb margin [2];
        ml margin [3];
        my margin [0, 2];
        border border [0, 1, 2, 3];
    }

    insets! { top top_0 0; right right_0 1; bottom bottom_0 2; left left_0 3; }

    flags! {
        flex lay = Lay::Row;
        flex_row lay = Lay::Row;
        flex_col lay = Lay::Column;
        flex_wrap wrap = true;
        flex_none none = true;
        flex_1 grow = true;
        absolute free = true;
        items_start items = 1;
        items_center items = 2;
        items_end items = 3;
        items_stretch items = 4;
        self_center own = 2;
        justify_start justify = 1;
        justify_center justify = 2;
        justify_end justify = 3;
        justify_between justify = 4;
        overflow_hidden clip = true;
        overflow_y_scroll scroll = Scroll::Down;
        overflow_x_scroll scroll = Scroll::Across;
        cursor_pointer cursor = 1;
        cursor_text cursor = 2;
        cursor_crosshair cursor = 3;
        cursor_grab cursor = 4;
        whitespace_nowrap whole = true;
    }

    /// (an element is what its free children stand in, always)
    pub fn relative(self) -> Self {
        self
    }
    pub fn w_full(self) -> Self {
        self.w(relative(1.0))
    }
    pub fn h_full(self) -> Self {
        self.h(relative(1.0))
    }
    pub fn size_full(self) -> Self {
        self.size(relative(1.0))
    }
    pub fn size_0(self) -> Self {
        self.size(px(0.0))
    }
    pub fn h_auto(self) -> Self {
        self.h(Length::Auto)
    }
    pub fn inset_0(self) -> Self {
        self.top_0().right_0().bottom_0().left_0()
    }
    pub fn border_1(self) -> Self {
        self.border(px(1.0))
    }
    pub fn border_2(self) -> Self {
        self.border(px(2.0))
    }
    pub fn border_b_1(mut self) -> Self {
        self.border[2] = 1.0;
        self
    }
    pub fn min_w_0(mut self) -> Self {
        self.min.0 = Some(0.0);
        self
    }
    pub fn min_h_0(mut self) -> Self {
        self.min.1 = Some(0.0);
        self
    }
    pub fn min_w(mut self, v: Pixels) -> Self {
        self.min.0 = Some(v.0);
        self
    }
    pub fn min_h(mut self, v: Pixels) -> Self {
        self.min.1 = Some(v.0);
        self
    }
    pub fn max_w(mut self, v: Pixels) -> Self {
        self.max.0 = Some(v.0);
        self
    }
    pub fn max_h(mut self, v: Pixels) -> Self {
        self.max.1 = Some(v.0);
        self
    }
    pub fn max_w_full(self) -> Self {
        self
    }
    pub fn gap(mut self, v: Pixels) -> Self {
        self.gap = (v.0, v.0);
        self
    }
    pub fn gap_x(mut self, v: Pixels) -> Self {
        self.gap.0 = v.0;
        self
    }
    pub fn gap_y(mut self, v: Pixels) -> Self {
        self.gap.1 = v.0;
        self
    }
    pub fn bg(mut self, v: impl Into<Fill>) -> Self {
        self.bg = Some(v.into());
        self
    }
    pub fn border_color(mut self, v: Ink) -> Self {
        self.border_color = Some(v);
        self
    }
    pub fn rounded(mut self, v: Pixels) -> Self {
        self.radius = v.0;
        self
    }
    pub fn shadow(mut self, v: Vec<Shadow>) -> Self {
        self.shadow = v;
        self
    }
    pub fn share(mut self, v: f32) -> Self {
        (self.grow, self.share) = (true, Some(v));
        self
    }
    pub fn opacity(mut self, v: f32) -> Self {
        self.opacity = Some(v.clamp(0.0, 1.0));
        self
    }
    pub fn text_size(mut self, v: Pixels) -> Self {
        self.text.size = Some(v.0);
        self
    }
    pub fn line_height(mut self, v: Pixels) -> Self {
        self.text.line = Some(v.0);
        self
    }
    pub fn text_color(mut self, v: Ink) -> Self {
        self.text.color = Some(v);
        self
    }
    pub fn font_weight(mut self, v: i32) -> Self {
        self.text.weight = Some(v);
        self
    }
    pub fn font_family(mut self, v: impl Into<SharedString>) -> Self {
        self.text.family = Some(v.into());
        self
    }
    pub fn italic(mut self) -> Self {
        self.text.italic = Some(true);
        self
    }
    pub fn underline(mut self) -> Self {
        self.text.under = Some(true);
        self
    }
    pub fn line_through(mut self) -> Self {
        self.text.strike = Some(true);
        self
    }
    pub fn text_center(mut self) -> Self {
        self.text.align = Some(1);
        self
    }
    pub fn text_right(mut self) -> Self {
        self.text.align = Some(2);
        self
    }
    /// One line, cut with an ellipsis.
    pub fn truncate(mut self) -> Self {
        self.lines = Some(1);
        self
    }
    pub fn line_clamp(mut self, lines: usize) -> Self {
        self.lines = Some(lines);
        self
    }
    pub fn object_fit(mut self, v: ObjectFit) -> Self {
        if let Some(LeafKind::Picture { fit, .. }) = &mut self.leaf {
            *fit = v;
        }
        self
    }
    pub fn id(mut self, v: impl Into<ElementId>) -> Self {
        self.id = Some(v.into());
        self
    }
    pub fn tab_index(mut self, _: isize) -> Self {
        self.tab = true;
        self
    }
    pub fn track_focus(mut self, v: &FocusHandle) -> Self {
        self.focus = Some(v.clone());
        self
    }
    pub fn track_scroll(mut self, v: &ScrollHandle) -> Self {
        self.scrolls = Some(v.clone());
        self
    }
    pub fn role(mut self, v: Role) -> Self {
        self.role = Some(v);
        self
    }
    pub fn aria_label(mut self, v: impl Into<SharedString>) -> Self {
        self.name = v.into();
        self
    }
    pub fn aria_selected(mut self, v: bool) -> Self {
        self.on = v;
        self
    }
    pub fn aria_toggled(self, v: bool) -> Self {
        self.aria_selected(v)
    }
    pub fn aria_expanded(self, v: bool) -> Self {
        self.aria_selected(v)
    }
    pub fn hover(mut self, f: impl FnOnce(Div) -> Div) -> Self {
        self.hover = Some(Box::new(f(div())));
        self
    }
    pub fn active(mut self, f: impl FnOnce(Div) -> Div) -> Self {
        self.active = Some(Box::new(f(div())));
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.answers.click.push(Rc::new(f));
        self
    }
    pub fn on_mouse_down(
        mut self,
        button: MouseButton,
        f: impl Fn(&MouseEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.answers.down.push((Some(button), Rc::new(f)));
        self
    }
    pub fn on_any_mouse_down(mut self, f: impl Fn(&MouseEvent, &mut Window, &mut App) + 'static) -> Self {
        self.answers.down.push((None, Rc::new(f)));
        self
    }
    pub fn on_mouse_up(
        mut self,
        button: MouseButton,
        f: impl Fn(&MouseEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.answers.up.push((Some(button), Rc::new(f)));
        self
    }
    /// (Slint keeps the pointer with the element it was pressed on: a release outside comes here too)
    pub fn on_mouse_up_out(self, _: MouseButton, _: impl Fn(&MouseEvent, &mut Window, &mut App) + 'static) -> Self {
        self
    }
    /// While a button is held on it.
    pub fn on_mouse_move(mut self, f: impl Fn(&MouseEvent, &mut Window, &mut App) + 'static) -> Self {
        self.answers.moves.push((None, Rc::new(f)));
        self
    }
    pub fn on_hover(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.answers.hover.push(Rc::new(f));
        self
    }
    pub fn on_scroll(mut self, f: impl Fn(&ScrollEvent, &mut Window, &mut App) + 'static) -> Self {
        self.answers.wheel.push(Rc::new(f));
        self
    }
    pub fn on_key_down(mut self, f: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static) -> Self {
        self.answers.keys.push((false, Rc::new(f)));
        self
    }
    /// Before the element that has the keyboard gets it.
    pub fn capture_key_down(mut self, f: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static) -> Self {
        self.answers.keys.push((true, Rc::new(f)));
        self
    }
    /// Where the element stands in the window, now and whenever that changes.
    pub fn stands(mut self, f: impl Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static) -> Self {
        self.answers.stands.push(Rc::new(f));
        self
    }

    pub fn child(mut self, el: impl IntoElement) -> Self {
        self.kids.push(el.into_kid());
        self
    }
    pub fn children(mut self, list: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.kids.extend(list.into_iter().map(IntoElement::into_kid));
        self
    }

    pub fn when(self, on: bool, f: impl FnOnce(Self) -> Self) -> Self {
        if on { f(self) } else { self }
    }
    pub fn when_some<T>(self, v: Option<T>, f: impl FnOnce(Self, T) -> Self) -> Self {
        match v {
            Some(v) => f(self, v),
            None => self,
        }
    }
    pub fn map<R>(self, f: impl FnOnce(Self) -> R) -> R {
        f(self)
    }
}

/// Remembers how large its parent came out, and builds the view again when that changed.
pub fn measure(size: Rc<Cell<Size<Pixels>>>) -> Div {
    div().absolute().inset_0().stands(move |bounds, window, _| {
        if size.get() != bounds.size {
            size.set(bounds.size);
            window.refresh();
        }
    })
}

/// Remembers where its parent stands in the window.
pub fn placed(at: Rc<Cell<Bounds<Pixels>>>) -> Div {
    div().absolute().inset_0().stands(move |bounds, _, _| at.set(bounds))
}

/// Something a view keeps by a name of its own from one build to the next.
#[derive(Default)]
pub struct Kept<T>(RefCell<std::collections::HashMap<u64, Rc<T>>>);

impl<T: Default> Kept<T> {
    pub fn of(&self, key: impl Hash) -> Rc<T> {
        self.0.borrow_mut().entry(hashed(key)).or_default().clone()
    }
}
