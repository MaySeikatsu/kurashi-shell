//! The weather of the places the user saved (docs/ux/weather.md of the main shell).

use std::rc::Rc;

use gpui::{
    AnyElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div,
    prelude::FluentBuilder, px, relative,
};
use kurashi_client::{Look as _, Value, json};

use super::{
    BASE, Glance, Native, ask, button, fact, field, go, head, key, note, open, own, settings, state, title, weekday,
};
use crate::{
    icons::icon,
    island::Face,
    kit, store,
    ui::{Ui, setting_on},
};

pub const MOD: Native = Native {
    id: "weather",
    width: 560.0,
    glance,
    panel: Some(panel),
    face,
    expanded: Some(panel),
    desk: |_, ui| desk(ui),
    peek,
    slot,
    ..BASE
};

fn symbol(code: &str, light: bool) -> &'static str {
    match code {
        "clear" | "mainly_clear" if light => "sunny",
        "clear" | "mainly_clear" => "clear_night",
        "partly_cloudy" if light => "partly_cloudy_day",
        "partly_cloudy" => "partly_cloudy_night",
        "fog" => "foggy",
        "drizzle" | "freezing_drizzle" | "rain" | "freezing_rain" | "showers" => "rainy",
        "snow" | "snow_grains" | "snow_showers" => "weather_snowy",
        "thunder" | "thunder_hail" => "thunderstorm",
        _ => "cloud",
    }
}

fn of(d: &Value) -> &'static str {
    symbol(d.text("now.code"), d.at("now.is_day").and_then(Value::as_bool) != Some(false))
}

fn deg(d: &Value, path: &str) -> String {
    d.maybe(path).map_or("—".into(), |v| format!("{}°", v.round()))
}

fn condition(d: &Value, ui: &mut Ui) -> SharedString {
    let code = d.text("now.code");
    ui.tr(&format!("mod-weather.condition.{}", if code.is_empty() { "unknown" } else { code }))
}

fn hm(iso: &str) -> String {
    iso.get(11..16).unwrap_or("").to_owned()
}

fn age(d: &Value, ui: &mut Ui) -> SharedString {
    let s = d.num("age_s").max(0.0) as i64;
    match s {
        ..60 => ui.tr("mod-weather.age.now"),
        60..3600 => ui.trf("mod-weather.age.minutes", &[("n", &(s / 60).to_string())]),
        _ => ui.trf("mod-weather.age.hours", &[("n", &(s / 3600).to_string())]),
    }
}

/// Rain or a storm that is near, in words, with its glyph.
fn alert(d: &Value, ui: &mut Ui) -> Option<(&'static str, SharedString)> {
    let storm = d.list("hours").iter().take(4).position(|h| h.text("code").starts_with("thunder"));
    if let Some(i) = storm {
        let at = hm(d.list("hours")[i].text("t"));
        let text = if i == 0 {
            ui.tr("mod-weather.sky.storm_now")
        } else {
            ui.trf("mod-weather.sky.storm", &[("time", &at)])
        };
        return Some(("thunderstorm", text));
    }
    let rain = d.at("rain_soon").filter(|r| !r.is_null())?;
    let how = match rain.text("intensity") {
        k @ ("moderate" | "heavy") => k,
        _ => "light",
    };
    let how = ui.tr(&format!("mod-weather.rain_intensity.{how}"));
    let min = rain.int("in_min").to_string();
    Some(("umbrella", ui.trf("mod-weather.sky.rain", &[("min", &min), ("intensity", &how)])))
}

fn stale(d: &Value) -> bool {
    matches!(d.text("tier"), "stale" | "very_stale")
}

/// Why there is no weather.
fn why(d: &Value, ui: &mut Ui) -> SharedString {
    ui.tr(match d.text("reason") {
        "" => "mod-weather.loading",
        why => why,
    })
}

fn unset(d: &Value) -> bool {
    d.text("reason") == "mod-weather.no_location"
}

fn glance(ui: &mut Ui) -> Option<Glance> {
    let d = own("weather", ui);
    let mut g = if d.on("available") {
        let form = match d.text("template") {
            "" => "{glyph} {temp}".to_owned(),
            form => form.to_owned(),
        };
        let condition = condition(&d, ui);
        let text = form
            .replace("{glyph}", "")
            .replace("{temp}", &deg(&d, "now.temp"))
            .replace("{feels}", &deg(&d, "now.feels"))
            .replace("{condition}", &condition)
            .replace("{place}", d.text("place.name"));
        let near = alert(&d, ui);
        let glyph = if form.contains("{glyph}") { of(&d) } else { "" };
        let mut g = Glance::new(near.as_ref().map_or(glyph, |a| a.0), text.trim().to_owned(), open("weather"), ui);
        if near.is_some() {
            g.ink = ui.l.accent;
        }
        let age = age(&d, ui);
        g.a11y = ui.trf(
            "mod-weather.a11y.widget",
            &[
                ("place", d.text("place.name")),
                ("temp", &deg(&d, "now.temp")),
                ("condition", &condition),
                ("age", &age),
            ],
        );
        g.dim = stale(&d);
        g
    } else if unset(&d) {
        let text = ui.tr("mod-weather.set_place");
        let mut g = Glance::new("location_on", text, open("weather"), ui);
        g.a11y = ui.tr("mod-weather.a11y.widget_none");
        g
    } else {
        let why = why(&d, ui);
        let mut g = Glance::new("cloud_off", "", open("weather"), ui);
        g.a11y = ui.trf("mod-weather.a11y.widget_state", &[("place", d.text("place.name")), ("state", &why)]);
        g.dim = true;
        g
    };
    g.middle = Some(go("weather", "weather.refresh", json!({})));
    if d.list("places").len() > 1 {
        g.wheel = Some(Rc::new(|_, cx| ask("weather", "weather.place.next", json!({}), cx)));
    }
    Some(g)
}

fn face(f: &mut Face, ui: &mut Ui) {
    let d = own("weather", ui);
    if let Some((name, text)) = alert(&d, ui) {
        (f.icon, f.text) = (name.into(), text);
    } else if d.on("available") {
        f.icon = of(&d).into();
        f.text = format!("{} · {}", deg(&d, "now.temp"), condition(&d, ui)).into();
    }
}

fn peek(ui: &mut Ui) -> Vec<SharedString> {
    let d = own("weather", ui);
    if !d.on("available") {
        return vec![why(&d, ui)];
    }
    let mut out = vec![SharedString::from(format!(
        "{} · {} · {}",
        d.text("place.name"),
        deg(&d, "now.temp"),
        condition(&d, ui)
    ))];
    out.push(high_low(&d, ui));
    out.extend(alert(&d, ui).map(|a| a.1));
    let age = age(&d, ui);
    let updated = ui.trf("mod-weather.updated", &[("age", &age)]);
    out.push(if stale(&d) { format!("{} · {updated}", ui.tr("mod-weather.tier.stale")).into() } else { updated });
    if d.list("places").len() > 1 {
        out.push(ui.tr("mod-weather.scroll_hint"));
    }
    out
}

fn high_low(d: &Value, ui: &mut Ui) -> SharedString {
    let day = d.list("days").first().cloned().unwrap_or_default();
    ui.trf("mod-weather.high_low", &[("max", &deg(&day, "max")), ("min", &deg(&day, "min"))])
}

fn hero(d: &Value, size: f32, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let words = condition(d, ui);
    let feels = ui.trf("mod-weather.feels", &[("temp", &deg(d, "now.feels"))]);
    let range = high_low(d, ui);
    kit::row()
        .w_full()
        .gap(px(l.lg))
        .child(icon(of(d), size, l.accent, true, l))
        .child(kit::text(deg(d, "now.temp"), size * 0.8, l.fg).font_weight(l.bold()))
        .child(
            kit::col()
                .flex_1()
                .min_w_0()
                .child(kit::text(words, l.title, l.fg).font_weight(l.medium()))
                .child(kit::text(feels, l.label, l.dim))
                .child(kit::text(range, l.label, l.dim)),
        )
        .into_any_element()
}

/// What stands instead of a forecast, with the way out of it.
fn none(d: &Value, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let text = why(d, ui);
    let mut el = kit::col().w_full().gap(px(l.md)).child(kit::empty(
        if unset(d) { "location_on" } else { "cloud_off" },
        text,
        l,
    ));
    if unset(d) {
        let help = ui.tr("mod-weather.no_location.help");
        el = el.child(note(help, ui));
    }
    if let Some(s) = d.maybe("next_try_s") {
        let text = ui.trf("mod-weather.next_try", &[("n", &((s / 60.0).ceil() as i64).to_string())]);
        el = el.child(note(text, ui));
    }
    el.into_any_element()
}

fn hours(d: &Value, n: usize, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let mut row = kit::row().w_full().gap(px(2.0));
    for (i, h) in d.list("hours").iter().take(n).enumerate() {
        let time = if i == 0 { ui.tr("mod-weather.now") } else { hm(h.text("t")).into() };
        let pop = h.num("pop");
        row = row.child(
            kit::col()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(2.0))
                .child(kit::text(time, l.caption, l.dim))
                .child(icon(
                    symbol(h.text("code"), h.at("is_day").and_then(Value::as_bool) != Some(false)),
                    l.icon + 2.0,
                    l.fg,
                    false,
                    l,
                ))
                .child(kit::text(deg(h, "temp"), l.label, l.fg).font_weight(l.medium()))
                .child(kit::text(
                    if pop >= 10.0 { format!("{pop:.0}%") } else { " ".into() },
                    l.caption,
                    l.secondary,
                )),
        );
    }
    row.into_any_element()
}

/// The days with their range on one scale.
fn days(d: &Value, n: usize, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let list = &d.list("days")[..d.list("days").len().min(n)];
    let low = list.iter().map(|d| d.num("min")).fold(f64::MAX, f64::min);
    let high = list.iter().map(|d| d.num("max")).fold(f64::MIN, f64::max);
    let of = |v: f64| if high > low { ((v - low) / (high - low)) as f32 } else { 0.0 };
    let mut el = kit::col().w_full().gap(px(l.xs));
    for (i, day) in list.iter().enumerate() {
        let name = if i == 0 { ui.tr("mod-weather.today") } else { weekday(day.text("date"), ui) };
        let (from, to) = (of(day.num("min")), of(day.num("max")));
        let pop = day.num("pop");
        el = el.child(
            kit::row()
                .w_full()
                .gap(px(l.sm))
                .child(kit::text(name, l.label, l.fg).w(px(56.0)).flex_none())
                .child(icon(symbol(day.text("code"), true), l.icon, l.fg, false, l))
                .child(
                    kit::text(
                        if pop >= 10.0 { format!("{pop:.0}%") } else { String::new() },
                        l.caption,
                        l.secondary,
                    )
                    .w(px(34.0))
                    .flex_none(),
                )
                .child(kit::text(deg(day, "min"), l.label, l.dim).w(px(30.0)).flex_none())
                .child(
                    div().flex_1().h(px(4.0)).rounded(px(2.0)).bg(l.high).relative().child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(relative(from))
                            .w(relative((to - from).max(0.03)))
                            .rounded(px(2.0))
                            .bg(l.accent),
                    ),
                )
                .child(kit::text(deg(day, "max"), l.label, l.fg).w(px(30.0)).flex_none()),
        );
    }
    el.into_any_element()
}

#[derive(Default)]
struct Places {
    open: bool,
    asked: String,
    /// The answer: the places, or why there are none.
    found: Option<Result<Value, SharedString>>,
}

fn panel(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("weather", ui);
    let at = state::<Places>("weather-places", ui);
    let shown = at.read(ui.cx).open || unset(&d);
    let mut top = title("mod-weather.title", ui);
    if d.on("available") {
        let age = age(&d, ui);
        let line = ui.trf("mod-weather.updated", &[("age", &age)]);
        let ink = if stale(&d) { l.warning } else { l.dim };
        top = kit::row().w_full().gap(px(l.xs)).child(
            kit::col()
                .flex_1()
                .min_w_0()
                .child(kit::text(d.text("place.name").to_owned(), l.title, l.fg).font_weight(l.bold()))
                .child(kit::text(line, l.caption, ink)),
        );
    }
    top = top.child(key(
        "weather-refresh",
        "refresh",
        "mod-weather.refresh",
        go("weather", "weather.refresh", json!({})),
        ui,
    ));
    if !unset(&d) {
        let label = ui.tr("mod-weather.places");
        let this = at.clone();
        top = top.child(kit::icon_button("weather-places", "location_on", label, 28.0, shown, l).on_click(
            move |_, _, cx| {
                this.update(cx, |p, cx| {
                    p.open = !p.open;
                    cx.notify();
                })
            },
        ));
    }
    top =
        top.child(key("weather-settings", "settings", "mod-weather.settings", settings("mods.weather.place"), ui));
    let el = kit::col().w_full().gap(px(l.md)).child(top);
    if shown {
        let none = unset(&d).then(|| none(&d, ui));
        return el.children(none).child(places(&d, at, ui)).into_any_element();
    }
    if !d.on("available") {
        return el.child(none(&d, ui)).into_any_element();
    }
    let hero = hero(&d, 56.0, ui);
    let mut el = el.child(hero);
    if let Some((name, text)) = alert(&d, ui) {
        el = el.child(
            kit::row()
                .w_full()
                .gap(px(l.sm))
                .p(px(l.sm))
                .rounded(px(l.r_sm))
                .bg(l.selected)
                .child(icon(name, l.icon, l.accent, true, l))
                .child(kit::text(text, l.label, l.fg)),
        );
    }
    let unit = |k: &str| {
        format!("mod-weather.unit.{k}.{}", if d.text("units") == "imperial" { "imperial" } else { "metric" })
    };
    let speed = ui.tr(&unit("wind"));
    let round = |k: &str| d.maybe(k).map_or("—".to_owned(), |v| format!("{}", v.round()));
    let gust = ui.trf("mod-weather.chip.gust", &[("gust", &round("now.gust")), ("unit", &speed)]);
    let uv = d.maybe("now.uv");
    let level = uv.map(|uv| match uv {
        ..3.0 => "low",
        ..6.0 => "moderate",
        ..8.0 => "high",
        ..11.0 => "very_high",
        _ => "extreme",
    });
    let level = level.map_or("".into(), |k| ui.tr(&format!("mod-weather.uv.{k}")));
    let (sun, word) = match d.text("sun.polar") {
        "day" => (ui.tr("mod-weather.sun.polar_day_short"), "".into()),
        "night" => (ui.tr("mod-weather.sun.polar_night_short"), "".into()),
        _ => {
            let sun = format!("{} – {}", hm(d.text("sun.sunrise")), hm(d.text("sun.sunset")));
            (sun.into(), ui.tr("mod-weather.fact.sun.word"))
        }
    };
    let names = ["wind", "humidity", "uv", "sun"].map(|k| ui.tr(&format!("mod-weather.fact.{k}")));
    let [a, b, c, e] = names;
    let facts = kit::row()
        .w_full()
        .items_stretch()
        .flex_wrap()
        .gap(px(l.sm))
        .child(fact("air", a, format!("{} {speed}", round("now.wind")), gust, None, l))
        .child(fact("humidity_percentage", b, format!("{}%", round("now.humidity")), "", None, l))
        .child(fact("sunny", c, round("now.uv"), level, None, l))
        .child(fact("wb_twilight", e, sun, word, None, l));
    el = el
        .child(head("mod-weather.hours", ui))
        .child(hours(&d, 12, ui))
        .child(head("mod-weather.days", ui))
        .child(days(&d, 7, ui))
        .child(facts);
    let credit = ui.tr("mod-weather.credit");
    el.child(kit::text(credit, l.caption, l.dim)).into_any_element()
}

fn places(d: &Value, at: gpui::Entity<Places>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let this = at.clone();
    let lang = store::strings(ui.cx).locale().to_owned();
    let search = field(
        "weather-search",
        "mod-weather.search.placeholder",
        move |text, cx| {
            this.update(cx, |p, cx| {
                (p.asked, p.found) = (text.clone(), None);
                cx.notify();
            });
            let then = this.downgrade();
            store::act_then(
                "weather.place.search",
                json!({ "query": text, "lang": lang }),
                move |reply, cx| {
                    let found = reply.map_err(|f| crate::ui::refusal(&f, "mod-weather.error.offline", cx));
                    let _ = then.update(cx, |p, cx| {
                        p.found = Some(found);
                        cx.notify();
                    });
                },
                cx,
            );
        },
        ui,
    );
    let mut el = kit::col().w_full().gap(px(l.sm)).child(search);
    let (asked, found) = {
        let p = at.read(ui.cx);
        (p.asked.clone(), p.found.clone())
    };
    match found {
        _ if asked.is_empty() => {}
        None => {
            let text = ui.tr("mod-weather.search.searching");
            el = el.child(note(text, ui));
        }
        Some(Err(why)) => el = el.child(kit::para(why, l.label, l.error, 3)),
        Some(Ok(v)) => {
            let list =
                [v.list("data.results"), v.list("results")].into_iter().find(|l| !l.is_empty()).unwrap_or(&[]);
            if list.is_empty() {
                let text = ui.trf("mod-weather.search.none", &[("query", &asked)]);
                el = el.child(note(text, ui));
            }
            for (i, p) in list.iter().take(6).enumerate() {
                let label = ui.tr("mod-weather.search.save");
                let where_ = [p.text("admin"), p.text("country")]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ");
                let (place, this) = (p.clone(), at.clone());
                let row = kit::line(
                    SharedString::from(format!("found-{i}")),
                    Some("add_location"),
                    p.text("name").to_owned(),
                    where_,
                    false,
                    l,
                );
                el = el.child(row.aria_label(label).on_click(move |_, _, cx| {
                    ask("weather", "weather.place.add", json!({ "place": place }), cx);
                    this.update(cx, |p, cx| {
                        p.asked.clear();
                        cx.notify();
                    });
                }));
            }
        }
    }
    let saved = d.list("places");
    if saved.is_empty() && !unset(d) {
        let text = ui.tr("mod-weather.saved.none");
        el = el.child(note(text, ui));
    }
    for (i, p) in saved.iter().enumerate() {
        let name = p.text("name").to_owned();
        let id = p.get("id").cloned().unwrap_or_default();
        let first = p.get("id") == d.get("default_id");
        let of = |s: &str| SharedString::from(format!("{s}-{i}"));
        let mut words = kit::col().flex_1().min_w_0().child(kit::text(name.clone(), l.body, l.fg));
        let line = [p.text("admin"), p.text("country")]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        words = words.child(kit::text(line, l.caption, l.dim));
        let mut row = kit::row().w_full().gap(px(l.xs)).child(words);
        if first {
            let text = ui.tr("mod-weather.saved.default");
            row = row.child(kit::text(text, l.caption, l.accent));
        }
        for (dir, glyph, k, can) in
            [("up", "keyboard_arrow_up", "up", i > 0), ("down", "keyboard_arrow_down", "down", i + 1 < saved.len())]
        {
            let label = ui.trf(&format!("mod-weather.saved.{k}"), &[("name", &name)]);
            let on = go("weather", "weather.place.move", json!({ "id": id, "dir": dir }));
            row = row.child(
                kit::icon_button(of(dir), glyph, label, 26.0, false, l)
                    .map(|el| if can { el.on_click(move |_, _, cx| on(cx)) } else { el.opacity(0.35) }),
            );
        }
        let label = ui.trf("mod-weather.saved.remove", &[("name", &name)]);
        let on = go("weather", "weather.place.remove", json!({ "id": id }));
        el = el.child(row.child(
            kit::icon_button(of("remove"), "close", label, 26.0, false, l).on_click(move |_, _, cx| on(cx)),
        ));
    }
    if saved.len() > 1 {
        let text = ui.tr("mod-weather.saved.hint");
        el = el.child(note(text, ui));
    }
    el.into_any_element()
}

fn slot(slot: &str, about: &str, ui: &mut Ui) -> Option<AnyElement> {
    let l = ui.l;
    let d = own("weather", ui);
    if slot.ends_with("daymark") {
        if setting_on("mods.weather.daymarks", ui.output, ui.cx).as_bool() != Some(true) {
            return None;
        }
        let day = d.list("days").iter().find(|d| d.text("date") == about)?;
        return Some(icon(symbol(day.text("code"), true), 10.0, l.dim, false, l).into_any_element());
    }
    if !slot.ends_with("aside") {
        return None;
    }
    if !d.on("available") {
        let text = why(&d, ui);
        let mut el = kit::col().w_full().gap(px(l.sm)).items_start().child(note(text, ui));
        if unset(&d) {
            el =
                el.child(button("aside-place", "location_on", "mod-weather.set_place", false, open("weather"), ui));
        }
        return Some(el.into_any_element());
    }
    let near = alert(&d, ui).map(|a| kit::para(a.1, l.label, l.accent, 2));
    Some(
        kit::col()
            .w_full()
            .gap(px(l.sm))
            .child(kit::heading(d.text("place.name").to_owned(), l))
            .child(hero(&d, 34.0, ui))
            .children(near)
            .child(hours(&d, 5, ui))
            .child(days(&d, 4, ui))
            .into_any_element(),
    )
}

fn desk(ui: &mut Ui) -> Option<AnyElement> {
    let l = ui.l;
    let d = own("weather", ui);
    if !d.on("available") {
        return None;
    }
    let near = alert(&d, ui).map(|a| kit::para(a.1, l.label, l.accent, 2));
    let mut el = kit::col()
        .w_full()
        .gap(px(l.md))
        .child(kit::heading(d.text("place.name").to_owned(), l))
        .child(hero(&d, 44.0, ui))
        .children(near)
        .child(hours(&d, 6, ui))
        .child(days(&d, 5, ui));
    if stale(&d) {
        let age = age(&d, ui);
        let text = ui.trf("mod-weather.updated", &[("age", &age)]);
        el = el.child(kit::text(text, l.caption, l.warning));
    }
    Some(el.into_any_element())
}
