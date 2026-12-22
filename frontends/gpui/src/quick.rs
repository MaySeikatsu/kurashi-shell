//! Quick settings: what is, in one line; the switches; the levels; what plays; and a page behind each switch that has more
//! to say. The tiles and their order are the user's `quick.tiles`.

use std::rc::Rc;

use gpui::{
    AnyElement, InteractiveElement, IntoElement, ParentElement, Role as A11y, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};
use kurashi_client::{Look as _, Value, json};

use crate::{
    cards::{self, error, level_row, transport},
    controls::{self, Control, TILES, WIDE, control},
    icons::icon,
    kit, local, store,
    ui::{self, Ui, act, app_icon},
};

fn saved(ui: &mut Ui) -> Vec<String> {
    let set = ui.setting("quick.tiles");
    let mut out: Vec<String> = Vec::new();
    let mut add = |id: &str| {
        let id = if id == "audio" { "volume" } else { id };
        if (TILES.contains(&id) || WIDE.contains(&id)) && !out.iter().any(|o| o == id) {
            out.push(id.to_owned());
        }
    };
    match set.as_array() {
        Some(list) => list.iter().filter_map(Value::as_str).for_each(&mut add),
        None => TILES.iter().filter(|t| !matches!(**t, "mic" | "airplane")).chain(&WIDE).for_each(|t| add(t)),
    }
    out.sort_by_key(|id| WIDE.contains(&id.as_str()));
    out
}

pub fn panel(ui: &mut Ui) -> AnyElement {
    let page_now = local::of(ui.cx).page.clone();
    if !page_now.is_empty() {
        return page(&page_now, ui);
    }
    tiles(ui)
}

/// The tiles alone, as a sidebar shows them; a tile's page takes their place.
pub fn toggles(ui: &mut Ui) -> AnyElement {
    let page_now = local::of(ui.cx).page.clone();
    if !page_now.is_empty() {
        return page(&page_now, ui);
    }
    let mut el = kit::col().gap(px(ui.l.md));
    for pair in saved(ui).iter().filter(|id| TILES.contains(&id.as_str())).collect::<Vec<_>>().chunks(2) {
        el = el.child(pair_row(pair, false, ui));
    }
    el.child(mod_tiles(ui)).into_any_element()
}

fn pair_row(pair: &[&String], editing: bool, ui: &mut Ui) -> gpui::Div {
    let mut row = kit::row().w_full().gap(px(ui.l.sm));
    for id in pair {
        if let Some(c) = control(id, ui) {
            row = row.child(tile(&c, editing, ui));
        }
    }
    row.when(pair.len() == 1, |el| el.child(div().flex_1()))
}

/// The tiles and rows, as the card shows them.
pub fn tiles(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let edit = local::of(ui.cx).edit.clone();
    let list = match &edit {
        Some(list) => list.clone(),
        None => saved(ui),
    };
    let editing = edit.is_some();
    let mut card = kit::col().gap(px(l.md)).child(status(editing, ui));
    if editing {
        let hint = ui.tr("quick.edit.tile_hint");
        card = card.child(kit::para(hint, l.caption, l.dim, 2));
    }
    let small: Vec<&String> = list.iter().filter(|id| TILES.contains(&id.as_str())).collect();
    for pair in small.chunks(2) {
        card = card.child(pair_row(pair, editing, ui));
    }
    if !editing {
        card = card.child(mod_tiles(ui));
    }
    for id in list.iter().filter(|id| WIDE.contains(&id.as_str())) {
        let body = match id.as_str() {
            "session" => Some(session(ui)),
            "volume_level" => level_row("volume_level", ui),
            _ => level_row("brightness_level", ui),
        };
        let Some(body) = body else { continue };
        let mut row = kit::row().w_full().gap(px(l.xs)).child(div().flex_1().min_w_0().child(body));
        if editing {
            row = row.child(remove(id, ui));
        }
        card = card.child(row);
    }
    card = card.children(error("volume", ui)).children(error("session", ui));
    if editing {
        return card.child(add_row(&list, ui)).into_any_element();
    }
    let media = ui.doc("svc.media");
    if media.on("available") && !media.text("title").is_empty() {
        let keys = transport(&media, 30.0, ui);
        let label = ui.tr("island.quick.media.open");
        card = card.child(
            kit::row()
                .p(px(l.sm))
                .gap(px(l.sm))
                .rounded(px(l.r_md))
                .bg(l.low)
                .children(ui::picture(media.text("art_url"), 40.0, l.r_sm))
                .child(
                    kit::focusable(div().id("quick-media").cursor_pointer(), l)
                        .role(A11y::Button)
                        .aria_label(label)
                        .flex_1()
                        .min_w_0()
                        .rounded(px(l.r_sm))
                        .child(kit::text(media.text("title").to_owned(), l.body, l.fg).font_weight(l.medium()))
                        .child(kit::text(media.text("artist").to_owned(), l.caption, l.dim))
                        .on_click(act("island.expand", json!({ "face": "media" }))),
                )
                .child(keys),
        );
    }
    card.children(error("media", ui)).into_any_element()
}

fn status(editing: bool, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let mut row = kit::row().w_full().gap(px(2.0));
    let mut words = kit::row().flex_1().min_w_0().flex_wrap();
    if !editing {
        for id in ["wifi", "volume", "power", "focus"] {
            let Some(c) = control(id, ui) else { continue };
            if c.status.is_empty() {
                continue;
            }
            let page = c.page;
            words = words.child(
                kit::press(SharedString::from(format!("st-{id}")), l.high.opacity(0.0), l.high, l.highest, l)
                    .role(A11y::Button)
                    .aria_label(c.status.clone())
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(l.r_sm))
                    .child(kit::text(c.status.clone(), l.label, l.dim).max_w(px(170.0)))
                    .on_click(move |_, _, cx| local::change(cx, |l| l.page = page.into())),
            );
        }
        let label = ui.tr("quick.edit.open");
        row = row.child(words).child(kit::icon_button("edit", "edit", label, 28.0, false, l).on_click(
            |_, window, cx| {
                let _ = window;
                let list = {
                    let set = ui::setting_on("quick.tiles", "", cx);
                    let known = |id: &str| TILES.contains(&id) || WIDE.contains(&id);
                    match set.as_array() {
                        Some(list) => {
                            list.iter().filter_map(Value::as_str).filter(|i| known(i)).map(str::to_owned).collect()
                        }
                        None => TILES.iter().chain(&WIDE).map(|s| (*s).to_owned()).collect::<Vec<_>>(),
                    }
                };
                local::change(cx, |l| l.edit = Some(list));
            },
        ));
        return row.into_any_element();
    }
    let (cancel, done) = (ui.tr("quick.edit.cancel"), ui.tr("quick.edit.done"));
    let heading = ui.tr("quick.edit.open");
    row.gap(px(l.sm))
        .child(kit::text(heading, l.title, l.fg).font_weight(l.bold()).flex_1())
        .child(
            kit::button("edit-cancel", cancel, false, l).on_click(|_, _, cx| local::change(cx, |l| l.edit = None)),
        )
        .child(kit::button("edit-done", done, true, l).on_click(|_, _, cx| {
            let list = local::of(cx).edit.clone().unwrap_or_default();
            // Ids this frontend does not know stay in the list: another one may draw them.
            let mut all = list.clone();
            if let Some(set) = ui::setting_on("quick.tiles", "", cx).as_array() {
                all.extend(
                    set.iter()
                        .filter_map(Value::as_str)
                        .filter(|id| !TILES.contains(id) && !WIDE.contains(id) && *id != "audio")
                        .map(str::to_owned),
                );
            }
            local::set("quick.tiles", json!(all), "quick.tiles", "quick.edit.refused", cx);
            local::change(cx, |l| l.edit = None);
        }))
        .into_any_element()
}

fn edit_list(cx: &mut gpui::App, f: impl FnOnce(&mut Vec<String>)) {
    local::change(cx, |l| {
        if let Some(list) = &mut l.edit {
            f(list);
        }
    });
}

fn remove(id: &str, ui: &mut Ui) -> AnyElement {
    let name = ui.tr(&format!("layout.module.{id}"));
    let label = ui.trf("quick.edit.remove", &[("name", &name)]);
    let id = id.to_owned();
    kit::icon_button(SharedString::from(format!("rm-{id}")), "close", label, 24.0, false, ui.l)
        .on_click(move |_, _, cx| edit_list(cx, |list| list.retain(|i| *i != id)))
        .into_any_element()
}

fn add_row(list: &[String], ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let mut row = kit::row().flex_wrap().gap(px(l.xs));
    for id in TILES.iter().chain(&WIDE).filter(|id| !list.iter().any(|i| i == *id)) {
        let name = match control(id, ui) {
            Some(c) => c.label,
            None => ui.tr(&format!("layout.module.{id}")),
        };
        let id = *id;
        row = row.child(
            kit::chip(SharedString::from(format!("add-{id}")), format!("+ {name}"), false, l)
                .on_click(move |_, _, cx| edit_list(cx, |list| list.push(id.to_owned()))),
        );
    }
    row.into_any_element()
}

/// One switch: the icon turns it, the words open its page. A look may say otherwise with `quick.click`.
fn tile(c: &Control, editing: bool, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let lit = c.on && !c.inert() && c.toggles;
    let p = ui.m.on(("tile", c.id), lit).clamp(0.0, 1.0);
    let line = c.line(ui.cx);
    let failed = local::failed(c.id, ui.cx).is_some();
    let busy = local::pending(c.id, ui.cx);
    let (off, full, over) = colors(l);
    let ground = off.blend(full.opacity(p));
    let ink = if lit { over } else { l.fg };
    let quiet = if failed {
        l.error
    } else if lit {
        ink.opacity(0.8)
    } else {
        l.dim
    };
    let radius = l.t.num("quick.tile.radius", l.r_md);
    let (page, turn, able) = (c.page, c.switch(), c.can_switch());
    let id = c.id;
    let body = kit::row()
        .id(SharedString::from(format!("tile-{id}")))
        .flex_1()
        .min_w_0()
        .h(px(56.0))
        .rounded(px(radius))
        .bg(ground)
        .relative()
        .children(crate::decor::over("button", radius, lit, l))
        .when(crate::showcase::on(), |el| el.border_t_1().border_color(l.fg))
        .when(c.inert(), |el| el.opacity(0.55))
        .when(busy, |el| el.opacity(0.7));
    if editing {
        let step = |d: isize| {
            move |cx: &mut gpui::App| {
                edit_list(cx, |list| {
                    if let Some(at) = list.iter().position(|i| i == id)
                        && let Some(to) = at.checked_add_signed(d).filter(|to| *to < list.len())
                        && TILES.contains(&list[to].as_str())
                    {
                        list.swap(at, to);
                    }
                })
            }
        };
        let (back, on) = (step(-1), step(1));
        let (kb, kf) = (step(-1), step(1));
        let key = |name: &str, k: &str| {
            kit::icon_button(SharedString::from(format!("{k}-{id}")), name, c.label.clone(), 24.0, false, l)
        };
        return kit::focusable(body, l)
            .px(px(l.xs))
            .on_key_down(move |e, _, cx| match e.keystroke.key.as_str() {
                "left" | "up" if e.keystroke.modifiers.alt => kb(cx),
                "right" | "down" if e.keystroke.modifiers.alt => kf(cx),
                "delete" => edit_list(cx, |list| list.retain(|i| i != id)),
                _ => {}
            })
            .child(key("chevron_left", "back").on_click(move |_, _, cx| back(cx)))
            .child(kit::text(c.label.clone(), l.label, ink).flex_1())
            .child(key("chevron_right", "on").on_click(move |_, _, cx| on(cx)))
            .child(remove(id, ui))
            .into_any_element();
    }
    let turn: Do =
        if able { Rc::new(turn) } else { Rc::new(move |cx| local::change(cx, |l| l.page = page.into())) };
    let page: Do = Rc::new(move |cx| local::change(cx, |l| l.page = page.into()));
    halves(body, id, (&c.icon, c.label.clone(), line), (lit, c.on), (ink, quiet), (turn, page), l)
}

type Do = crate::mods::Do;

/// The glyph of a tile switches, the rest of it opens its page.
fn halves(
    body: gpui::Stateful<gpui::Div>,
    id: &str,
    (glyph, label, line): (&str, SharedString, SharedString),
    (lit, on): (bool, bool),
    (ink, quiet): (gpui::Hsla, gpui::Hsla),
    (turn, page): (Do, Do),
    l: &crate::look::Look,
) -> AnyElement {
    let radius = l.t.num("quick.tile.radius", l.r_md);
    let a11y = SharedString::from(format!("{label}: {line}"));
    let clear = ink.opacity(0.0);
    let press = |part: &str| {
        let id = SharedString::from(format!("{part}-{id}"));
        kit::press(id, clear, ink.opacity(0.08), ink.opacity(0.14), l)
            .aria_label(a11y.clone())
            .h_full()
            .rounded(px(radius))
    };
    body.child(
        press("sw")
            .role(A11y::Switch)
            .aria_toggled(on.into())
            .w(px(48.0))
            .flex_none()
            .justify_center()
            .map(|el| {
                if crate::showcase::on() {
                    return el.child(crate::showcase::point(on, ink));
                }
                el.child(icon(glyph, l.icon + 4.0, ink, lit, l))
            })
            .on_click(move |_, _, cx| turn(cx)),
    )
    .child(
        press("pg")
            .role(A11y::Button)
            .flex_1()
            .min_w_0()
            .pr(px(l.sm))
            .child(
                kit::col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        kit::text(label, if crate::showcase::on() { l.title } else { l.label }, ink)
                            .font_weight(l.bold()),
                    )
                    .child(kit::text(line, l.caption, quiet)),
            )
            .child(icon("chevron_right", l.icon - 2.0, quiet, false, l))
            .on_click(move |_, _, cx| page(cx)),
    )
    .into_any_element()
}

/// A tile that is off, one that is on, and the ink on that. (The showcase sets no tile: a rule, and full ink for what is on.)
fn colors(l: &crate::look::Look) -> (gpui::Hsla, gpui::Hsla, gpui::Hsla) {
    if crate::showcase::on() {
        return (l.surface, l.accent, l.on_accent);
    }
    let on = l.c("quick.tile.on.bg", l.accent);
    (l.c("quick.tile.bg", l.high), on, l.c("quick.tile.on.fg", l.on_accent))
}

/// The tiles the mods bring, two to a row, after the shell's own.
fn mod_tiles(ui: &mut Ui) -> gpui::Div {
    let l = ui.l;
    let mut card = kit::col().gap(px(l.sm));
    let mut tiles = crate::mods::tiles(ui).into_iter().peekable();
    while tiles.peek().is_some() {
        let mut row = kit::row().w_full().gap(px(l.sm));
        for _ in 0..2 {
            let Some(t) = tiles.next() else {
                row = row.child(div().flex_1());
                continue;
            };
            let p = ui.m.on(("tile", t.id), t.on).clamp(0.0, 1.0);
            let (off, full, over) = colors(l);
            let ground = off.blend(full.opacity(p));
            let ink = if t.on { over } else { l.fg };
            let radius = l.t.num("quick.tile.radius", l.r_md);
            let body = kit::row()
                .id(SharedString::from(format!("tile-{}", t.id)))
                .flex_1()
                .min_w_0()
                .h(px(56.0))
                .rounded(px(radius))
                .bg(ground)
                .relative()
                .children(crate::decor::over("button", radius, t.on, l))
                .when(crate::showcase::on(), |el| el.border_t_1().border_color(l.fg));
            let quiet = if t.on { ink.opacity(0.8) } else { l.dim };
            let words = (&*t.icon, t.label, t.line);
            row = row.child(halves(body, t.id, words, (t.on, t.on), (ink, quiet), (t.press, t.page), l));
        }
        card = card.child(row);
    }
    card
}

fn session(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let ok = ui.doc("svc.session").on("available");
    let armed = local::of(ui.cx).armed == "session.suspend";
    let keys = [
        ("session.lock", "island.quick.session.lock"),
        (
            "session.suspend",
            if armed { "frontend.session.confirm.suspend" } else { "island.quick.session.suspend" },
        ),
        ("session.menu", "island.quick.session.power_menu"),
    ];
    let mut row = kit::row().w_full().gap(px(l.xs));
    for (action, label) in keys {
        let label = ui.tr(label);
        let key = kit::button(SharedString::from(format!("q-{action}")), label, false, l).flex_1().min_w_0();
        row = row.child(if !ok && action != "session.menu" {
            key.opacity(0.4)
        } else {
            key.on_click(move |_, _, cx| {
                let args = if action == "session.suspend" { json!({ "confirm": true }) } else { json!({}) };
                if action != "session.suspend" || local::armed("session.suspend", cx) {
                    local::request("session", action, args, "island.quick.session.failed", cx);
                }
            })
        });
    }
    if ok {
        return row.into_any_element();
    }
    let why = ui.tr("frontend.session.unavailable");
    kit::col().gap(px(l.xs)).child(row).child(kit::para(why, l.caption, l.dim, 3)).into_any_element()
}

/// A control as one line with a switch.
pub fn switch_row(c: &Control, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let p = ui.m.on(("row", c.id), c.on);
    let line = c.line(ui.cx);
    let able = c.can_switch();
    let turn = c.switch();
    kit::row()
        .w_full()
        .gap(px(l.sm))
        .children(crate::showcase::glyph(icon(&c.icon, l.icon + 2.0, if c.on { l.accent } else { l.dim }, c.on, l)))
        .child(
            kit::col()
                .flex_1()
                .min_w_0()
                .child(kit::text(c.label.clone(), l.body, l.fg))
                .child(kit::text(line, l.caption, l.dim)),
        )
        .child(
            kit::toggle(SharedString::from(format!("row-{}", c.id)), c.on, p, !able, c.label.clone(), l)
                .on_click(move |_, _, cx| turn(cx)),
        )
        .into_any_element()
}

fn choice(
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    lit: bool,
    ui: &Ui,
) -> gpui::Stateful<gpui::Div> {
    let name = if lit { "radio_button_checked" } else { "radio_button_unchecked" };
    kit::line(id.into(), Some(name), title, detail, lit, ui.l)
}

/// The page behind a switch.
pub fn page(name: &str, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let main = match name {
        "wifi" => "wifi",
        "bluetooth" => "bluetooth",
        "audio" => "volume",
        "power" => "power",
        "display" => "brightness",
        "focus" => "focus",
        "night" => "nightlight",
        "caffeine" => "caffeine",
        "dark" => "darkmode",
        "recorder" => "recorder",
        _ => return tiles(ui),
    };
    let Some(c) = control(main, ui) else { return tiles(ui) };
    // Opened from its own module in the bar there is no page before it.
    let inside = ui.doc("runtime.ui").text("panel") == "quick" && local::of(ui.cx).by.is_empty();
    let back = ui.tr("island.quick.back");
    let head = kit::row()
        .w_full()
        .gap(px(l.xs))
        .when(inside, |el| {
            el.child(
                kit::icon_button("page-back", "arrow_back", back, 30.0, false, l)
                    .on_click(|_, _, cx| local::change(cx, |l| l.page = "".into())),
            )
        })
        .child(kit::text(c.label.clone(), l.title, l.fg).font_weight(l.bold()).flex_1());
    let mut el = kit::col().gap(px(l.md)).child(head);
    if name != "display" && name != "power" {
        el = el.child(switch_row(&c, ui)).children(error(c.id, ui));
    } else if c.inert() {
        el = el.child(kit::para(c.reason.clone(), l.body, l.dim, 3));
    }
    el = match name {
        "wifi" => el.child(networks(ui)),
        "bluetooth" => el.child(devices(ui)),
        "audio" => {
            let row = level_row("volume_level", ui);
            el.children(row).child(sound(ui))
        }
        "power" => el.child(power(ui)),
        "display" => {
            let row = level_row("brightness_level", ui);
            let night = control("nightlight", ui).map(|c| switch_row(&c, ui));
            el.children(row).children(night)
        }
        "focus" => el.child(focus(ui)),
        "night" => el.child(night(ui)),
        "caffeine" => el.child(awake(ui)),
        "dark" => el.child(schemes(ui)),
        _ => el.child(record(ui)),
    };
    if !c.settings.is_empty() {
        let more = ui.tr("quick.page.settings");
        let page = c.settings;
        el = el.child(kit::row().child(kit::button("page-settings", more, false, l).on_click(move |_, _, cx| {
            store::act("ui.close", json!({}), cx);
            ui::open_settings(page, cx);
        })));
    }
    el.into_any_element()
}

fn networks(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let scan = ui.doc("svc.network.scan");
    let heading = ui.tr("island.quick.wifi.networks");
    let mut el = kit::col().gap(px(2.0)).child(kit::heading(heading, l)).children(error("join", ui));
    if scan.at("available") == Some(&Value::Bool(false)) {
        let why = ui.tr(scan.text("reason"));
        return el.child(kit::para(why, l.body, l.dim, 3)).into_any_element();
    }
    let list = scan.list("networks");
    if list.is_empty() {
        let line =
            ui.tr(if scan.has("available") { "island.quick.wifi.none" } else { "island.quick.wifi.scanning" });
        return el.child(kit::text(line, l.body, l.dim)).into_any_element();
    }
    for n in list.iter().take(8) {
        let ssid = n.text("ssid").to_owned();
        let kind = ui.tr(if n.on("secure") { "island.quick.wifi.secured" } else { "island.quick.wifi.open" });
        let active = n.on("active");
        let line = match (active, n.on("known")) {
            (true, _) => "island.quick.wifi.line_active",
            (_, true) => "island.quick.wifi.line_saved",
            _ => "island.quick.wifi.line_new",
        };
        let line = ui.trf(line, &[("s", &kind)]);
        let bars = match n.num("strength") {
            s if s > 75.0 => "signal_wifi_4_bar",
            s if s > 50.0 => "network_wifi_3_bar",
            s if s > 25.0 => "network_wifi_2_bar",
            _ => "network_wifi_1_bar",
        };
        el = el.child(
            kit::line(SharedString::from(format!("net-{ssid}")), Some(bars), ssid.clone(), line, active, l)
                .on_click(move |_, _, cx| {
                    if active {
                        local::request(
                            "join",
                            "network.disconnect",
                            json!({}),
                            "island.quick.wifi.disconnect_failed",
                            cx,
                        );
                    } else {
                        let args = json!({ "ssid": ssid });
                        local::request("join", "network.connect", args, "island.quick.wifi.connect_failed", cx);
                    }
                }),
        );
    }
    if local::pending("join", ui.cx) {
        let wait = ui.tr("island.quick.connecting");
        el = el.child(kit::text(wait, l.caption, l.dim));
    }
    if let Some(air) = control("airplane", ui).filter(|c| !c.inert()) {
        el = el.child(div().pt(px(l.sm)).child(switch_row(&air, ui)));
    }
    el.into_any_element()
}

fn devices(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = ui.doc("svc.bluetooth");
    let mut el = kit::col().gap(px(2.0)).children(error("bt", ui));
    if !d.on("powered") {
        let line = ui.tr("frontend.bt.off_hint");
        return el.child(kit::para(line, l.body, l.dim, 2)).into_any_element();
    }
    let scanning = d.on("discovering");
    for (paired, heading) in [(true, "frontend.bt.devices"), (false, "frontend.bt.nearby")] {
        let list: Vec<&Value> = d.list("devices").iter().filter(|d| d.on("paired") == paired).collect();
        if list.is_empty() && !paired {
            continue;
        }
        let heading = ui.tr(heading);
        el = el.child(kit::heading(heading, l).pt(px(l.xs)));
        if list.is_empty() {
            let none = ui.tr("frontend.bt.none");
            el = el.child(kit::text(none, l.body, l.dim));
        }
        for device in list {
            let address = device.text("address").to_owned();
            let on = device.on("connected");
            let state = ui.tr(match (on, paired) {
                (true, _) => "frontend.bt.connected",
                (_, true) => "frontend.bt.paired",
                _ => "frontend.bt.new",
            });
            let line = match device.maybe("battery") {
                Some(b) => SharedString::from(format!("{state} · {b} %")),
                None => state,
            };
            let name = match device.text("icon") {
                "input-keyboard" => "keyboard",
                "input-mouse" => "mouse",
                "input-gaming" => "sports_esports",
                "phone" => "smartphone",
                "computer" => "computer",
                i if i.starts_with("audio") => "headphones",
                _ => "bluetooth",
            };
            let action = if on { "bluetooth.disconnect" } else { "bluetooth.connect" };
            el = el.child(
                kit::line(
                    SharedString::from(address.clone()),
                    Some(name),
                    device.text("name").to_owned(),
                    line,
                    on,
                    l,
                )
                .on_click(move |_, _, cx| {
                    local::request("bt", action, json!({ "address": address }), "frontend.bt.failed", cx)
                }),
            );
        }
    }
    let label = ui.tr(if scanning { "frontend.bt.scan_stop" } else { "frontend.bt.scan" });
    el.child(kit::row().pt(px(l.xs)).child(kit::button("bt-scan", label, scanning, l).on_click(move |_, _, cx| {
        local::request("bt", "bluetooth.scan", json!({ "on": !scanning }), "frontend.bt.failed", cx)
    })))
    .into_any_element()
}

/// Outputs, the microphone and its inputs, and each application's own level.
pub fn sound(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = ui.doc("svc.audio");
    let mut el = kit::col().gap(px(2.0));
    if !d.on("available") {
        let why = ui.tr("island.quick.audio.unavailable");
        return el.child(kit::para(why, l.body, l.dim, 3)).into_any_element();
    }
    for (list, heading, none, action, fallback) in [
        (
            "sinks",
            "island.quick.audio.output",
            "island.quick.audio.none",
            "audio.sink.default",
            "island.quick.audio.failed",
        ),
        (
            "sources",
            "island.quick.audio.input",
            "island.quick.audio.no_input",
            "audio.source.default",
            "island.quick.audio.source_failed",
        ),
    ] {
        let heading = ui.tr(heading);
        el = el.child(kit::heading(heading, l).pt(px(l.sm)));
        let items = d.list(list);
        if items.is_empty() {
            let none = ui.tr(none);
            el = el.child(kit::text(none, l.body, l.dim));
        }
        for item in items {
            let (id, on) = (item.int("id"), item.on("default"));
            let name = match item.text("description") {
                "" => item.text("name"),
                name => name,
            };
            let row = choice(format!("{list}-{id}"), name.to_owned(), "", on, ui);
            el = el.child(row.on_click(move |_, _, cx| {
                if !on {
                    local::request("sound", action, json!({ "id": id }), fallback, cx);
                }
            }));
        }
    }
    if let Some(mic) = control("mic", ui).filter(|c| !c.inert()) {
        el = el.child(div().pt(px(l.xs)).child(switch_row(&mic, ui))).children(error("mic", ui));
    }
    el = el.children(error("sound", ui));
    let heading = ui.tr("island.quick.audio.apps");
    el = el.child(kit::heading(heading, l).pt(px(l.sm)));
    let streams = d.list("streams");
    if streams.is_empty() {
        let none = ui.tr("island.quick.audio.no_apps");
        el = el.child(kit::text(none, l.body, l.dim));
    }
    for s in streams {
        let (id, muted) = (s.int("id"), s.on("muted"));
        let app = s.text("app").to_owned();
        let v = s.num("volume") as f32;
        let mute =
            ui.trf(if muted { "island.volume.app.unmute" } else { "island.volume.app.mute" }, &[("app", &app)]);
        let set: kit::OnValue = Rc::new(move |v, _, cx| {
            store::act("audio.stream.volume", json!({ "id": id, "value": v }), cx);
        });
        let slider = kit::slider(("stream", id as usize), v, false, app.clone(), set, l, ui.window, ui.cx);
        el = el.child(
            kit::row()
                .w_full()
                .gap(px(l.sm))
                .child(app_icon(if s.has("icon") { s.text("icon") } else { &app }, &app, 22.0, l))
                .child(kit::text(app.clone(), l.label, if muted { l.dim } else { l.fg }).w(px(92.0)).flex_none())
                .child(slider)
                .child(
                    kit::icon_button(
                        ("stream-mute", id as usize),
                        if muted { "volume_off" } else { "volume_up" },
                        mute,
                        28.0,
                        false,
                        l,
                    )
                    .on_click(move |_, _, cx| {
                        local::request(
                            "sound",
                            "audio.stream.mute",
                            json!({ "id": id }),
                            "island.quick.audio.stream_failed",
                            cx,
                        )
                    }),
                ),
        );
    }
    el.into_any_element()
}

fn power(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = ui.doc("svc.power");
    let mut el = kit::col().gap(px(l.xs)).children(error("power", ui));
    if !d.on("available") {
        return el.into_any_element();
    }
    if d.on("present") && d.has("percent") {
        let v = (d.num("percent") / 100.0) as f32;
        let state = ui.tr(&format!(
            "island.quick.power.{}",
            match d.text("state") {
                "" => "discharging",
                state => state,
            }
        ));
        let left = controls::time_left(&d, ui);
        let line = if left.is_empty() { state } else { format!("{state} · {left}").into() };
        let color = if v <= 0.1 { l.error } else { l.accent };
        let shown = cards::eased("battery", v, ui);
        el = el.child(
            kit::row().gap(px(l.md)).child(kit::ring(shown, 52.0, 5.0, color, l)).child(
                kit::col()
                    .flex_1()
                    .min_w_0()
                    .child(kit::text(controls::percent(v), l.title, l.fg).font_weight(l.bold()))
                    .child(kit::text(line, l.label, l.dim)),
            ),
        );
    } else {
        let line = ui.tr("island.quick.power.ac");
        el = el.child(kit::text(line, l.body, l.dim));
    }
    let profiles = d.list("profiles");
    if !profiles.is_empty() {
        let heading = ui.tr("island.quick.power.profile");
        el = el.child(kit::heading(heading, l).pt(px(l.sm)));
        for name in profiles.iter().filter_map(Value::as_str) {
            let title = controls::profile_name(name, ui);
            let on = d.text("profile") == name;
            let args = json!({ "name": name });
            el = el.child(choice(format!("profile-{name}"), title, "", on, ui).on_click(move |_, _, cx| {
                local::request("power", "power.profile", args.clone(), "island.quick.power.failed", cx)
            }));
        }
    }
    el.into_any_element()
}

fn focus(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = ui.doc("svc.notifications");
    let mut el = kit::col().gap(px(2.0));
    let holds: Vec<&Value> = d.list("held_by").iter().collect();
    if !holds.is_empty() {
        let heading = ui.tr("island.quick.focus.held");
        el = el.child(kit::heading(heading, l));
        for h in holds {
            let (label, by) = (h.text("label"), h.text("by"));
            let by = by.split(':').next().unwrap_or(by);
            let line = match h.maybe("until") {
                Some(t) => {
                    ui.trf("island.quick.focus.held_until", &[("label", label), ("by", by), ("t", &ui::hhmm(t))])
                }
                None => ui.trf("island.quick.focus.held_one", &[("label", label), ("by", by)]),
            };
            let line = if h.on("waived") {
                let waived = ui.tr("island.quick.focus.waived");
                SharedString::from(format!("{line} ({waived})"))
            } else {
                line
            };
            el = el.child(kit::text(line, l.body, l.fg));
        }
    }
    let heading = ui.tr("island.quick.focus.choose");
    el = el.child(kit::heading(heading, l).pt(px(l.xs)));
    let hour = ui.tr("island.quick.focus.hour");
    let morning = ui.tr("island.quick.focus.tomorrow");
    let always = ui.tr("island.quick.focus.indefinite");
    let timed = d.has("dnd_until");
    let quiet = |until: Option<f64>, cx: &mut gpui::App| {
        let mut args = json!({ "on": true });
        if let Some(until) = until {
            args["until"] = json!(until as i64);
        }
        local::request("focus", "notify.dnd", args, "island.quick.focus.failed", cx);
    };
    el.child(
        kit::line("dnd-hour", Some("schedule"), hour, "", false, l)
            .on_click(move |_, _, cx| quiet(Some(ui::now_ms() + 3_600_000.0), cx)),
    )
    .child(kit::line("dnd-morning", Some("wb_twilight"), morning, "", false, l).on_click(move |_, _, cx| {
        let at = jiff::Zoned::now()
            .tomorrow()
            .and_then(|t| t.date().at(8, 0, 0, 0).to_zoned(jiff::tz::TimeZone::system()))
            .map(|t| t.timestamp().as_millisecond() as f64);
        if let Ok(at) = at {
            quiet(Some(at), cx);
        }
    }))
    .child(
        kit::line("dnd-always", Some("all_inclusive"), always, "", d.on("dnd") && !timed, l)
            .on_click(move |_, _, cx| quiet(None, cx)),
    )
    .into_any_element()
}

fn night(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = ui.doc("svc.nightlight");
    let now = d.text("schedule");
    let heading = ui.tr("power.night.schedule");
    let mut el = kit::col().gap(px(2.0)).child(kit::heading(heading, l)).children(error("night", ui));
    for (id, sub) in
        [("manual", "power.night.schedule.manual_sub"), ("sun", "power.night.schedule.sun_sub"), ("always", "")]
    {
        let title = ui.tr(&format!("power.night.schedule.{id}"));
        let sub = if sub.is_empty() { "".into() } else { ui.tr(sub) };
        el = el.child(choice(format!("night-{id}"), title, sub, now == id, ui).on_click(move |_, _, cx| {
            local::set("night_light.schedule", json!(id), "night", "quick.options.refused", cx)
        }));
    }
    let warmth = ui.tr("power.night.warmth");
    el.child(kit::row().pt(px(l.sm)).child(kit::text(warmth, l.body, l.fg).flex_1()).child(kit::text(
        format!("{} K", d.int("temperature")),
        l.label,
        l.dim,
    )))
    .into_any_element()
}

fn awake(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = ui.doc("svc.idle");
    let list = d.list("inhibitors");
    if list.is_empty() {
        return div().into_any_element();
    }
    let heading = ui.tr("quick.caffeine.others");
    let mut el = kit::col().gap(px(2.0)).child(kit::heading(heading, l));
    for i in list {
        el = el.child(kit::col().child(kit::text(i.text("who").to_owned(), l.body, l.fg)).child(kit::text(
            i.text("why").to_owned(),
            l.caption,
            l.dim,
        )));
    }
    el.into_any_element()
}

fn schemes(ui: &mut Ui) -> AnyElement {
    let ap = ui.l.t.appearance().clone();
    let scheme = ap.text("scheme").to_owned();
    let mut el = kit::col().gap(px(2.0)).children(error("darkmode", ui));
    for id in ["auto", "wallpaper"] {
        let title = ui.tr(&format!("island.quick.tile.dark.{id}"));
        el = el.child(choice(format!("scheme-{id}"), title, "", scheme == id, ui).on_click(move |_, _, cx| {
            local::set("theme.colors.scheme", json!(id), "darkmode", "power.quick.failed", cx)
        }));
    }
    el.into_any_element()
}

fn record(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = ui.doc("svc.recorder");
    let on = d.on("recording");
    if on {
        ui.tick = Some(1000);
    }
    let since = d.maybe("since_ms").unwrap_or_else(ui::now_ms);
    let label = if on {
        ui.trf("quick.recorder.stop", &[("t", &ui::span((ui::now_ms() - since) / 1000.0))])
    } else {
        ui.tr("quick.recorder.start")
    };
    let hint = ui.tr(if on { "quick.recorder.recording_hint" } else { "quick.recorder.idle_hint" });
    let dir = match ui.setting("recorder.directory").as_str() {
        Some(dir) if !dir.is_empty() => dir.to_owned(),
        _ => ui.tr("quick.recorder.videos").to_string(),
    };
    let folder = ui.trf("quick.recorder.folder", &[("dir", &dir)]);
    let mut el =
        kit::col().gap(px(l.xs)).child(kit::para(hint, l.label, l.dim, 3)).child(kit::text(folder, l.label, l.dim));
    if d.has("last") {
        let last = ui.trf("quick.recorder.last", &[("file", d.text("last"))]);
        el = el.child(kit::text(last, l.label, l.dim));
    }
    let (action, args) =
        if on { ("recorder.stop", json!({})) } else { ("recorder.start", json!({ "output": ui.output })) };
    let able = d.on("available") || on;
    let key = kit::button("rec-go", label, true, l).mt(px(l.xs));
    el.child(kit::row().child(if able {
        key.on_click(move |_, _, cx| {
            local::request("recorder", action, args.clone(), "power.quick.record.failed", cx)
        })
    } else {
        key.opacity(0.4)
    }))
    .into_any_element()
}
