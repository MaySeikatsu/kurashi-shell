//! A sidebar on one edge: sections one under another, or a tab for each (`sidebar.<side>.*`, `runtime.layout`).

use std::{cell::Cell, rc::Rc};

use el::{
    AnyElement, App, Bounds, Context, FocusHandle, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Pixels, Point, Render, SharedString, Size, StatefulInteractiveElement, Styled, Window, div,
    layer_shell::{KeyboardInteractivity, Layer},
    point,
    prelude::FluentBuilder,
    px, size,
};
use kurashi_client::{Edge, Look as _, OutputLayout, Role, Value, json};

use crate::{
    bar, cards, decor,
    icons::icon,
    ink, keys, kit, local, mods, quick,
    reveal::Reveal,
    store::{self, Base},
    ui::{Ui, act, measure, picture, setting_on},
    windows::{self, Kind, Output, Spec},
};

fn key(side: Edge, name: &str) -> String {
    format!("sidebar.{}.{name}", side.name())
}

/// Opened by its action, on this output.
pub fn open_on(side: Edge, output: &str, cx: &mut App) -> bool {
    let ui = store::doc("runtime.ui", cx);
    ui.text("sidebar") == side.name() && on(ui.text("sidebar_output"), output)
}

fn on(named: &str, output: &str) -> bool {
    matches!(named, "" | "*") || named == output
}

/// It stays: pinned, or set to be always there.
pub fn stays(side: Edge, out: &OutputLayout, output: &str, cx: &mut App) -> bool {
    let shown = out.sidebar(side.name()).is_some_and(|s| s.visibility == "always");
    shown || setting_on(&key(side, "pinned"), output, cx).as_bool() == Some(true)
}

/// Its window, where it is out or can come out by itself.
pub fn spec(side: Edge, out: &OutputLayout, output: &Output, cx: &mut App) -> Option<Spec> {
    let s = out.sidebar(side.name())?;
    let open = open_on(side, &output.name, cx);
    let stays = stays(side, out, &output.name, cx);
    let any = !sections(side, &output.name, cx).is_empty();
    if !(open || (any && (stays || matches!(s.visibility.as_str(), "hover" | "empty_desktop")))) {
        return None;
    }
    let mut margin = [0.0; 4];
    let (width, height);
    if side.is_side() {
        margin[0] = s.span.start;
        margin[2] = s.span.end;
        (width, height) = (s.width + s.inset, 0.0);
    } else {
        // A share of the edge, in its middle.
        let room = output.width - s.span.start - s.span.end;
        let free = room * (1.0 - s.length.unwrap_or(100.0).clamp(20.0, 100.0) / 100.0) / 2.0;
        margin[3] = s.span.start + free;
        margin[1] = s.span.end + free;
        (width, height) = (0.0, output.height * s.height.clamp(10.0, 90.0) / 100.0 + s.inset);
    }
    let zone = if stays { s.reserve_open.max(s.reserve) } else { s.reserve };
    Some(Spec {
        layer: if stays { Layer::Top } else { Layer::Overlay },
        anchor: bar::anchor(side),
        width,
        height,
        margin,
        zone: if zone > 0.0 { zone } else { -1.0 },
        keys: KeyboardInteractivity::OnDemand,
    })
}

fn sections(side: Edge, output: &str, cx: &mut App) -> Vec<String> {
    let list = setting_on(&key(side, "sections"), output, cx);
    list.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect()
}

pub struct Sidebar {
    side: Edge,
    output: SharedString,
    base: Base,
    focus: FocusHandle,
    reveal: Reveal,
    body: Rc<Cell<Size<Pixels>>>,
    input: Vec<Bounds<Pixels>>,
    ink: ink::Ink,
}

impl Sidebar {
    pub fn new(side: Edge, output: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Sidebar {
            side,
            output,
            base: Base::default(),
            focus,
            reveal: Reveal::default(),
            body: Rc::default(),
            input: Vec::new(),
            ink: Default::default(),
        }
    }
}

/// Where a surface that is `p` of the way out stands in its own window, which reaches to the screen's edge.
pub fn slid(side: Edge, full: Bounds<Pixels>, p: f32, whole: Size<Pixels>) -> Bounds<Pixels> {
    let away = 1.0 - p;
    let by = match side {
        Edge::Left => point(-(full.right()) * away, px(0.0)),
        Edge::Right => point((whole.width - full.left()) * away, px(0.0)),
        Edge::Top => point(px(0.0), -(full.bottom()) * away),
        Edge::Bottom => point(px(0.0), (whole.height - full.top()) * away),
    };
    Bounds::new(full.origin + by, full.size)
}

/// One that is joined to its edge, or to what stands at its ends, is drawn on past it: only its free corners are round.
pub fn joined(side: Edge, r: Bounds<Pixels>, by: f32, ends: (bool, bool)) -> Bounds<Pixels> {
    let by = px(by);
    let (mut a, mut b) = (r.origin, r.bottom_right());
    match side {
        Edge::Left => a.x -= by,
        Edge::Right => b.x += by,
        Edge::Top => a.y -= by,
        Edge::Bottom => b.y += by,
    }
    if ends.0 {
        if side.is_side() { a.y -= by } else { a.x -= by }
    }
    if ends.1 {
        if side.is_side() { b.y += by } else { b.x += by }
    }
    Bounds::from_corners(a, b)
}

/// The strip at the screen's edge that a hidden surface feels the pointer in.
pub fn strip(side: Edge, whole: Size<Pixels>) -> Bounds<Pixels> {
    let w = px(2.0);
    match side {
        Edge::Left => Bounds::new(Point::default(), size(w, whole.height)),
        Edge::Right => Bounds::new(point(whole.width - w, px(0.0)), size(w, whole.height)),
        Edge::Top => Bounds::new(Point::default(), size(whole.width, w)),
        Edge::Bottom => Bounds::new(point(px(0.0), whole.height - w), size(whole.width, w)),
    }
}

impl Render for Sidebar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.base.begin(cx);
        let l = &*look;
        let side = self.side;
        let layout = store::layout(cx).of(&self.output);
        let s = layout.sidebar(side.name()).cloned().unwrap_or_default();
        let whole = window.viewport_size();
        let open = open_on(side, &self.output, cx);
        let stays = stays(side, &layout, &self.output, cx);
        let output = self.output.clone();
        let target = format!("sidebar:{}", side.name());
        let own = if s.visibility == "hidden" { "none" } else { &s.visibility };
        let out = self.reveal.shown(own, &target, &output, window, cx, |v| &mut v.reveal) && own != "none";
        let up = open || stays || out;
        let p = self.base.m.enter("side", 0.0, if up { 1.0 } else { 0.0 }, Role::Auto);
        let still = self.base.m.still("side");
        if !up && p <= 0.01 && still {
            windows::gone(Kind::Sidebar(side), self.output.clone(), cx);
        }
        let inset = px(s.inset);
        let full = match side {
            Edge::Left => Bounds::new(point(inset, px(0.0)), size(whole.width - inset, whole.height)),
            Edge::Right => Bounds::new(Point::default(), size(whole.width - inset, whole.height)),
            Edge::Top => Bounds::new(point(px(0.0), inset), size(whole.width, whole.height - inset)),
            Edge::Bottom => Bounds::new(Point::default(), size(whole.width, whole.height - inset)),
        };
        let fades = l.fades("sidebar", up);
        let rect = slid(side, full, if fades { 1.0 } else { p }, whole);
        let input = vec![if up { full } else { strip(side, whole) }];
        if input != self.input {
            window.set_input_region(Some(&input));
            self.input = input;
        }
        let hidden = !up && still;
        let view = cx.entity_id();
        let mut ui = Ui { l, m: &mut self.base.m, window, cx: &mut *cx, output: &output, tick: None };
        let (ground, see) = ui.ground("popup.bg", l.surface);
        // Folded away it draws nothing, so its documents are not watched either.
        let inner = (!hidden).then(|| body(side, stays, &mut ui));
        let tick = ui.tick;
        let radius = if s.draw == "floating" { l.t.num("popup.radius", l.r_lg) } else { s.radius };
        let shape = if s.draw == "floating" {
            rect
        } else {
            joined(side, rect, radius, (s.joins.start.is_some(), s.joins.end.is_some()))
        };
        if see {
            let shapes = [(shape, radius)];
            self.base.blur(if p > 0.05 { &shapes } else { &[] }, window);
        }
        if let Some(ms) = tick {
            self.base.tick(ms, view, cx);
        }
        self.base.end(window, cx);
        let name = store::tr(&format!("sidebar.a11y.{}", side.name()), cx);
        let root = div().id("sidebar").size_full().overflow_hidden().font(l.font.clone()).text_color(l.fg);
        let Some(inner) = inner else {
            self.ink.clear();
            return root;
        };
        let wet = ink::on().then(|| {
            let from = match side {
                Edge::Left => point(shape.left(), shape.center().y),
                Edge::Right => point(shape.right(), shape.center().y),
                Edge::Top => point(shape.center().x, shape.top()),
                Edge::Bottom => point(shape.center().x, shape.bottom()),
            };
            let sheet = self.ink.sheet((), shape.size, 4.0, ink::still(l), || ink::card(from, shape));
            ink::ground(sheet, ink::wash(ground, radius, l))
        });
        root.when(fades && p < 1.0, |el| el.opacity(p.clamp(0.0, 1.0)))
            .track_focus(&self.focus)
            .key_context("Sidebar")
            .aria_label(name)
            .on_key_down(|e, window, cx| match e.keystroke.key.as_str() {
                "escape" => {
                    if !cards::back(cx) {
                        store::act("sidebar.close", json!({}), cx);
                    }
                }
                _ => keys::tab(e, window, cx),
            })
            .child({
                let place =
                    div().absolute().left(shape.left()).top(shape.top()).w(shape.size.width).h(shape.size.height);
                match wet {
                    Some(sheet) => place.overflow_hidden().child(sheet),
                    None => decor::surface(place, "frame", ground, see, radius, l)
                        .overflow_hidden()
                        .children(decor::over("frame", radius, false, l)),
                }
            })
            .child(
                div().absolute().left(rect.left()).top(rect.top()).w(rect.size.width).h(rect.size.height).child(
                    div()
                        .id("side-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .p(px(l.lg))
                        .child(div().relative().w_full().child(inner).child(measure(self.body.clone()))),
                ),
            )
    }
}

fn body(side: Edge, stays: bool, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let list = sections(side, ui.output, ui.cx);
    if list.is_empty() {
        let (line, choose) = (ui.tr("sidebar.left.empty"), ui.tr("sidebar.left.settings"));
        return kit::empty("view_sidebar", line, l)
            .child(
                kit::button("choose", choose, false, l)
                    .on_click(act("settings.open", json!({ "page": "sidebar" }))),
            )
            .into_any_element();
    }
    let pages = setting_on(&key(side, "mode"), ui.output, ui.cx).as_str() == Some("pages");
    let mut el = kit::col().w_full().gap(px(l.lg));
    if !pages || list.len() == 1 {
        for id in &list {
            el = el.child(section(id, side, stays, ui));
        }
        // (a column without the header still says how to keep it open)
        return el.into_any_element();
    }
    let at = local::of(ui.cx).tabs.get(side.name()).copied().unwrap_or(0).min(list.len() - 1);
    let mut tabs = kit::row().gap(px(l.xs)).flex_wrap();
    for (i, id) in list.iter().enumerate() {
        let label = title(id, ui);
        tabs = tabs.child(kit::chip(("side-tab", i), label, i == at, l).on_click(move |_, _, cx| {
            local::change(cx, |l| {
                l.tabs.insert(side.name().to_owned(), i);
            })
        }));
    }
    el.child(kit::row().child(tabs.flex_1()).child(pin(side, stays, ui)))
        .child(section(&list[at], side, stays, ui))
        .into_any_element()
}

fn title(id: &str, ui: &mut Ui) -> SharedString {
    if let Some(m) = id.strip_prefix("mod:") {
        return mods::name(m.split(':').next().unwrap_or(m), ui);
    }
    let key = format!("sidebar.section.{id}");
    if store::strings(ui.cx).has(&key) {
        return ui.tr(&key);
    }
    id.strip_prefix("group:").unwrap_or(id).to_owned().into()
}

fn pin(side: Edge, stays: bool, ui: &mut Ui) -> AnyElement {
    let label = ui.tr(if stays { "sidebar.unpin" } else { "sidebar.pin" });
    kit::icon_button("pin", "push_pin", label, 32.0, stays, ui.l)
        .on_click(move |_, _, cx| {
            let key = key(side, "pinned");
            local::set(&key, json!(!stays), &key, "quick.options.refused", cx)
        })
        .into_any_element()
}

/// The user, and the three keys of the session.
fn header(side: Edge, stays: bool, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let daemon = ui.doc("daemon");
    let user = daemon.get("user").cloned().unwrap_or_default();
    let name = match (user.text("full_name"), user.text("name")) {
        ("", "") => ui.tr("sidebar.header.user"),
        ("", name) => name.to_owned().into(),
        (name, _) => name.to_owned().into(),
    };
    let face = picture(user.text("icon"), 40.0, l.r_full.min(20.0)).unwrap_or_else(|| {
        kit::row()
            .size(px(40.0))
            .flex_none()
            .justify_center()
            .rounded(px(l.r_full.min(20.0)))
            .bg(l.selected)
            .child(icon("person", 22.0, l.fg, true, l))
            .into_any_element()
    });
    let session = ui.doc("svc.session").on("available");
    let [settings, lock, power] =
        ["sidebar.header.settings", "island.quick.session.lock", "island.quick.session.power_menu"]
            .map(|k| ui.tr(k));
    let failed = cards::error("side-header", ui);
    let ask = |action: &'static str| {
        move |_: &el::ClickEvent, _: &mut Window, cx: &mut App| {
            local::request("side-header", action, json!({}), "sidebar.header.failed", cx)
        }
    };
    kit::col()
        .gap(px(l.xs))
        .child(
            kit::row()
                .gap(px(l.sm))
                .child(face)
                .child(kit::text(name, l.title, l.fg).font_weight(l.bold()).flex_1())
                .child(pin(side, stays, ui))
                .child(
                    kit::icon_button("side-set", "settings", settings, 32.0, false, l)
                        .on_click(ask("settings.open")),
                )
                .when(session, |el| {
                    el.child(
                        kit::icon_button("side-lock", "lock", lock, 32.0, false, l).on_click(ask("session.lock")),
                    )
                })
                .child(
                    kit::icon_button("side-power", "power_settings_new", power, 32.0, false, l)
                        .on_click(ask("session.menu")),
                ),
        )
        .children(failed)
        .into_any_element()
}

fn section(id: &str, side: Edge, stays: bool, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    match id {
        "header" => header(side, stays, ui),
        "toggles" => quick::toggles(ui),
        "sliders" => {
            let rows: Vec<AnyElement> =
                ["volume_level", "brightness_level"].into_iter().filter_map(|w| cards::level_row(w, ui)).collect();
            kit::col().gap(px(l.sm)).children(rows).into_any_element()
        }
        "notifications" => cards::notifications(ui),
        "calendar" => cards::calendar(ui),
        "media" => cards::media(ui),
        "settings" => {
            let label = ui.tr("sidebar.header.settings");
            kit::button("side-settings", label, false, l)
                .on_click(act("settings.open", json!({})))
                .into_any_element()
        }
        "launcher" => {
            let label = ui.tr("launcher.placeholder");
            kit::line("side-launcher", Some("search"), label, "", false, l)
                .on_click(act("launcher.toggle", json!({})))
                .into_any_element()
        }
        _ => match id.strip_prefix("mod:") {
            Some(part) => mods::panel(part, ui),
            None => kit::text(title(id, ui), l.label, l.dim).into_any_element(),
        },
    }
}

/// What catches a press beside an open sidebar.
pub struct Away {
    output: SharedString,
    base: Base,
    input: Vec<Bounds<Pixels>>,
}

impl Away {
    pub fn new(output: SharedString, _: &mut Window, _: &mut Context<Self>) -> Self {
        Away { output, base: Base::default(), input: Vec::new() }
    }

    pub fn spec() -> Spec {
        Spec { layer: Layer::Top, keys: KeyboardInteractivity::None, ..crate::stage::over() }
    }
}

impl Render for Away {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.base.begin(cx);
        let layout = store::layout(cx);
        let input = vec![bar::free(&layout.of(&self.output), &layout, window.viewport_size())];
        if input != self.input {
            window.set_input_region(Some(&input));
            self.input = input;
        }
        self.base.end(window, cx);
        let close =
            |_: &el::MouseDownEvent, _: &mut Window, cx: &mut App| store::act("sidebar.close", json!({}), cx);
        div().size_full().on_mouse_down(MouseButton::Left, close).on_mouse_down(MouseButton::Right, close)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folded_away_it_is_outside_and_joined_it_reaches_past_its_edge() {
        let whole = size(px(420.0), px(900.0));
        let full = Bounds::new(point(px(8.0), px(8.0)), size(px(400.0), px(800.0)));
        assert!(slid(Edge::Left, full, 0.0, whole).right() <= px(0.0));
        assert!(slid(Edge::Right, full, 0.0, whole).left() >= whole.width);
        assert_eq!(slid(Edge::Right, full, 1.0, whole), full);
        let j = joined(Edge::Right, full, 20.0, (true, false));
        assert_eq!((j.left(), j.top(), j.right()), (full.left(), full.top() - px(20.0), full.right() + px(20.0)));
        assert_eq!(j.bottom(), full.bottom());
    }
}
