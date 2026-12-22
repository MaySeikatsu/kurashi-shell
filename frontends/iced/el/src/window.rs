//! One window's frame: the tree that is laid out, what it paints, who listens, and what lasts from one frame to the next.

use std::{
    any::{Any, TypeId},
    cell::Cell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

use iced_core::window::Id;
use rustc_hash::{FxHashMap, FxHashSet};
use taffy::{AvailableSpace, NodeId, TaffyTree};

use crate::{
    access::{Access, Gathered, Said},
    app::{AnyWindowHandle, App, AppContext, Context, Display, Entity, EntityId},
    element::{AnyElement, ElementId},
    geometry::*,
    host::Command,
    ink::{Sheet, Wash},
    input::*,
    style::{BoxShadow, Style, TextStyle},
    text::Shaped,
};

pub(crate) type Root = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type Measure = Box<dyn Fn(taffy::Size<Option<f32>>, taffy::Size<AvailableSpace>) -> taffy::Size<f32>>;
type OnMouse = Box<dyn Fn(&MouseInput, DispatchPhase, &mut Window, &mut App)>;
pub(crate) type OnKey = Rc<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;
pub(crate) type OnModifiers = Rc<dyn Fn(&ModifiersChangedEvent, &mut Window, &mut App)>;
pub(crate) type OnHover = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
pub(crate) type Tip = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LayoutId(pub(crate) NodeId);

/// Where the keyboard can be.
#[derive(Clone, Debug)]
pub struct FocusHandle {
    id: u64,
    stop: Rc<Cell<bool>>,
}

impl PartialEq for FocusHandle {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl FocusHandle {
    pub(crate) fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        FocusHandle { id: NEXT.fetch_add(1, Ordering::Relaxed), stop: Rc::new(Cell::new(false)) }
    }
    /// Whether Tab stops here.
    pub fn tab_stop(self, stop: bool) -> Self {
        self.stop.set(stop);
        self
    }
    pub(crate) fn stops(&self) -> bool {
        self.stop.get()
    }
    pub fn is_focused(&self, window: &Window) -> bool {
        window.focus == Some(self.id)
    }
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(self, cx);
    }
}

/// A view that takes text: from the keys, and from an input method while it composes.
pub trait TextInput: Sized + 'static {
    fn insert(&mut self, text: &str, cx: &mut Context<Self>);
    /// Text that is still being composed, and the bytes of it that are selected.
    fn compose(&mut self, text: &str, selected: Option<std::ops::Range<usize>>, cx: &mut Context<Self>);
    /// Where the text goes, for the input method's own window.
    fn caret(&self) -> Bounds;
    fn secret(&self) -> bool;
}

trait Sink {
    fn insert(&self, text: &str, cx: &mut App);
    fn compose(&self, text: &str, selected: Option<std::ops::Range<usize>>, cx: &mut App);
    fn place(&self, cx: &App) -> (Bounds, bool);
}

impl<T: TextInput> Sink for Entity<T> {
    fn insert(&self, text: &str, cx: &mut App) {
        self.update(cx, |t, cx| t.insert(text, cx));
    }
    fn compose(&self, text: &str, selected: Option<std::ops::Range<usize>>, cx: &mut App) {
        self.update(cx, |t, cx| t.compose(text, selected, cx));
    }
    fn place(&self, cx: &App) -> (Bounds, bool) {
        let t = self.read(cx);
        (t.caret(), t.secret())
    }
}

/// What a frame draws, in order.
pub(crate) enum Op {
    Quad {
        bounds: Bounds,
        fill: Background,
        radii: Corners,
        border: Option<(f32, Hsla)>,
        shadow: Option<BoxShadow>,
    },
    Text {
        shaped: Arc<Shaped>,
        at: Point,
        color: Hsla,
    },
    Svg {
        handle: iced_core::svg::Handle,
        bounds: Bounds,
        color: Option<Hsla>,
        opacity: f32,
    },
    Image {
        handle: iced_core::image::Handle,
        bounds: Bounds,
        radii: Corners,
        opacity: f32,
    },
    Path {
        path: Path,
        fill: Background,
    },
    Ink {
        sheet: Sheet,
        card: Bounds,
        wash: Wash,
        opacity: f32,
        /// The words that stand on it, in its own pixels: left, top, right, bottom, and how much of the ink they keep off.
        words: Vec<[f32; 5]>,
    },
}

pub(crate) struct Painted {
    pub op: Op,
    /// All it covers.
    pub bounds: Bounds,
    /// What it is cut to, where that cuts something.
    pub clip: Option<Bounds>,
}

/// A path that is built, to be filled or drawn along.
#[derive(Clone)]
pub struct Path {
    pub(crate) path: iced_graphics::geometry::Path,
    pub(crate) stroke: Option<f32>,
    bounds: Bounds,
}

/// Nothing to draw.
#[derive(Debug)]
pub struct EmptyPath;

pub struct PathBuilder {
    builder: iced_graphics::geometry::path::Builder,
    stroke: Option<f32>,
    reach: Option<(Point, Point)>,
}

impl PathBuilder {
    pub fn fill() -> Self {
        PathBuilder { builder: iced_graphics::geometry::path::Builder::new(), stroke: None, reach: None }
    }
    pub fn stroke(width: Pixels) -> Self {
        PathBuilder { stroke: Some(width.0), ..Self::fill() }
    }
    fn to(&mut self, p: Point) -> iced_core::Point {
        let (a, b) = self.reach.unwrap_or((p, p));
        self.reach = Some((point(a.x.min(p.x), a.y.min(p.y)), point(b.x.max(p.x), b.y.max(p.y))));
        iced_core::Point::new(p.x.0, p.y.0)
    }
    pub fn move_to(&mut self, p: Point) {
        let p = self.to(p);
        self.builder.move_to(p);
    }
    pub fn line_to(&mut self, p: Point) {
        let p = self.to(p);
        self.builder.line_to(p);
    }
    pub fn curve_to(&mut self, to: Point, control: Point) {
        let (c, p) = (self.to(control), self.to(to));
        self.builder.quadratic_curve_to(c, p);
    }
    pub fn cubic_bezier_to(&mut self, to: Point, a: Point, b: Point) {
        let (a, b, p) = (self.to(a), self.to(b), self.to(to));
        self.builder.bezier_curve_to(a, b, p);
    }
    pub fn close(&mut self) {
        self.builder.close();
    }
    pub fn build(self) -> Result<Path, EmptyPath> {
        let (a, b) = self.reach.ok_or(EmptyPath)?;
        let bounds = Bounds::from_corners(a, b).dilate(px(self.stroke.unwrap_or(0.0) + 1.0));
        Ok(Path { path: self.builder.build(), stroke: self.stroke, bounds })
    }
}

/// A filled rectangle to paint.
#[derive(Clone)]
pub struct PaintQuad {
    bounds: Bounds,
    fill: Background,
    radii: Corners,
}

impl PaintQuad {
    pub fn corner_radii(self, radii: impl Into<Corners>) -> Self {
        PaintQuad { radii: radii.into(), ..self }
    }
}

pub fn fill(bounds: Bounds, fill: impl Into<Background>) -> PaintQuad {
    PaintQuad { bounds, fill: fill.into(), radii: Corners::default() }
}

/// Holds what is painted back to a part of the window.
#[derive(Clone, Copy, Debug)]
pub struct ContentMask {
    pub bounds: Bounds,
}

/// A place the pointer can be in.
#[derive(Clone, Copy, Debug)]
pub struct Hitbox {
    pub bounds: Bounds,
}

impl Hitbox {
    pub fn is_hovered(&self, window: &Window) -> bool {
        window.over(&self.bounds)
    }
}

#[derive(Default)]
struct Node {
    parent: Option<usize>,
    focus: Option<u64>,
    capture: Vec<OnKey>,
    keys: Vec<OnKey>,
    modifiers: Vec<OnModifiers>,
}

/// What a frame leaves for the events after it.
#[derive(Default)]
struct Frame {
    mouse: Vec<OnMouse>,
    nodes: Vec<Node>,
    /// Places that look otherwise under the pointer, and whether it was there.
    hovers: Vec<(Bounds, bool)>,
    watches: Vec<(u64, Bounds, OnHover)>,
    tips: Vec<(u64, Bounds, Tip)>,
    cursors: Vec<(Bounds, crate::style::CursorStyle)>,
    /// Tab's stops: their index, and in what order they were drawn.
    stops: Vec<(isize, u64)>,
    sink: Option<Rc<dyn Sink>>,
    asked_hover: bool,
    told: Vec<(accesskit::NodeId, Bounds, Option<FocusHandle>)>,
}

struct Kept {
    value: Rc<dyn Any>,
    frame: u64,
}

pub struct Window {
    pub(crate) id: Id,
    root: Option<Root>,
    pub(crate) view: Option<Rc<dyn Any>>,
    pub(crate) size: Size,
    pub(crate) dirty: bool,
    /// Something it shows changed since it was drawn, and whether the next frame was asked for only to move ink.
    pub(crate) stale: bool,
    pub(crate) only_ink: bool,
    pub(crate) raf: bool,
    removed: bool,
    pub(crate) reads: FxHashSet<EntityId>,
    tree: TaffyTree<Measure>,
    path: Vec<u64>,
    text: Vec<TextStyle>,
    clip: Bounds,
    opacity: f32,
    node: Option<usize>,
    pub(crate) ops: Vec<Painted>,
    last: Frame,
    kept: FxHashMap<(u64, TypeId), Kept>,
    frame: u64,
    focus: Option<u64>,
    pub(crate) by_key: bool,
    focused_now: bool,
    mouse: Option<Point>,
    modifiers: Modifiers,
    caps: bool,
    held: Option<MouseButton>,
    /// The elements the left button went down on, and those that show it.
    pressed: Vec<(u64, MouseDownEvent)>,
    active: Vec<u64>,
    clicks: Option<(Instant, Point, MouseButton, usize)>,
    hovered: FxHashSet<u64>,
    tip: Option<(u64, bool)>,
    pub(crate) blur: Vec<[i32; 4]>,
    pub(crate) input: Option<Vec<Bounds>>,
    /// The tree for a screen reader: the adapter, once a role was named, and a frame's while it is drawn.
    access: Option<Access>,
    gathered: Option<Gathered>,
    named: bool,
}

impl Window {
    pub(crate) fn new(id: Id, size: Size) -> Self {
        let mut tree = TaffyTree::new();
        tree.enable_rounding();
        Window {
            id,
            root: None,
            view: None,
            size,
            dirty: false,
            stale: true,
            only_ink: false,
            raf: false,
            removed: false,
            reads: Default::default(),
            tree,
            path: Vec::new(),
            text: Vec::new(),
            clip: Bounds::default(),
            opacity: 1.0,
            node: None,
            ops: Vec::new(),
            last: Frame::default(),
            kept: Default::default(),
            frame: 0,
            focus: None,
            by_key: false,
            focused_now: false,
            mouse: None,
            modifiers: Modifiers::default(),
            caps: false,
            held: None,
            pressed: Vec::new(),
            active: Vec::new(),
            clicks: None,
            hovered: Default::default(),
            tip: None,
            blur: Vec::new(),
            input: None,
            access: None,
            gathered: None,
            named: false,
        }
    }

    pub(crate) fn set_root(&mut self, root: Root) {
        self.root = Some(root);
    }

    /// After a call that had the window: what it asked for goes to the app.
    pub(crate) fn settle(&mut self, cx: &mut App) {
        if self.removed {
            self.removed = false;
            cx.commands.push(Command::Close(self.id));
        }
        if self.dirty {
            cx.dirty.insert(self.id);
        }
    }

    // --- what a view asks of its window

    pub fn window_handle(&self) -> AnyWindowHandle {
        AnyWindowHandle { id: self.id }
    }
    pub fn viewport_size(&self) -> Size {
        self.size
    }
    pub fn mouse_position(&self) -> Point {
        self.mouse.unwrap_or(point(px(-1e6), px(-1e6)))
    }
    pub fn modifiers(&self) -> Modifiers {
        self.modifiers
    }
    pub fn capslock(&self) -> Capslock {
        Capslock { on: self.caps }
    }
    /// Whether the pointer is in the window; the window is drawn again when that changes.
    pub fn is_window_hovered(&mut self) -> bool {
        self.last.asked_hover = true;
        self.mouse.is_some()
    }
    /// Draws the window again.
    pub fn refresh(&mut self) {
        self.dirty = true;
    }
    /// Draws the window again with the output's next frame.
    pub fn request_animation_frame(&mut self) {
        self.raf = true;
    }
    pub fn remove_window(&mut self) {
        self.removed = true;
    }
    /// The parts that take the pointer; all of it with None.
    pub fn set_input_region(&mut self, region: Option<&[Bounds]>) {
        match region {
            Some(region) => self.input = Some(region.to_vec()),
            None if self.input.is_some() => self.input = Some(vec![Bounds::new(Point::default(), self.size)]),
            None => {}
        }
    }
    /// Rows of whole pixels the compositor blurs behind this frame.
    pub fn set_blur_region(&mut self, rows: Vec<[i32; 4]>) {
        self.blur = rows;
    }

    // --- the keyboard

    pub fn focus(&mut self, handle: &FocusHandle, _: &mut App) {
        if self.focus != Some(handle.id) {
            self.focus = Some(handle.id);
            self.dirty = true;
        }
    }
    pub fn blur(&mut self) {
        self.dirty |= self.focus.take().is_some();
    }
    pub fn focus_next(&mut self, _: &mut App) {
        self.step(1);
    }
    pub fn focus_prev(&mut self, _: &mut App) {
        self.step(-1);
    }
    fn step(&mut self, by: isize) {
        // (the sort is stable: those of one index stay in the order they are drawn in)
        let mut stops = std::mem::take(&mut self.last.stops);
        stops.sort_by_key(|s| s.0);
        let n = stops.len() as isize;
        if n > 0 {
            let at = stops.iter().position(|s| Some(s.1) == self.focus);
            let next = match at {
                Some(at) => (at as isize + by).rem_euclid(n),
                None if by > 0 => 0,
                None => n - 1,
            };
            self.focus = Some(stops[next as usize].1);
            self.by_key = true;
            self.dirty = true;
        }
        self.last.stops = stops;
    }

    /// The view that takes text while this has the keyboard. Called while painting.
    pub fn handle_input<T: TextInput>(&mut self, focus: &FocusHandle, view: Entity<T>) {
        if focus.is_focused(self) {
            self.last.sink = Some(Rc::new(view));
        }
    }

    // --- state that lasts as long as each frame asks for it

    pub(crate) fn key(&self, id: ElementId) -> u64 {
        crate::element::hash((self.path.last(), id.0))
    }

    pub(crate) fn kept<T: 'static>(&mut self, key: u64, make: impl FnOnce(&mut Self) -> T) -> Rc<T> {
        let key = (key, TypeId::of::<T>());
        if let Some(kept) = self.kept.get_mut(&key) {
            kept.frame = self.frame;
            return kept.value.clone().downcast().expect("kept by its type");
        }
        let value = Rc::new(make(self));
        self.kept.insert(key, Kept { value: value.clone(), frame: self.frame });
        value
    }

    pub fn use_keyed_state<T: 'static>(
        &mut self,
        key: impl Into<ElementId>,
        cx: &mut App,
        make: impl FnOnce(&mut Window, &mut Context<T>) -> T,
    ) -> Entity<T> {
        let key = self.key(key.into());
        let entity = self.kept::<Entity<T>>(key, |window| cx.new(|cx| make(window, cx)));
        cx.saw(entity.entity_id());
        (*entity).clone()
    }

    // --- laying out

    pub(crate) fn within<R>(
        &mut self,
        key: Option<u64>,
        text: Option<TextStyle>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let (keyed, styled) = (key.is_some(), text.is_some());
        self.path.extend(key);
        self.text.extend(text);
        let out = f(self);
        if keyed {
            self.path.pop();
        }
        if styled {
            self.text.pop();
        }
        out
    }

    pub fn text_style(&self) -> TextStyle {
        self.text.last().cloned().unwrap_or_default()
    }
    pub fn line_height(&self) -> Pixels {
        px(self.text.last().map_or(21.0, TextStyle::line))
    }

    pub fn request_layout(&mut self, style: &Style, children: &[LayoutId]) -> LayoutId {
        let children: Vec<NodeId> = children.iter().map(|c| c.0).collect();
        LayoutId(self.tree.new_with_children(style.lay.clone(), &children).expect("a new node"))
    }

    pub(crate) fn request_measured(&mut self, lay: taffy::Style, measure: Measure) -> LayoutId {
        LayoutId(self.tree.new_leaf_with_context(lay, measure).expect("a new node"))
    }

    pub(crate) fn compute(&mut self, id: LayoutId, room: Size<AvailableSpace>) -> Size {
        let room = taffy::Size { width: room.width, height: room.height };
        self.tree
            .compute_layout_with_measure(id.0, room, |inputs, _, measure, style| {
                let measured = |known, room| measure.map_or(taffy::Size::ZERO, |measure| measure(known, room));
                taffy::compute_leaf_layout(inputs, style, |_, _| 0.0, measured)
            })
            .expect("a tree of its own nodes");
        self.place(id).size
    }

    /// An element's place in its parent.
    pub(crate) fn place(&self, id: LayoutId) -> Bounds {
        let l = self.tree.layout(id.0).expect("laid out");
        Bounds::new(point(px(l.location.x), px(l.location.y)), size(px(l.size.width), px(l.size.height)))
    }

    /// How far what is in it reaches out of it.
    pub(crate) fn excess(&self, id: LayoutId) -> Point {
        let l = self.tree.layout(id.0).expect("laid out");
        point(px(l.scroll_width()), px(l.scroll_height()))
    }

    // --- painting

    pub(crate) fn over(&self, place: &Bounds) -> bool {
        self.mouse.is_some_and(|m| place.contains(&m))
    }
    pub(crate) fn visible(&self, bounds: &Bounds) -> Bounds {
        self.clip.intersect(bounds)
    }
    pub(crate) fn clipped<R>(&mut self, to: Bounds, f: impl FnOnce(&mut Self) -> R) -> R {
        let was = self.clip;
        self.clip = was.intersect(&to);
        let out = f(self);
        self.clip = was;
        out
    }
    pub fn with_content_mask<R>(&mut self, mask: Option<ContentMask>, f: impl FnOnce(&mut Self) -> R) -> R {
        match mask {
            Some(mask) => self.clipped(mask.bounds, f),
            None => f(self),
        }
    }
    pub(crate) fn faded<R>(&mut self, opacity: Option<f32>, f: impl FnOnce(&mut Self) -> R) -> R {
        let was = self.opacity;
        self.opacity *= opacity.unwrap_or(1.0).clamp(0.0, 1.0);
        let out = f(self);
        self.opacity = was;
        out
    }
    pub(crate) fn opacity(&self) -> f32 {
        self.opacity
    }

    pub(crate) fn push(&mut self, op: Op, bounds: Bounds) {
        let seen = self.clip.intersect(&bounds);
        if seen.is_empty() || self.opacity <= 0.0 {
            return;
        }
        let clip = (seen != bounds).then_some(self.clip);
        self.ops.push(Painted { op, bounds: seen, clip });
    }

    pub fn paint_quad(&mut self, quad: PaintQuad) {
        let fill = quad.fill.opacity(self.opacity);
        if !fill.clear() {
            let op = Op::Quad { bounds: quad.bounds, fill, radii: quad.radii, border: None, shadow: None };
            self.push(op, quad.bounds);
        }
    }

    pub(crate) fn paint_box(
        &mut self,
        bounds: Bounds,
        fill: Background,
        radii: Corners,
        border: Option<(f32, Hsla)>,
        shadow: Option<BoxShadow>,
    ) {
        let fill = fill.opacity(self.opacity);
        let border = border.map(|(w, c)| (w, c.opacity(self.opacity))).filter(|b| !b.1.is_transparent());
        let shadow = shadow.map(|s| BoxShadow { color: s.color.opacity(self.opacity), ..s });
        if fill.clear() && border.is_none() && shadow.is_none() {
            return;
        }
        let reach = match &shadow {
            Some(s) => {
                let cast = Bounds::new(bounds.origin + s.offset, bounds.size).dilate(s.blur_radius);
                Bounds::from_corners(
                    point(cast.left().min(bounds.left()), cast.top().min(bounds.top())),
                    point(cast.right().max(bounds.right()), cast.bottom().max(bounds.bottom())),
                )
            }
            None => bounds,
        };
        self.push(Op::Quad { bounds, fill, radii, border, shadow }, reach);
    }

    pub fn paint_path(&mut self, path: Path, fill: impl Into<Background>) {
        let fill = fill.into().opacity(self.opacity);
        let bounds = path.bounds;
        if !fill.clear() {
            self.push(Op::Path { path, fill }, bounds);
        }
    }

    /// A sheet of paper with the ink on it. Words that are painted over it later keep it calm where they stand.
    pub fn paint_ink(&mut self, sheet: &Sheet, card: Bounds, wash: Wash) {
        let op = Op::Ink { sheet: sheet.clone(), card, wash, opacity: self.opacity, words: Vec::new() };
        self.push(op, card);
    }

    /// Whether ink still moves here.
    pub(crate) fn wet(&self) -> bool {
        self.ops.iter().any(|p| matches!(&p.op, Op::Ink { sheet, .. } if sheet.wet()))
    }

    fn calm(&mut self) {
        let sheets: Vec<_> =
            self.ops.iter().enumerate().filter(|(_, p)| matches!(p.op, Op::Ink { .. })).map(|(i, _)| i).collect();
        for i in sheets {
            let (under, over) = self.ops.split_at_mut(i + 1);
            let Some(Painted { op: Op::Ink { card, words, wash, .. }, .. }) = under.last_mut() else { continue };
            // (a card has a handful of colours and a hundred words)
            let mut known: Vec<(Hsla, f32)> = Vec::new();
            let mut word = |color: Hsla| match known.iter().find(|(of, _)| *of == color) {
                Some((_, off)) => *off,
                None => {
                    known.push((color, wash.keeps_off(color)));
                    known[known.len() - 1].1
                }
            };
            for on in over {
                let off = match &on.op {
                    Op::Text { color, .. } => word(*color),
                    Op::Svg { color, opacity, .. } => word(color.unwrap_or(wash.ink).opacity(*opacity)),
                    // What is not to be used now is faded, its ground too: ink would show through it.
                    Op::Quad { fill: Background::Solid(c), .. } => crate::ink::faded_ground(c.a),
                    _ => 0.0,
                };
                let at = on.bounds.intersect(card);
                if off > 0.0 && !at.is_empty() {
                    let from = at.origin - card.origin;
                    words.push([from.x.0, from.y.0, from.x.0 + at.size.width.0, from.y.0 + at.size.height.0, off]);
                }
            }
        }
    }

    /// Text that is laid out, from its top left corner.
    pub fn paint_text(&mut self, shaped: Arc<Shaped>, at: Point, color: Hsla) {
        // (whole pixels: a glyph between two is blurred)
        let at = point(at.x.round(), at.y.round());
        for (ground, color) in &shaped.grounds {
            self.paint_quad(crate::fill(Bounds::new(ground.origin + at, ground.size), *color));
        }
        let ink = color.opacity(self.opacity);
        // (letters lean out of their line's box a little)
        let bounds = Bounds::new(at, shaped.size()).dilate(px(3.0));
        let rules: Vec<_> = shaped.rules.iter().map(|(b, c)| (*b, c.unwrap_or(color))).collect();
        self.push(Op::Text { shaped, at, color: ink }, bounds);
        for (rule, color) in rules {
            self.paint_quad(crate::fill(Bounds::new(rule.origin + at, rule.size), color));
        }
    }

    // --- who listens, said while painting

    pub fn insert_hitbox(&mut self, bounds: Bounds) -> Hitbox {
        Hitbox { bounds: self.visible(&bounds) }
    }

    pub fn on_mouse_event<E: MouseEvent>(
        &mut self,
        f: impl Fn(&E, DispatchPhase, &mut Window, &mut App) + 'static,
    ) {
        self.on_mouse(Box::new(move |input, phase, window, cx| {
            if let Some(event) = E::of(input) {
                f(event, phase, window, cx);
            }
        }));
    }
    pub(crate) fn on_mouse(&mut self, f: OnMouse) {
        self.last.mouse.push(f);
    }
    pub(crate) fn hover_look(&mut self, place: Bounds) -> bool {
        let over = self.over(&place);
        self.last.hovers.push((place, over));
        over
    }
    pub(crate) fn hover_watch(&mut self, key: u64, place: Bounds, f: OnHover) {
        self.last.watches.push((key, place, f));
    }
    pub(crate) fn hover_tip(&mut self, key: u64, place: Bounds, f: Tip) {
        self.last.tips.push((key, place, f));
    }
    pub(crate) fn cursor(&mut self, place: Bounds, cursor: crate::style::CursorStyle) {
        self.last.cursors.push((place, cursor));
    }
    pub(crate) fn stop(&mut self, index: isize, focus: &FocusHandle) {
        self.last.stops.push((index, focus.id));
    }
    pub(crate) fn listen<R>(
        &mut self,
        focus: Option<&FocusHandle>,
        capture: Vec<OnKey>,
        keys: Vec<OnKey>,
        modifiers: Vec<OnModifiers>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let parent = self.node;
        self.last.nodes.push(Node { parent, focus: focus.map(|f| f.id), capture, keys, modifiers });
        self.node = Some(self.last.nodes.len() - 1);
        let out = f(self);
        self.node = parent;
        out
    }

    // --- pressed elements

    pub(crate) fn is_active(&self, key: u64) -> bool {
        self.active.contains(&key)
    }
    pub(crate) fn press(&mut self, key: u64, event: &MouseDownEvent, shows: bool) {
        self.pressed.push((key, event.clone()));
        if shows {
            self.active.push(key);
            self.dirty = true;
        }
    }
    pub(crate) fn was_pressed(&self, key: u64) -> Option<MouseDownEvent> {
        self.pressed.iter().find(|p| p.0 == key).map(|p| p.1.clone())
    }
    /// The press belongs to the first element that takes the keyboard for it.
    pub(crate) fn focus_by_press(&mut self, handle: &FocusHandle, cx: &mut App) {
        if !std::mem::replace(&mut self.focused_now, true) {
            self.focus(handle, cx);
        }
    }

    // --- a frame

    pub(crate) fn draw(&mut self, cx: &mut App) {
        let Some(root) = self.root.clone() else { return };
        self.dirty = false;
        self.stale = false;
        self.raf = false;
        self.frame += 1;
        self.tree.clear();
        self.ops.clear();
        self.last = Frame::default();
        self.path = vec![0];
        self.text = vec![TextStyle::default()];
        self.opacity = 1.0;
        self.node = None;
        self.gathered = self.access.as_ref().filter(|a| a.on()).map(|_| Gathered::new());
        let whole = Bounds::new(Point::default(), self.size);
        self.clip = whole;
        let room = size(AvailableSpace::Definite(self.size.width.0), AvailableSpace::Definite(self.size.height.0));
        cx.drawing = Some(self.id);
        cx.reads.replace(Some(Default::default()));
        let mut el = root(self, cx);
        el.layout_as_root(room, self, cx);
        el.prepaint_at(whole.origin, self, cx);
        el.paint(self, cx);
        drop(el);
        self.draw_tip(cx);
        self.calm();
        self.reads = cx.reads.take().unwrap_or_default();
        cx.drawing = None;
        // (what views ask for while they are drawn is in this frame)
        self.dirty = false;
        if self.named && self.access.is_none() {
            self.access = Some(Access::new(self, cx));
        }
        if let (Some(access), Some(mut gathered)) = (&mut self.access, self.gathered.take()) {
            self.last.told = std::mem::take(&mut gathered.places);
            access.tell(gathered);
        }
        let frame = self.frame;
        self.kept.retain(|_, k| k.frame == frame);
        crate::text::turn();
    }

    fn draw_tip(&mut self, cx: &mut App) {
        let Some((key, true)) = self.tip else { return };
        let Some((_, place, tip)) = self.last.tips.iter().find(|t| t.0 == key).cloned() else {
            self.tip = None;
            return;
        };
        let mut el = tip(self, cx);
        let s = el.layout_as_root(size(AvailableSpace::MaxContent, AvailableSpace::MaxContent), self, cx);
        let x = (place.center().x - s.width / 2.0).min(self.size.width - s.width).max(px(0.0));
        let above = place.top() - s.height - px(6.0);
        let y = if above.0 >= 0.0 { above } else { place.bottom() + px(6.0) };
        el.prepaint_at(point(x.round(), y.round()), self, cx);
        el.paint(self, cx);
    }

    // --- a screen reader

    /// An element says what it is; [`Window::said`] ends it if this is true.
    pub(crate) fn say(
        &mut self,
        said: &Said,
        key: Option<u64>,
        at: Bounds,
        focus: Option<(&FocusHandle, bool)>,
        pressed: bool,
    ) -> bool {
        self.named = true;
        match &mut self.gathered {
            Some(g) if !at.is_empty() => g.open(said, key, at, focus, pressed),
            _ => return false,
        }
        true
    }
    pub(crate) fn said(&mut self) {
        if let Some(g) = &mut self.gathered {
            g.close();
        }
    }
    pub(crate) fn say_text(&mut self, text: &str, at: Bounds) {
        if let Some(g) = &mut self.gathered {
            g.text(text, at);
        }
    }
    pub(crate) fn has_keyboard(&mut self, on: bool) {
        if let Some(access) = &mut self.access {
            access.focused(on);
        }
    }
    /// What a screen reader does to an element. A press is one in the middle of what is seen of it.
    pub(crate) fn asked(&mut self, node: accesskit::NodeId, action: accesskit::Action, cx: &mut App) {
        let Some((_, at, focus)) = self.last.told.iter().find(|t| t.0 == node).cloned() else { return };
        match (action, focus) {
            (accesskit::Action::Click, _) => {
                let was = self.mouse;
                self.mouse_to(Some(at.center()), cx);
                self.mouse_down(MouseButton::Left, cx);
                self.mouse_up(MouseButton::Left, cx);
                self.mouse_to(was, cx);
            }
            (accesskit::Action::Focus, Some(focus)) => self.focus(&focus, cx),
            _ => {}
        }
    }

    /// The shape of the pointer where it is.
    pub(crate) fn pointer(&self) -> Option<crate::style::CursorStyle> {
        self.last.cursors.iter().rev().find(|c| self.over(&c.0)).map(|c| c.1)
    }

    /// Where the input method writes, while something here takes text.
    pub(crate) fn writes(&self, cx: &App) -> Option<(Bounds, bool)> {
        self.last.sink.as_ref().map(|sink| sink.place(cx))
    }

    // --- events

    fn dispatch(&mut self, input: MouseInput, cx: &mut App) {
        let list = std::mem::take(&mut self.last.mouse);
        cx.propagate = true;
        for f in &list {
            if cx.propagate {
                f(&input, DispatchPhase::Capture, self, cx);
            }
        }
        for f in list.iter().rev() {
            if cx.propagate {
                f(&input, DispatchPhase::Bubble, self, cx);
            }
        }
        self.last.mouse = list;
    }

    pub(crate) fn mouse_down(&mut self, button: MouseButton, cx: &mut App) {
        let Some(position) = self.mouse else { return };
        let count = match self.clicks {
            Some((at, was, b, n))
                if b == button && at.elapsed().as_millis() < 400 && (position - was).magnitude() < 5.0 =>
            {
                n + 1
            }
            _ => 1,
        };
        self.clicks = Some((Instant::now(), position, button, count));
        self.held = Some(button);
        self.dirty |= std::mem::take(&mut self.by_key);
        self.focused_now = false;
        self.pressed.clear();
        self.tip = None;
        let modifiers = self.modifiers;
        self.dispatch(MouseInput::Down(MouseDownEvent { button, position, modifiers, click_count: count }), cx);
    }

    pub(crate) fn mouse_up(&mut self, button: MouseButton, cx: &mut App) {
        let position = self.mouse_position();
        self.held = None;
        self.dispatch(MouseInput::Up(MouseUpEvent { button, position, modifiers: self.modifiers }), cx);
        self.pressed.clear();
        self.dirty |= !std::mem::take(&mut self.active).is_empty();
    }

    /// The pointer is somewhere else, or gone.
    pub(crate) fn mouse_to(&mut self, to: Option<Point>, cx: &mut App) {
        if to.is_some() != self.mouse.is_some() && self.last.asked_hover {
            self.dirty = true;
        }
        if let (Some(from), Some(to)) = (self.mouse, to) {
            for painted in &self.ops {
                if let Op::Ink { sheet, card, .. } = &painted.op
                    && painted.bounds.contains(&to)
                {
                    let part =
                        |p: Point| [(p.x - card.left()) / card.size.width, (p.y - card.top()) / card.size.height];
                    sheet.stir(part(from), part(to));
                }
            }
        }
        self.mouse = to;
        if let Some(position) = to {
            let event = MouseMoveEvent { position, pressed_button: self.held, modifiers: self.modifiers };
            self.dispatch(MouseInput::Move(event), cx);
        }
        self.dirty |= self.last.hovers.iter().any(|(place, was)| self.over(place) != *was);
        self.hover_changes(cx);
    }

    /// Tells those that watch the pointer that it came or went: after it moved, and after what is under it did.
    pub(crate) fn hover_changes(&mut self, cx: &mut App) {
        let mut told = Vec::new();
        for (key, place, f) in &self.last.watches {
            let over = self.over(place);
            if over != self.hovered.contains(key) {
                told.push((*key, over, f.clone()));
            }
        }
        for (key, over, f) in told {
            if over {
                self.hovered.insert(key);
            } else {
                self.hovered.remove(&key);
            }
            f(&over, self, cx);
        }
        let tip = self.last.tips.iter().rev().find(|t| self.over(&t.1)).map(|t| t.0);
        if tip != self.tip.map(|t| t.0) {
            self.dirty |= self.tip.is_some_and(|t| t.1);
            self.tip = tip.map(|key| (key, false));
            if let Some(key) = tip {
                let window = self.window_handle();
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(std::time::Duration::from_millis(500)).await;
                    let _ = window.update(cx, |window, _| {
                        if window.tip == Some((key, false)) {
                            window.tip = Some((key, true));
                            window.dirty = true;
                        }
                    });
                })
                .detach();
            }
        }
    }

    pub(crate) fn scrolled(&mut self, delta: ScrollDelta, cx: &mut App) {
        let Some(position) = self.mouse else { return };
        self.dispatch(MouseInput::Scroll(ScrollEvent { position, delta, modifiers: self.modifiers }), cx);
    }

    /// From the window's root to what has the keyboard.
    fn chain(&self) -> Vec<usize> {
        let nodes = &self.last.nodes;
        let mut at = nodes.iter().rposition(|n| n.focus.is_some() && n.focus == self.focus);
        if at.is_none() && !nodes.is_empty() {
            at = Some(0);
        }
        let mut chain = Vec::new();
        while let Some(i) = at {
            chain.push(i);
            at = nodes[i].parent;
        }
        chain.reverse();
        chain
    }

    pub(crate) fn key_down(&mut self, event: KeyDownEvent, cx: &mut App) {
        self.dirty |= !std::mem::replace(&mut self.by_key, true) && self.focus.is_some();
        self.tip = None;
        let chain = self.chain();
        let capture = chain.iter().flat_map(|i| self.last.nodes[*i].capture.iter());
        let bubble = chain.iter().rev().flat_map(|i| self.last.nodes[*i].keys.iter());
        let all: Vec<OnKey> = capture.chain(bubble).cloned().collect();
        cx.propagate = true;
        for f in all {
            f(&event, self, cx);
            if !cx.propagate {
                return;
            }
        }
        let text = event.keystroke.key_char.filter(|_| !event.keystroke.modifiers.modified());
        if let (Some(sink), Some(text)) = (self.last.sink.clone(), text) {
            sink.insert(&text, cx);
        }
    }

    pub(crate) fn modifiers_to(&mut self, modifiers: Modifiers, caps: bool, cx: &mut App) {
        self.modifiers = modifiers;
        self.caps = caps;
        let event = ModifiersChangedEvent { modifiers, capslock: Capslock { on: caps } };
        let all: Vec<OnModifiers> =
            self.chain().iter().rev().flat_map(|i| self.last.nodes[*i].modifiers.iter()).cloned().collect();
        cx.propagate = true;
        for f in all {
            if cx.propagate {
                f(&event, self, cx);
            }
        }
    }

    pub(crate) fn typed(&mut self, text: &str, cx: &mut App) {
        if let Some(sink) = self.last.sink.clone() {
            sink.insert(text, cx);
        }
    }
    pub(crate) fn composed(&mut self, text: &str, selected: Option<std::ops::Range<usize>>, cx: &mut App) {
        if let Some(sink) = self.last.sink.clone() {
            sink.compose(text, selected, cx);
        }
    }
}

/// The window of a lock surface, made when the compositor has it.
pub(crate) fn lock_window(id: Id, display: &Display, cx: &mut App) -> Option<Window> {
    let build = cx.lock_root.clone()?;
    let mut window = Window::new(id, display.size);
    let root = build(display, &mut window, cx);
    window.set_root(root);
    Some(window)
}
