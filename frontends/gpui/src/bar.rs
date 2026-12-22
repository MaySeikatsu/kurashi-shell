//! The bar on one edge of one output (`runtime.layout`).

use gpui::{
    AnyElement, Bounds, Context, IntoElement, ParentElement, Pixels, Point, Render, SharedString, Size, Styled,
    Window, div,
    layer_shell::{Anchor, KeyboardInteractivity, Layer},
    point,
    prelude::FluentBuilder,
    px, size,
};
use kurashi_client::{Edge, OutputLayout, layout::Module};

use crate::{
    kit,
    modules::{self, Place},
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

pub fn spec(edge: Edge, out: &OutputLayout, gap: f32) -> Option<Spec> {
    let bar = out.bar(edge)?;
    let floating = bar.draw == "floating";
    let beside = |e: Edge| {
        if floating { out.frame.band.of(e) + gap } else { 0.0 }
    };
    let (start, end) =
        if edge.is_side() { (bar.span.start, bar.span.end) } else { (beside(Edge::Left), beside(Edge::Right)) };
    let mut margin = [0.0; 4];
    let (at, a, b) = match edge {
        Edge::Top => (0, 3, 1),
        Edge::Bottom => (2, 3, 1),
        Edge::Left => (3, 0, 2),
        Edge::Right => (1, 0, 2),
    };
    margin[at] = bar.inset;
    margin[a] = start;
    margin[b] = end;
    // The compositor adds the margin to a zone; the layout's reserve counts from the screen's edge.
    let zone = if bar.holder == "bar" { (bar.reserve - bar.inset).max(0.0) } else { -1.0 };
    let (width, height) = if edge.is_side() { (bar.size, 0.0) } else { (0.0, bar.size) };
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
}

impl Bar {
    pub fn new(edge: Edge, output: SharedString, _: &mut Window, _: &mut Context<Self>) -> Self {
        Bar { base: Base::default(), edge, output }
    }
}

/// Where the bar stands on its output.
pub fn rect(edge: Edge, out: &OutputLayout, gap: f32, whole: Size<Pixels>) -> Bounds<Pixels> {
    let Some(spec) = spec(edge, out, gap) else { return Bounds::default() };
    let [top, right, bottom, left] = spec.margin.map(px);
    let (w, h) = if edge.is_side() {
        (px(spec.width), whole.height - top - bottom)
    } else {
        (whole.width - left - right, px(spec.height))
    };
    let at = match edge {
        Edge::Top | Edge::Left => point(left, top),
        Edge::Bottom => point(left, whole.height - bottom - h),
        Edge::Right => point(whole.width - right - w, top),
    };
    Bounds::new(at, size(w, h))
}

impl Render for Bar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.base.begin(cx);
        let l = &*look;
        let layouts = store::layout(cx);
        let layout = layouts.of(&self.output);
        let Some(bar) = layout.bar(self.edge) else {
            self.base.end(window, cx);
            return div();
        };
        let floating = bar.draw == "floating";
        let radius = if floating { l.r_lg } else { 0.0 };
        let origin = windows::output(&self.output, cx).map_or(Point::default(), |o| {
            rect(self.edge, &layout, layouts.gap, size(px(o.width), px(o.height))).origin
        });
        let at = Place { edge: self.edge, thick: bar.size, origin };
        let view = cx.entity_id();
        let output = self.output.clone();
        let mut ui = Ui { l, m: &mut self.base.m, window, cx: &mut *cx, view, output: &output, tick: None };
        let (ground, see) = ui.ground("bar.bg", l.surface);
        let mut zone = |modules: &[Module]| -> Vec<AnyElement> {
            modules.iter().filter_map(|m| modules::module(m, at, &mut ui)).collect()
        };
        let (start, center, end) = (zone(&bar.zones.start), zone(&bar.zones.center), zone(&bar.zones.end));
        let tick = ui.tick;
        if see {
            self.base.blur(&[(Bounds::new(Point::default(), window.viewport_size()), radius)], window);
        }
        if let Some(ms) = tick {
            self.base.tick(ms, view, cx);
        }
        let side = self.edge.is_side();
        let line = |modules: Vec<AnyElement>| {
            let el = if side { kit::col() } else { kit::row() };
            el.items_center().gap(px(l.t.num("bar.gap", 2.0))).children(modules)
        };
        let pad = px(if floating { l.sm } else { l.xs });
        let stale = store::stale(cx);
        let root = if side { kit::col().py(pad) } else { kit::row().px(pad) }
            .size_full()
            .overflow_hidden()
            .font(l.font.clone())
            .text_color(l.c("bar.fg", l.fg))
            .bg(ground)
            .rounded(px(radius))
            // (the daemon is gone: what stands here is the last it said)
            .when(stale, |el| el.opacity(0.6))
            // The outer zones share what the middle leaves, so the middle stays in the middle.
            .child(line(start).flex_1().min_w_0().min_h_0().overflow_hidden())
            .child(line(center).flex_none())
            .child(line(end).flex_1().min_w_0().min_h_0().overflow_hidden().justify_end());
        self.base.end(window, cx);
        root
    }
}
