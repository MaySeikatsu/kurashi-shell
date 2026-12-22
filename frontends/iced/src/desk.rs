//! Cards on the desktop, under every window (`desktop.*`): the clock, the month, what plays, and the mods' own.

use std::{cell::RefCell, rc::Rc, time::Instant};

use el::{
    AnyElement, App, Bounds, Context, IntoElement, MouseButton, ParentElement, Pixels, Render, SharedString,
    Styled, Window, canvas,
    catch::{self, Catch},
    div,
    layer_shell::{Anchor, KeyboardInteractivity, Layer},
    px,
};
use futures::{StreamExt, channel::mpsc};
use kurashi_client::{Edge, Look as _, Value, json};

use crate::{
    cards, decor, kit, local, mods,
    store::{self, Base},
    ui::{Ui, setting_on},
    windows::Spec,
};

/// The desktop's own right click. The wallpaper is another program's surface, so an empty one of ours lies over it and
/// under everything else.
pub fn catch(cx: &mut App) -> Option<Catch> {
    let (tell, mut heard) = mpsc::unbounded();
    let catch = Catch::new("kurashi-desk-catch", move |press| {
        let _ = tell.unbounded_send(press);
    });
    if catch.is_none() {
        log::info!("the compositor lacks a protocol for it: the desktop has no menu of its own");
    }
    cx.spawn(async move |cx| {
        while let Some(press) = heard.next().await {
            cx.update(|cx| pressed(press, cx));
        }
    })
    .detach();
    catch
}

fn pressed(press: catch::Press, cx: &mut App) {
    if press.button != MouseButton::Right {
        return;
    }
    // The card's corner is at the pointer; below the middle it stands over it.
    let low = press.at.y > press.size.height / 2.0;
    let id = format!("desktop:{}", press.output);
    let press = local::Press {
        output: press.output.into(),
        edge: if low { Edge::Bottom } else { Edge::Top },
        rect: Bounds::new(press.at, Default::default()),
        at: Instant::now(),
    };
    local::note(press, cx);
    store::act("tray.menu.open", json!({ "id": id }), cx);
}

const CARD: f32 = 300.0;
const SIDE: f32 = 32.0;

/// The cards of a side, those that are shown.
fn list(side: Edge, output: &str, cx: &mut App) -> Vec<String> {
    let on = |key: &str, cx: &mut App| setting_on(&format!("desktop.{key}"), output, cx).as_bool();
    if on("enabled", cx) != Some(true) {
        return Vec::new();
    }
    let hidden = setting_on("desktop.hidden", output, cx);
    let hidden = |id: &str| hidden.as_array().is_some_and(|h| h.iter().any(|v| v == id));
    let list = setting_on(&format!("desktop.{}", side.name()), output, cx);
    let list = list.as_array().into_iter().flatten().filter_map(Value::as_str);
    list.filter(|id| !hidden(id))
        .filter(|id| id.starts_with("mod:") || on(id, cx) != Some(false))
        .map(str::to_owned)
        .collect()
}

pub fn spec(side: Edge, output: &str, cx: &mut App) -> Option<Spec> {
    if list(side, output, cx).is_empty() {
        return None;
    }
    let to = if side == Edge::Left { Anchor::Left } else { Anchor::Right };
    Some(Spec {
        layer: Layer::Bottom,
        anchor: to | Anchor::Top | Anchor::Bottom,
        width: CARD + 2.0 * SIDE,
        height: 0.0,
        margin: [0.0; 4],
        // Beside the bars, not under them.
        zone: 0.0,
        keys: KeyboardInteractivity::None,
    })
}

pub struct Desk {
    side: Edge,
    output: SharedString,
    base: Base,
    places: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    input: Vec<Bounds<Pixels>>,
}

impl Desk {
    pub fn new(side: Edge, output: SharedString, _: &mut Window, _: &mut Context<Self>) -> Self {
        Desk { side, output, base: Base::default(), places: Rc::default(), input: vec![Bounds::default()] }
    }
}

fn body(id: &str, ui: &mut Ui) -> Option<AnyElement> {
    match id {
        "clock" => Some(clock(ui)),
        "calendar" => Some(cards::calendar(ui)),
        // Nothing plays: no card, as nothing stands in the bar.
        "media" => ui.doc("svc.media").on("available").then(|| cards::media(ui)),
        _ => mods::desk(id.strip_prefix("mod:")?, ui),
    }
}

fn clock(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = ui.doc("svc.clock");
    let part = |k: &str| if d.has(k) { d.text(k).to_owned() } else { "--".into() };
    kit::col()
        .child(kit::text(format!("{}:{}", part("hh"), part("mm")), l.display * 2.0, l.fg).font_weight(l.bold()))
        .child(kit::text(d.text("weekday").to_owned(), l.title, l.fg))
        .child(kit::text(d.text("date").to_owned(), l.body, l.dim))
        .into_any_element()
}

impl Render for Desk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.base.begin(cx);
        let l = &*look;
        let output = self.output.clone();
        let view = cx.entity_id();
        let list = list(self.side, &output, cx);
        let mut ui = Ui { l, m: &mut self.base.m, window, cx: &mut *cx, output: &output, tick: None };
        let (ground, see) = ui.ground("card.bg", l.surface);
        let radius = l.t.num("radius.widget", l.r_lg);
        let bodies: Vec<AnyElement> = list.iter().filter_map(|id| body(id, &mut ui)).collect();
        let tick = ui.tick;
        let known = self.places.borrow().clone();
        // Presses beside the cards are the desktop's.
        let input = if known.is_empty() { vec![Bounds::default()] } else { known.clone() };
        if input != self.input {
            window.set_input_region(Some(&input));
            self.input = input;
        }
        if see {
            let shapes: Vec<_> = known.iter().map(|b| (*b, radius)).collect();
            self.base.blur(&shapes, window);
        }
        if let Some(ms) = tick {
            self.base.tick(ms, view, cx);
        }
        self.base.end(window, cx);
        let n = bodies.len();
        let cards = bodies.into_iter().enumerate().map(|(i, body)| {
            let places = self.places.clone();
            decor::surface(kit::col().relative().w(px(CARD)).p(px(l.lg)), "frame", ground, see, radius, l)
                .children(decor::over("frame", radius, false, l))
                .child(body)
                .child(
                    canvas(
                        move |b, window, _| {
                            let mut places = places.borrow_mut();
                            places.truncate(n);
                            places.resize(n.max(i + 1), Bounds::default());
                            if places[i] != b {
                                places[i] = b;
                                window.request_animation_frame();
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
        });
        div()
            .size_full()
            .overflow_hidden()
            .font(l.font.clone())
            .text_color(l.fg)
            .flex()
            .flex_col()
            .items_center()
            .gap(px(l.lg))
            .pt(px(28.0))
            .children(cards)
    }
}
