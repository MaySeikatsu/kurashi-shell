//! What the calendars hold: the next hour on the bar, a day's list in the clock's card, the agenda on the desk
//! (docs/ux/calendar.md of the main shell).

use gpui::{
    AnyElement, Hsla, IntoElement, ParentElement, Rgba, Role as A11y, SharedString, StatefulInteractiveElement,
    Styled, div, px,
};
use jiff::civil::Date;
use kurashi_client::{Look as _, Value, json};

use super::{
    BASE, Glance, Native, after, day, day_of, go, note, or, own, settings, short_day, state, title, today, weekday,
};
use crate::{
    icons::icon,
    island::Face,
    kit,
    ui::{Ui, hhmm, now_ms},
};

pub const MOD: Native = Native { id: "calendar", glance, face, desk: |_, ui| Some(agenda(ui)), peek, slot, ..BASE };

fn now() -> f64 {
    now_ms() / 1000.0
}

fn hm(seconds: f64) -> String {
    hhmm(seconds * 1000.0)
}

fn ink(ev: &Value, ui: &Ui) -> Hsla {
    Rgba::try_from(ev.text("color")).map_or(ui.l.accent, Hsla::from)
}

fn name(ev: &Value, ui: &mut Ui) -> SharedString {
    match ev.text("title") {
        "" => ui.tr("mod-calendar.untitled"),
        name => name.to_owned().into(),
    }
}

fn running(ev: &Value) -> bool {
    !ev.on("all_day") && (ev.num("start")..ev.num("end")).contains(&now())
}

fn events(d: &Value, on: Date) -> &[Value] {
    d.get("days").and_then(|days| days.get(on.to_string())).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// What is on and what comes, each once, without whole days.
fn upcoming(d: &Value) -> Vec<Value> {
    let (now, today) = (now(), today().to_string());
    let mut out: Vec<Value> = Vec::new();
    for (_, list) in d.get("days").and_then(Value::as_object).into_iter().flatten().filter(|(k, _)| **k >= today) {
        for ev in list.as_array().into_iter().flatten() {
            let (start, end) = (ev.num("start"), ev.num("end"));
            let ahead = end > now || (end == start && start >= now);
            if !ev.on("all_day") && ahead && !out.iter().any(|o| o.text("id") == ev.text("id")) {
                out.push(ev.clone());
            }
        }
    }
    out.sort_by(|a, b| a.num("start").total_cmp(&b.num("start")));
    out
}

/// The event that runs, or the next one within the hour.
fn next(d: &Value) -> Option<Value> {
    let list = upcoming(d);
    let on = list.iter().position(running);
    let i = on.or_else(|| list.first().filter(|ev| ev.num("start") - now() <= 3600.0).map(|_| 0))?;
    list.into_iter().nth(i)
}

/// Draws again when the minute turns, as what is said here counts minutes.
fn minute(ui: &mut Ui) {
    let left = 60_050 - (now_ms() as u64 % 60_000);
    ui.tick = Some(ui.tick.map_or(left, |t| t.min(left)));
}

fn away(ev: &Value) -> i64 {
    ((ev.num("start") - now()) / 60.0).ceil().max(0.0) as i64
}

fn relative(ev: &Value, ui: &mut Ui) -> SharedString {
    if running(ev) {
        return ui.trf("mod-calendar.now_until", &[("time", &hm(ev.num("end")))]);
    }
    let (min, on) = (away(ev), day_of(ev.num("start")));
    if on == today() {
        return if min < 60 {
            ui.trf("mod-calendar.in_min", &[("n", &min.to_string())])
        } else {
            ui.trf("mod-calendar.in_h_min", &[("h", &(min / 60).to_string()), ("n", &(min % 60).to_string())])
        };
    }
    let time = hm(ev.num("start"));
    if on == after(today(), 1) {
        return ui.trf("mod-calendar.tomorrow_at", &[("time", &time)]);
    }
    format!("{} {time}", weekday(&on.to_string(), ui)).into()
}

/// The time of an event as a day's list has it.
fn time(ev: &Value, on: Date, ui: &mut Ui) -> SharedString {
    let (start, end) = (ev.num("start"), ev.num("end"));
    let (before, past) = (day_of(start) < on, day_of(end - 1.0) > on);
    match () {
        _ if ev.on("all_day") || (before && past) => ui.tr("mod-calendar.all_day"),
        _ if before => ui.trf("mod-calendar.until", &[("time", &hm(end))]),
        _ if past => ui.trf("mod-calendar.from", &[("time", &hm(start))]),
        _ if end <= start => hm(start).into(),
        _ => format!("{}–{}", hm(start), hm(end)).into(),
    }
}

/// When an event is, in full.
fn span(ev: &Value, ui: &mut Ui) -> String {
    let (start, end) = (ev.num("start"), ev.num("end"));
    let last = if ev.on("all_day") { end - 1.0 } else { end };
    let (first, last) = (day_of(start), day_of(last));
    let (a, b) = (short_day(first, ui), short_day(last, ui));
    match (ev.on("all_day"), last <= first) {
        (true, true) => format!("{a} · {}", ui.tr("mod-calendar.all_day")),
        (true, _) => format!("{a} – {b} · {}", ui.tr("mod-calendar.all_day")),
        (_, true) if end > start => format!("{a} · {}–{}", hm(start), hm(end)),
        (_, true) => format!("{a} · {}", hm(start)),
        _ => format!("{a} {} – {b} {}", hm(start), hm(end)),
    }
}

fn glance(ui: &mut Ui) -> Option<Glance> {
    let d = own("calendar", ui);
    minute(ui);
    let ev = next(&d)?;
    let (name, n) = (name(&ev, ui), away(&ev).to_string());
    let on = running(&ev);
    let when = if on { ui.tr("mod-calendar.now") } else { ui.trf("mod-calendar.min_short", &[("n", &n)]) };
    let mut g = Glance::new(
        "event",
        format!("{when} · {name}"),
        go("calendar", "island.expand", json!({ "face": "clock" })),
        ui,
    );
    g.a11y = if on {
        ui.trf("mod-calendar.a11y.widget_now", &[("title", &name)])
    } else {
        ui.trf("mod-calendar.a11y.widget", &[("title", &name), ("n", &n)])
    };
    g.ink = ui.l.accent;
    Some(g)
}

fn face(f: &mut Face, ui: &mut Ui) {
    let d = own("calendar", ui);
    minute(ui);
    f.icon = "event".into();
    if let Some(ev) = next(&d) {
        f.text = format!("{} · {}", name(&ev, ui), relative(&ev, ui)).into();
    }
}

fn peek(ui: &mut Ui) -> Vec<SharedString> {
    let d = own("calendar", ui);
    minute(ui);
    let list = upcoming(&d);
    list.iter().take(3).map(|ev| format!("{} · {}", name(ev, ui), relative(ev, ui)).into()).collect()
}

/// A calendar that cannot be read says so, with how old its copy is.
fn notes(d: &Value, ui: &mut Ui) -> Vec<AnyElement> {
    let mut out = Vec::new();
    for s in d.list("sources").iter().filter(|s| !matches!(s.text("state"), "ready" | "loading")) {
        let state = format!("mod-calendar.state.{}", s.text("state"));
        let mut line = format!("{}: {}", s.text("name"), ui.tr(or(s, "reason", &state)));
        if let Some(at) = s.maybe("fetched_at") {
            let s = now() - at;
            let (k, n) = match () {
                _ if s < 3600.0 => ("min", (s / 60.0).round().max(1.0)),
                _ if s < 172_800.0 => ("h", (s / 3600.0).round()),
                _ => ("d", (s / 86_400.0).round()),
            };
            let age = ui.trf(&format!("mod-calendar.age.{k}"), &[("n", &n.to_string())]);
            line = format!("{line} · {}", ui.trf("mod-calendar.copy_from", &[("age", &age)]));
        }
        let bad = matches!(s.text("state"), "error" | "missing");
        out.push(kit::para(line, ui.l.caption, if bad { ui.l.error } else { ui.l.dim }, 2).into_any_element());
    }
    out
}

/// The document's own state, when there is no list to show for it.
fn stands(d: &Value, ui: &mut Ui) -> Option<AnyElement> {
    let l = ui.l;
    match d.text("state") {
        "none" => {
            let text = ui.tr("mod-calendar.no_source");
            let add =
                super::button("cal-add", "add", "mod-calendar.add", false, settings("mods.calendar.sources"), ui);
            Some(kit::col().gap(px(l.sm)).items_start().child(note(text, ui)).child(add).into_any_element())
        }
        "loading" | "" => {
            let text = ui.tr("mod-calendar.loading");
            Some(note(text, ui))
        }
        "error" => {
            let text = ui.tr("mod-calendar.error.all");
            Some(kit::col().child(kit::para(text, l.label, l.error, 2)).children(notes(d, ui)).into_any_element())
        }
        _ => None,
    }
}

fn row(ev: &Value, on: Date, open: gpui::Entity<String>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let past = ev.num("end") <= now();
    let (time, name) = (time(ev, on, ui), name(ev, ui));
    let id = ev.text("id").to_owned();
    kit::press(SharedString::from(format!("ev-{id}")), l.high.opacity(0.0), l.high, l.highest, l)
        .role(A11y::Button)
        .aria_label(SharedString::from(format!("{time}, {name}")))
        .w_full()
        .gap(px(l.sm))
        .px(px(l.xs))
        .py(px(3.0))
        .rounded(px(l.r_sm))
        .child(div().w(px(3.0)).h(px(26.0)).flex_none().rounded(px(2.0)).bg(ink(ev, ui)))
        .child(
            kit::col()
                .flex_1()
                .min_w_0()
                .child(kit::text(name, l.body, if past { l.dim } else { l.fg }))
                .child(kit::text(time, l.caption, if running(ev) { l.accent } else { l.dim })),
        )
        .on_click(move |_, _, cx| {
            open.update(cx, |open, cx| {
                *open = id.clone();
                cx.notify();
            })
        })
        .into_any_element()
}

fn slot(slot: &str, about: &str, ui: &mut Ui) -> Option<AnyElement> {
    let on = day(about)?;
    let l = ui.l;
    let d = own("calendar", ui);
    let list = events(&d, on);
    if slot.ends_with("daymark") {
        let mut row = kit::row().gap(px(1.0));
        for ev in list.iter().take(3) {
            row = row.child(div().size(px(4.0)).rounded(px(2.0)).bg(ink(ev, ui)));
        }
        return (!list.is_empty()).then(|| row.into_any_element());
    }
    minute(ui);
    if let Some(el) = stands(&d, ui) {
        return Some(el);
    }
    let open = state::<String>("cal-event", ui);
    let shown = open.read(ui.cx).clone();
    if let Some(ev) = list.iter().find(|ev| ev.text("id") == shown) {
        let label = ui.tr("mod-calendar.details.back");
        let back = open.clone();
        let line = |name: &str, text: &str| {
            (!text.is_empty()).then(|| {
                kit::row()
                    .items_start()
                    .gap(px(l.sm))
                    .child(icon(name, l.icon, l.dim, false, l))
                    .child(kit::para(text.to_owned(), l.label, l.fg, 8).flex_1())
            })
        };
        let (name, when) = (name(ev, ui), span(ev, ui));
        return Some(
            kit::col()
                .w_full()
                .gap(px(l.sm))
                .child(
                    kit::row()
                        .gap(px(l.xs))
                        .child(kit::icon_button("cal-back", "arrow_back", label, 28.0, false, l).on_click(
                            move |_, _, cx| {
                                back.update(cx, |open, cx| {
                                    open.clear();
                                    cx.notify();
                                })
                            },
                        ))
                        .child(kit::para(name, l.title, l.fg, 3).font_weight(l.medium()).flex_1()),
                )
                .children(line("schedule", &when))
                .children(line("location_on", ev.text("location")))
                .children(line("event_note", ev.text("description")))
                .children(line("calendar_month", ev.text("calendar")))
                .into_any_element(),
        );
    }
    let heading = if on == today() {
        ui.tr("mod-calendar.title")
    } else {
        SharedString::from(format!("{} {}", weekday(about, ui), short_day(on, ui)))
    };
    let mut el = kit::col().w_full().gap(px(2.0)).child(kit::heading(heading, l));
    if list.is_empty() {
        let text = ui.tr("mod-calendar.empty_day");
        el = el.child(note(text, ui));
    }
    for ev in list.iter().take(6) {
        el = el.child(row(ev, on, open.clone(), ui));
    }
    if list.len() > 6 {
        let more = ui.trf("mod-calendar.more", &[("n", &(list.len() - 6).to_string())]);
        el = el.child(note(more, ui));
    }
    Some(el.children(notes(&d, ui)).into_any_element())
}

fn agenda(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("calendar", ui);
    minute(ui);
    let today = today();
    let date = format!("{} {}", weekday(&today.to_string(), ui), short_day(today, ui));
    let top = title("mod-calendar.title", ui).child(kit::text(date, l.label, l.dim));
    let mut el = kit::col().w_full().gap(px(l.sm)).child(top);
    if let Some(state) = stands(&d, ui) {
        return el.child(state).into_any_element();
    }
    let whole: Vec<&Value> = events(&d, today).iter().filter(|ev| ev.on("all_day")).collect();
    if !whole.is_empty() {
        let mut row = kit::row().flex_wrap().gap(px(l.xs));
        for ev in whole {
            let name = name(ev, ui);
            row = row.child(
                kit::row()
                    .gap(px(l.xs))
                    .px(px(l.sm))
                    .py(px(2.0))
                    .rounded(px(l.r_sm))
                    .bg(l.high)
                    .child(div().size(px(6.0)).rounded(px(3.0)).bg(ink(ev, ui)))
                    .child(kit::text(name, l.caption, l.fg)),
            );
        }
        el = el.child(row);
    }
    let list = upcoming(&d);
    if !list.first().is_some_and(|ev| day_of(ev.num("start")) <= today) {
        let text = ui.tr("mod-calendar.nothing_else");
        el = el.child(note(text, ui));
    }
    let mut before = today;
    for (i, ev) in list.iter().take(5).enumerate() {
        let on = day_of(ev.num("start")).max(today);
        if on != before {
            before = on;
            let label = if on == after(today, 1) {
                ui.tr("mod-calendar.tomorrow")
            } else {
                SharedString::from(format!("{} {}", weekday(&on.to_string(), ui), short_day(on, ui)))
            };
            el = el.child(kit::heading(label, l));
        }
        let name = name(ev, ui);
        let hero = i == 0 && on == today;
        let line = if hero { relative(ev, ui) } else { time(ev, on, ui) };
        let line = match ev.text("location") {
            "" => line,
            place => format!("{line} · {place}").into(),
        };
        el = el.child(
            kit::row()
                .w_full()
                .gap(px(l.sm))
                .child(
                    div()
                        .w(px(3.0))
                        .h(px(if hero { 36.0 } else { 26.0 }))
                        .flex_none()
                        .rounded(px(2.0))
                        .bg(ink(ev, ui)),
                )
                .child(
                    kit::col()
                        .flex_1()
                        .min_w_0()
                        .child(kit::text(name, if hero { l.title } else { l.body }, l.fg).font_weight(if hero {
                            l.bold()
                        } else {
                            l.medium()
                        }))
                        .child(kit::text(line, l.caption, if hero { l.accent } else { l.dim })),
                ),
        );
    }
    el.children(notes(&d, ui)).into_any_element()
}
