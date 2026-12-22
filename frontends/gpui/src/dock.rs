//! The dock: the pinned apps, the running ones, the launcher (`dock.*`, `svc.workspaces`).

use std::{cell::Cell, rc::Rc, time::Instant};

use gpui::{
    AnyElement, App, Bounds, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Render,
    Role as A11y, SharedString, StatefulInteractiveElement, Styled, Window, div,
    layer_shell::{KeyboardInteractivity, Layer},
    prelude::FluentBuilder,
    px,
};
use kurashi_client::{Edge, Look as _, OutputLayout, Role, Value, json};

use crate::{
    apps, bar, decor,
    icons::icon,
    kit, local,
    reveal::Reveal,
    sidebar::{slid, strip},
    store::{self, Base},
    ui::{Ui, app_icon, placed, setting_on},
    windows::{self, Spec},
};

fn icon_size(output: &str, cx: &mut App) -> f32 {
    setting_on("dock.icon_size", output, cx).as_f64().unwrap_or(44.0).clamp(24.0, 96.0) as f32
}

const PAD: f32 = 8.0;
const DOT: f32 = 7.0;

pub fn spec(out: &OutputLayout, output: &str, cx: &mut App) -> Option<Spec> {
    let edge = Edge::parse(&out.dock.edge).filter(|_| out.dock.on)?;
    let thick = icon_size(output, cx) + 2.0 * PAD + DOT + out.dock.inset;
    let holder = out.edge(edge).filter(|e| e.holder == "dock");
    let (width, height) = if edge.is_side() { (thick, 0.0) } else { (0.0, thick) };
    Some(Spec {
        layer: Layer::Top,
        anchor: bar::anchor(edge),
        width,
        height,
        margin: [0.0; 4],
        zone: holder.map_or(-1.0, |e| e.reserve),
        keys: KeyboardInteractivity::None,
    })
}

#[derive(Clone, PartialEq)]
struct Tile {
    key: String,
    /// What starts it; empty for a window whose app is not installed.
    id: String,
    name: String,
    icon: String,
    pinned: bool,
    windows: Vec<Win>,
}

#[derive(Clone, PartialEq)]
struct Win {
    id: i64,
    focused: bool,
    urgent: bool,
}

fn tiles(output: &str, cx: &mut App) -> Vec<Tile> {
    let mut out: Vec<Tile> = Vec::new();
    let mut tile = |id: &str, pinned: bool, cx: &mut App| -> usize {
        let app = apps::find(id, cx);
        let key = app.as_ref().map_or_else(|| apps::norm(id), |app| apps::norm(&app.id));
        if let Some(i) = out.iter().position(|t| t.key == key) {
            return i;
        }
        let app = app.map(|app| (*app).clone()).unwrap_or_default();
        let name = if app.name.is_empty() { id.trim_end_matches(".desktop").to_owned() } else { app.name };
        let icon = if app.icon.is_empty() { id.to_owned() } else { app.icon };
        out.push(Tile { key, id: app.id, name, icon, pinned, windows: Vec::new() });
        out.len() - 1
    };
    let pinned = setting_on("dock.pinned", output, cx);
    for id in pinned.as_array().into_iter().flatten().filter_map(Value::as_str).filter(|id| !id.is_empty()) {
        tile(id, true, cx);
    }
    let running = setting_on("dock.show_running", output, cx).as_bool() != Some(false);
    let doc = store::doc("svc.workspaces", cx);
    let mut wins = Vec::new();
    for w in doc.list("windows").iter().filter(|w| w.has("app_id")) {
        let i = tile(w.text("app_id"), false, cx);
        wins.push((i, Win { id: w.int("id"), focused: w.on("focused"), urgent: w.on("urgent") }));
    }
    for (i, win) in wins {
        out[i].windows.push(win);
    }
    out.retain(|t| t.pinned || running);
    out
}

pub struct Dock {
    output: SharedString,
    base: Base,
    reveal: Reveal,
    shape: Rc<Cell<Bounds<Pixels>>>,
    input: Vec<Bounds<Pixels>>,
}

impl Dock {
    pub fn new(output: SharedString, _: &mut Window, _: &mut Context<Self>) -> Self {
        Dock { output, base: Base::default(), reveal: Reveal::default(), shape: Rc::default(), input: Vec::new() }
    }
}

fn launch(id: &str, cx: &mut App) {
    let key = format!("dock-{}", apps::norm(id));
    local::request(&key, "launcher.launch", json!({ "id": id }), "dock.error.launch", cx);
}

/// A press: the app's window, the next one of several, or the app itself.
fn activate(t: &Tile, cx: &mut App) {
    if t.windows.is_empty() {
        return launch(&t.id, cx);
    }
    let at = t.windows.iter().position(|w| w.focused).map_or(0, |i| (i + 1) % t.windows.len());
    store::act("window.focus", json!({ "id": t.windows[at].id }), cx);
}

impl Render for Dock {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.base.begin(cx);
        let l = &*look;
        let layout = store::layout(cx).of(&self.output);
        let d = layout.dock.clone();
        let edge = Edge::parse(&d.edge).unwrap_or(Edge::Bottom);
        let output = self.output.clone();
        let menu = local::of(cx).dock.as_ref().is_some_and(|(on, _)| *on == output);
        let up = self.reveal.shown(&d.visibility, "dock", &output, window, cx, |v| &mut v.reveal) || menu;
        let whole = window.viewport_size();
        let p = self.base.m.enter("dock", 0.0, if up { 1.0 } else { 0.0 }, Role::Auto);
        let hidden = !up && self.base.m.still("dock");
        let shape = self.shape.get();
        let known = f32::from(shape.size.width) > 0.0;
        let input = vec![if up && known { shape } else { strip(edge, whole) }];
        if input != self.input {
            window.set_input_region(Some(&input));
            self.input = input;
        }
        let origin = windows::output(&output, cx).map(|o| match edge {
            Edge::Top | Edge::Left => gpui::Point::default(),
            Edge::Bottom => gpui::point(px(0.0), px(o.height) - whole.height),
            Edge::Right => gpui::point(px(o.width) - whole.width, px(0.0)),
        });
        let origin = origin.unwrap_or_default();
        let size = icon_size(&output, cx);
        let view = cx.entity_id();
        let mut ui = Ui { l, m: &mut self.base.m, window, cx: &mut *cx, view, output: &output, tick: None };
        let (ground, see) = ui.ground("dock.bg", l.surface);
        let list: Vec<AnyElement> = if hidden {
            Vec::new()
        } else {
            let tiles = tiles(&output, ui.cx);
            let split = tiles.iter().position(|t| !t.pinned).filter(|i| *i > 0);
            let mut list = Vec::new();
            for (i, t) in tiles.iter().enumerate() {
                if split == Some(i) {
                    let (w, h) = if edge.is_side() { (size * 0.6, 1.0) } else { (1.0, size * 0.6) };
                    list.push(div().w(px(w)).h(px(h)).flex_none().bg(l.line).into_any_element());
                }
                list.push(tile(t, size, edge, origin, &mut ui));
            }
            let label = ui.tr("dock.empty.name");
            list.push(
                kit::press("dock-all", l.high, l.highest, l.highest, l)
                    .role(A11y::Button)
                    .aria_label(label)
                    .size(px(size))
                    .mb(px(if edge.is_side() { 0.0 } else { DOT }))
                    .flex_none()
                    .justify_center()
                    .rounded(px(l.inner(l.t.num("radius.dock", l.r_lg), PAD)))
                    .child(icon("apps", size * 0.52, l.fg, false, l))
                    .on_click(|_, _, cx| store::act("launcher.toggle", json!({}), cx))
                    .into_any_element(),
            );
            list
        };
        let radius = match l.t.num("decor.dock.radius", -1.0) {
            r if r >= 0.0 => r,
            _ => l.t.num("radius.dock", l.r_lg),
        };
        let shift = slid(edge, shape, p, whole).origin - shape.origin;
        if see {
            let mut out = Bounds::new(shape.origin + shift, shape.size);
            if d.draw != "floating" {
                out = crate::sidebar::joined(edge, out, radius, (false, false));
            }
            let shapes = [(out, radius)];
            self.base.blur(if known && p > 0.05 { &shapes } else { &[] }, window);
        }
        self.base.end(window, cx);
        let root = div().size_full().flex().font(l.font.clone()).text_color(l.fg);
        if hidden {
            return root;
        }
        let inset = px(d.inset);
        let row = if edge.is_side() { kit::col() } else { kit::row() };
        // Joined to its edge it is drawn on past it, so only the corners inside the screen are round.
        let past = px(if d.draw == "floating" { 0.0 } else { -radius });
        let of = |e: Edge| if e == edge { past } else { px(0.0) };
        let plate = decor::surface(
            div()
                .absolute()
                .top(of(Edge::Top))
                .bottom(of(Edge::Bottom))
                .left(of(Edge::Left))
                .right(of(Edge::Right)),
            "dock",
            ground,
            see,
            radius,
            l,
        )
        .children(decor::over("dock", radius, false, l));
        let row = row
            .relative()
            .left(shift.x)
            .top(shift.y)
            .items_center()
            .gap(px(6.0))
            .p(px(PAD))
            .when(!edge.is_side(), |el| el.pb(px(PAD - 3.0)))
            .child(plate)
            .children(list);
        let root = match edge {
            Edge::Bottom => root.items_end().justify_center().pb(inset),
            Edge::Top => root.items_start().justify_center().pt(inset),
            Edge::Left => root.items_center().justify_start().pl(inset),
            Edge::Right => root.items_center().justify_end().pr(inset),
        };
        // (measured where it rests: the shape without the way it has to go)
        let kept = self.shape.clone();
        root.child(
            row.child(
                gpui::canvas(
                    move |b, window, _| {
                        let rest = Bounds::new(b.origin - shift, b.size);
                        if (kept.get().origin - rest.origin).magnitude() > 0.5 || kept.get().size != rest.size {
                            kept.set(rest);
                            window.request_animation_frame();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            ),
        )
    }
}

fn tile(t: &Tile, size: f32, edge: Edge, origin: gpui::Point<Pixels>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let n = t.windows.len();
    let label = match n {
        0 => t.name.clone(),
        n => format!("{}, {}", t.name, ui.trf("dock.a11y.windows", &[("n", &n.to_string())])),
    };
    let urgent = t.windows.iter().any(|w| w.urgent);
    let focused = t.windows.iter().any(|w| w.focused);
    let at: Rc<Cell<Bounds<Pixels>>> = Rc::default();
    let failed = local::failed(&format!("dock-{}", t.key), ui.cx).is_some();
    let side = edge.is_side();
    let mut dots = if side { kit::col() } else { kit::row() }.gap(px(3.0)).justify_center();
    for i in 0..n.min(3) {
        let on = focused && i == 0;
        let ink = if urgent {
            l.error
        } else if on {
            l.accent
        } else {
            l.dim
        };
        let long = if on && n == 1 { 14.0 } else { 4.0 };
        dots = dots.child(
            div()
                .w(px(if side { 4.0 } else { long }))
                .h(px(if side { long } else { 4.0 }))
                .rounded(px(2.0))
                .bg(ink),
        );
    }
    let (press, middle, menu) = (t.clone(), t.id.clone(), t.key.clone());
    let (out, place) = (SharedString::from(ui.output.to_owned()), at.clone());
    let tip = SharedString::from(if failed { format!("{}  !", t.name) } else { t.name.clone() });
    let look = l.doc.clone();
    if side { kit::row() } else { kit::col() }
        .items_center()
        .flex_none()
        .child(
            kit::press(SharedString::from(t.key.clone()), l.high.opacity(0.0), l.high, l.highest, l)
                .role(A11y::Button)
                .aria_label(SharedString::from(label))
                .relative()
                .size(px(size))
                .justify_center()
                .rounded(px(l.inner(l.t.num("radius.dock", l.r_lg), PAD)))
                .when(failed, |el| el.border_1().border_color(l.error))
                .child(app_icon(&t.icon, &t.name, size * 0.84, l))
                .child(placed(at))
                .tooltip(move |_, cx| gpui::AppContext::new(cx, |_| Tip(tip.clone(), look.clone())).into())
                .on_click(move |_, _, cx| activate(&press, cx))
                .on_mouse_up(MouseButton::Middle, move |_, _, cx| launch(&middle, cx))
                .on_mouse_up(MouseButton::Right, move |_, _, cx| {
                    let rect = Bounds::new(place.get().origin + origin, place.get().size);
                    local::note(local::Press { output: out.clone(), edge, rect, at: Instant::now() }, cx);
                    let on = (out.clone(), SharedString::from(menu.clone()));
                    local::change(cx, |l| l.dock = Some(on));
                    windows::reconcile(cx);
                }),
        )
        .child(dots.w(px(if side { DOT } else { size })).h(px(if side { size } else { DOT })).items_center())
        .into_any_element()
}

/// The name under the pointer.
pub struct Tip(pub SharedString, pub std::sync::Arc<Value>);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let l = crate::look::Look::new(self.1.clone());
        div()
            .font(l.font.clone())
            .px(px(l.sm))
            .py(px(3.0))
            .rounded(px(l.t.num("decor.tooltip.radius", 4.0)))
            .bg(l.c("decor.tooltip.fill", l.fg))
            .child(kit::text(self.0.clone(), l.label, l.c("decor.tooltip.on", l.surface)))
    }
}

/// The menu of one tile, on the stage.
pub fn menu(key: &str, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let output = ui.output.to_owned();
    let Some(t) = tiles(&output, ui.cx).into_iter().find(|t| t.key == key) else {
        let line = ui.tr("dock.error.no_entry");
        return kit::text(line, l.label, l.dim).into_any_element();
    };
    let config = ui.doc("config");
    let pins = kurashi_client::theme::Setting::of(&config, "dock.pinned", Some(&output));
    let by = pins.as_ref().map(|p| p.0.text("forced_by").to_owned()).unwrap_or_default();
    let list: Vec<String> = pins
        .and_then(|p| p.value().as_array().cloned())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    let mut el = kit::col().gap(px(l.xs)).child(kit::text(t.name.clone(), l.title, l.fg).font_weight(l.bold()));
    if t.id.is_empty() {
        let line = ui.tr("dock.error.no_entry");
        el = el.child(kit::para(line, l.label, l.dim, 2));
    } else {
        let new = ui.tr("dock.menu.new_window");
        let id = t.id.clone();
        el = el.child(kit::line("dock-new", Some("add"), new, "", false, l).on_click(move |_, _, cx| {
            launch(&id, cx);
            crate::stage::close(cx);
        }));
        let label = ui.tr(if t.pinned { "dock.menu.unpin" } else { "dock.menu.pin" });
        let row = kit::line("dock-pin", Some("push_pin"), label, "", false, l);
        el = el.child(if by.is_empty() {
            let (key, id, pinned) = (t.key.clone(), t.id.clone(), t.pinned);
            row.on_click(move |_, _, cx| {
                let mut list = list.clone();
                list.retain(|p| apps::norm(p) != key);
                if !pinned {
                    list.push(id.clone());
                }
                local::set("dock.pinned", json!(list), "dock-menu", "dock.error.write", cx);
                crate::stage::close(cx);
            })
        } else {
            row.opacity(0.5)
        });
        if !by.is_empty() {
            let why = ui.trf("dock.menu.forced", &[("by", &by)]);
            el = el.child(kit::para(why, l.caption, l.dim, 2));
        }
    }
    if !t.windows.is_empty() {
        let label = match t.windows.len() {
            1 => ui.tr("dock.menu.close"),
            n => ui.trf("dock.menu.close_all", &[("n", &n.to_string())]),
        };
        let ids: Vec<i64> = t.windows.iter().map(|w| w.id).collect();
        el = el.child(kit::line("dock-close", Some("close"), label, "", false, l).on_click(move |_, _, cx| {
            for id in &ids {
                store::act("window.close", json!({ "id": id }), cx);
            }
            crate::stage::close(cx);
        }));
    }
    el.children(crate::cards::error("dock-menu", ui)).into_any_element()
}
