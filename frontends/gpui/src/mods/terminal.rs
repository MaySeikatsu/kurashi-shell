//! The user's terminal (docs/ux/terminal.md of the main shell). Its text is drawn by a program of its own, in a window
//! that stands over the well of whichever place shows it; here are the tabs, the well and what is said without it.

use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div,
    layer_shell::{Anchor, KeyboardInteractivity, Layer},
    prelude::FluentBuilder,
    px,
};
use kurashi_client::{Edge, Look as _, Role, Value, json};

use super::{
    BASE, Glance, Native, PLAIN, Spot, Surface, Told, ask, button, go, key, open, or, own, put, state, well,
};
use crate::{
    bar, decor,
    icons::icon,
    kit, schema, store,
    ui::Ui,
    windows::{self, Kind, Output, Spec},
};

pub const MOD: Native = Native {
    id: "terminal",
    host: true,
    width: 760.0,
    glance,
    panel: Some(|ui| {
        let place = match windows::here(ui.window, ui.cx) {
            Some((Kind::Stage, ..)) => "card",
            Some((Kind::Sidebar(_), ..)) => "sidebar",
            _ => "",
        };
        body(place, Some(if place == "card" { 380.0 } else { 420.0 }), ui)
    }),
    surfaces: &[
        Surface {
            name: "kurashi-terminal-away",
            doc: "mod.terminal",
            // Under the drop-down while it has the keys: a press beside it gives them back.
            spec: |d, out, cx| {
                (d.on("keys") && down(d, out, cx)).then(|| Spec {
                    layer: Layer::Top,
                    anchor: Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
                    width: 0.0,
                    height: 0.0,
                    margin: [0.0; 4],
                    zone: -1.0,
                    keys: KeyboardInteractivity::None,
                })
            },
            draw: |_| {
                let blur = |cx: &mut App| store::act("terminal.blur", json!({}), cx);
                div().size_full().on_any_mouse_down(move |_, _, cx| blur(cx)).into_any_element()
            },
            ..PLAIN
        },
        Surface {
            name: "kurashi-terminal-dropdown",
            doc: "mod.terminal",
            spec: |d, out, cx| down(d, out, cx).then(|| sheet(d, out, cx)),
            draw: |ui| {
                let l = ui.l;
                let (ground, see) = ui.ground("popup.bg", l.surface);
                let radius = l.t.num("popup.radius", l.r_lg);
                let p = ui.m.enter("sheet", 0.0, 1.0, Role::Effects).clamp(0.0, 1.0);
                let inner = body("dropdown", None, ui);
                decor::surface(div().size_full(), "frame", ground, see, radius, l)
                    .children(decor::over("frame", radius, false, l))
                    .opacity(p)
                    .p(px(l.sm))
                    .child(inner)
                    .into_any_element()
            },
            ..PLAIN
        },
    ],
    ..BASE
};

/// The drop-down is out on this output.
fn down(d: &Value, out: &Output, cx: &mut App) -> bool {
    d.on("dropdown.open")
        && match d.text("dropdown.output") {
            "" => windows::focused(cx).is_some_and(|on| on == out.name),
            on => on == &*out.name,
        }
}

/// Where the drop-down stands: under the main bar, at an edge, in the middle or in a corner (`mods.terminal.*`).
fn sheet(d: &Value, out: &Output, cx: &mut App) -> Spec {
    let gap = store::layout(cx).gap;
    let all = store::layout(cx);
    let of = all.of(&out.name);
    let whole = gpui::size(px(out.width), px(out.height));
    let room = bar::free(&of, &all, whole);
    let (left, top) = (f32::from(room.left()), f32::from(room.top()));
    let (right, bottom) = (out.width - f32::from(room.right()), out.height - f32::from(room.bottom()));
    let s = d.get("settings").cloned().unwrap_or_default();
    let of_size = |k: &str, or: f64| s.maybe(k).unwrap_or(or) as f32 / 100.0;
    let tall = s
        .get("sizes")
        .and_then(|v| v.get(&*out.name))
        .and_then(Value::as_f64)
        .unwrap_or(s.maybe("height").unwrap_or(45.0));
    let tall = tall as f32 / 100.0;
    let main = [Edge::Top, Edge::Bottom].into_iter().find(|e| bar::stands(*e, &of).is_some());
    let (mode, edge) = match or(&s, "place", "bar") {
        "bar" => match main {
            Some(edge) => ("bar", edge),
            None => ("edge", Edge::Top),
        },
        mode => (mode, Edge::parse(or(&s, "edge", "top")).unwrap_or(Edge::Top)),
    };
    let sideways = mode == "edge" && edge.is_side();
    let length = of_size("length", 100.0);
    let (w, h) = if sideways {
        (out.width * tall, out.height * length - if length >= 1.0 { top + bottom } else { 0.0 })
    } else if mode == "edge" {
        (out.width * length - if length >= 1.0 { left + right } else { 0.0 }, out.height * tall)
    } else {
        (out.width * of_size("width", 60.0), out.height * tall)
    };
    let (mut x, mut y) = ((out.width - w) / 2.0, (out.height - h) / 2.0);
    match mode {
        "center" => {}
        "position" => {
            let at = or(&s, "anchor", "top-left");
            let along = |a: &str, b: &str, before: f32, after: f32, len: f32, all: f32, mid: f32| match () {
                _ if at.contains(a) => before + gap,
                _ if at.contains(b) => all - after - gap - len,
                _ => mid,
            };
            x = along("left", "right", left, right, w, out.width, x) + s.num("offset_x") as f32;
            y = along("top", "bottom", top, bottom, h, out.height, y) + s.num("offset_y") as f32;
        }
        _ => match edge {
            Edge::Top => y = top,
            Edge::Bottom => y = out.height - bottom - h,
            Edge::Left => x = left,
            Edge::Right => x = out.width - right - w,
        },
    }
    Spec {
        layer: Layer::Overlay,
        anchor: Anchor::TOP | Anchor::LEFT,
        width: w.round().max(1.0),
        height: h.round().max(1.0),
        margin: [y.round(), 0.0, 0.0, x.round()],
        zone: -1.0,
        keys: KeyboardInteractivity::None,
    }
}

fn tell(told: Told, cx: &mut App) {
    let of = |s: &Spot| match s.kind {
        Kind::Stage => "card",
        Kind::Sidebar(_) => "sidebar",
        _ => "dropdown",
    };
    let args = match &told {
        Told::Rests(s, fresh) => {
            let mut args = json!({
                "where": of(s), "on": true, "output": s.output, "x": s.x, "y": s.y, "width": s.width, "height": s.height,
            });
            if *fresh {
                args["fresh"] = json!(true);
            }
            args
        }
        Told::Moves(s) => json!({ "where": of(s), "on": false }),
        Told::Closed(s) => json!({ "where": of(s), "closed": true }),
    };
    store::act("terminal.place", args, cx);
}

fn tail(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or("/")
}

fn named(t: &Value) -> String {
    match t.text("title") {
        "" => tail(or(t, "cwd", t.text("dir"))).to_owned(),
        title => title.to_owned(),
    }
}

fn broken(d: &Value) -> bool {
    matches!(d.text("host.state"), "missing" | "failed") || d.on("host.crashed")
}

fn glance(ui: &mut Ui) -> Option<Glance> {
    let l = ui.l;
    let d = own("terminal", ui);
    let out = d.on("dropdown.open");
    let tab = d.list("tabs").iter().find(|t| t.text("id") == d.text("active"));
    let status = tab.map_or(String::new(), |t| match t.text("program") {
        "" => tail(or(t, "cwd", t.text("dir"))).to_owned(),
        program => program.to_owned(),
    });
    let shown = or(&d, "settings.bar_mode", "icon") != "icon";
    let mut g = Glance::new("terminal", if shown { status.clone() } else { String::new() }, open("terminal"), ui);
    g.filled = out;
    if broken(&d) {
        g.ink = l.error;
    } else if out {
        g.ink = l.accent;
    }
    let mut said = ui.tr(if broken(&d) { "terminal.widget.broken" } else { "terminal.widget" }).to_string();
    if out {
        said += &format!(", {}", ui.tr("terminal.widget.out"));
    }
    if !status.is_empty() {
        said += &format!(", {status}");
    }
    g.a11y = said.into();
    g.middle = Some(go("terminal", "terminal.toggle", json!({ "output": ui.output })));
    Some(g)
}

#[derive(Default)]
struct Row {
    /// The tab whose name is written, and whether the favourite folders are unfolded.
    naming: String,
    menu: bool,
}

fn tabs(d: &Value, place: &str, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let at = state::<Row>("terminal-row", ui);
    let (naming, menu) = {
        let r = at.read(ui.cx);
        (r.naming.clone(), r.menu)
    };
    let list = d.list("tabs");
    let mut row = kit::row()
        .id("terminal-tabs")
        .role(gpui::Role::TabList)
        .flex_1()
        .min_w_0()
        .gap(px(l.xs))
        .overflow_x_scroll();
    for (i, t) in list.iter().enumerate() {
        let id = t.text("id").to_owned();
        let name = named(t);
        let on = id == d.text("active");
        if naming == id {
            let (this, of) = (at.clone(), id.clone());
            let input = schema::input(
                "terminal-name",
                "".into(),
                &name,
                std::rc::Rc::new(move |text, done, cx| {
                    if done {
                        ask("terminal", "terminal.rename", json!({ "tab": of, "title": text }), cx);
                        store::act("terminal.hold", json!({ "on": false }), cx);
                        put(&this, |r: &mut Row| r.naming.clear())(cx);
                    }
                }),
                ui,
            );
            row = row.child(div().w(px(160.0)).flex_none().child(input));
            continue;
        }
        let a11y = ui.trf(
            "terminal.tab.a11y",
            &[("n", &(i + 1).to_string()), ("of", &list.len().to_string()), ("title", &name)],
        );
        let close = ui.tr("terminal.tab.close");
        let this = json!({ "tab": id });
        let (shut, middle) = (this.clone(), this.clone());
        // (the drop-down takes no keys of its own, so a name is written in the card)
        let write = (place != "dropdown").then(|| (at.clone(), id.clone()));
        row = row.child(
            kit::chip(SharedString::from(format!("tab-{id}")), name, on, l)
                .role(gpui::Role::Tab)
                .aria_label(a11y)
                .aria_selected(on)
                .flex_none()
                .max_w(px(220.0))
                .gap(px(l.xs))
                .child(
                    div()
                        .id(SharedString::from(format!("shut-{id}")))
                        .role(gpui::Role::Button)
                        .aria_label(close)
                        .cursor_pointer()
                        .child(icon("close", l.body, l.dim, false, l))
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            ask("terminal", "terminal.close_tab", shut.clone(), cx);
                        }),
                )
                .on_mouse_down(MouseButton::Middle, move |_, _, cx| {
                    ask("terminal", "terminal.close_tab", middle.clone(), cx)
                })
                .on_click(move |e, _, cx| match &write {
                    Some((row, id)) if e.click_count() == 2 => {
                        let id = id.clone();
                        store::act("terminal.hold", json!({ "on": true }), cx);
                        put(row, move |r: &mut Row| r.naming = id.clone())(cx);
                    }
                    _ => ask("terminal", "terminal.select", this.clone(), cx),
                }),
        );
    }
    let favourites = d.list("settings.favourites");
    let mut keys = kit::row().flex_none().child(key(
        "terminal-new",
        "add",
        "terminal.tab.new",
        go("terminal", "terminal.new_tab", json!({})),
        ui,
    ));
    if !favourites.is_empty() {
        let glyph = if menu { "expand_less" } else { "expand_more" };
        keys = keys.child(key(
            "terminal-dirs",
            glyph,
            "terminal.menu.favourites",
            put(&at, |r: &mut Row| r.menu = !r.menu),
            ui,
        ));
    }
    if place == "dropdown" {
        let (on, by) = (d.on("settings.pinned"), d.text("forced.pinned"));
        let label = match by {
            "" => ui.tr(if on { "terminal.pin.off" } else { "terminal.pin.on" }),
            by => ui.trf("terminal.pin.forced", &[("by", by)]),
        };
        let free = by.is_empty();
        keys = keys.child(
            kit::icon_button("terminal-pin", "push_pin", label, 28.0, on, l)
                .when(!free, |el| el.opacity(0.5))
                .when(free, |el| el.on_click(|_, _, cx| ask("terminal", "terminal.pin", json!({}), cx))),
        );
    }
    let mut el = kit::col().w_full().gap(px(l.xs)).child(kit::row().w_full().gap(px(l.sm)).child(row).child(keys));
    if menu {
        let mut dirs = kit::row().w_full().flex_wrap().gap(px(l.xs));
        for (i, f) in favourites.iter().enumerate() {
            let name = or(f, "label", tail(f.text("path"))).to_owned();
            let gone = f.on("missing");
            let label =
                ui.trf(if gone { "terminal.menu.dir_missing" } else { "terminal.dir.open" }, &[("label", &name)]);
            let args = json!({ "path": f["path"], "output": ui.output });
            let close = put(&at, |r: &mut Row| r.menu = false);
            let chip = kit::chip(("dir", i), label, false, l);
            dirs = dirs.child(match gone {
                true => chip.opacity(0.5),
                false => chip.on_click(move |_, _, cx| {
                    ask("terminal", "terminal.open_dir", args.clone(), cx);
                    close(cx);
                }),
            });
        }
        el = el.child(dirs);
    }
    el.into_any_element()
}

/// The tabs over the well. `tall`: the well's height, else it fills what is there.
fn body(place: &'static str, tall: Option<f32>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("terminal", ui);
    let head = tabs(&d, place, ui);
    let mut el = kit::col().w_full().gap(px(l.sm)).when(tall.is_none(), |el| el.h_full()).child(head);
    if d.has("notice.key") {
        let text = ui.trf(d.text("notice.key"), &[("path", d.text("notice.path"))]);
        let away = key(
            "terminal-notice",
            "close",
            "terminal.notice.dismiss",
            go("terminal", "terminal.dismiss", json!({})),
            ui,
        );
        el = el.child(
            kit::row()
                .w_full()
                .gap(px(l.sm))
                .child(icon("folder_off", l.icon, l.error, false, l))
                .child(kit::text(text, l.label, l.fg).flex_1())
                .child(away),
        );
    }
    let elsewhere = d.has("shown_in")
        && d.text("shown_in") != place
        && d.list("open").iter().any(|p| p.as_str() == Some(place));
    let what = match d.text("host.state") {
        _ if place.is_empty() => "unplaced",
        "missing" => "missing",
        _ if broken(&d) => "crashed",
        _ if elsewhere => "elsewhere",
        _ if d.list("tabs").is_empty() => "exited",
        "ready" => "",
        _ => "starting",
    };
    let ink = l.surface.opacity((d.maybe("settings.opacity").unwrap_or(60.0) as f32 / 100.0).clamp(0.0, 1.0));
    let mut pane = div()
        .relative()
        .w_full()
        .map(|el| match tall {
            Some(tall) => el.h(px(tall)),
            None => el.flex_1().min_h_0(),
        })
        .rounded(px(l.r_sm))
        .bg(ink)
        .flex()
        .items_center()
        .justify_center();
    if !place.is_empty() {
        pane = pane.child(well("terminal-well", tell, ui));
    }
    if !what.is_empty() {
        let shown = ui.tr(&format!("terminal.place.{}", d.text("shown_in")));
        let line = ui.trf(&format!("terminal.state.{what}"), &[("place", &shown)]);
        let detail = match what {
            "crashed" => d.text("host.detail").to_owned().into(),
            "missing" | "exited" => ui.tr(&format!("terminal.state.{what}.detail")),
            _ => "".into(),
        };
        let press = match what {
            "crashed" => Some(("terminal.press.crashed", go("terminal", "terminal.restart", json!({})))),
            "elsewhere" => {
                Some(("terminal.press.elsewhere", go("terminal", "terminal.bring", json!({ "where": place }))))
            }
            "exited" => Some(("terminal.press.exited", go("terminal", "terminal.new_tab", json!({})))),
            "missing" => {
                Some(("terminal.press.missing", go("terminal", "settings.open", json!({ "page": "mod:terminal" }))))
            }
            "unplaced" => Some(("terminal.press.dropdown", go("terminal", "terminal.show", json!({})))),
            _ => None,
        };
        let alarm = matches!(what, "crashed" | "missing");
        let mut say = kit::col()
            .items_center()
            .gap(px(l.sm))
            .max_w(px(440.0))
            .child(icon("terminal", 28.0, if alarm { l.error } else { l.dim }, false, l))
            .child(kit::para(line, l.body, l.fg, 3))
            .when(!detail.is_empty(), |el| el.child(kit::para(detail, l.caption, l.dim, 3)));
        if let Some((label, on)) = press {
            say = say.child(button("terminal-press", "", label, what != "missing", on, ui));
        }
        pane = pane.child(say);
    }
    el.child(pane).into_any_element()
}
