//! From a view's elements to the models Slint shows. Each build is compared with the last one, node by node, so a model tells
//! Slint only of what is different; Slint then lays out and draws only that.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use kurashi_slint_tree::DEPTH;
use slint::{ModelRc, SharedString, VecModel};

use crate::{
    Leaf, Skin, Surface,
    app::{App, Window},
    el::{Answers, Div, KeyFn, Kid, Lay, LeafKind, Paint, Scroll, ScrollHandle, TextStyle, hashed},
    paint::Painter,
    pictures,
    units::{Bounds, Length, Pixels, px, size},
};

/// What an element answers to, found by the number Slint knows it by.
#[derive(Default)]
pub struct On {
    pub parent: Option<i32>,
    answers: Answers,
    pub scroll: Option<ScrollHandle>,
}

impl std::ops::Deref for On {
    type Target = Answers;
    fn deref(&self) -> &Answers {
        &self.answers
    }
}

pub struct KeyOn {
    pub id: i32,
    /// Of an element that can have the keyboard itself: only then is it asked.
    pub own: bool,
    pub capture: bool,
    pub f: KeyFn,
}

#[derive(Default)]
pub struct Handlers {
    pub on: HashMap<i32, On>,
    pub keys: Vec<KeyOn>,
}

/// A node before it is a model.
#[derive(Default)]
pub struct Flat {
    pub p: Skin,
    pub t: Leaf,
    pub kids: Vec<Flat>,
    /// Out of the flow: under it (`z` below zero) or over it.
    pub free: Vec<Flat>,
}

impl Flat {
    /// Whether any of it can be seen, now or under the pointer or the keyboard.
    pub fn shows(&self) -> bool {
        let p = &self.p;
        let paints = |b: &slint::Brush| !b.is_transparent();
        p.op > 0.0
            && (self.t.kind != 0
                || p.tab
                || paints(&p.bg)
                || paints(&p.bgh)
                || paints(&p.bgd)
                || p.bw > 0.0 && p.bc.alpha() > 0
                || p.sc.alpha() > 0
                || self.kids.iter().chain(&self.free).any(Flat::shows))
    }
}

struct CanvasState {
    paint: Paint,
    painter: Painter,
    size: Cell<(f32, f32)>,
    rev: i32,
    drawn: RefCell<Option<((f32, f32, f32), slint::Image)>>,
    seen: bool,
}

/// One level of the unrolled tree.
trait Level: Clone + 'static {
    type Kid: Level;
    fn make(p: Skin, t: Leaf, lists: [ModelRc<Self::Kid>; 2]) -> Self;
}

/// Below the last level.
#[derive(Clone)]
struct Nothing;

impl Level for Nothing {
    type Kid = Nothing;
    fn make(_: Skin, _: Leaf, _: [ModelRc<Nothing>; 2]) -> Self {
        Nothing
    }
}

macro_rules! level {
    ($node:ident, $kid:ident) => {
        impl Level for kurashi_slint_tree::$node {
            type Kid = kurashi_slint_tree::$kid;
            fn make(p: Skin, t: Leaf, [kids, free]: [ModelRc<kurashi_slint_tree::$kid>; 2]) -> Self {
                kurashi_slint_tree::$node { p, t, kids, free }
            }
        }
    };
}
macro_rules! last {
    ($node:ident) => {
        impl Level for kurashi_slint_tree::$node {
            type Kid = Nothing;
            fn make(p: Skin, t: Leaf, _: [ModelRc<Nothing>; 2]) -> Self {
                kurashi_slint_tree::$node { p, t }
            }
        }
    };
}
kurashi_slint_tree::levels!(level last);

/// The rows of one list as Slint has them.
struct List<L: Level> {
    model: Option<Rc<VecModel<L>>>,
    rows: Vec<Row<L>>,
}

struct Row<L: Level> {
    p: Skin,
    t: Leaf,
    lists: Option<Box<dyn Lists<L>>>,
}

/// The two lists of a row. (A trait object, or the type of the first level would hold those of all below it.)
trait Lists<L: Level> {
    fn show(&mut self, flats: [Vec<Flat>; 2]) -> bool;
    fn node(&self, p: Skin, t: Leaf) -> L;
}

impl<L: Level> Lists<L> for [List<L::Kid>; 2] {
    fn show(&mut self, flats: [Vec<Flat>; 2]) -> bool {
        let mut new = false;
        for (list, flats) in self.iter_mut().zip(flats) {
            new |= list.show(flats);
        }
        new
    }

    fn node(&self, p: Skin, t: Leaf) -> L {
        L::make(p, t, std::array::from_fn(|i| self[i].handle()))
    }
}

impl<L: Level> Default for List<L> {
    fn default() -> Self {
        List { model: None, rows: Vec::new() }
    }
}

impl<L: Level> List<L> {
    fn handle(&self) -> ModelRc<L> {
        self.model.clone().map(ModelRc::from).unwrap_or_default()
    }

    /// True when the list is another model than before: its owner has to be told.
    fn show(&mut self, flats: Vec<Flat>) -> bool {
        let new = self.model.is_none() && !flats.is_empty();
        if new {
            self.model = Some(Rc::new(VecModel::default()));
        }
        let Some(model) = self.model.clone() else { return false };
        while self.rows.len() > flats.len() {
            self.rows.pop();
            model.remove(self.rows.len());
        }
        for (i, flat) in flats.into_iter().enumerate() {
            match self.rows.get_mut(i) {
                Some(row) => {
                    if row.show(flat) {
                        slint::Model::set_row_data(&*model, i, row.node());
                    }
                }
                None => {
                    let mut row = Row::<L> { p: Default::default(), t: Default::default(), lists: None };
                    row.show(flat);
                    model.push(row.node());
                    self.rows.push(row);
                }
            }
        }
        new
    }
}

impl<L: Level> Row<L> {
    fn show(&mut self, flat: Flat) -> bool {
        let mut changed = false;
        if self.p != flat.p {
            self.p = flat.p;
            changed = true;
        }
        if self.t != flat.t {
            self.t = flat.t;
            changed = true;
        }
        if self.lists.is_none() && !(flat.kids.is_empty() && flat.free.is_empty()) {
            self.lists = Some(Box::<[List<L::Kid>; 2]>::default());
        }
        if let Some(lists) = &mut self.lists {
            changed |= lists.show([flat.kids, flat.free]);
        }
        changed
    }

    fn node(&self) -> L {
        let (p, t) = (self.p.clone(), self.t.clone());
        match &self.lists {
            Some(lists) => lists.node(p, t),
            None => L::make(p, t, Default::default()),
        }
    }
}

/// What a window shows now.
#[derive(Default)]
pub struct Mirror {
    root: Option<Row<kurashi_slint_tree::Node0>>,
    canvases: HashMap<i32, CanvasState>,
    wraps: HashMap<u64, (bool, Rc<Wrap>)>,
}

/// A row that breaks: Slint's own (FlexboxLayout) is a binding loop round children whose height follows from their width,
/// so its lines are made here, from the lengths Slint gave the children.
#[derive(Default)]
struct Wrap {
    room: Cell<f32>,
    lens: RefCell<Vec<f32>>,
    /// Those longer than a line: they alone are cut.
    long: RefCell<Vec<bool>>,
}

impl Wrap {
    /// How many children each line has.
    fn lines(&self, n: usize, gap: f32) -> Vec<usize> {
        let lens = self.lens.borrow();
        let mut lines = Vec::new();
        let (mut used, mut count) = (0.0, 0);
        for i in 0..n {
            // (one that was never measured has a line to itself, so that it shows its length)
            let len = lens.get(i).copied().filter(|v| *v > 0.0).unwrap_or(f32::MAX);
            if count > 0 && used + gap + len > self.room.get() + 0.5 {
                lines.push(count);
                (used, count) = (0.0, 0);
            }
            used += len + if count > 0 { gap } else { 0.0 };
            count += 1;
        }
        if count > 0 {
            lines.push(count);
        }
        lines
    }
}

impl Mirror {
    pub fn show(
        &mut self,
        el: Div,
        ui: &Surface,
        tell: impl FnOnce(&Flat),
        window: &mut Window,
        cx: &mut App,
    ) -> Handlers {
        for canvas in self.canvases.values_mut() {
            canvas.seen = false;
        }
        self.wraps.values_mut().for_each(|w| w.0 = false);
        let mut low = Low {
            handlers: Handlers::default(),
            canvases: &mut self.canvases,
            wraps: &mut self.wraps,
            scale: window.scale(),
        };
        let text = TextStyle {
            size: Some(13.0),
            color: Some(crate::units::white()),
            weight: Some(400),
            ..Default::default()
        };
        let mut flat = low.node(
            el,
            &Around { text, id: 1, parent: None, lay: Lay::Block, items: 0, depth: 0, firm: false },
            window,
            cx,
        );
        flat.p.w = -1.0;
        flat.p.h = -1.0;
        (flat.p.xw, flat.p.xh) = (MOST, MOST);
        let handlers = low.handlers;
        tell(&flat);
        self.canvases.retain(|_, c| c.seen);
        self.wraps.retain(|_, w| w.0);
        let first = self.root.is_none();
        let row =
            self.root.get_or_insert_with(|| Row { p: Default::default(), t: Default::default(), lists: None });
        if row.show(flat) || first {
            ui.set_tree(row.node());
        }
        handlers
    }

    /// The pixels of a canvas, for the size Slint gave it.
    pub fn paint(&self, id: i32, w: f32, h: f32, scale: f32) -> slint::Image {
        let Some(canvas) = self.canvases.get(&id) else { return Default::default() };
        if w < 0.5 || h < 0.5 {
            return Default::default();
        }
        if let Some((of, image)) = &*canvas.drawn.borrow()
            && *of == (w, h, scale)
        {
            return image.clone();
        }
        let again;
        let painter = if canvas.size.replace((w, h)) == (w, h) {
            &canvas.painter
        } else {
            let mut painter = Painter::default();
            (canvas.paint)(of(w, h), &mut painter);
            again = painter;
            &again
        };
        let map = painter.draw((w * scale).round() as u32, (h * scale).round() as u32, scale);
        let image = map.map(pictures::image).unwrap_or_default();
        canvas.drawn.replace(Some(((w, h, scale), image.clone())));
        image
    }
}

fn of(w: f32, h: f32) -> Bounds<Pixels> {
    Bounds::new(Default::default(), size(px(w), px(h)))
}

struct Around {
    text: TextStyle,
    id: u64,
    parent: Option<i32>,
    lay: Lay,
    items: i32,
    depth: usize,
    firm: bool,
}

struct Low<'a> {
    handlers: Handlers,
    canvases: &'a mut HashMap<i32, CanvasState>,
    wraps: &'a mut HashMap<u64, (bool, Rc<Wrap>)>,
    scale: f32,
}

/// More than any length.
const MOST: f32 = 100_000.0;

fn blank() -> Skin {
    Skin {
        w: -1.0,
        h: -1.0,
        nw: -1.0,
        nh: -1.0,
        xw: MOST,
        xh: MOST,
        mx: MOST,
        my: MOST,
        op: 1.0,
        want: -1.0,
        ..Default::default()
    }
}

/// An element that only hands its place on to the one child it has.
fn thin(el: &Div) -> bool {
    el.kids.len() == 1
        && el.leaf.is_none()
        && el.id.is_none()
        && el.focus.is_none()
        && el.role.is_none()
        && !el.free
        && !el.clip
        && !el.wrap
        && el.scroll == Scroll::None
        && el.bg.is_none()
        && el.hover.is_none()
        && el.opacity.is_none()
        && el.shadow.is_empty()
        && el.border == [0.0; 4]
        && el.pad == [0.0; 4]
        && el.margin == [0.0; 4]
        && el.justify <= 1
        && (el.items == 0 || el.items == 4)
        && el.own == 0
        && el.w == Length::Auto
        && el.h == Length::Auto
        && el.min.0.unwrap_or(0.0) == 0.0
        && el.min.1.unwrap_or(0.0) == 0.0
        && el.max == (None, None)
        && el.lay != Lay::Row
        && !el.answers.pointer()
        && el.answers.stands.is_empty()
        && el.answers.keys.is_empty()
        && matches!(&el.kids[0], Kid::El(kid) if !kid.free && kid.leaf.is_none())
}

impl Low<'_> {
    fn node(&mut self, mut el: Div, around: &Around, window: &mut Window, cx: &mut App) -> Flat {
        while thin(&el) {
            let Some(Kid::El(mut kid)) = el.kids.pop() else { break };
            kid.grow |= el.grow;
            kid.none |= el.none;
            kid.text = kid.text.over(&el.text);
            kid.lines = kid.lines.or(el.lines);
            el = kid;
        }
        if el.margin != [0.0; 4] {
            let mut out = Div { pad: el.margin, grow: el.grow, none: el.none, own: el.own, ..Default::default() };
            if el.w == Length::Share(1.0) {
                out.w = el.w;
            }
            el.margin = [0.0; 4];
            el.grow = false;
            out.kids.push(Kid::El(el));
            el = out;
        }
        let id = match el.id {
            Some(id) => hashed((around.id, id)),
            None => around.id,
        };
        let text = std::mem::take(&mut el.text).over(&around.text);
        let mut p = blank();
        let mut free = Vec::new();
        self.place(&el, around, &mut p);
        self.dress(&el, &mut p, &mut free);
        let wrap = el.wrap.then(|| self.wrap(&mut el, id, window, cx));
        let wrap = wrap.map(|(lines, wide)| {
            p.pw = wide;
            lines
        });

        // What it answers to.
        let el_pointer = el.answers.pointer() || el.hover.is_some() || el.active.is_some() || el.cursor != 0;
        let clickable = !el.answers.click.is_empty();
        let tells = !el.answers.stands.is_empty() || el.scrolls.is_some();
        let scrolls = el.scroll != Scroll::None;
        let mut own = (id as i32).max(1);
        let leaf_answers =
            !(el.answers.edited.is_empty() && el.answers.entered.is_empty() && el.answers.level.is_empty());
        let mut parent = around.parent;
        if el_pointer || tells || scrolls || leaf_answers || !el.answers.keys.is_empty() || el.tab {
            while self.handlers.on.contains_key(&own) {
                own = own.wrapping_add(7919).max(1);
            }
            for (capture, f) in std::mem::take(&mut el.answers.keys) {
                self.handlers.keys.push(KeyOn { id: own, own: el.tab, capture, f });
            }
            p.id = own;
            p.act = el_pointer;
            p.wheel = !el.answers.wheel.is_empty();
            p.tell = tells;
            p.tab = el.tab && clickable;
            p.cursor = el.cursor;
            self.handlers
                .on
                .insert(own, On { parent, answers: std::mem::take(&mut el.answers), scroll: el.scrolls.clone() });
            parent = Some(own);
        }
        if let Some(wish) = el.scrolls.as_ref().and_then(ScrollHandle::wish) {
            // (a wish for the place it already names must still be another number)
            thread_local!(static TURN: Cell<bool> = const { Cell::new(false) });
            let turn = TURN.replace(!TURN.get());
            p.want = wish.max(0.0) + if turn { 0.01 } else { 0.0 };
        }
        p.role = el.role.map_or(0, |r| r as i32);
        p.name = el.name.clone();
        p.on = el.on;

        let below = Around {
            text,
            id,
            parent,
            lay: el.lay,
            items: el.items,
            depth: around.depth + 1 + el.wrap as usize,
            firm: around.firm || el.firm,
        };
        let mut flat = Flat { p, free, ..Default::default() };
        if let Some(leaf) = el.leaf.take() {
            self.leaf(leaf, &el, &below, own, &mut flat);
            return flat;
        }
        // A string by itself is its parent's own text.
        if let [Kid::El(only)] = &el.kids[..]
            && let Some(LeafKind::Text(_)) = &only.leaf
            && el.scroll == Scroll::None
        {
            let Some(Kid::El(mut only)) = el.kids.pop() else { unreachable!() };
            let mut below = below;
            below.text = std::mem::take(&mut only.text).over(&below.text);
            if el.lay == Lay::Row && el.justify == 2 || el.lay != Lay::Row && el.items == 2 {
                below.text.align = Some(1);
            }
            let leaf = only.leaf.take().unwrap();
            self.leaf(leaf, &el, &below, own, &mut flat);
            return flat;
        }
        flat.p.lay = match (el.scroll, el.lay) {
            (Scroll::Down, _) => 4,
            (Scroll::Across, _) => 5,
            (_, Lay::Row) => 1,
            _ => 2,
        };
        if around.depth >= DEPTH && !el.kids.is_empty() {
            log::error!("a view is deeper than {DEPTH} levels; what is below is not shown");
            return flat;
        }
        let row = matches!(flat.p.lay, 1 | 5);
        let mut growers = 0;
        for kid in std::mem::take(&mut el.kids) {
            let kid = match kid {
                Kid::El(el) => el,
                Kid::View(view) => {
                    let mut inner = view(window, cx);
                    inner.w = if inner.w == Length::Auto { crate::units::relative(1.0) } else { inner.w };
                    inner
                }
            };
            let mut filler = None;
            if el.justify == 4 && !flat.kids.is_empty() && !kid.free {
                let mut p = blank();
                if row {
                    (p.gx, p.nw) = (1.0, flat.p.gap)
                } else {
                    (p.gy, p.nh) = (1.0, flat.p.gapy)
                }
                filler = Some(Flat { p, ..Default::default() });
            }
            let free = kid.free
                || matches!(kid.w, Length::Share(s) if s != 1.0)
                || matches!(kid.h, Length::Share(s) if s != 1.0);
            let mut kid = self.node(kid, &below, window, cx);
            if free {
                // (`z` is told apart only where there is a flow)
                kid.p.z = if flat.kids.is_empty() { -1.0 } else { 1.0 };
                flat.free.push(kid);
            } else {
                growers += (if row { kid.p.gx } else { kid.p.gy } > 0.0) as usize;
                flat.kids.extend(filler);
                flat.kids.push(kid);
            }
        }
        if el.justify == 4 && flat.kids.len() > 1 {
            (flat.p.gap, flat.p.gapy) = (0.0, 0.0);
            growers += 1;
        }
        if let Some(lines) = wrap {
            let mut kids = std::mem::take(&mut flat.kids).into_iter();
            for n in lines {
                let mut line = Flat { p: blank(), ..Default::default() };
                (line.p.lay, line.p.gap, line.p.al) = (1, flat.p.gap, el.justify.max(1));
                line.kids = kids.by_ref().take(n).collect();
                flat.kids.push(line);
            }
            flat.p.lay = 2;
            flat.p.al = 1;
            return flat;
        }
        // Several that share the room start from nothing, so they come out the same; one alone keeps what it needs.
        if row && growers > 1 {
            for kid in flat.kids.iter_mut().filter(|k| k.p.gx > 0.0) {
                kid.p.zx = true;
            }
        }
        flat.p.al = if growers > 0 { 0 } else { el.justify.max(1) };
        flat
    }

    /// Has the children tell their lengths; says how many of them each line takes, and how long one line of all would be.
    fn wrap(&mut self, el: &mut Div, id: u64, window: &mut Window, cx: &mut App) -> (Vec<usize>, f32) {
        let mut key = hashed((id, "wrap"));
        while self.wraps.get(&key).is_some_and(|w| w.0) {
            key = key.wrapping_add(1);
        }
        let slot = self.wraps.entry(key).or_default();
        slot.0 = true;
        let state = slot.1.clone();
        state.lens.borrow_mut().resize(el.kids.len(), 0.0);
        state.long.borrow_mut().resize(el.kids.len(), false);
        let pad = el.pad[1] + el.pad[3];
        let of = state.clone();
        el.answers.stands.push(Rc::new(move |b, window, _| {
            let room = b.size.width.0 - pad;
            if (of.room.replace(room) - room).abs() > 0.5 {
                of.long.borrow_mut().fill(false);
                window.refresh();
            }
        }));
        el.kids = std::mem::take(&mut el.kids)
            .into_iter()
            .enumerate()
            .map(|(i, kid)| {
                let mut kid = match kid {
                    Kid::El(el) => el,
                    Kid::View(view) => view(window, cx),
                };
                kid.none = true;
                kid.firm = !state.long.borrow()[i];
                let of = state.clone();
                kid.id.get_or_insert(("wrapped", i).into());
                kid.answers.stands.push(Rc::new(move |b, window, _| {
                    let mut lens = of.lens.borrow_mut();
                    if lens.get(i).is_some_and(|v| (v - b.size.width.0).abs() > 0.5) {
                        lens[i] = b.size.width.0;
                        if of.room.get() > 1.0 && lens[i] > of.room.get() + 0.5 {
                            of.long.borrow_mut()[i] = true;
                        }
                        window.refresh();
                    }
                }));
                Kid::El(kid)
            })
            .collect();
        let wide =
            state.lens.borrow().iter().sum::<f32>() + el.gap.0 * el.kids.len().saturating_sub(1) as f32 + pad;
        (state.lines(el.kids.len(), el.gap.0), wide.ceil())
    }

    fn place(&self, el: &Div, around: &Around, p: &mut Skin) {
        let row = around.lay == Lay::Row;
        (p.gap, p.gapy) = el.gap;
        let [t, r, b, l] = el.pad;
        let e = el.border;
        (p.pt, p.pr, p.pb, p.pl) = (t + e[0], r + e[1], b + e[2], l + e[3]);
        let (mut across, own) = (false, if el.own == 0 { around.items } else { el.own });
        match el.w {
            Length::Px(v) => p.w = v.max(0.0),
            Length::Share(s) if s == 1.0 && !el.free => {
                if row {
                    p.gx = 1.0
                } else {
                    across = true
                }
            }
            Length::Share(s) => p.fw = s,
            Length::Auto => {}
        }
        match el.h {
            Length::Px(v) => p.h = v.max(0.0),
            Length::Share(s) if s == 1.0 && !el.free => {
                if row {
                    across = true
                } else {
                    p.gy = 1.0
                }
            }
            Length::Share(s) => p.fh = s,
            Length::Auto => {}
        }
        if el.grow {
            if row { p.gx = el.share.unwrap_or(1.0) } else { p.gy = 1.0 }
        }
        if let Some(v) = el.min.0.filter(|v| *v > 0.0) {
            p.nw = v;
        }
        if let Some(v) = el.min.1.filter(|v| *v > 0.0) {
            p.nh = v;
        }
        if let Some(v) = el.max.0 {
            p.xw = v;
        }
        if let Some(v) = el.max.1 {
            p.xh = v;
        }
        if el.free {
            // (its place is its own)
        } else if row {
            p.mx = if p.w >= 0.0 { p.w } else { p.xw };
            p.cy = if across || own == 4 { 0 } else { own };
        } else {
            p.my = if p.h >= 0.0 { p.h } else { p.xh };
            p.cx = if across || own == 4 { 0 } else { own };
        }
        if p.w >= 0.0 {
            p.xw = p.w;
        }
        if p.h >= 0.0 {
            p.xh = p.h;
        }
        if el.free {
            let [t, r, b, l] = el.inset;
            let along = |from: Option<Length>, to: Option<Length>, sized: bool| match (from, to) {
                (Some(_), Some(_)) if !sized => 2,
                (None, Some(_)) => 1,
                _ => 0,
            };
            p.ax = along(l, r, el.w != Length::Auto);
            p.ay = along(t, b, el.h != Length::Auto);
            let of = |side: Option<Length>| match side {
                Some(Length::Px(v)) => (v, 0.0),
                Some(Length::Share(s)) => (0.0, s),
                _ => (0.0, 0.0),
            };
            ((p.t, p.ft), (p.l, p.fl)) = (of(t), of(l));
            (p.r, p.b) = (of(r).0, of(b).0);
        }
    }

    fn dress(&self, el: &Div, p: &mut Skin, free: &mut Vec<Flat>) {
        let bg = el.bg.clone().unwrap_or_default();
        p.bg = bg.slint();
        let hover = el.hover.as_ref().and_then(|h| h.bg.clone());
        p.live = hover.is_some();
        let hover = hover.unwrap_or(bg);
        p.bgh = hover.slint();
        p.bgd = el.active.as_ref().and_then(|a| a.bg.clone()).unwrap_or(hover).slint();
        p.rad = el.radius.max(0.0);
        p.op = el.opacity.unwrap_or(1.0);
        p.clip = el.clip || el.scroll != Scroll::None;
        let line = el.border_color.unwrap_or_default();
        if el.border.iter().all(|w| *w == el.border[0]) {
            p.bw = el.border[0];
            p.bc = line.slint();
        } else if el.border[2] > 0.0 {
            let mut rule = Flat { p: blank(), ..Default::default() };
            rule.p.bg = slint::Brush::SolidColor(line.slint());
            (rule.p.h, rule.p.ax, rule.p.ay) = (el.border[2], 2, 1);
            rule.p.z = -2.0;
            free.push(rule);
        }
        if let Some(s) = el.shadow.first() {
            (p.sx, p.sy) = (s.offset.x.0, s.offset.y.0);
            (p.sb, p.ss) = (s.blur, s.spread);
            p.sc = s.color.slint();
        }
    }

    fn leaf(&mut self, leaf: LeafKind, el: &Div, around: &Around, own: i32, flat: &mut Flat) {
        let style = &around.text;
        let size_ = style.size.unwrap_or(13.0);
        let t = &mut flat.t;
        t.size = size_;
        t.lh = style.line.unwrap_or((size_ * 1.4).round());
        t.weight = style.weight.unwrap_or(400);
        t.italic = style.italic.unwrap_or(false);
        t.family = style.family.clone().unwrap_or_default();
        t.align = style.align.unwrap_or(0);
        t.fg = style.color.unwrap_or_default().slint();
        t.id = own;
        match leaf {
            LeafKind::Text(s) => {
                let lines = el.lines.unwrap_or(1);
                t.kind = if lines == 1 { 1 } else { 2 };
                t.lines = lines.min(10_000) as i32;
                t.text = if lines == 1 && s.contains('\n') { SharedString::from(s.replace('\n', " ")) } else { s };
                t.whole = el.whole || el.none || around.firm;
                if let Some(family) = crate::look::family_for(&t.text) {
                    t.family = family;
                }
                if style.strike == Some(true) {
                    let mut rule = Flat { p: blank(), ..Default::default() };
                    rule.p.bg = slint::Brush::SolidColor(t.fg);
                    (rule.p.h, rule.p.ax, rule.p.t) = (1.0, 2, (t.lh / 2.0).round());
                    rule.p.z = 1.0;
                    flat.free.push(rule);
                }
                if style.under == Some(true) {
                    let mut rule = Flat { p: blank(), ..Default::default() };
                    rule.p.bg = slint::Brush::SolidColor(t.fg);
                    (rule.p.h, rule.p.ax, rule.p.ay, rule.p.b) = (1.0, 2, 1, 2.0);
                    rule.p.z = 1.0;
                    flat.free.push(rule);
                }
            }
            LeafKind::Rich(text) => {
                t.kind = 7;
                t.rich = text;
            }
            LeafKind::Picture { source, tint, fit } => {
                let fixed = match (el.w, el.h) {
                    (Length::Px(w), Length::Px(h)) => Some((w, h)),
                    _ => None,
                };
                let Some((w, h)) = fixed else {
                    let radius = el.radius;
                    let paint: Paint = Rc::new(move |b, p| p.picture(source.clone(), b, fit, radius));
                    self.canvas(paint, around, flat);
                    return;
                };
                t.kind = 3;
                t.tint = tint.is_some();
                if let Some(tint) = tint {
                    t.fg = tint.slint();
                }
                let pixels = |v: f32| (v * self.scale).round() as u32;
                t.img =
                    pictures::get(&source, pixels(w), pixels(h), fit, el.radius * self.scale).unwrap_or_default();
            }
            LeafKind::Canvas(paint) => self.canvas(paint, around, flat),
            LeafKind::Field { text, hint, handle, lines, secret, off } => {
                t.kind = 5;
                t.text = text;
                t.hint = hint;
                t.lines = lines;
                t.secret = secret;
                t.off = off;
                t.track = style.color.unwrap_or_default().opacity(0.6).slint();
                // Slint tells of an edit by this number, and the window's focus names it too.
                t.id = handle.0;
                let on = On { parent: Some(own), ..Default::default() };
                self.handlers.on.insert(handle.0, on);
            }
            LeafKind::Level { value, height, track, fill, knob, off } => {
                t.kind = 6;
                t.value = value;
                t.size = height;
                t.track = track.slint();
                t.fg = fill.slint();
                t.knob = knob.slint();
                t.off = off;
            }
        }
    }

    fn canvas(&mut self, paint: Paint, around: &Around, flat: &mut Flat) {
        let mut id = (hashed((around.id, "canvas")) as i32).max(1);
        while self.canvases.get(&id).is_some_and(|c| c.seen) {
            id = id.wrapping_add(7919).max(1);
        }
        let old = self.canvases.remove(&id);
        let known = old.as_ref().map_or((0.0, 0.0), |c| c.size.get());
        let mut painter = Painter::default();
        if known.0 > 0.0 {
            paint(of(known.0, known.1), &mut painter);
        }
        let state = match old {
            Some(old) if old.painter == painter => CanvasState { paint, seen: true, ..old },
            old => CanvasState {
                paint,
                painter,
                size: Cell::new(known),
                rev: old.map_or(0, |o| o.rev) + 1,
                drawn: RefCell::default(),
                seen: true,
            },
        };
        flat.t.kind = 4;
        flat.t.id = id;
        flat.t.rev = state.rev;
        self.canvases.insert(id, state);
    }
}
