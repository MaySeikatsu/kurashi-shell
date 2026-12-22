//! The cards the stage shows: the island's faces, quick settings, the notification centre and the power menu.

use std::rc::Rc;

use gpui::{
    AnyElement, App, IntoElement, ParentElement, Role as A11y, SharedString, StatefulInteractiveElement, Styled,
    div, prelude::FluentBuilder, px,
};
use jiff::civil::{Date, Weekday};
use kurashi_client::{Look as _, Role, Value, json};

use crate::{
    controls::{self, control},
    icons::icon,
    island::{face, face_name},
    kit, local, menu, notes, quick,
    stage::Open,
    store,
    ui::{self, Ui, act, app_icon},
};

pub struct Card {
    pub width: f32,
    pub body: AnyElement,
}

pub fn card(open: &Open, ui: &mut Ui) -> Card {
    let (width, body) = match &*open.panel {
        "island" => match &*open.face {
            "clock" | "" => clock(ui),
            "media" => (400.0, media(ui)),
            "volume" => (380.0, volume(ui)),
            "brightness" => (360.0, brightness(ui)),
            "notifications" => (420.0, notifications(ui)),
            "power" => (360.0, quick::page("power", ui)),
            "bluetooth" => (360.0, quick::page("bluetooth", ui)),
            name => crate::mods::expanded(name, ui).unwrap_or_else(|| (340.0, generic(name, ui))),
        },
        "quick" => (400.0, quick::panel(ui)),
        "notifications" => (420.0, notifications(ui)),
        "session" => (if crate::showcase::on() { 620.0 } else { 540.0 }, session(ui)),
        "tray" => (if open.tray.contains(':') { 380.0 } else { 300.0 }, menu::card(&open.tray, ui)),
        "dock" => (260.0, crate::dock::menu(&open.tray, ui)),
        name if name.starts_with("appearance") => {
            (400.0, menu::appearance(name.split_once(':').map_or("", |(_, pane)| pane), ui))
        }
        name => match name.strip_prefix("mod:") {
            Some(part) => (crate::mods::width(part), crate::mods::panel(part, ui)),
            None => (300.0, title(ui)),
        },
    };
    Card { width, body }
}

/// Escape inside a card: one step back, before it closes. True when there was one.
pub fn back(cx: &mut App) -> bool {
    let l = local::of(cx);
    if l.edit.is_some() {
        local::change(cx, |l| l.edit = None);
        return true;
    }
    if !l.unfolded.is_empty() {
        local::change(cx, |l| l.unfolded = "".into());
        return true;
    }
    if !l.page.is_empty() && l.by.is_empty() {
        local::change(cx, |l| l.page = "".into());
        return true;
    }
    false
}

fn title(ui: &mut Ui) -> AnyElement {
    let name = ui.tr("frontend.stage.title");
    kit::text(name, ui.l.title, ui.l.fg).into_any_element()
}

/// The line under a control that failed.
pub fn error(key: &str, ui: &mut Ui) -> Option<AnyElement> {
    let why = local::failed(key, ui.cx)?;
    Some(kit::para(why, ui.l.label, ui.l.error, 3).into_any_element())
}

fn heading(name: &str, title: SharedString, ui: &Ui) -> gpui::Div {
    kit::row()
        .gap(px(ui.l.sm))
        .children(crate::showcase::glyph(icon(name, ui.l.icon + 3.0, ui.l.accent, true, ui.l)))
        .child(kit::text(title, ui.l.title, ui.l.fg).font_weight(ui.l.bold()).flex_1())
}

/// A face without a card of its own: what the daemon says of it.
fn generic(name: &str, ui: &mut Ui) -> AnyElement {
    let title = face_name(name, ui);
    let f = face(name, ui);
    kit::col()
        .gap(px(ui.l.sm))
        .child(heading(&f.icon, title, ui))
        .child(kit::para(f.text, ui.l.body, ui.l.dim, 4))
        .into_any_element()
}

/// The month's name and year as the locale writes them.
fn month_title(day: Date, locale: &str) -> String {
    if locale.starts_with("ja") {
        format!("{}年{}月", day.year(), day.month())
    } else {
        day.strftime("%B %Y").to_string()
    }
}

fn clock(ui: &mut Ui) -> (f32, AnyElement) {
    let l = ui.l;
    let d = ui.doc("svc.clock");
    let part = |k| if d.has(k) { d.text(k).to_owned() } else { "--".into() };
    let time = format!("{}:{}", part("hh"), part("mm"));
    let head = if crate::showcase::on() {
        kit::col()
            .child(kit::text(d.text("weekday").to_owned(), l.title, l.fg).font_weight(l.medium()))
            .child(crate::showcase::figures("card-clock", &time, 108.0, 800.0, l.fg, ui).ml(px(-7.0)))
    } else {
        kit::row()
            .gap(px(l.md))
            .items_end()
            .child(kit::text(time, l.display * 1.5, l.fg).font_weight(l.bold()).flex_none())
            .child(
                kit::col()
                    .flex_1()
                    .min_w_0()
                    .pb(px(l.xs))
                    .child(kit::text(d.text("weekday").to_owned(), l.body, l.fg).font_weight(l.medium()))
                    .child(kit::text(d.text("date").to_owned(), l.label, l.dim)),
            )
    };
    let month = calendar(ui);
    let day = match &*local::of(ui.cx).day {
        "" => d.text("date").to_owned(),
        day => day.to_owned(),
    };
    // What the mods know of the chosen day, and what they set beside the month.
    let below = crate::mods::slot("clock.expanded.day", &day, ui);
    let beside = crate::mods::slot("clock.expanded.aside", &day, ui);
    let main = kit::col().flex_1().min_w_0().gap(px(l.md)).child(head).child(month);
    let main = main.children(below.into_iter().flat_map(|el| [kit::separator(l).into_any_element(), el]));
    if beside.is_empty() {
        return (340.0, main.into_any_element());
    }
    let beside = kit::col().w(px(250.0)).flex_none().gap(px(l.lg)).children(beside);
    let line = div().w(px(1.0)).flex_none().bg(l.line);
    (640.0, kit::row().items_stretch().gap(px(l.lg)).child(main).child(line).child(beside).into_any_element())
}

/// One month, turned by its keys; today is marked.
pub fn calendar(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let today: Option<Date> = ui.doc("svc.clock").text("date").parse().ok();
    let locale = store::strings(ui.cx).locale().to_owned();
    let turned = local::of(ui.cx).month;
    let chosen = local::of(ui.cx).day.clone();
    let mut card = kit::col().gap(px(l.sm));
    if let Some(today) = today {
        let first = today.first_of_month();
        let first = first.saturating_add(jiff::Span::new().months(turned as i64));
        // (`clock.week_start`: its automatic follows the language)
        let lead = match ui.setting("clock.week_start").as_str().unwrap_or("auto") {
            "sunday" => 1,
            "saturday" => 2,
            "auto" if locale.starts_with("ja") => 1,
            _ => 0,
        };
        let numbers = ui.setting("clock.week_numbers") != Value::Bool(false);
        let column = (i64::from(first.weekday().to_monday_zero_offset()) + lead) % 7;
        let start = first.saturating_sub(jiff::Span::new().days(column));
        let prev = ui.tr("island.clock.prev_month");
        let next = ui.tr("island.clock.next_month");
        let back = ui.tr("island.clock.today");
        let bar = kit::row()
            .gap(px(l.xs))
            .child(kit::text(month_title(first, &locale), l.body, l.fg).font_weight(l.bold()).flex_1())
            .when(turned != 0, |el| {
                el.child(
                    kit::chip("today", back, false, l)
                        .on_click(|_, _, cx| local::change(cx, |l| (l.month, l.day) = (0, "".into()))),
                )
            })
            .child(
                kit::icon_button("prev", "chevron_left", prev, 28.0, false, l)
                    .on_click(|_, _, cx| local::change(cx, |l| l.month -= 1)),
            )
            .child(
                kit::icon_button("next", "chevron_right", next, 28.0, false, l)
                    .on_click(|_, _, cx| local::change(cx, |l| l.month += 1)),
            );
        let mut names = kit::row().when(numbers, |el| el.child(div().w(px(24.0))));
        for i in 0..7 {
            let name = ui.tr(&format!("clock.weekday.{}", (i - lead).rem_euclid(7) + 1));
            names = names.child(div().flex_1().flex().justify_center().child(kit::text(name, l.caption, l.dim)));
        }
        let mut grid = kit::col().gap(px(2.0)).child(names);
        for week in 0..6 {
            let from = start.saturating_add(jiff::Span::new().days(week * 7));
            let monday = from.saturating_add(jiff::Span::new().days(lead));
            let mut line = kit::row().when(numbers, |el| {
                let number = monday.iso_week_date().week().to_string();
                el.child(div().w(px(24.0)).child(kit::text(number, l.caption, l.dim)))
            });
            for i in 0..7 {
                let day = from.saturating_add(jiff::Span::new().days(i));
                let inside = day.month() == first.month();
                let now = day == today;
                let ink = match () {
                    _ if now => l.on_accent,
                    _ if !inside => l.dim.opacity(0.5),
                    _ if matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday) => l.dim,
                    _ => l.fg,
                };
                let iso = SharedString::from(day.to_string());
                let lit = if chosen.is_empty() { now } else { chosen == iso };
                let marks = crate::mods::slot("clock.expanded.daymark", &iso, ui);
                let label = SharedString::from(day.strftime("%-d %B %Y").to_string());
                line = line.child(
                    div().flex_1().flex().justify_center().child(
                        kit::press(
                            iso.clone(),
                            if now { l.accent } else { l.high.opacity(0.0) },
                            l.high,
                            l.highest,
                            l,
                        )
                        .role(A11y::Button)
                        .aria_label(label)
                        .size(px(30.0))
                        .relative()
                        .justify_center()
                        .rounded(px(15.0_f32.min(l.r_full)))
                        .when(lit && !now, |el| el.border_1().border_color(l.accent))
                        .child(
                            kit::text(day.day().to_string(), l.label, ink).when(now, |el| el.font_weight(l.bold())),
                        )
                        .when(!marks.is_empty(), |el| {
                            el.child(
                                kit::row()
                                    .absolute()
                                    .left_0()
                                    .right_0()
                                    .bottom(px(-1.0))
                                    .justify_center()
                                    .gap(px(1.0))
                                    .children(marks.into_iter().take(3)),
                            )
                        })
                        .on_click(move |_, _, cx| {
                            let iso = iso.clone();
                            local::change(cx, |l| l.day = iso)
                        }),
                    ),
                );
            }
            grid = grid.child(line);
        }
        card = card.child(bar).child(grid);
    }
    card.into_any_element()
}

/// Where the player is now, in seconds: the daemon reads it only when something about it changes.
pub fn position(d: &Value) -> Option<f64> {
    let at = d.maybe("position_us")?;
    let since = if d.on("playing") {
        (ui::now_ms() - d.maybe("position_at_ms").unwrap_or_else(ui::now_ms))
            * 1000.0
            * d.maybe("rate").unwrap_or(1.0)
    } else {
        0.0
    };
    let end = d.maybe("length_us").unwrap_or(f64::MAX);
    Some((at + since).clamp(0.0, end) / 1e6)
}

/// Previous, play or pause, next. Each greys where the player does not allow it.
pub fn transport(d: &Value, side: f32, ui: &mut Ui) -> gpui::Div {
    let l = ui.l;
    let playing = d.on("playing");
    let keys = [
        ("media.prev", "skip_previous", "island.media.prev", d.on("can.prev")),
        (
            "media.play_pause",
            if playing { "pause" } else { "play_arrow" },
            if playing { "island.media.pause" } else { "island.media.play" },
            d.on("can.play") || d.on("can.pause"),
        ),
        ("media.next", "skip_next", "island.media.next", d.on("can.next")),
    ];
    let mut row = kit::row().gap(px(l.xs)).flex_none();
    for (action, name, label, can) in keys {
        let label = ui.tr(label);
        let middle = action == "media.play_pause";
        let key = kit::icon_button(action, name, label, if middle { side + 6.0 } else { side }, middle && can, l)
            .rounded(px(((side + 6.0) / 2.0).min(l.r_full)));
        row = row.child(if can {
            key.on_click(move |_, _, cx| local::request("media", action, json!({}), "island.media.failed", cx))
        } else {
            key.opacity(0.35)
        });
    }
    row
}

pub fn media(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = ui.doc("svc.media");
    if !d.on("available") {
        let line = ui.tr("island.media.unavailable");
        return kit::col()
            .child(kit::empty("music_off", "", l))
            .child(kit::para(line, l.body, l.dim, 3))
            .into_any_element();
    }
    if d.text("title").is_empty() {
        let line = ui.tr("island.media.idle");
        return kit::empty("music_note", line, l).into_any_element();
    }
    let none = || {
        div()
            .size(px(96.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(l.r_md))
            .bg(l.high)
            .child(icon("music_note", 40.0, l.accent, true, l))
            .into_any_element()
    };
    // (without a picture the showcase has the title alone, and larger)
    let words = crate::showcase::on();
    let art = ui::picture(d.text("art_url"), 96.0, l.r_md).or_else(|| (!words).then(none));
    let title = if words && art.is_none() { 34.0 } else { l.title };
    let names = kit::col()
        .flex_1()
        .min_w_0()
        .gap(px(2.0))
        .child(kit::text(d.text("title").to_owned(), title, l.fg).font_weight(l.bold()))
        .child(kit::text(d.text("artist").to_owned(), l.body, l.dim))
        .when(!d.text("album").is_empty(), |el| el.child(kit::text(d.text("album").to_owned(), l.label, l.dim)));
    let mut card = kit::col().gap(px(l.md)).child(kit::row().gap(px(l.md)).children(art).child(names));

    let length = d.maybe("length_us").filter(|v| *v > 0.0).map(|v| v / 1e6);
    card = match (position(&d), length) {
        (Some(at), Some(length)) => {
            if d.on("playing") {
                ui.tick = Some(1000);
            }
            let seek: kit::OnValue = Rc::new(move |v, _, cx| {
                store::act("media.set_position", json!({ "us": (v as f64 * length * 1e6) as i64 }), cx)
            });
            let label = ui.tr("island.media.position");
            let bar =
                kit::slider("seek", (at / length) as f32, !d.on("can.seek"), label, seek, l, ui.window, ui.cx);
            card.child(
                kit::row()
                    .gap(px(l.sm))
                    .child(kit::text(ui::span(at), l.caption, l.dim).flex_none())
                    .child(bar)
                    .child(kit::text(ui::span(length), l.caption, l.dim).flex_none()),
            )
        }
        (at, _) => {
            let line = ui.tr(if at.is_some() { "island.media.live" } else { "island.media.position.none" });
            card.child(kit::text(line, l.caption, l.dim))
        }
    };
    card = card.child(kit::row().justify_center().child(transport(&d, 34.0, ui))).children(error("media", ui));
    let players = d.list("players");
    if players.len() > 1 {
        let mut row = kit::row().flex_wrap().gap(px(l.xs));
        for p in players {
            let id = p.text("id").to_owned();
            row = row.child(
                kit::chip(SharedString::from(id.clone()), p.text("name").to_owned(), p.on("active"), l)
                    .on_click(act("media.player.select", json!({ "id": id }))),
            );
        }
        card = card.child(row);
    }
    card = card.children(crate::mods::slot("media.expanded.below", "", ui));
    let audio = ui.doc("svc.audio");
    let sink = ui::first(audio.list("sinks"), "default").map(|s| s.text("description").to_owned());
    let line = match sink {
        Some(name) => ui.trf("island.media.output", &[("name", &name)]),
        None => ui.tr("island.media.output.none"),
    };
    card.child(
        kit::line("media-out", Some("speaker"), line, "", false, l)
            .on_click(|_, _, cx| local::page("audio", "".into(), cx)),
    )
    .into_any_element()
}

/// A glyph that mutes, a slider and the number.
pub fn level_row(which: &'static str, ui: &mut Ui) -> Option<AnyElement> {
    let l = ui.l;
    let (control_id, intent, label) = match which {
        "volume_level" => ("volume", "audio.volume", "island.quick.level.volume"),
        _ => ("brightness", "brightness.set", "island.brightness.heading"),
    };
    let c = control(control_id, ui)?;
    let v = if control_id == "volume" {
        controls::level(&ui.doc("svc.audio"))
    } else {
        (ui.doc("svc.brightness").num("percent") / 100.0) as f32
    };
    let set: kit::OnValue = Rc::new(move |v, _, cx| store::intent(intent, v as f64, cx));
    let name = ui.tr(label);
    let turn = c.switch();
    let slider = kit::slider(which, v, c.inert(), name, set, l, ui.window, ui.cx);
    let number = if c.inert() { c.reason.clone() } else { controls::percent(v) };
    let key = SharedString::from(format!("{which}-key"));
    let glyph = if crate::showcase::on() {
        // (one width for both, so the two scales stand under each other)
        kit::press(key, l.high.opacity(0.0), l.high, l.highest, l)
            .role(A11y::Button)
            .aria_label(c.label.clone())
            .h(px(32.0))
            .w(px(78.0))
            .flex_none()
            .child(kit::text(c.label.clone(), l.label, l.fg).font_weight(l.bold()))
    } else {
        kit::icon_button(key, &c.glance, c.label.clone(), 32.0, false, l)
    };
    Some(
        kit::row()
            .w_full()
            .gap(px(l.sm))
            .child(if c.can_switch() { glyph.on_click(move |_, _, cx| turn(cx)) } else { glyph })
            .child(slider)
            .child(kit::text(number, l.label, l.dim).flex_none().when(!c.inert(), |el| el.w(px(44.0)).text_right()))
            .into_any_element(),
    )
}

fn volume(ui: &mut Ui) -> AnyElement {
    let title = ui.tr("island.volume.heading");
    let l = ui.l;
    let row = level_row("volume_level", ui);
    kit::col()
        .gap(px(l.md))
        .child(heading("volume_up", title, ui))
        .children(row)
        .children(error("volume", ui))
        .child(quick::sound(ui))
        .into_any_element()
}

fn brightness(ui: &mut Ui) -> AnyElement {
    let title = ui.tr("island.brightness.heading");
    let l = ui.l;
    let name = ui.tr("island.brightness.builtin");
    let row = level_row("brightness_level", ui);
    let night = control("nightlight", ui).map(|c| quick::switch_row(&c, ui));
    let others = ui.tr("island.brightness.others");
    kit::col()
        .gap(px(l.md))
        .child(heading("light_mode", title, ui))
        .child(kit::heading(name, l))
        .children(row)
        .children(night)
        .child(kit::para(others, l.caption, l.dim, 3))
        .into_any_element()
}

pub fn notifications(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = ui.doc("svc.notifications");
    let items = d.list("items");
    let title = ui.tr("notifications.center.title");
    let clear = ui.tr("notifications.center.clear_all");
    let head = heading("notifications", title, ui).when(!items.is_empty(), |el| {
        el.child(kit::button("clear", clear, false, l).on_click(|_, _, cx| {
            local::request("notes", "notify.dismiss", json!({}), "island.notifications.failed", cx)
        }))
    });
    let quiet = control("focus", ui).map(|c| quick::switch_row(&c, ui));
    let mut card = kit::col().gap(px(l.sm)).child(head).children(quiet).children(error("notes", ui));
    if items.is_empty() {
        return card.child(notes::none(ui)).into_any_element();
    }
    // Grouped by the application, in the order of each one's newest.
    let mut groups: Vec<(&str, Vec<&Value>)> = Vec::new();
    let mut sorted: Vec<&Value> = items.iter().collect();
    sorted.sort_by(|a, b| b.num("time").total_cmp(&a.num("time")));
    for item in sorted {
        let app = item.text("app_name");
        match groups.iter_mut().find(|(name, _)| *name == app) {
            Some((_, list)) => list.push(item),
            None => groups.push((app, vec![item])),
        }
    }
    for (app, list) in groups {
        if list.len() > 1 {
            card = card.child(
                kit::row()
                    .pt(px(l.xs))
                    .gap(px(l.xs))
                    .child(app_icon(list[0].text("app_icon"), app, 16.0, l))
                    .child(kit::heading(format!("{app} · {}", list.len()), l)),
            );
        }
        for item in list {
            card = card.child(notes::note(item, false, ui));
        }
    }
    card.into_any_element()
}

fn session(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let gated = ui.doc("svc.session").at("available") == Some(&Value::Bool(false));
    let keys = [
        ("session.lock", "action.session.lock", "", "lock"),
        ("session.suspend", "action.session.suspend", "frontend.session.confirm.suspend", "bedtime"),
        ("session.logout", "action.session.logout", "frontend.session.confirm.logout", "logout"),
        ("session.reboot", "action.session.reboot", "frontend.session.confirm.reboot", "restart_alt"),
        ("session.poweroff", "action.session.poweroff", "frontend.session.confirm.poweroff", "power_settings_new"),
    ];
    // (the showcase says them large, one under the other)
    let words = crate::showcase::on();
    let mut row = if words { kit::col().w_full() } else { kit::row().w_full().gap(px(l.sm)) };
    for (action, label, confirm, name) in keys {
        let armed = local::of(ui.cx).armed == action;
        let lit = ui.m.on(("session", action), armed);
        let label = ui.tr(if armed { confirm } else { label });
        let ground = l.low.blend(l.error.opacity(lit.clamp(0.0, 1.0)));
        let ink = if armed { l.c("color.on_error", l.on_accent) } else { l.fg };
        let key = kit::press(action, ground, if armed { ground } else { l.high }, l.highest, l)
            .role(A11y::Button)
            .aria_label(label.clone());
        let key = if words {
            let size = if armed { 30.0 } else { 54.0 };
            key.w_full().h(px(72.0)).px(px(l.sm)).child(kit::text(label, size, ink).font_weight(l.bold()))
        } else {
            key.flex_col()
                .flex_1()
                .min_w_0()
                .h(px(96.0))
                .px(px(l.xs))
                .justify_center()
                .gap(px(l.sm))
                .rounded(px(l.r_md))
                .child(icon(name, 26.0, ink, true, l))
                .child(kit::para(label, l.caption, ink, 2).text_center())
        };
        row = row.child(if gated {
            key.opacity(0.4)
        } else {
            key.on_click(move |_, _, cx| {
                if confirm.is_empty() {
                    local::request("session", action, json!({}), "frontend.session.failed", cx);
                } else if local::armed(action, cx) {
                    local::request("session", action, json!({ "confirm": true }), "frontend.session.failed", cx);
                }
            })
        });
    }
    let note = ui.tr(if gated { "frontend.session.unavailable" } else { "frontend.session.hint" });
    kit::col()
        .gap(px(l.md))
        .child(row)
        .children(error("session", ui))
        .child(kit::para(note, l.caption, l.dim, 2).text_center())
        .into_any_element()
}

/// The room a value in motion has left, for a caller that draws a shape after it.
pub fn eased(key: &'static str, v: f32, ui: &mut Ui) -> f32 {
    ui.m.to(key, v, Role::Fast)
}
