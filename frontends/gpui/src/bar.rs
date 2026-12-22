//! The bar on one edge of one output (`runtime.layout`).

use gpui::{
    AnyElement, Bounds, Context, Div, IntoElement, ParentElement, Pixels, Point, Render, SharedString, Size,
    Styled, Window, div,
    layer_shell::{Anchor, KeyboardInteractivity, Layer},
    point,
    prelude::FluentBuilder,
    px, size,
};
use kurashi_client::{
    Edge, Layout, OutputLayout, Role,
    layout::{EdgeLayout, Module},
};

use crate::{
    decor, kit,
    modules::{self, Place},
    reveal::Reveal,
    sidebar::{slid, strip},
    store::{self, Base},
    ui::Ui,
    windows::{self, Spec},
};

pub fn anchor(edge: Edge) -> Anchor {
    match edge {
        Edge::Top => Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
        Edge::Bottom => Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
        Edge::Left => Anchor::LEFT | Anchor::TOP | Anchor::BOTTOM,
        Edge::Right => Anchor::RIGHT | Anchor::TOP | Anchor::BOTTOM,
    }
}

/// What stands on an edge: a bar, or modules without one.
pub fn stands(edge: Edge, out: &OutputLayout) -> Option<&EdgeLayout> {
    out.edge(edge).filter(|e| e.bar || !e.zones.is_empty())
}

fn thick(bar: &EdgeLayout, all: &Layout) -> f32 {
    if bar.size > 0.0 { bar.size } else { all.bar_size }
}

/// One that comes and goes has a window that reaches to the screen's edge, where the pointer is felt.
fn reach(bar: &EdgeLayout) -> f32 {
    if bar.visibility == "always" { 0.0 } else { bar.inset }
}

fn ends(edge: Edge, bar: &EdgeLayout, out: &OutputLayout, gap: f32) -> (f32, f32) {
    let beside = |e: Edge| if bar.draw == "floating" { out.frame.band.of(e) + gap } else { 0.0 };
    if edge.is_side() { (bar.span.start, bar.span.end) } else { (beside(Edge::Left), beside(Edge::Right)) }
}

pub fn spec(edge: Edge, out: &OutputLayout, all: &Layout) -> Option<Spec> {
    let bar = stands(edge, out)?;
    let (start, end) = ends(edge, bar, out, all.gap);
    let mut margin = [0.0; 4];
    let (at, a, b) = match edge {
        Edge::Top => (0, 3, 1),
        Edge::Bottom => (2, 3, 1),
        Edge::Left => (3, 0, 2),
        Edge::Right => (1, 0, 2),
    };
    margin[at] = bar.inset - reach(bar);
    margin[a] = start;
    margin[b] = end;
    // The compositor adds the margin to a zone; the layout's reserve counts from the screen's edge.
    let zone = if bar.holder == "bar" { (bar.reserve - margin[at]).max(0.0) } else { -1.0 };
    let across = thick(bar, all) + reach(bar);
    let (width, height) = if edge.is_side() { (across, 0.0) } else { (0.0, across) };
    Some(Spec {
        layer: Layer::Top,
        anchor: anchor(edge),
        width,
        height,
        margin,
        zone,
        keys: KeyboardInteractivity::None,
    })
}

pub struct Bar {
    base: Base,
    edge: Edge,
    output: SharedString,
    reveal: Reveal,
    input: Option<Vec<Bounds<Pixels>>>,
}

impl Bar {
    pub fn new(edge: Edge, output: SharedString, _: &mut Window, _: &mut Context<Self>) -> Self {
        Bar { base: Base::default(), edge, output, reveal: Reveal::default(), input: None }
    }
}

/// Where the bar stands on its output.
pub fn rect(edge: Edge, out: &OutputLayout, all: &Layout, whole: Size<Pixels>) -> Bounds<Pixels> {
    let Some(bar) = stands(edge, out) else { return Bounds::default() };
    let (start, end) = ends(edge, bar, out, all.gap);
    let (inset, start, end, thick) = (px(bar.inset), px(start), px(end), px(thick(bar, all)));
    let (w, h) =
        if edge.is_side() { (thick, whole.height - start - end) } else { (whole.width - start - end, thick) };
    let at = match edge {
        Edge::Top => point(start, inset),
        Edge::Left => point(inset, start),
        Edge::Bottom => point(start, whole.height - inset - h),
        Edge::Right => point(whole.width - inset - w, start),
    };
    Bounds::new(at, size(w, h))
}

/// The output without what its bars cover.
pub fn free(out: &OutputLayout, all: &Layout, whole: Size<Pixels>) -> Bounds<Pixels> {
    let mut free = Bounds::new(Point::default(), whole);
    for edge in Edge::ALL {
        if stands(edge, out).is_none() {
            continue;
        }
        let bar = rect(edge, out, all, whole);
        let (mut a, mut b) = (free.origin, free.bottom_right());
        match edge {
            Edge::Top => a.y = a.y.max(bar.bottom()),
            Edge::Bottom => b.y = b.y.min(bar.top()),
            Edge::Left => a.x = a.x.max(bar.right()),
            Edge::Right => b.x = b.x.min(bar.left()),
        }
        free = Bounds::from_corners(a, b);
    }
    free
}

impl Render for Bar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.base.begin(cx);
        let l = &*look;
        let layouts = store::layout(cx);
        let layout = layouts.of(&self.output);
        let edge = self.edge;
        let Some(bar) = stands(edge, &layout) else {
            self.base.end(window, cx);
            return div();
        };
        let whole = window.viewport_size();
        let output = self.output.clone();
        // A card that hangs from it keeps it out, and so does a key.
        let held =
            windows::stage_on(cx).as_ref() == Some(&output) && crate::local::press_edge(&output, cx) == Some(edge);
        let targets = if bar.bar {
            vec![format!("bar:{}", edge.name())]
        } else {
            ["start", "center", "end"].map(|z| format!("module:{}:{z}", edge.name())).to_vec()
        };
        let asked = targets.iter().any(|t| crate::reveal::asked(t, &output, cx));
        let up = self.reveal.shown(&bar.visibility, &targets[0], &output, window, cx, |v| &mut v.reveal)
            || held
            || asked;
        let p = self.base.m.enter("out", up as u8 as f32, up as u8 as f32, Role::Auto);
        let hidden = !up && self.base.m.still("out");
        let out = reach(bar);
        let full = match edge {
            Edge::Top => Bounds::new(point(px(0.0), px(out)), size(whole.width, whole.height - px(out))),
            Edge::Left => Bounds::new(point(px(out), px(0.0)), size(whole.width - px(out), whole.height)),
            Edge::Bottom => Bounds::new(Point::default(), size(whole.width, whole.height - px(out))),
            Edge::Right => Bounds::new(Point::default(), size(whole.width - px(out), whole.height)),
        };
        if bar.visibility != "always" {
            let input = Some(vec![if up { Bounds::new(Point::default(), whole) } else { strip(edge, whole) }]);
            if input != self.input {
                window.set_input_region(input.as_deref());
                self.input = input;
            }
        }
        if hidden {
            self.base.blur(&[], window);
            self.base.end(window, cx);
            return div();
        }
        let floating = bar.draw == "floating" || !bar.bar;
        let radius = if floating { l.r_lg } else { 0.0 };
        let origin = windows::output(&self.output, cx)
            .map_or(Point::default(), |o| rect(edge, &layout, &layouts, size(px(o.width), px(o.height))).origin);
        let thick = thick(bar, &layouts);
        let at = Place { edge, thick, origin: origin - full.origin };
        let view = cx.entity_id();
        let mut ui = Ui { l, m: &mut self.base.m, window, cx: &mut *cx, view, output: &output, tick: None };
        let (ground, see) = ui.ground("bar.bg", l.surface);
        let mut zone = |modules: &[Module]| -> Vec<AnyElement> {
            modules.iter().filter_map(|m| modules::module(m, at, &mut ui)).collect()
        };
        let (start, center, end) = (zone(&bar.zones.start), zone(&bar.zones.center), zone(&bar.zones.end));
        let tick = ui.tick;
        let shown = slid(edge, full, p, whole);
        if see && bar.bar {
            self.base.blur(&[(shown, radius)], window);
        }
        if let Some(ms) = tick {
            self.base.tick(ms, view, cx);
        }
        let side = edge.is_side();
        // (one that runs into the corners keeps out of their round)
        let round = if side { 0.0 } else { layout.frame.screen_radius * 0.4 };
        let pad = px(if floating { l.sm } else { l.xs.max(round) });
        // Without a bar each zone is a ground of its own.
        let own = !bar.bar;
        let line = |modules: Vec<AnyElement>| {
            let el = if side { kit::col() } else { kit::row() };
            el.items_center()
                .gap(px(l.t.num("bar.gap", 2.0)))
                .when(own && !modules.is_empty(), |el| {
                    el.bg(l.c("bar.bg", l.surface))
                        .rounded(px(l.r_lg))
                        .map(|el| if side { el.py(pad) } else { el.px(pad) })
                })
                .children(modules)
        };
        let stale = store::stale(cx);
        let (rule, ink) = (l.t.num("chrome.outline", 0.0), l.c("chrome.outline_color", l.line));
        let cell = |el: Div| kit::row().flex_1().min_w_0().min_h_0().overflow_hidden().child(el);
        let root = if side { kit::col().py(pad) } else { kit::row().px(pad) }
            .absolute()
            .left(shown.left())
            .top(shown.top())
            .w(shown.size.width)
            .h(shown.size.height)
            .overflow_hidden()
            .font(l.font.clone())
            .text_color(l.c("bar.fg", l.fg))
            .when(!own, |el| {
                el.bg(decor::ground("bar", ground, see, l))
                    .rounded(px(radius))
                    .when(rule > 0.0 && floating, |el| el.border(px(rule)).border_color(ink))
                    .children(decor::over("bar", radius, false, l))
            })
            // (the daemon is gone: what stands here is the last it said)
            .when(stale, |el| el.opacity(0.6))
            // The outer zones share what the middle leaves, so the middle stays in the middle.
            .child(cell(line(start)).map(|el| if side { el.flex_col() } else { el }))
            .child(line(center).flex_none())
            .child(cell(line(end)).justify_end().map(|el| if side { el.flex_col() } else { el }));
        self.base.end(window, cx);
        div().size_full().child(root)
    }
}
