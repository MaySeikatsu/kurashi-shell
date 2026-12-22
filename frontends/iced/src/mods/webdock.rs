//! Pinned sites and views (docs/ux/webdock.md of the main shell). A page is drawn by the web engine, a program of its own
//! whose window stands over the well of the card or the sidebar; a view is another mod's panel, drawn here.

use el::{
    AnyElement, App, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};
use kurashi_client::{Look as _, Value, json};

use super::{BASE, Do, Glance, Native, Told, ask, button, go, key, open, or, own, put, state, well};
use crate::{
    kit, store,
    ui::{Ui, app_icon, picture},
    windows::{self, Kind},
};

pub const MOD: Native = Native { id: "webdock", host: true, width: 460.0, glance, panel: Some(panel), ..BASE };

fn pin<'a>(d: &'a Value, id: &str) -> Option<&'a Value> {
    d.list("pins").iter().find(|p| p.text("id") == id && !id.is_empty())
}

fn title(p: &Value) -> &str {
    or(p, "title", p.text("id"))
}

fn glance(ui: &mut Ui) -> Option<Glance> {
    let l = ui.l;
    let d = own("webdock", ui);
    let here = d.at("available").and_then(Value::as_bool) != Some(false);
    let out = or(&d, "mode", "hidden") != "hidden";
    let plays = |p: &&Value| p.on("audible") && p.has("page_title");
    let playing = d
        .on("bar_playing")
        .then(|| pin(&d, d.text("shown")).filter(plays).or(d.list("pins").iter().find(plays)))
        .flatten();
    let site = playing.or_else(|| pin(&d, d.text("shown")).filter(|_| d.on("bar_site")));
    let mut g =
        Glance::new("web_asset", playing.map_or("", |p| p.text("page_title")).to_owned(), open("webdock"), ui);
    g.filled = out;
    if out {
        g.ink = l.accent;
    }
    g.dim = !here;
    if let Some(p) = site {
        g.lead = Some(face(p, l.icon, l));
    }
    let mut said = vec![
        ui.tr("webdock.dock.widget"),
        ui.tr(if out { "webdock.dock.widget.open" } else { "webdock.dock.widget.closed" }),
    ];
    if d.on("pinned") {
        said.push(ui.tr("webdock.dock.widget.pinned"));
    }
    if let Some(p) = playing {
        said.push(ui.trf("webdock.dock.widget.playing", &[("site", title(p)), ("title", p.text("page_title"))]));
    } else if let Some(p) = site {
        said.push(ui.trf("webdock.dock.widget.site", &[("site", title(p))]));
    }
    g.a11y = if here { said.join(", ").into() } else { ui.tr("webdock.dock.unavailable") };
    g.middle = Some(go("webdock", "webdock.toggle", json!({ "output": ui.output })));
    Some(g)
}

fn face(p: &Value, side: f32, l: &crate::look::Look) -> AnyElement {
    picture(p.text("icon"), side, 4.0).unwrap_or_else(|| app_icon("", title(p), side, l))
}

fn place(told: Told, cx: &mut App) {
    let (card, args) = match told {
        Told::Rests(s, fresh) => {
            let mut args = json!({ "on": true, "output": s.output, "width": s.width, "height": s.height });
            let card = !matches!(s.kind, Kind::Sidebar(_));
            if let Kind::Sidebar(side) = s.kind {
                let right = side == kurashi_client::Edge::Right;
                args["side"] = json!(if right { "right" } else { "left" });
                args["inset"] = json!(if right { s.screen.0 - s.x - s.width } else { s.x });
                args["top"] = json!(s.y);
            } else {
                args["x"] = json!(s.x);
                args["y"] = json!(s.y);
            }
            if fresh {
                args["fresh"] = json!(true);
            }
            (card, args)
        }
        Told::Moves(s) => (!matches!(s.kind, Kind::Sidebar(_)), json!({ "on": false })),
        Told::Closed(s) => match s.kind {
            Kind::Sidebar(_) => (false, json!({ "on": false })),
            _ => (true, json!({ "on": false, "closed": true })),
        },
    };
    store::act(if card { "webdock.card" } else { "webdock.sidebar" }, args, cx);
}

#[derive(Default)]
struct Panel {
    /// The pin whose menu stands in the well.
    menu: String,
    /// How often the page asked the card to close, when it opened.
    closes: Option<i64>,
}

fn panel(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("webdock", ui);
    let here = windows::here(ui.window, ui.cx);
    let side = matches!(here, Some((Kind::Sidebar(e), ..)) if e.is_side());
    let card = matches!(here, Some((Kind::Stage, ..)));
    let at = state::<Panel>("webdock", ui);
    let of = d.get(if card { "card" } else { "sidebar" }).cloned().unwrap_or_default();
    if card && !d.is_null() {
        let closes = of.int("close");
        match at.read(ui.cx).closes {
            None => at.update(ui.cx, |p, _| p.closes = Some(closes)),
            Some(seen) if closes > seen => {
                at.update(ui.cx, |p, _| p.closes = Some(closes));
                store::act("ui.close", json!({}), ui.cx);
            }
            _ => {}
        }
    }
    let listed: Vec<&Value> = d.list("pins").iter().filter(|p| !p.on("temporary")).collect();
    let chosen = match of.text("pin") {
        "" => listed.first().map_or("", |p| p.text("id")).to_owned(),
        id => id.to_owned(),
    };
    let chosen_pin = pin(&d, &chosen);
    let choose = |id: &str| {
        let action = match () {
            _ if side => "webdock.sidebar_select",
            _ if card => "webdock.card_select",
            _ => "webdock.open",
        };
        go("webdock", action, json!({ "pin": id }))
    };
    let menu = at.read(ui.cx).menu.clone();
    let mut row = kit::row().id("webdock-pins").flex_1().min_w_0().gap(px(l.xs)).overflow_x_scroll();
    for p in &listed {
        let id = p.text("id").to_owned();
        let mut a11y = title(p).to_owned();
        if p.has("error") {
            a11y += &format!(", {}", ui.tr("webdock.dock.state.error"));
        } else if p.on("loaded") {
            a11y += &format!(", {}", ui.tr("webdock.dock.state.loaded"));
        }
        let on = choose(&id);
        let ask_menu = put(&at, move |s: &mut Panel| s.menu = id.clone());
        row = row.child(
            kit::press(
                SharedString::from(format!("pin-{}", p.text("id"))),
                if p.text("id") == chosen { l.selected } else { l.low },
                l.high,
                l.highest,
                l,
            )
            .role(el::Role::Tab)
            .aria_label(SharedString::from(a11y))
            .aria_selected(p.text("id") == chosen)
            .relative()
            .size(px(40.0))
            .flex_none()
            .justify_center()
            .rounded(px(l.r_sm))
            .child(face(p, 24.0, l))
            .when(p.on("loaded") || p.has("error"), |el| {
                let ink = if p.has("error") { l.error } else { l.accent };
                el.child(div().absolute().right(px(3.0)).top(px(3.0)).size(px(5.0)).rounded(px(3.0)).bg(ink))
            })
            .on_click(move |_, _, cx| on(cx))
            .on_mouse_down(MouseButton::Right, move |_, _, cx| {
                cx.stop_propagation();
                ask_menu(cx);
            }),
        );
    }
    let browse =
        json!({ "place": if card { "card" } else if side { "sidebar" } else { "edge" }, "output": ui.output });
    let mut keys = kit::row().flex_none().child(key(
        "webdock-add",
        "add",
        "webdock.browse",
        go("webdock", "webdock.browse", browse),
        ui,
    ));
    if card {
        let shell = ui.doc("runtime.ui");
        let kept = shell.has("kept") && shell.text("kept") == shell.text("panel");
        let label = ui.tr(if kept { "webdock.keep.card_off" } else { "webdock.keep.card" });
        keys = keys.child(
            kit::icon_button("webdock-keep", "push_pin", label, 28.0, kept, l)
                .on_click(move |_, _, cx| ask("webdock", "ui.keep", json!({ "on": !kept }), cx)),
        );
        let size = or(&d, "card_size", "dock").to_owned();
        let size = ui.tr(&format!("mods.webdock.card_size.{size}"));
        let label = ui.trf("webdock.card_size.key", &[("size", &size)]);
        let forced = d.has("forced.card_size");
        keys = keys.child(
            kit::icon_button("webdock-size", "resize", label, 28.0, false, l)
                .when(forced, |el| el.opacity(crate::ink::faded(0.5)))
                .when(!forced, |el| el.on_click(|_, _, cx| ask("webdock", "webdock.card_size", json!({}), cx))),
        );
    }
    keys = keys.child(key(
        "webdock-settings",
        "settings",
        "webdock.dock.settings",
        super::settings("mods.webdock.pins"),
        ui,
    ));
    let head = kit::row().w_full().gap(px(l.sm)).child(row).child(keys);

    // What the well holds: a pin's menu, another mod's view, a word, or nothing under the page itself.
    let tall = match or(&d, "card_size", "dock") {
        _ if !card => 520.0,
        "phone" => 724.0,
        "tablet" => 864.0,
        "wide" => 684.0,
        _ => d.get("sizes").and_then(|s| s.get(ui.output)).map_or(788.0, |s| s.num("height") as f32 - 36.0),
    };
    let most = f32::from(ui.window.viewport_size().height) - 260.0;
    let pane = div()
        .relative()
        .w_full()
        .h(px(tall.min(most.max(240.0))))
        .rounded(px(l.r_lg))
        .bg(l.high)
        .border_1()
        .border_color(l.line)
        .overflow_hidden();
    let mut el = kit::col().w_full().gap(px(l.sm)).child(head);
    if let Some(p) = pin(&d, &menu) {
        let i = listed.iter().position(|q| q.text("id") == menu).unwrap_or(0);
        return el.child(pane.h_auto().p(px(l.md)).child(options(p, i, listed.len(), &at, ui))).into_any_element();
    }
    let view = chosen_pin.filter(|p| p.text("kind") == "view").and_then(|p| p.text("target").strip_prefix("mod:"));
    if let Some(part) = view.filter(|part| !part.starts_with("webdock:")) {
        let part = part.to_owned();
        let body = super::panel(&part, ui);
        return el.child(pane.h_auto().p(px(l.md)).child(body)).into_any_element();
    }
    let elsewhere = of.text("elsewhere");
    let web = chosen_pin.is_some_and(|p| p.text("kind") == "web");
    let host = or(&d, "host.state", "off");
    let bad = matches!(host, "missing" | "failed");
    let word = match () {
        _ if d.is_null() => "webdock.dock.unavailable",
        _ if chosen_pin.is_none() => "webdock.empty",
        _ if !web => "webdock.view.gone",
        _ if host == "missing" => "webdock.host.missing",
        _ if host == "failed" => or(&d, "host.reason", "webdock.dock.host.failed"),
        _ if elsewhere == "edge" => "webdock.edge.elsewhere",
        _ if elsewhere == "card" => "webdock.card.elsewhere",
        _ if !elsewhere.is_empty() => "webdock.side.elsewhere",
        _ if !card && !side => "webdock.side.unplaced",
        _ if host != "ready" => "webdock.host.starting",
        _ if chosen_pin.is_some_and(|p| p.on("loaded")) => "",
        _ => "webdock.loading",
    };
    let press: Option<(&str, Do)> = match () {
        _ if d.is_null() => None,
        _ if chosen_pin.is_none() => Some(("webdock.dock.empty.add", super::settings("mods.webdock.pins"))),
        _ if web && !bad && !elsewhere.is_empty() => Some(("webdock.elsewhere.here", choose(&chosen))),
        _ if web && !card && !side => {
            Some(("webdock.side.at_edge", go("webdock", "webdock.open", json!({ "pin": chosen }))))
        }
        _ => None,
    };
    let mut say = kit::col().size_full().items_center().justify_center().gap(px(l.sm)).p(px(l.lg));
    if !word.is_empty() {
        let text = ui.tr(word);
        say = say.child(kit::para(text, l.body, if bad { l.error } else { l.dim }, 4));
    }
    if let Some((label, on)) = press {
        say = say.child(button("webdock-press", "", label, true, on, ui));
    }
    let mut pane = pane.child(say);
    if (card || side) && web {
        pane = pane.child(well("webdock-well", place, ui));
    }
    el = el.child(pane);
    el.into_any_element()
}

/// What can be done with a pin.
fn options(p: &Value, i: usize, count: usize, at: &el::Entity<Panel>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let id = p.text("id").to_owned();
    let (free, site, loaded) = (!p.has("forced_by"), p.text("kind") == "web", p.on("loaded"));
    let close = put(at, |s: &mut Panel| s.menu.clear());
    let mut el = kit::col()
        .w_full()
        .gap(px(l.sm))
        .child(kit::text(title(p).to_owned(), l.title, l.fg).font_weight(l.bold()));
    let mut line = Vec::new();
    if p.on("background") && site {
        line.push(ui.tr("webdock.pin.background").to_string());
    }
    if !free {
        line.push(format!("{} {}", ui.tr("webdock.dock.forced"), p.text("forced_by")));
    }
    if site && !loaded {
        line.push(ui.tr("webdock.menu.not_loaded").to_string());
    }
    if !line.is_empty() {
        el = el.child(kit::para(line.join(" · "), l.caption, l.dim, 3));
    }
    let bar = p.on("bar");
    let ways = [
        (
            "webdock.dock.move_up",
            "webdock.move",
            json!({ "pin": id, "to": i.saturating_sub(1) }),
            free && i > 0,
            true,
        ),
        ("webdock.dock.move_down", "webdock.move", json!({ "pin": id, "to": i + 1 }), free && i + 1 < count, true),
        ("webdock.dock.remove", "webdock.remove", json!({ "pin": id }), free, true),
        ("webdock.menu.reload", "webdock.reload", json!({ "pin": id }), loaded, site),
        ("webdock.menu.unload", "webdock.unload", json!({ "pin": id }), loaded, site),
        ("webdock.menu.retarget", "webdock.retarget", json!({ "pin": id }), free && loaded && p.has("at"), site),
        ("webdock.menu.unpin", "webdock.unpin", json!({ "pin": id }), free, site),
        (
            if bar { "webdock.menu.bar_off" } else { "webdock.menu.bar_on" },
            "webdock.bar",
            json!({ "pin": id, "on": !bar }),
            free,
            site,
        ),
        ("webdock.open_browser", "webdock.open_external", json!({ "url": p["target"] }), true, site),
    ];
    let mut keys = kit::row().w_full().flex_wrap().gap(px(l.xs));
    for (label, action, args, on, there) in ways {
        if !there {
            continue;
        }
        let text = ui.tr(label);
        let close = close.clone();
        let key = kit::button(SharedString::from(label), text, false, l);
        keys = keys.child(match on {
            false => key.opacity(crate::ink::faded(0.5)),
            true => key.on_click(move |_, _, cx| {
                ask("webdock", action, args.clone(), cx);
                close(cx);
            }),
        });
    }
    el.child(keys)
        .child(kit::row().child(button("pin-close", "", "webdock.dock.close", true, close, ui)))
        .into_any_element()
}
