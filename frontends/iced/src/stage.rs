//! The stage: one card over an output, opened by the daemon's `runtime.ui.panel`. It grows out of the module that was
//! pressed and folds back into it; the window exists only for that long.

use std::{cell::Cell, rc::Rc};

use el::{
    Bounds, Context, FocusHandle, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point,
    Render, SharedString, Size, StatefulInteractiveElement, Styled, Window, div,
    layer_shell::{Anchor, KeyboardInteractivity, Layer},
    point,
    prelude::FluentBuilder,
    px, size,
};
use kurashi_client::{Edge, Look as _, OutputLayout, Role, json};

use crate::{
    bar, cards, decor, ink, keys, local,
    store::{self, Base},
    ui::{Ui, measure},
    windows::{self, Kind, Spec},
};

/// Over the whole output, with all the keys.
pub fn over() -> Spec {
    Spec {
        layer: Layer::Overlay,
        anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
        width: 0.0,
        height: 0.0,
        margin: [0.0; 4],
        // Over the whole output, bars too: a card is placed in the output's coordinates.
        zone: -1.0,
        keys: KeyboardInteractivity::Exclusive,
    }
}

pub fn spec(cx: &mut el::App) -> Spec {
    // (a mod's program that stands over its own card takes the keys while it is the one that is used)
    let shared = open(cx).is_some_and(|o| o.panel.strip_prefix("mod:").is_some_and(crate::mods::hosts));
    Spec { keys: if shared { KeyboardInteractivity::OnDemand } else { KeyboardInteractivity::Exclusive }, ..over() }
}

/// What is open: the panel with the parts that make it another card.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Open {
    pub panel: SharedString,
    pub face: SharedString,
    pub tray: SharedString,
}

impl Open {
    /// The surface the theme's motion knows it as.
    fn surface(&self) -> &'static str {
        match &*self.panel {
            "island" => "island",
            "notifications" => "centre",
            "tray" | "dock" => "menu",
            _ => "panel",
        }
    }
}

pub fn open(cx: &mut el::App) -> Option<Open> {
    let ui = store::doc("runtime.ui", cx);
    let text = |k| SharedString::from(ui.text(k).to_owned());
    let mut open = Open { panel: text("panel"), face: text("face"), tray: text("tray") };
    if open.panel.is_empty() {
        if let Some((_, key)) = &local::of(cx).dock {
            return Some(Open { panel: "dock".into(), face: "".into(), tray: key.clone() });
        }
        if !ui.on("popup") {
            return None;
        }
        open.panel = "popup".into();
    }
    Some(open)
}

/// Closes what is open: the daemon's card, and the dock's menu, which only this frontend knows.
pub fn close(cx: &mut el::App) {
    if local::of(cx).dock.is_some() {
        local::change(cx, |l| l.dock = None);
        windows::reconcile(cx);
    }
    store::act("ui.close", json!({}), cx);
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
    ink: ink::Ink,
    /// How many cards it has shown: each has its own sheet.
    count: u32,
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
            ink: Default::default(),
            count: 0,
        };
        if let Some(open) = open(cx) {
            stage.enter(open, cx);
        }
        stage
    }

    fn enter(&mut self, open: Open, cx: &mut Context<Self>) {
        let layout = store::layout(cx).of(&self.output);
        self.origin = origin(&open, &self.output, &layout, cx);
        if &*open.panel == "tray" {
            crate::menu::load(open.tray.clone(), cx);
        }
        self.open = open;
        self.count += 1;
    }
}

/// The pressed module, else the module the card belongs to; a card of neither stands free.
fn origin(open: &Open, output: &str, layout: &OutputLayout, cx: &mut el::App) -> Origin {
    if let Some(press) = local::recent(cx).filter(|p| p.output == output) {
        return Origin { rect: press.rect, edge: Some(press.edge) };
    }
    let Some(out) = windows::output(output, cx) else {
        return Origin { rect: Bounds::default(), edge: None };
    };
    let whole = size(px(out.width), px(out.height));
    // A press on the desktop's own menu, or a card with no module.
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
        "tray" => match open.tray.split_once(':') {
            Some(("module", of)) => id == of,
            Some(_) => false,
            None => id == "tray" && !open.tray.starts_with("desktop"),
        },
        "notifications" => id == "island",
        "dock" => false,
        panel => panel
            .strip_prefix("mod:")
            .is_some_and(|p| id.starts_with(&format!("mod:{}", p.split(':').next().unwrap_or(p)))),
    };
    if let Some(edge) = open.tray.strip_prefix("bar:").and_then(|b| Edge::parse(b.rsplit('/').next()?)) {
        let bar = bar::rect(edge, layout, &store::layout(cx), whole);
        return Origin {
            rect: Bounds::centered_at(bar.center(), size(px(40.0), px(40.0)).min(&bar.size)),
            edge: Some(edge),
        };
    }
    for edge in Edge::ALL {
        let Some(at) = bar::stands(edge, layout) else { continue };
        let zones = [(&at.zones.start, 0.08), (&at.zones.center, 0.5), (&at.zones.end, 0.94)];
        let Some((_, part)) = zones.iter().find(|(zone, _)| zone.iter().any(|m| own(&m.id))) else { continue };
        let bar = bar::rect(edge, layout, &store::layout(cx), whole);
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
        // A menu at the pointer: a corner of it is there, turned to where there is room.
        Some(edge) if origin.rect.size == Size::default() => {
            let left = c.x + body.width + gap > whole.width;
            point(
                hold(if left { c.x - body.width } else { c.x }, body.width, whole.width),
                hold(if edge == Edge::Bottom { c.y - body.height } else { c.y }, body.height, whole.height),
            )
        }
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
        let layouts = store::layout(cx);
        let gap = layouts.gap;
        let whole = window.viewport_size();
        // Open, it takes every press beside the bars (one outside the card closes it); closing, none.
        let input = if closing { vec![Bounds::default()] } else { vec![bar::free(&layout, &layouts, whole)] };
        if input != self.input {
            window.set_input_region(Some(&input));
            self.input = input;
        }

        let known = f32::from(self.body.get().height) > 0.0;
        let to = if closing || !known { 0.0 } else { 1.0 };
        let form = l.t.form(self.open.surface(), !closing).to_owned();
        let p = self.base.m.enter("stage", 0.0, to, Role::Auto);
        let seen = self.base.m.enter("stage-fade", 0.0, to, Role::Effects).clamp(0.0, 1.0);
        if closing && p <= 0.01 && self.base.m.still("stage") {
            windows::gone(Kind::Stage, self.output.clone(), cx);
        }

        let view = cx.entity_id();
        let output = self.output.clone();
        let mut ui = Ui { l, m: &mut self.base.m, window, cx: &mut *cx, output: &output, tick: None };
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
        let from = if self.origin.edge.is_some() { self.origin.rect.center() } else { full.center() };
        let wet = ink::on().then(|| {
            let sheet =
                known.then(|| self.ink.sheet(self.count, full.size, 4.0, ink::still(l), || ink::card(from, full)));
            let ink = ink::wash(ground, corner, l);
            sheet.map(|sheet| ink::ground(sheet, el::ink::Wash { front: ink::front(from, full, p, l), ..ink }))
        });
        // (a card of ink does not grow: its front runs over it, and the words come once it has passed)
        let (rect, see) = if wet.is_some() { (full, false) } else { (rect, see) };
        let through = if wet.is_some() && !ink::still(l) { ((p - 0.35) / 0.5).clamp(0.0, 1.0) } else { 1.0 };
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
                        close(cx);
                    }
                }
                _ => keys::tab(e, window, cx),
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| close(cx))
            .on_mouse_down(MouseButton::Right, |_, _, cx| close(cx))
            .child(
                {
                    let place =
                        div().absolute().left(rect.left()).top(rect.top()).w(rect.size.width).h(rect.size.height);
                    match wet {
                        Some(sheet) => place.when(ink::still(l), |el| el.opacity(seen)).children(sheet),
                        None => decor::surface(place, "frame", ground, see, corner, l)
                            .opacity(seen)
                            .children(decor::over("frame", corner, false, l)),
                    }
                }
                .id("card")
                .overflow_hidden()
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
                        .when(through < 1.0, |el| el.opacity(through))
                        .p(px(pad))
                        .child(div().relative().w_full().child(card.body).child(measure(self.body.clone()))),
                ),
            )
    }
}
