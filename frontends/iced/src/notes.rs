//! Notifications: the card one is drawn as, and the toasts.

use std::{cell::Cell, collections::HashMap, rc::Rc};

use el::{
    AnyElement, App, Bounds, Context, Hsla, InteractiveElement, IntoElement, ParentElement, Pixels, Point, Render,
    Role as A11y, SharedString, StatefulInteractiveElement, Styled, Window, div,
    ink::{Drop, Wash},
    layer_shell::{Anchor, KeyboardInteractivity, Layer},
    point,
    prelude::FluentBuilder,
    px,
};
use kurashi_client::{Look as _, OutputLayout, Role, Value, json};

use crate::{
    icons::icon,
    ink, kit,
    look::Look,
    store::{self, Base},
    ui::{self, Ui, act, app_icon, plain},
    windows::{self, Kind, Spec},
};

const WIDTH: f32 = 380.0;
const HEIGHT: f32 = 560.0;
const MOST: usize = 3;

/// One notification. `solid`: on a surface of its own (a toast), not inside a card.
pub fn note(item: &Value, solid: bool, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let id = item.int("id");
    let critical = item.text("urgency") == "critical";
    let app = item.text("app_name");
    let app = if app.is_empty() { ui.tr("island.notifications.app.unknown") } else { app.to_owned().into() };
    let time = item.maybe("time").map(ui::hhmm).unwrap_or_default();
    let dismiss = ui.tr("frontend.notification.dismiss");
    let body = plain(item.text("body"));
    let image = item.text("image");
    let lead = ui::picture(image, 36.0, l.r_sm).unwrap_or_else(|| app_icon(item.text("app_icon"), &app, 32.0, l));
    let default = item.list("actions").iter().any(|a| a.text("key") == "default");
    let head = kit::row()
        .gap(px(l.xs))
        .child(kit::text(app.clone(), l.caption, l.dim).flex_1())
        .child(kit::text(time, l.caption, l.dim).flex_none())
        .child(
            kit::icon_button(("note-x", id as usize), "close", dismiss, 22.0, false, l)
                .on_click(act("notify.dismiss", json!({ "id": id }))),
        );
    let actions: Vec<AnyElement> = item
        .list("actions")
        .iter()
        .filter(|a| a.text("key") != "default")
        .take(3)
        .map(|a| {
            let key = a.text("key").to_owned();
            kit::button(SharedString::from(format!("note-{id}-{key}")), a.text("label").to_owned(), false, l)
                .h(px(28.0))
                .on_click(act("notify.invoke", json!({ "id": id, "key": key })))
                .into_any_element()
        })
        .collect();
    let base = if solid { l.surface.opacity(0.0) } else { l.c("notification.bg", l.low) };
    div()
        .id(("note", id as usize))
        .role(A11y::Alert)
        .aria_label(SharedString::from(format!("{app}: {}", item.text("summary"))))
        .w_full()
        .flex()
        .gap(px(l.md))
        .p(px(l.md))
        .rounded(px(l.r_md))
        .bg(base)
        .when(critical, |el| el.border_1().border_color(l.error))
        .child(lead)
        .child(
            kit::col()
                .flex_1()
                .min_w_0()
                .gap(px(2.0))
                .child(head)
                .child(kit::text(item.text("summary").to_owned(), l.body, l.fg).font_weight(l.bold()))
                .when(!body.is_empty(), |el| el.child(kit::para(body, l.label, l.dim, if solid { 3 } else { 6 })))
                .when(!actions.is_empty(), |el| el.child(kit::row().pt(px(l.xs)).gap(px(l.xs)).children(actions))),
        )
        .when(default, |el| {
            el.cursor_pointer().on_click(act("notify.invoke", json!({ "id": id, "key": "default" })))
        })
        .into_any_element()
}

/// The toasts that should be up, newest first: none while a surface that lists them, or another card, is open.
pub fn wanted(cx: &mut App) -> Vec<Value> {
    let ui = store::doc("runtime.ui", cx);
    if ui.on("launcher") || ui.on("popup") || !ui.text("panel").is_empty() || ui.text("sidebar") == "right" {
        return Vec::new();
    }
    let doc = store::doc("svc.notifications", cx);
    let ids = doc.list("toasts");
    let mut out: Vec<Value> =
        doc.list("items").iter().filter(|i| i.get("id").is_some_and(|id| ids.contains(id))).cloned().collect();
    out.sort_by(|a, b| b.num("time").total_cmp(&a.num("time")));
    out
}

pub fn spec(out: &OutputLayout, look: &Look) -> Spec {
    let place = look.t.text("decor.toast.place", "island");
    let anchor = match place {
        "bottom" => Anchor::Bottom,
        "corner" => Anchor::Top | Anchor::Right,
        _ => Anchor::Top,
    };
    let edge = out.edge(kurashi_client::Edge::Top).filter(|e| e.bar && e.reserve <= 0.0).map_or(0.0, |e| e.size);
    Spec {
        layer: Layer::Overlay,
        anchor,
        width: WIDTH,
        height: HEIGHT,
        margin: [edge, 0.0, 0.0, 0.0],
        // (beside the bars, whatever they reserve)
        zone: 0.0,
        keys: KeyboardInteractivity::None,
    }
}

struct Shown {
    item: Value,
    leaving: bool,
    at: Rc<Cell<Bounds<Pixels>>>,
    ink: ink::Ink,
}

impl Shown {
    /// Its paper with one drop where its picture stands, in the colour of its urgency; none before it has a size.
    fn sheet(&mut self, p: f32, ground: Hsla, l: &Look) -> Option<AnyElement> {
        let at = self.at.get();
        if at.size.height <= px(0.0) {
            return None;
        }
        let whole = Bounds::new(Point::default(), at.size);
        let from = point(px(28.0), at.size.height / 2.0);
        let urgency = self.item.text("urgency").to_owned();
        let sheet = self.ink.sheet((), at.size, 3.0, ink::still(l), || {
            let drop = ink::drop(from, whole, f32::from(at.size.width) * 0.62);
            let (accent, alarm) = match urgency.as_str() {
                "critical" => (0.0, 1.0),
                "low" => (0.0, 0.0),
                _ => (1.0, 0.0),
            };
            vec![Drop { accent, alarm, rings: 9.0, ..drop }]
        });
        let front = ink::front(from, whole, p, l);
        Some(ink::ground(sheet, Wash { front, ..ink::wash(ground, l.r_md, l) }))
    }
}

pub struct Toasts {
    output: SharedString,
    base: Base,
    shown: Vec<(i64, Shown)>,
    input: Vec<Bounds<Pixels>>,
}

impl Toasts {
    pub fn new(output: SharedString, _: &mut Window, _: &mut Context<Self>) -> Self {
        Toasts { output, base: Base::default(), shown: Vec::new(), input: vec![Bounds::default()] }
    }

    fn sync(&mut self, top: &[Value]) {
        let now: HashMap<i64, &Value> = top.iter().map(|i| (i.int("id"), i)).collect();
        for (id, shown) in &mut self.shown {
            match now.get(id) {
                Some(item) => {
                    shown.leaving = false;
                    if shown.item != **item {
                        shown.item = (*item).clone();
                    }
                }
                None => shown.leaving = true,
            }
        }
        for item in top.iter().rev() {
            let id = item.int("id");
            if !self.shown.iter().any(|(i, _)| *i == id) {
                self.shown.insert(
                    0,
                    (id, Shown { item: item.clone(), leaving: false, at: Rc::default(), ink: Default::default() }),
                );
            }
        }
    }
}

impl Render for Toasts {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.base.begin(cx);
        let l = &*look;
        let all = wanted(cx);
        self.sync(&all[..all.len().min(MOST)]);
        let m = &mut self.base.m;
        self.shown.retain(|(id, shown)| {
            !(shown.leaving && m.enter(("toast", *id), 0.0, 0.0, Role::Effects) <= 0.01 && m.still(("toast", *id)))
        });
        let bottom = l.t.text("decor.toast.place", "island") == "bottom";
        let output = self.output.clone();
        let mut ui = Ui { l, m: &mut self.base.m, window, cx: &mut *cx, output: &output, tick: None };
        let (ground, see) = ui.ground("notification.bg", l.surface);
        let mut cards = Vec::new();
        let mut shapes = Vec::new();
        for (id, shown) in &mut self.shown {
            let to = if shown.leaving { 0.0 } else { 1.0 };
            let p = ui.m.enter(("toast", *id), 0.0, to, Role::Effects).clamp(0.0, 1.0);
            let slide = ui.m.enter(("toast-y", *id), 0.0, to, Role::Auto);
            let slide = if l.fades("toast", !shown.leaving) { 1.0 } else { slide };
            let body = note(&shown.item, true, &mut ui);
            let from = (1.0 - slide) * if bottom { 24.0 } else { -24.0 };
            let wet = ink::on().then(|| shown.sheet(slide, ground, l));
            let see = see && wet.is_none();
            cards.push(
                div()
                    .relative()
                    .top(px(from))
                    .w_full()
                    .rounded(px(l.r_md))
                    .map(|el| match wet {
                        Some(sheet) => el.children(sheet),
                        None => el
                            .bg(ground)
                            .border_1()
                            .border_color(l.c("popup.border", l.line))
                            .when(!see, |el| el.shadow(l.shadow())),
                    })
                    .opacity(p)
                    .child(ui::placed(shown.at.clone()))
                    .child(body)
                    .into_any_element(),
            );
            // The blur comes in one step, once most of the card stands on it.
            if p > 0.5 {
                shapes.push((shown.at.get(), l.r_md));
            }
        }
        let extra = all.len().saturating_sub(MOST);
        if extra > 0 {
            let more = ui.trf("island.overflow", &[("n", &extra.to_string())]);
            cards.push(
                kit::row()
                    .justify_center()
                    .child(kit::chip("toast-more", more, false, l).on_click(act("notifications.center", json!({}))))
                    .into_any_element(),
            );
        }
        let input: Vec<Bounds<Pixels>> =
            self.shown.iter().filter(|(_, s)| !s.leaving).map(|(_, s)| s.at.get()).collect();
        if see {
            self.base.blur(&shapes, window);
        }
        if input != self.input {
            // Only the cards take the pointer, not the empty rest of the window. (The chip is under the last of them.)
            let mut region = input.clone();
            if extra > 0
                && let Some(last) = input.last()
            {
                region.push(Bounds::new(last.bottom_left(), el::size(last.size.width, px(48.0))));
            }
            window.set_input_region(Some(&region));
            self.input = input;
            window.request_animation_frame();
        }
        if self.shown.is_empty() {
            windows::gone(Kind::Toasts, self.output.clone(), cx);
        }
        self.base.end(window, cx);
        kit::col()
            .size_full()
            .p(px(l.sm))
            .gap(px(l.sm))
            .when(bottom, |el| el.justify_end())
            .font(l.font.clone())
            .text_color(l.fg)
            .children(cards)
    }
}

/// The icon of an empty list.
pub fn none(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let line = ui.tr("notifications.center.empty");
    kit::empty("notifications", line, l).child(icon("check", 0.0, l.dim, false, l).invisible()).into_any_element()
}
