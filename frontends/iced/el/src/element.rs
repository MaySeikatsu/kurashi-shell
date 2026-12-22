//! What a view is made of: boxes, text, pictures and places to paint by hand.

use std::{
    any::TypeId,
    cell::RefCell,
    hash::{Hash, Hasher},
    rc::Rc,
};

use rustc_hash::FxHasher;
use taffy::AvailableSpace;

use crate::{
    app::{App, Context, Entity},
    geometry::*,
    input::*,
    picture::{ImageSource, Picture},
    style::*,
    text::{HighlightStyle, Marks},
    window::{FocusHandle, LayoutId, OnHover, OnKey, OnModifiers, Op, Tip, Window},
};

pub(crate) fn hash(v: impl Hash) -> u64 {
    let mut h = FxHasher::default();
    v.hash(&mut h);
    h.finish()
}

/// Names an element among its siblings, so that what it keeps finds it in the next frame.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ElementId(pub(crate) u64);

macro_rules! ids {
    ($($ty:ty),*) => {$(
        impl From<$ty> for ElementId {
            fn from(v: $ty) -> Self {
                ElementId(hash(v))
            }
        }
    )*};
}
ids!(&'static str, String, SharedString, usize, u64, i32, (&'static str, usize), (&'static str, u64));
ids!((SharedString, usize), (&'static str, SharedString), (&'static str, &'static str));

pub trait Element: 'static {
    fn request_layout(&mut self, window: &mut Window, cx: &mut App) -> LayoutId;
    fn prepaint(&mut self, bounds: Bounds, window: &mut Window, cx: &mut App);
    fn paint(&mut self, bounds: Bounds, window: &mut Window, cx: &mut App);
}

pub trait IntoElement: Sized {
    fn into_any_element(self) -> AnyElement;
}

impl<E: Element> IntoElement for E {
    fn into_any_element(self) -> AnyElement {
        AnyElement { el: Box::new(self), id: None, bounds: Bounds::default() }
    }
}

/// Draws itself from its state, again each time that changes.
pub trait Render: Sized + 'static {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement;
}

pub struct AnyElement {
    el: Box<dyn Element>,
    id: Option<LayoutId>,
    bounds: Bounds,
}

impl IntoElement for AnyElement {
    fn into_any_element(self) -> AnyElement {
        self
    }
}

impl AnyElement {
    pub(crate) fn request_layout(&mut self, window: &mut Window, cx: &mut App) -> LayoutId {
        let id = self.el.request_layout(window, cx);
        self.id = Some(id);
        id
    }

    /// Lays it out on its own.
    pub fn layout_as_root(&mut self, room: Size<AvailableSpace>, window: &mut Window, cx: &mut App) -> Size {
        let id = self.request_layout(window, cx);
        window.compute(id, room)
    }

    /// Places it, its parent's top left corner being here.
    pub fn prepaint_at(&mut self, origin: Point, window: &mut Window, cx: &mut App) {
        let Some(id) = self.id else { return };
        let place = window.place(id);
        self.bounds = Bounds::new(origin + place.origin, place.size);
        self.el.prepaint(self.bounds, window, cx);
    }

    pub fn paint(&mut self, window: &mut Window, cx: &mut App) {
        self.el.paint(self.bounds, window, cx);
    }
}

pub trait ParentElement: Sized {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>);

    fn child(mut self, child: impl IntoElement) -> Self {
        self.extend([child.into_any_element()]);
        self
    }
    fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.extend(Iterator::map(children.into_iter(), IntoElement::into_any_element));
        self
    }
}

// --- a box

/// What an element is to someone who does not see it. iced 0.14 has nothing to hand it to; it is kept for when it does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Button,
    CheckBox,
    Dialog,
    Grid,
    Group,
    Image,
    Label,
    List,
    ListBox,
    ListBoxOption,
    ListItem,
    Log,
    Menu,
    MenuItem,
    ProgressIndicator,
    RadioButton,
    Slider,
    SpinButton,
    Status,
    Switch,
    Tab,
    TabList,
    TextInput,
    Toolbar,
    Alert,
    AlertDialog,
    Search,
    SearchInput,
    Heading,
    Link,
    Meter,
    Navigation,
    ListGrid,
    RadioGroup,
    Region,
    Canvas,
    ComboBox,
    Tooltip,
    Application,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Toggled {
    True,
    False,
}

impl From<bool> for Toggled {
    fn from(on: bool) -> Self {
        if on { Toggled::True } else { Toggled::False }
    }
}

type Look = Box<dyn Fn(Style) -> Style>;
type Act<E> = Rc<dyn Fn(&E, &mut Window, &mut App)>;

#[derive(Default)]
struct Heard {
    down: Vec<(Option<MouseButton>, Act<MouseDownEvent>)>,
    up: Vec<(MouseButton, Act<MouseUpEvent>)>,
    up_out: Vec<(MouseButton, Act<MouseUpEvent>)>,
    moves: Vec<Act<MouseMoveEvent>>,
    scroll: Vec<Act<ScrollEvent>>,
    click: Vec<Act<ClickEvent>>,
    capture: Vec<OnKey>,
    keys: Vec<OnKey>,
    modifiers: Vec<OnModifiers>,
}

#[derive(Default)]
pub struct Interactivity {
    style: Style,
    id: Option<ElementId>,
    key: u64,
    hover: Option<Look>,
    active: Option<Look>,
    focus_look: Option<Look>,
    focus_visible: Option<Look>,
    heard: Heard,
    on_hover: Option<OnHover>,
    tip: Option<Tip>,
    focus: Option<FocusHandle>,
    tab: Option<isize>,
    scroll: Option<ScrollHandle>,
}

#[derive(Default)]
pub struct Div {
    i: Box<Interactivity>,
    children: Vec<AnyElement>,
    text: Option<TextStyle>,
    node: Option<LayoutId>,
}

/// An element that has an id.
pub type Stateful<E> = E;

pub fn div() -> Div {
    Div::default()
}

impl Styled for Div {
    fn style(&mut self) -> &mut Style {
        &mut self.i.style
    }
}

impl ParentElement for Div {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl InteractiveElement for Div {
    fn interactivity(&mut self) -> &mut Interactivity {
        &mut self.i
    }
}
impl StatefulInteractiveElement for Div {}
impl<T: IntoElement> FluentBuilder for T {}
impl FluentBuilder for Style {}

macro_rules! hear {
    ($($name:ident $list:ident $event:ty;)*) => {$(
        fn $name(mut self, f: impl Fn(&$event, &mut Window, &mut App) + 'static) -> Self {
            self.interactivity().heard.$list.push(Rc::new(f));
            self
        }
    )*};
}

pub trait InteractiveElement: Sized {
    fn interactivity(&mut self) -> &mut Interactivity;

    fn id(mut self, id: impl Into<ElementId>) -> Stateful<Self> {
        self.interactivity().id = Some(id.into());
        self
    }
    fn on_mouse_down(
        mut self,
        button: MouseButton,
        f: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity().heard.down.push((Some(button), Rc::new(f)));
        self
    }
    fn on_any_mouse_down(mut self, f: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static) -> Self {
        self.interactivity().heard.down.push((None, Rc::new(f)));
        self
    }
    fn on_mouse_up(
        mut self,
        button: MouseButton,
        f: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity().heard.up.push((button, Rc::new(f)));
        self
    }
    /// A release that is not on it.
    fn on_mouse_up_out(
        mut self,
        button: MouseButton,
        f: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interactivity().heard.up_out.push((button, Rc::new(f)));
        self
    }
    hear! {
        on_mouse_move moves MouseMoveEvent;
        on_scroll scroll ScrollEvent;
        on_key_down keys KeyDownEvent;
        capture_key_down capture KeyDownEvent;
        on_modifiers_changed modifiers ModifiersChangedEvent;
    }
    fn hover(mut self, f: impl Fn(Style) -> Style + 'static) -> Self {
        self.interactivity().hover = Some(Box::new(f));
        self
    }
    fn focus(mut self, f: impl Fn(Style) -> Style + 'static) -> Self {
        self.interactivity().focus_look = Some(Box::new(f));
        self
    }
    /// While it has the keyboard, and the keyboard is what was used last.
    fn focus_visible(mut self, f: impl Fn(Style) -> Style + 'static) -> Self {
        self.interactivity().focus_visible = Some(Box::new(f));
        self
    }
    fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.interactivity().focus = Some(handle.clone());
        self
    }
    /// Tab stops here, those of a lower index first.
    fn tab_index(mut self, index: isize) -> Self {
        self.interactivity().tab = Some(index);
        self
    }
    /// A name for the place in the window that keys are pressed in.
    fn key_context(self, _: &'static str) -> Self {
        self
    }
}

pub trait StatefulInteractiveElement: InteractiveElement {
    hear! {
        on_click click ClickEvent;
    }
    fn on_hover(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.interactivity().on_hover = Some(Rc::new(f));
        self
    }
    fn active(mut self, f: impl Fn(Style) -> Style + 'static) -> Self {
        self.interactivity().active = Some(Box::new(f));
        self
    }
    fn tooltip(mut self, f: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.interactivity().tip = Some(Rc::new(f));
        self
    }
    fn overflow_x_scroll(mut self) -> Self {
        let s = &mut self.interactivity().style;
        s.clip.0 = true;
        s.lay.overflow.x = taffy::Overflow::Scroll;
        self
    }
    fn overflow_y_scroll(mut self) -> Self {
        let s = &mut self.interactivity().style;
        s.clip.1 = true;
        s.lay.overflow.y = taffy::Overflow::Scroll;
        self
    }
    fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.interactivity().scroll = Some(handle.clone());
        self
    }
    fn role(self, _: Role) -> Self {
        self
    }
    fn aria_label(self, _: impl Into<SharedString>) -> Self {
        self
    }
    fn aria_placeholder(self, _: impl Into<SharedString>) -> Self {
        self
    }
    fn aria_selected(self, _: bool) -> Self {
        self
    }
    fn aria_expanded(self, _: bool) -> Self {
        self
    }
    fn aria_toggled(self, _: Toggled) -> Self {
        self
    }
    fn aria_numeric_value(self, _: f64) -> Self {
        self
    }
    fn aria_min_numeric_value(self, _: f64) -> Self {
        self
    }
    fn aria_max_numeric_value(self, _: f64) -> Self {
        self
    }
}

#[derive(Clone, Copy)]
enum Want {
    Item(usize),
    Bottom,
}

#[derive(Default)]
struct Scroll {
    /// Below zero where it is scrolled.
    offset: Point,
    most: Point,
    place: Bounds,
    items: Vec<Bounds>,
    want: Option<Want>,
}

/// Where a scrolled box stands, shared with who owns it.
#[derive(Clone, Default)]
pub struct ScrollHandle(Rc<RefCell<Scroll>>);

impl ScrollHandle {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn offset(&self) -> Point {
        self.0.borrow().offset
    }
    pub fn set_offset(&self, to: Point) {
        self.0.borrow_mut().offset = to;
    }
    /// How far it can go, above zero.
    pub fn max_offset(&self) -> Point {
        self.0.borrow().most
    }
    pub fn bounds(&self) -> Bounds {
        self.0.borrow().place
    }
    /// Brings a child into view with the next frame.
    pub fn scroll_to_item(&self, at: usize) {
        self.0.borrow_mut().want = Some(Want::Item(at));
    }
    pub fn scroll_to_bottom(&self) {
        self.0.borrow_mut().want = Some(Want::Bottom);
    }

    fn lay(&self, place: Bounds, most: Point, items: Vec<Bounds>) -> Point {
        let mut s = self.0.borrow_mut();
        (s.place, s.most, s.items) = (place, most, items);
        match s.want.take() {
            Some(Want::Bottom) => s.offset.y = -most.y,
            Some(Want::Item(at)) => {
                // (a child's place is where it is without any scrolling)
                if let Some(item) = s.items.get(at).copied() {
                    let top = place.top() - item.top();
                    let foot = place.bottom() - item.bottom();
                    s.offset.y = s.offset.y.max(top.min(foot)).min(top.max(foot)).min(top);
                }
            }
            None => {}
        }
        s.offset.x = s.offset.x.max(-most.x).min(px(0.0));
        s.offset.y = s.offset.y.max(-most.y).min(px(0.0));
        s.offset
    }

    /// Whether it moved.
    fn by(&self, d: Point, axes: (bool, bool)) -> bool {
        let mut s = self.0.borrow_mut();
        let was = s.offset;
        // (a wheel that only goes up and down also moves what only goes sideways)
        let x = if axes.0 && !axes.1 && d.x.0 == 0.0 { d.y } else { d.x };
        if axes.0 {
            s.offset.x = (was.x + x).max(-s.most.x).min(px(0.0));
        }
        if axes.1 {
            s.offset.y = (was.y + d.y).max(-s.most.y).min(px(0.0));
        }
        s.offset != was
    }
}

const WHEEL: f32 = 20.0;

impl Div {
    fn scrolls(&self) -> (bool, bool) {
        let o = &self.i.style.lay.overflow;
        (o.x == taffy::Overflow::Scroll, o.y == taffy::Overflow::Scroll)
    }
}

impl Element for Div {
    fn request_layout(&mut self, window: &mut Window, cx: &mut App) -> LayoutId {
        let i = &mut self.i;
        if let Some(id) = i.id {
            i.key = window.key(id);
        }
        if i.tab.is_some() && i.focus.is_none() {
            i.focus = Some((*window.kept(i.key, |_| FocusHandle::new().tab_stop(true))).clone());
        }
        let overflow = i.style.lay.overflow;
        if (overflow.x == taffy::Overflow::Scroll || overflow.y == taffy::Overflow::Scroll) && i.scroll.is_none() {
            i.scroll = Some((*window.kept(i.key, |_| ScrollHandle::new())).clone());
        }
        self.text = i.style.text.as_ref().map(|t| t.over(&window.text_style()));
        let children = &mut self.children;
        let ids: Vec<LayoutId> = window.within(i.id.map(|_| i.key), self.text.clone(), |window| {
            Iterator::map(children.iter_mut(), |c| c.request_layout(window, cx)).collect()
        });
        let id = window.request_layout(&self.i.style, &ids);
        self.node = Some(id);
        id
    }

    fn prepaint(&mut self, bounds: Bounds, window: &mut Window, cx: &mut App) {
        let mut origin = bounds.origin;
        if let Some(scroll) = &self.i.scroll {
            let most = self.node.map_or(Point::default(), |id| window.excess(id));
            let place = |id| {
                let place = window.place(id);
                Bounds::new(place.origin + bounds.origin, place.size)
            };
            let items = self.children.iter().filter_map(|c| c.id.map(place)).collect();
            origin = origin + scroll.lay(bounds, most, items);
        }
        let children = &mut self.children;
        window.within(self.i.id.map(|_| self.i.key), self.text.clone(), |window| {
            for child in children {
                child.prepaint_at(origin, window, cx);
            }
        });
    }

    fn paint(&mut self, bounds: Bounds, window: &mut Window, cx: &mut App) {
        if self.i.style.hidden {
            return;
        }
        let axes = self.scrolls();
        let widths = self.i.style.widths;
        let i = &mut *self.i;
        let place = window.visible(&bounds);
        let mut style = std::mem::take(&mut i.style);
        if let Some(focus) = &i.focus
            && focus.is_focused(window)
        {
            if let Some(f) = &i.focus_look {
                style = f(style);
            }
            if let Some(f) = i.focus_visible.as_ref().filter(|_| window.by_key) {
                style = f(style);
            }
        }
        if let Some(f) = &i.hover
            && window.hover_look(place)
        {
            style = f(style);
        }
        if let Some(f) = i.active.as_ref().filter(|_| window.is_active(i.key)) {
            style = f(style);
        }
        if let Some(cursor) = style.cursor {
            window.cursor(place, cursor);
        }
        if let Some(f) = i.on_hover.take() {
            window.hover_watch(i.key, place, f);
        }
        if let Some(f) = i.tip.take() {
            window.hover_tip(i.key, place, f);
        }
        if let Some(focus) = &i.focus
            && (i.tab.is_some() || focus.stops())
        {
            window.stop(i.tab.unwrap_or(0), focus);
        }
        let mut heard = std::mem::take(&mut i.heard);
        if let (Some(focus), false) = (&i.focus, heard.click.is_empty()) {
            // Enter and Space press what has the keyboard.
            let (focus, click) = (focus.clone(), heard.click.clone());
            heard.keys.push(Rc::new(move |e: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let key = e.keystroke.key.as_str();
                if matches!(key, "enter" | "space")
                    && !e.is_held
                    && !e.keystroke.modifiers.modified()
                    && focus.is_focused(window)
                {
                    let event = ClickEvent { by_key: true, ..Default::default() };
                    click.iter().for_each(|f| f(&event, window, cx));
                    cx.stop_propagation();
                }
            }));
        }
        let (capture, keys, modifiers) = (
            std::mem::take(&mut heard.capture),
            std::mem::take(&mut heard.keys),
            std::mem::take(&mut heard.modifiers),
        );
        hear(heard, i.key, place, i.focus.clone(), i.active.is_some(), window);
        if let Some(scroll) = i.scroll.clone() {
            window.on_mouse_event(move |e: &ScrollEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble
                    && window.over(&place)
                    && scroll.by(e.delta.pixel_delta(px(WHEEL * 3.0)), axes)
                {
                    window.refresh();
                    cx.stop_propagation();
                }
            });
        }
        let children = &mut self.children;
        let text = self.text.clone();
        let mut inside = bounds;
        if style.clip.0 {
            inside.origin.x += px(widths[3]);
            inside.size.width -= px(widths[1] + widths[3]);
        } else {
            (inside.origin.x, inside.size.width) = (px(-1e6), px(2e6));
        }
        if style.clip.1 {
            inside.origin.y += px(widths[0]);
            inside.size.height -= px(widths[0] + widths[2]);
        } else {
            (inside.origin.y, inside.size.height) = (px(-1e6), px(2e6));
        }
        let key = i.id.map(|_| i.key);
        let node = i.focus.is_some() || !(capture.is_empty() && keys.is_empty() && modifiers.is_empty());
        let focus = i.focus.clone();
        window.faded(style.opacity, |window| {
            ground(&style, bounds, widths, window);
            let inner = |window: &mut Window| {
                window.within(key, text, |window| {
                    window.clipped(inside, |window| {
                        for child in children {
                            child.paint(window, cx);
                        }
                    });
                });
            };
            if node {
                window.listen(focus.as_ref(), capture, keys, modifiers, inner);
            } else {
                inner(window);
            }
        });
    }
}

/// A box's shadow, ground and border.
fn ground(style: &Style, bounds: Bounds, widths: [f32; 4], window: &mut Window) {
    let clear = Background::Solid(Hsla::default());
    let radii = |grow: f32| {
        let most = bounds.size.width.min(bounds.size.height) / 2.0 + px(grow);
        let r = |r: Pixels| if r.0 > 0.0 { (r + px(grow)).max(px(0.0)).min(most) } else { px(0.0) };
        let c = &style.radii;
        Corners {
            top_left: r(c.top_left),
            top_right: r(c.top_right),
            bottom_right: r(c.bottom_right),
            bottom_left: r(c.bottom_left),
        }
    };
    for s in &style.shadows {
        let grow = s.spread_radius.0;
        let cast = bounds.dilate(s.spread_radius);
        if s.blur_radius.0 > 0.0 {
            window.paint_box(cast, clear, radii(grow), None, Some(*s));
        } else if s.offset == Point::default() && grow > 0.0 {
            // (a ring: only what lies outside, so that a see-through ground stays one)
            window.paint_box(cast, clear, radii(grow), Some((grow, s.color)), None);
        } else {
            window.paint_box(
                Bounds::new(cast.origin + s.offset, cast.size),
                s.color.into(),
                radii(grow),
                None,
                None,
            );
        }
    }
    let fill = style.bg.unwrap_or(clear);
    let line = style.border.unwrap_or(black());
    let even = widths.iter().all(|w| *w == widths[0]);
    // The border lies on the ground: a see-through one shows it.
    let on = match fill {
        Background::Solid(c) if !c.is_transparent() => c.blend(line),
        _ => line,
    };
    let border = (even && widths[0] > 0.0 && !line.is_transparent()).then_some((widths[0], on));
    window.paint_box(bounds, fill, radii(0.0), border, None);
    if !even {
        let [top, right, bottom, left] = widths.map(px);
        let (o, s) = (bounds.origin, bounds.size);
        for (at, s) in [
            (o, size(s.width, top)),
            (point(bounds.right() - right, o.y), size(right, s.height)),
            (point(o.x, bounds.bottom() - bottom), size(s.width, bottom)),
            (o, size(left, s.height)),
        ] {
            if s.width.0 > 0.0 && s.height.0 > 0.0 {
                window.paint_quad(crate::fill(Bounds::new(at, s), line));
            }
        }
    }
}

/// One listener for all a box hears of the pointer.
fn hear(heard: Heard, key: u64, place: Bounds, focus: Option<FocusHandle>, shows: bool, window: &mut Window) {
    let Heard { down, up, up_out, moves, scroll, click, .. } = heard;
    let quiet = down.is_empty() && up.is_empty() && up_out.is_empty() && moves.is_empty() && scroll.is_empty();
    if quiet && click.is_empty() && focus.is_none() && !shows {
        return;
    }
    window.on_mouse(Box::new(move |input, phase, window, cx| {
        let over = window.over(&place);
        if phase == DispatchPhase::Capture {
            if let MouseInput::Up(e) = input
                && !over
            {
                up_out.iter().filter(|f| f.0 == e.button).for_each(|f| (f.1)(e, window, cx));
            }
            return;
        }
        if !over {
            return;
        }
        match input {
            MouseInput::Down(e) => {
                if let Some(focus) = &focus {
                    window.focus_by_press(focus, cx);
                }
                if e.button == MouseButton::Left && (shows || !click.is_empty()) {
                    window.press(key, e, shows);
                }
                down.iter().filter(|f| f.0.is_none_or(|b| b == e.button)).for_each(|f| (f.1)(e, window, cx));
            }
            MouseInput::Up(e) => {
                up.iter().filter(|f| f.0 == e.button).for_each(|f| (f.1)(e, window, cx));
                if e.button == MouseButton::Left
                    && !click.is_empty()
                    && let Some(down) = window.was_pressed(key)
                {
                    let event = ClickEvent { down, by_key: false };
                    click.iter().for_each(|f| f(&event, window, cx));
                }
            }
            MouseInput::Move(e) => moves.iter().for_each(|f| f(e, window, cx)),
            MouseInput::Scroll(e) => scroll.iter().for_each(|f| f(e, window, cx)),
        }
    }));
}

/// Nothing, without a place.
pub struct Empty;

impl Element for Empty {
    fn request_layout(&mut self, window: &mut Window, _: &mut App) -> LayoutId {
        let mut style = Style::default();
        style.lay.display = taffy::Display::None;
        window.request_layout(&style, &[])
    }
    fn prepaint(&mut self, _: Bounds, _: &mut Window, _: &mut App) {}
    fn paint(&mut self, _: Bounds, _: &mut Window, _: &mut App) {}
}

// --- a view in a view

struct ViewElement<V> {
    entity: Entity<V>,
    drawn: Option<AnyElement>,
}

impl<V: Render> IntoElement for Entity<V> {
    fn into_any_element(self) -> AnyElement {
        ViewElement { entity: self, drawn: None }.into_any_element()
    }
}

impl<V: Render> Element for ViewElement<V> {
    fn request_layout(&mut self, window: &mut Window, cx: &mut App) -> LayoutId {
        let key = hash((TypeId::of::<V>(), self.entity.entity_id()));
        window.within(Some(key), None, |window| {
            let mut el = crate::app::draw_view(&self.entity, window, cx);
            let id = el.request_layout(window, cx);
            self.drawn = Some(el);
            // (its root is the view itself: one node in the tree)
            id
        })
    }
    fn prepaint(&mut self, bounds: Bounds, window: &mut Window, cx: &mut App) {
        if let Some(el) = &mut self.drawn {
            let at = el.id.map_or(Point::default(), |id| window.place(id).origin);
            el.prepaint_at(bounds.origin - at, window, cx);
        }
    }
    fn paint(&mut self, _: Bounds, window: &mut Window, cx: &mut App) {
        if let Some(el) = &mut self.drawn {
            el.paint(window, cx);
        }
    }
}

// --- text

pub struct StyledText {
    text: SharedString,
    marks: Rc<Marks>,
    style: Option<Rc<TextStyle>>,
}

impl StyledText {
    pub fn new(text: impl Into<SharedString>) -> Self {
        StyledText { text: text.into(), marks: Rc::default(), style: None }
    }
    pub fn with_highlights(
        mut self,
        marks: impl IntoIterator<Item = (std::ops::Range<usize>, HighlightStyle)>,
    ) -> Self {
        self.marks = Rc::new(marks.into_iter().collect());
        self
    }
}

impl IntoElement for SharedString {
    fn into_any_element(self) -> AnyElement {
        StyledText::new(self).into_any_element()
    }
}
impl IntoElement for String {
    fn into_any_element(self) -> AnyElement {
        StyledText::new(self).into_any_element()
    }
}
impl IntoElement for &'static str {
    fn into_any_element(self) -> AnyElement {
        StyledText::new(self).into_any_element()
    }
}

impl Element for StyledText {
    fn request_layout(&mut self, window: &mut Window, _: &mut App) -> LayoutId {
        let style = Rc::new(window.text_style());
        self.style = Some(style.clone());
        let (text, marks) = (self.text.clone(), self.marks.clone());
        window.request_measured(
            taffy::Style { display: taffy::Display::Block, ..Default::default() },
            Box::new(move |known, room| {
                let width = known.width.or(match room.width {
                    AvailableSpace::Definite(w) => Some(w),
                    _ => None,
                });
                let s = crate::text::shape(&text, &style, &marks, width).size();
                let fits =
                    |w: f32| if style.nowrap && !style.ellipsis { w } else { width.map_or(w, |most| w.min(most)) };
                taffy::Size {
                    width: known.width.unwrap_or(fits(s.width.0)),
                    height: known.height.unwrap_or(s.height.0),
                }
            }),
        )
    }
    fn prepaint(&mut self, _: Bounds, _: &mut Window, _: &mut App) {}
    fn paint(&mut self, bounds: Bounds, window: &mut Window, _: &mut App) {
        let Some(style) = &self.style else { return };
        if self.text.is_empty() || window.visible(&bounds.dilate(px(4.0))).is_empty() {
            return;
        }
        let shaped = crate::text::shape(&self.text, style, &self.marks, Some(bounds.size.width.0));
        let mut at = bounds.origin;
        if !shaped.aligned {
            let left = (bounds.size.width - shaped.width()).max(px(0.0));
            at.x += match style.align {
                TextAlign::Left => px(0.0),
                TextAlign::Center => left / 2.0,
                TextAlign::Right => left,
            };
        }
        window.paint_text(shaped, at, style.color);
    }
}

// --- painted by hand

type Prepaint<T> = Box<dyn FnOnce(Bounds, &mut Window, &mut App) -> T>;
type Paint<T> = Box<dyn FnOnce(Bounds, T, &mut Window, &mut App)>;

pub struct Canvas<T> {
    style: Style,
    prepaint: Option<Prepaint<T>>,
    paint: Option<Paint<T>>,
    state: Option<T>,
}

/// A box that is measured with the first and painted with the second.
pub fn canvas<T: 'static>(
    prepaint: impl FnOnce(Bounds, &mut Window, &mut App) -> T + 'static,
    paint: impl FnOnce(Bounds, T, &mut Window, &mut App) + 'static,
) -> Canvas<T> {
    Canvas {
        style: Style::default(),
        prepaint: Some(Box::new(prepaint)),
        paint: Some(Box::new(paint)),
        state: None,
    }
}

impl<T> Styled for Canvas<T> {
    fn style(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl<T: 'static> Element for Canvas<T> {
    fn request_layout(&mut self, window: &mut Window, _: &mut App) -> LayoutId {
        window.request_layout(&self.style, &[])
    }
    fn prepaint(&mut self, bounds: Bounds, window: &mut Window, cx: &mut App) {
        if let Some(f) = self.prepaint.take() {
            self.state = Some(f(bounds, window, cx));
        }
    }
    fn paint(&mut self, bounds: Bounds, window: &mut Window, cx: &mut App) {
        if let (Some(f), Some(state)) = (self.paint.take(), self.state.take()) {
            let opacity = self.style.opacity;
            window.faded(opacity, |window| f(bounds, state, window, cx));
        }
    }
}

// --- pictures

#[derive(Default)]
pub struct Svg {
    style: Style,
    path: Option<SharedString>,
    color: Option<Hsla>,
}

/// A drawing in one colour, by its path among the app's assets.
pub fn svg() -> Svg {
    Svg::default()
}

impl Svg {
    pub fn path(mut self, path: impl Into<SharedString>) -> Self {
        self.path = Some(path.into());
        self
    }
}

impl Styled for Svg {
    fn style(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Element for Svg {
    fn request_layout(&mut self, window: &mut Window, _: &mut App) -> LayoutId {
        let base = window.text_style();
        self.color = Some(self.style.text.as_ref().map_or(base.color, |t| t.over(&base).color));
        window.request_layout(&self.style, &[])
    }
    fn prepaint(&mut self, _: Bounds, _: &mut Window, _: &mut App) {}
    fn paint(&mut self, bounds: Bounds, window: &mut Window, cx: &mut App) {
        let Some(handle) = self.path.take().and_then(|path| cx.drawing(&path)) else { return };
        let opacity = window.opacity() * self.style.opacity.unwrap_or(1.0);
        window.push(Op::Svg { handle, bounds, color: self.color, opacity }, bounds);
    }
}

pub struct Img {
    style: Style,
    source: ImageSource,
    fit: ObjectFit,
}

/// A picture from a file or from bytes.
pub fn img(source: impl Into<ImageSource>) -> Img {
    Img { style: Style::default(), source: source.into(), fit: ObjectFit::default() }
}

impl Styled for Img {
    fn style(&mut self) -> &mut Style {
        &mut self.style
    }
}

pub trait StyledImage: Sized {
    fn object_fit(self, fit: ObjectFit) -> Self;
}

impl StyledImage for Img {
    fn object_fit(self, fit: ObjectFit) -> Self {
        Img { fit, ..self }
    }
}

impl Element for Img {
    fn request_layout(&mut self, window: &mut Window, _: &mut App) -> LayoutId {
        window.request_layout(&self.style, &[])
    }
    fn prepaint(&mut self, _: Bounds, _: &mut Window, _: &mut App) {}
    fn paint(&mut self, bounds: Bounds, window: &mut Window, cx: &mut App) {
        let opacity = window.opacity() * self.style.opacity.unwrap_or(1.0);
        if window.visible(&bounds).is_empty() {
            return;
        }
        if let Some(path) = self.source.vector() {
            let handle = cx.vector(path);
            window.push(Op::Svg { handle, bounds, color: None, opacity }, bounds);
            return;
        }
        let picture: Entity<Picture> = cx.picture(&self.source, self.fit, bounds.size);
        // The window holds what it draws.
        window.kept(hash(("picture", picture.entity_id())), |_| picture.clone());
        let p = picture.read(cx);
        let Some(handle) = p.shown.clone() else { return };
        let mut place = bounds;
        if self.fit == ObjectFit::Contain {
            let (w, h) = (bounds.size.width.0, bounds.size.height.0);
            let (w, h) = if w / h > p.ratio { (h * p.ratio, h) } else { (w, w / p.ratio) };
            place = Bounds::centered_at(bounds.center(), size(px(w), px(h)));
        }
        window.push(Op::Image { handle, bounds: place, radii: self.style.radii, opacity }, place);
    }
}

impl App {
    /// An asset, drawn once and then kept.
    fn drawing(&mut self, path: &SharedString) -> Option<iced_core::svg::Handle> {
        if let Some(known) = self.svgs.get(path) {
            return known.clone();
        }
        let handle = self.assets.load(path).map(iced_core::svg::Handle::from_memory);
        self.svgs.insert(path.clone(), handle.clone());
        handle
    }
    fn vector(&mut self, path: &std::path::Path) -> iced_core::svg::Handle {
        let name = SharedString::from(path.to_string_lossy());
        let handle = self.svgs.entry(name).or_insert_with(|| Some(iced_core::svg::Handle::from_path(path)));
        handle.clone().expect("made from a path")
    }
}
