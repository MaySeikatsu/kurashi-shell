//! The stage: one card over an output, opened by the daemon's `runtime.ui.panel`. It grows out of the module that was
//! pressed and folds back into it; the window exists only for that long.

use std::{cell::Cell, rc::Rc};

use gpui::{
    Bounds, Context, FocusHandle, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point,
    Render, SharedString, Size, StatefulInteractiveElement, Styled, Window, div,
    layer_shell::{Anchor, KeyboardInteractivity, Layer},
    point,
    prelude::FluentBuilder,
    px, size,
};
use kurashi_client::{Edge, Look as _, OutputLayout, Role, json};

use crate::{
    bar, cards, keys, local,
    store::{self, Base},
    ui::{Ui, measure},
    windows::{self, Kind, Spec},
};

pub fn spec() -> Spec {
    Spec {
        layer: Layer::Overlay,
        anchor: Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
        width: 0.0,
        height: 0.0,
        margin: [0.0; 4],
        // Over the whole output, bars too: a card is placed in the output's coordinates.
        zone: -1.0,
        keys: KeyboardInteractivity::Exclusive,
    }
}

/// What is open: the panel with the parts that make it another card.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Open {
    pub panel: SharedString,
    pub face: SharedString,
    pub tray: SharedString,
}

pub fn open(cx: &mut gpui::App) -> Option<Open> {
    let ui = store::doc("runtime.ui", cx);
    let text = |k| SharedString::from(ui.text(k).to_owned());
    let mut open = Open { panel: text("panel"), face: text("face"), tray: text("tray") };
    if open.panel.is_empty() {
        if !ui.on("popup") {
            return None;
        }
        open.panel = "popup".into();
    }
    Some(open)
}

/// Where the card comes from, and which edge it hangs from.
#[derive(Clone, Copy)]
struct Origin {
    rect: Bounds<Pixels>,
    edge: Option<Edge>,
}

pub struct Stage {
    output: SharedString,
    base: Base,
    focus: FocusHandle,
    open: Open,
    origin: Origin,
    body: Rc<Cell<Size<Pixels>>>,
    input: Vec<Bounds<Pixels>>,
}

impl Stage {
    pub fn new(output: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut stage = Stage {
            output,
            base: Base::default(),
            focus,
            open: Open::default(),
            origin: Origin { rect: Bounds::default(), edge: None },
            body: Rc::default(),
            input: Vec::new(),
        };
        if let Some(open) = open(cx) {
            stage.enter(open, cx);
        }
        stage
    }

    fn enter(&mut self, open: Open, cx: &mut Context<Self>) {
        let layout = store::layout(cx).of(&self.output);
        self.origin = origin(&open, &self.output, &layout, cx);
        self.open = open;
    }
}

/// The pressed module, else the module the card belongs to; a card of neither stands free.
fn origin(open: &Open, output: &str, layout: &OutputLayout, cx: &mut gpui::App) -> Origin {
    if let Some(press) = local::recent(cx).filter(|p| p.output == output) {
        return Origin { rect: press.rect, edge: Some(press.edge) };
    }
    let Some(out) = windows::output(output, cx) else {
        return Origin { rect: Bounds::default(), edge: None };
    };
    let whole = size(px(out.width), px(out.height));
    let centre = Origin {
        rect: Bounds::centered_at(point(whole.width / 2.0, whole.height / 2.0), Size::default()),
        edge: None,
    };
    if &*open.panel == "session" || &*open.panel == "popup" {
        return centre;
    }
    // Opened without a press: by a key, or a command. It hangs where its own module stands.
    let own = |id: &str| match &*open.panel {
        "island" => id == "island",
        "quick" => id == "quick",
        "tray" => id == "tray" || open.tray.strip_prefix("module:") == Some(id),
        "notifications" => id == "island",
        panel => panel
            .strip_prefix("mod:")
            .is_some_and(|p| id.starts_with(&format!("mod:{}", p.split(':').next().unwrap_or(p)))),
    };
    for edge in Edge::ALL {
        let Some(at) = layout.bar(edge) else { continue };
        let zones = [(&at.zones.start, 0.08), (&at.zones.center, 0.5), (&at.zones.end, 0.94)];
        let Some((_, part)) = zones.iter().find(|(zone, _)| zone.iter().any(|m| own(&m.id))) else { continue };
        let bar = bar::rect(edge, layout, store::layout(cx).gap, whole);
        let at = if edge.is_side() {
            point(bar.center().x, bar.top() + bar.size.height * *part)
        } else {
            point(bar.left() + bar.size.width * *part, bar.center().y)
        };
        return Origin {
            rect: Bounds::centered_at(at, size(px(40.0), bar.size.height.min(px(40.0)))),
            edge: Some(edge),
        };
    }
    centre
}

/// The card's place: along its bar under the module, held inside the output.
fn place(origin: &Origin, body: Size<Pixels>, whole: Size<Pixels>, gap: Pixels) -> Bounds<Pixels> {
    let hold = |v: Pixels, len: Pixels, all: Pixels| v.min(all - len - gap).max(gap);
    let c = origin.rect.center();
    let at: Point<Pixels> = match origin.edge {
        None => point((whole.width - body.width) / 2.0, (whole.height - body.height) / 2.0),
        Some(Edge::Top) => point(hold(c.x - body.width / 2.0, body.width, whole.width), origin.rect.bottom() + gap),
        Some(Edge::Bottom) => {
            point(hold(c.x - body.width / 2.0, body.width, whole.width), origin.rect.top() - gap - body.height)
        }
        Some(Edge::Left) => {
            point(origin.rect.right() + gap, hold(c.y - body.height / 2.0, body.height, whole.height))
        }
        Some(Edge::Right) => {
            point(origin.rect.left() - gap - body.width, hold(c.y - body.height / 2.0, body.height, whole.height))
        }
    };
    Bounds::new(at, body)
}

fn between(a: Bounds<Pixels>, b: Bounds<Pixels>, t: f32) -> Bounds<Pixels> {
    let mix = |a: Pixels, b: Pixels| a + (b - a) * t;
    Bounds::new(
        point(mix(a.origin.x, b.origin.x), mix(a.origin.y, b.origin.y)),
        size(mix(a.size.width, b.size.width).max(px(0.0)), mix(a.size.height, b.size.height).max(px(0.0))),
    )
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.base.begin(cx);
        let l = &*look;
        let mine = windows::stage_on(cx).as_ref() == Some(&self.output);
        let now = open(cx).filter(|_| mine);
        let closing = now.is_none();
        if let Some(open) = now
            && open != self.open
        {
            self.enter(open, cx);
        }
        let layout = store::layout(cx).of(&self.output);
        let gap = store::layout(cx).gap;
        let whole = window.viewport_size();
        // Open, it takes every press beside the bars (one outside the card closes it); closing, none.
        let input = if closing {
            vec![Bounds::default()]
        } else {
            let mut free = Bounds::new(Point::default(), whole);
            for edge in Edge::ALL {
                if layout.bar(edge).is_none() {
                    continue;
                }
                let bar = bar::rect(edge, &layout, gap, whole);
                let (mut a, mut b) = (free.origin, free.bottom_right());
                match edge {
                    Edge::Top => a.y = a.y.max(bar.bottom()),
                    Edge::Bottom => b.y = b.y.min(bar.top()),
                    Edge::Left => a.x = a.x.max(bar.right()),
                    Edge::Right => b.x = b.x.min(bar.left()),
                }
                free = Bounds::from_corners(a, b);
            }
            vec![free]
        };
        if input != self.input {
            window.set_input_region(Some(&input));
            self.input = input;
        }

        let known = f32::from(self.body.get().height) > 0.0;
        let to = if closing || !known { 0.0 } else { 1.0 };
        let form = l.t.form("popup", !closing).to_owned();
        let p = self.base.m.enter("stage", 0.0, to, Role::Auto);
        let seen = self.base.m.enter("stage-fade", 0.0, to, Role::Effects).clamp(0.0, 1.0);
        if closing && p <= 0.01 && self.base.m.still("stage") {
            windows::gone(Kind::Stage, self.output.clone(), cx);
        }

        let view = cx.entity_id();
        let output = self.output.clone();
        let mut ui = Ui { l, m: &mut self.base.m, window, cx: &mut *cx, view, output: &output, tick: None };
        let card = cards::card(&self.open, &mut ui);
        let tick = ui.tick;
        let (ground, see) = ui.ground("popup.bg", l.surface);
        let most = f32::from(whole.height) - 2.0 * gap - 60.0;
        let pad = l.lg;
        let width = card.width.min(f32::from(whole.width) - 2.0 * gap);
        // The body's own height; the frame around it follows on the spring when a page changes.
        let measured = self.body.get();
        let tall = (f32::from(measured.height) + 2.0 * pad).min(most);
        let (tall, wide) = if known {
            (self.base.m.to("stage-h", tall, Role::Auto), self.base.m.to("stage-w", width, Role::Auto))
        } else {
            (tall, width)
        };
        let full = place(&self.origin, size(px(wide), px(tall)), whole, px(gap));
        let radius = l.t.num("popup.radius", l.r_lg);
        let (rect, corner) = match form.as_str() {
            "none" | "fade" => (full, radius),
            "slide" => {
                let d = px(28.0 * (1.0 - p));
                let by = match self.origin.edge {
                    Some(Edge::Top) => point(px(0.0), -d),
                    Some(Edge::Left) => point(-d, px(0.0)),
                    Some(Edge::Right) => point(d, px(0.0)),
                    _ => point(px(0.0), d),
                };
                (Bounds::new(full.origin + by, full.size), radius)
            }
            // The others open as a shape that grows from where it was pressed.
            _ => {
                let from = if self.origin.edge.is_some() {
                    self.origin.rect
                } else {
                    Bounds::centered_at(full.center(), size(full.size.width * 0.9, full.size.height * 0.9))
                };
                (between(from, full, p), radius)
            }
        };
        if see {
            let shapes = [(rect, corner)];
            self.base.blur(if seen > 0.4 { &shapes } else { &[] }, window);
        }
        if let Some(ms) = tick {
            self.base.tick(ms, view, cx);
        }
        self.base.end(window, cx);

        div()
            .id("stage")
            .size_full()
            .font(l.font.clone())
            .text_color(l.fg)
            .track_focus(&self.focus)
            .key_context("Stage")
            .on_key_down(|e, window, cx| match e.keystroke.key.as_str() {
                "escape" => {
                    if !cards::back(cx) {
                        store::act("ui.close", json!({}), cx);
                    }
                }
                _ => keys::tab(e, window, cx),
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| store::act("ui.close", json!({}), cx))
            .on_mouse_down(MouseButton::Right, |_, _, cx| store::act("ui.close", json!({}), cx))
            .child(
                div()
                    .id("card")
                    .absolute()
                    .left(rect.left())
                    .top(rect.top())
                    .w(rect.size.width)
                    .h(rect.size.height)
                    .overflow_hidden()
                    .rounded(px(corner))
                    .bg(ground)
                    .border_1()
                    .border_color(l.c("popup.border", l.line))
                    .when(!see, |el| el.shadow(l.shadow()))
                    .opacity(seen)
                    // (a press inside is the card's)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .id("card-scroll")
                            .absolute()
                            .left((rect.size.width - px(wide)) / 2.0)
                            .top_0()
                            .w(px(wide))
                            .h(px(tall.max(0.0)))
                            .overflow_y_scroll()
                            .p(px(pad))
                            .child(div().relative().w_full().child(card.body).child(measure(self.body.clone()))),
                    ),
            )
    }
}
