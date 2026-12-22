//! The bar on one edge of one output (`runtime.layout`).

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use el::{
    AnyElement, App, Bounds, Context, Hsla, IntoElement, ParentElement, Pixels, Point, Render, SharedString, Size,
    Styled, Window, canvas, div,
    ink::Wash,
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
    ambient, decor, fit, frame, ink, kit, local,
    look::Look,
    modules::{self, Form, Place},
    reveal::Reveal,
    sidebar::{slid, strip},
    store::{self, Base},
    ui::Ui,
    windows::{self, Spec},
};

pub fn anchor(edge: Edge) -> Anchor {
    match edge {
        Edge::Top => Anchor::Top | Anchor::Left | Anchor::Right,
        Edge::Bottom => Anchor::Bottom | Anchor::Left | Anchor::Right,
        Edge::Left => Anchor::Left | Anchor::Top | Anchor::Bottom,
        Edge::Right => Anchor::Right | Anchor::Top | Anchor::Bottom,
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
    /// Its modules did not fit in full.
    tight: bool,
    ink: ink::Ink,
    /// When the last press fell on its sheet.
    pressed: Option<std::time::Instant>,
}

impl Bar {
    pub fn new(edge: Edge, output: SharedString, _: &mut Window, _: &mut Context<Self>) -> Self {
        Bar {
            base: Base::default(),
            edge,
            output,
            reveal: Reveal::default(),
            input: None,
            tight: true,
            ink: Default::default(),
            pressed: None,
        }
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

impl Bar {
    /// Its paper, dried long ago; a press that opens a card is a drop on it.
    #[allow(clippy::too_many_arguments)]
    fn sheet(
        &mut self,
        size: Size<Pixels>,
        from: Point<Pixels>,
        held: bool,
        ground: Hsla,
        radius: f32,
        l: &Look,
        cx: &App,
    ) -> AnyElement {
        let place = Bounds::new(from, size);
        let whole = Bounds::new(Point::default(), size);
        let long = f32::from(size.width.max(size.height));
        let sheet =
            self.ink.sheet((f32::from(size.width) as i32, f32::from(size.height) as i32), size, 4.0, true, || {
                [0.13, 0.5, 0.88]
                    .map(|part| ink::drop(point(size.width * part, size.height * part), whole, long * 0.14))
                    .to_vec()
            });
        let press = local::of(cx).press.as_ref().filter(|p| held && p.output == self.output && p.edge == self.edge);
        let press = press.filter(|p| self.pressed != Some(p.at));
        if let Some(press) = press {
            self.pressed = Some(press.at);
            ink::fall(&sheet, vec![ink::drop(press.rect.center(), place, 74.0)], ink::still(l));
        }
        // (a thin strip full of words: its ink stays faint)
        ink::ground(sheet, Wash { strong: 0.3, ..ink::wash(ground, radius, l) })
    }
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
        let at = Place { edge, thick, origin: origin - full.origin, form: Form::Full };
        let view = cx.entity_id();
        let mut ui = Ui { l, m: &mut self.base.m, window, cx: &mut *cx, output: &output, tick: None };
        let (ground, see) = ui.ground("bar.bg", l.surface);
        // Crowded, each module comes in both its forms; which of them stands is known once they are measured.
        let form = if self.tight { Form::Loose } else { Form::Full };
        let tight = self.tight;
        let mut zone = |modules: &[Module]| -> Vec<fit::Item> {
            let mut item = |m: &Module| {
                let full = modules::module(m, Place { form, ..at }, &mut ui)?;
                let short = (tight && modules::shortens(&m.id))
                    .then(|| modules::module(m, Place { form: Form::Tight, ..at }, &mut ui))
                    .flatten();
                Some(fit::Item { id: m.id.clone().into(), full, short, elastic: modules::elastic(&m.id) })
            };
            modules.iter().filter_map(&mut item).collect()
        };
        let zones = [zone(&bar.zones.start), zone(&bar.zones.center), zone(&bar.zones.end)];
        let claim = ambient::claim(&mut ui);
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
        let ids = zones.each_ref().map(|z| z.iter().map(|item| item.id.to_string()).collect::<Vec<_>>());
        let gone = Rc::<RefCell<[Vec<usize>; 3]>>::default();
        let crowded = Rc::new(Cell::new(tight));
        let words = store::strings(cx);
        let more = {
            let (look, output) = (look.clone(), output.clone());
            move |zone: usize, n: usize| {
                let over = fit::Over { output: output.clone(), edge, zone, thick, rect: Bounds::default() };
                let name = words.fill("frontend.bar.overflow", &[("n", &n.to_string())]);
                fit::key(over, n, name.into(), at, &look)
            }
        };
        let line = fit::Fit {
            side,
            gap: l.t.num("bar.gap", 2.0),
            zones,
            block: own.then(|| fit::Block { ground: l.c("bar.bg", l.surface), radius: l.r_lg, pad: pad.into() }),
            more: Box::new(more),
            gone: gone.clone(),
            crowded: crowded.clone(),
            placed: Default::default(),
        };
        // What gave way is known once it is laid out; the card that shows it reads it from here.
        let this = cx.weak_entity();
        let tell = canvas(
            move |_, _, cx| {
                if crowded.get() != tight {
                    let (this, tight) = (this.clone(), crowded.get());
                    cx.defer(move |cx| {
                        let _ = this.update(cx, |bar, cx| {
                            bar.tight = tight;
                            cx.notify();
                        });
                    });
                }
                let gone = std::array::from_fn(|z| gone.borrow()[z].iter().map(|i| ids[z][*i].clone()).collect());
                let key = (output.clone(), edge);
                if local::of(cx).gone.get(&key) != Some(&gone) {
                    local::gone(key, gone, cx);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_0();
        let wet = (!own && ink::on())
            .then(|| self.sheet(shown.size, at.origin + shown.origin, held, ground, radius, l, cx));
        let stale = store::stale(cx);
        let (rule, ink) = (l.t.num("chrome.outline", 0.0), l.c("chrome.outline_color", l.line));
        let root = if own {
            div()
        } else if side {
            kit::col().py(pad)
        } else {
            kit::row().px(pad)
        }
        .absolute()
        .left(shown.left())
        .top(shown.top())
        .w(shown.size.width)
        .h(shown.size.height)
        .overflow_hidden()
        .font(l.font.clone())
        .text_color(l.c("bar.fg", l.fg))
        .children(wet)
        .when(!own && !ink::on(), |el| {
            el.bg(decor::ground("bar", ground, see, l))
                .rounded(px(radius))
                .when(rule > 0.0 && floating, |el| el.border(px(rule)).border_color(ink))
                .children(decor::over("bar", radius, false, l))
        })
        // (the daemon is gone: what stands here is the last it said)
        .when(stale, |el| el.opacity(0.6))
        .when_some(claim, |el, claim| {
            let screen = windows::output(&self.output, cx).map(|o| size(px(o.width), px(o.height)));
            let (from, len) = (at.origin + shown.origin, shown.size);
            let inset = if floating { len.width.min(len.height) / 2.0 } else { px(0.0) };
            // Without a bar there is no ground to fill: a line stands in for it.
            if claim.fill && !own {
                el.child(claim.ground(side, len, radius))
            } else if !layout.frame.on || claim.fill {
                el.child(claim.line(edge, len, inset))
            } else if let Some(screen) = screen.filter(|_| frame::docked(&layout, edge)) {
                let (hole, r) = frame::hole(&layout, screen);
                el.child(claim.ring(hole, r, from, screen, Some(Bounds::new(Point::default(), len))))
            } else {
                el
            }
        })
        .child(line)
        .child(tell);
        self.base.end(window, cx);
        div().size_full().child(root)
    }
}
