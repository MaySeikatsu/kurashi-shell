//! The bar on one edge of one output (`runtime.layout`).

use gpui::{
    Context, IntoElement, ParentElement, Render, SharedString, Styled, Window,
    layer_shell::{Anchor, KeyboardInteractivity, Layer},
    px,
};
use kurashi_client::{Edge, Look as _, layout::OutputLayout};

use crate::{
    blur, kit,
    store::{self, Base},
    windows::Spec,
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
        if floating {
            out.frame.band.of(e) + gap
        } else {
            0.0
        }
    };
    let (start, end) = if edge.is_side() {
        (bar.span.start, bar.span.end)
    } else {
        (beside(Edge::Left), beside(Edge::Right))
    };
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
    let zone = if bar.holder == "bar" {
        (bar.reserve - bar.inset).max(0.0)
    } else {
        -1.0
    };
    let (width, height) = if edge.is_side() {
        (bar.size, 0.0)
    } else {
        (0.0, bar.size)
    };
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
        Bar {
            base: Base::default(),
            edge,
            output,
        }
    }
}

impl Render for Bar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let l = self.base.begin(cx);
        let layout = store::layout(cx).of(&self.output);
        let floating = layout
            .bar(self.edge)
            .is_some_and(|bar| bar.draw == "floating");
        let radius = if floating { l.r_lg } else { 0.0 };
        let clock = store::doc("svc.clock", cx);
        let see = l.blur && l.alpha < 1.0 && blur::available(window);
        if see {
            self.base.blur(
                &[(
                    gpui::Bounds::new(Default::default(), window.viewport_size()),
                    radius,
                )],
                window,
            );
        }
        let ground = l.c("bar.bg", l.surface);
        let root = kit::row()
            .size_full()
            .justify_center()
            .font(l.font.clone())
            .text_color(l.c("bar.fg", l.fg))
            .bg(if see { ground.opacity(l.alpha) } else { ground })
            .rounded(px(radius))
            .child(kit::text(
                format!("{}:{}", clock.text("hh"), clock.text("mm")),
                l.body,
                l.fg,
            ));
        self.base.end(window, cx);
        root
    }
}
