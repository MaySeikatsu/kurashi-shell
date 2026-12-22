//! Time in front of the screen, counted by the daemon (docs/ux/screen-time.md of the main shell).

use el::{
    AnyElement, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    div, prelude::FluentBuilder, px, relative,
};
use kurashi_client::{Look as _, Value, json};

use super::{
    BASE, Do, Glance, Native, after, app_name, button, data, day, go, key, note, own, put, settings, state, sure,
    tabs, title,
};
use crate::{
    kit, store,
    ui::{Ui, app_icon, hhmm, now_ms, setting_on},
};

pub const MOD: Native = Native {
    id: "screentime",
    width: 520.0,
    glance,
    panel: Some(panel),
    desk: |_, ui| desk(ui),
    peek,
    slot,
    ..BASE
};

/// "1h 5m"
fn short(ms: f64, ui: &mut Ui) -> SharedString {
    let min = (ms.max(0.0) / 60_000.0).round() as i64;
    let (h, m) = ((min / 60).to_string(), (min % 60).to_string());
    match (min / 60, min % 60) {
        (0, 0) => ui.tr(if ms > 0.0 { "mod-screentime.ui.dur.lt1" } else { "mod-screentime.ui.dur.zero" }),
        (0, _) => ui.trf("mod-screentime.ui.dur.m", &[("m", &m)]),
        (_, 0) => ui.trf("mod-screentime.ui.dur.h", &[("h", &h)]),
        _ => ui.trf("mod-screentime.ui.dur.hm", &[("h", &h), ("m", &m)]),
    }
}

fn ago(ms: f64, ui: &mut Ui) -> SharedString {
    let min = ((now_ms() - ms) / 60_000.0).max(0.0) as i64;
    if min >= 1440 {
        let (d, h) = ((min / 1440).to_string(), (min % 1440 / 60).to_string());
        return ui.trf("mod-screentime.ui.up.dh", &[("d", &d), ("h", &h)]);
    }
    short(min as f64 * 60_000.0, ui)
}

fn date(iso: &str, ui: &mut Ui) -> SharedString {
    let Some(day) = day(iso) else { return "".into() };
    let months = ui.tr("mod-screentime.ui.months");
    let month = months.split(',').nth(day.month() as usize - 1).unwrap_or("").to_owned();
    let weekday = short_weekday(iso, ui);
    ui.trf("mod-screentime.ui.date", &[("wd", &weekday), ("d", &day.day().to_string()), ("mon", &month)])
}

fn short_weekday(iso: &str, ui: &mut Ui) -> String {
    let Some(day) = day(iso) else { return String::new() };
    let names = ui.tr("mod-screentime.ui.weekdays");
    names.split(',').nth(day.weekday().to_monday_zero_offset() as usize).unwrap_or("").to_owned()
}

fn app(id: &str, ui: &mut Ui) -> SharedString {
    if id == "?" { ui.tr("mod-screentime.ui.unnamed") } else { app_name(id).into() }
}

fn counting(d: &Value, ui: &mut Ui) -> SharedString {
    let state = super::or(d, "state", "counting");
    ui.tr(&format!("mod-screentime.ui.state.{state}"))
}

fn glance(ui: &mut Ui) -> Option<Glance> {
    let d = own("screentime", ui);
    let show = super::go("screentime", "screentime.show", json!({ "tab": "day" }));
    if !d.on("available") {
        let mut g = Glance::new("hourglass_top", "", show, ui);
        g.a11y = ui.tr("mod-screentime.ui.off");
        g.dim = true;
        return Some(g);
    }
    let of = (d.text("glance") == "app" && d.text("state") == "counting")
        .then(|| d.text("app"))
        .filter(|a| !a.is_empty());
    let ms = match of {
        Some(app) => d.list("today.apps").iter().find(|a| a.text("app") == app).map_or(0.0, |a| a.num("ms")),
        None => d.num("today.total_ms"),
    };
    let text = short(ms, ui);
    let limit = d.num("limit.daily_min") * 60_000.0;
    let paused = d.text("state") == "paused";
    let mut g = Glance::new(if paused { "pause_circle" } else { "hourglass_top" }, text.clone(), show, ui);
    g.a11y = match of {
        Some(id) => {
            let name = app(id, ui);
            ui.trf("mod-screentime.ui.glance.app", &[("app", &name), ("t", &text)])
        }
        None => ui.trf("mod-screentime.ui.glance.total", &[("t", &text)]),
    };
    if limit > 0.0 {
        let share = (d.num("today.total_ms") / limit) as f32;
        let ink = if share >= 1.0 { ui.l.warning } else { ui.l.accent };
        g.lead = Some(kit::ring(share.min(1.0), ui.l.icon, 2.5, ink, ui.l).into_any_element());
    }
    g.dim = d.text("state") != "counting";
    Some(g)
}

fn peek(ui: &mut Ui) -> Vec<SharedString> {
    let d = own("screentime", ui);
    let total = short(d.num("today.total_ms"), ui);
    let mut out = vec![ui.trf("mod-screentime.ui.glance.total", &[("t", &total)])];
    if d.num("avg7_ms") > 0.0 {
        let avg = short(d.num("avg7_ms"), ui);
        out.push(ui.trf("mod-screentime.ui.avg7", &[("t", &avg)]));
    }
    for a in d.list("today.apps").iter().take(4) {
        let line = format!("{} · {}", app(a.text("app"), ui), short(a.num("ms"), ui));
        out.push(line.into());
    }
    let n = d.int("today.pickups");
    out.push(if n == 1 {
        ui.tr("mod-screentime.ui.pickups.one")
    } else {
        ui.trf("mod-screentime.ui.pickups", &[("n", &n.to_string())])
    });
    out
}

#[derive(Default)]
struct Panel {
    seq: Option<i64>,
    week: bool,
    /// The day that is shown, empty for today.
    date: String,
    offset: i64,
    /// What was fetched for that day or week.
    day: Value,
    past: Value,
    open: String,
    forget: bool,
    saved: SharedString,
}

/// A day or a week that is not the current one is asked for.
fn fetch(at: &el::Entity<Panel>, week: bool, args: Value, cx: &mut el::App) {
    let at = at.downgrade();
    let action = if week { "screentime.week" } else { "screentime.day" };
    store::act_then(
        action,
        args,
        move |reply, cx| {
            let _ = at.update(cx, |p, cx| {
                let v = reply.ok().unwrap_or_default();
                let part = if week { "week" } else { "day" };
                let v = v.at(&format!("data.{part}")).or(v.get(part)).cloned().unwrap_or_default();
                if week {
                    p.past = v
                } else {
                    p.day = v
                }
                cx.notify();
            });
        },
        cx,
    );
}

fn turn_day(at: &el::Entity<Panel>, to: String, today: &str) -> Do {
    let (at, now) = (at.clone(), to == today);
    std::rc::Rc::new(move |cx| {
        let to = if now { String::new() } else { to.clone() };
        at.update(cx, |p, cx| {
            (p.week, p.date, p.day, p.open) = (false, to.clone(), Value::Null, String::new());
            cx.notify();
        });
        if !to.is_empty() {
            fetch(&at, false, json!({ "date": to }), cx);
        }
    })
}

fn turn_week(at: &el::Entity<Panel>, offset: i64) -> Do {
    let at = at.clone();
    std::rc::Rc::new(move |cx| {
        at.update(cx, |p, cx| {
            (p.offset, p.past) = (offset, Value::Null);
            cx.notify();
        });
        if offset != 0 {
            fetch(&at, true, json!({ "offset": offset }), cx);
        }
    })
}

fn step(id: &str, title: SharedString, back: Option<Do>, on: Option<Do>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let mut turn = |k: &str, name: &str, label: &str, to: Option<Do>| match to {
        Some(to) => key(format!("{id}-{k}"), name, label, to, ui),
        None => {
            key(format!("{id}-{k}"), name, label, std::rc::Rc::new(|_| {}), ui).opacity(crate::ink::faded(0.35))
        }
    };
    let (back, on) = (
        turn("back", "chevron_left", "mod-screentime.ui.earlier", back),
        turn("on", "chevron_right", "mod-screentime.ui.later", on),
    );
    kit::row()
        .w_full()
        .gap(px(l.xs))
        .child(back)
        .child(kit::text(title, l.body, l.fg).font_weight(l.medium()))
        .child(on)
        .into_any_element()
}

fn figure(value: impl Into<SharedString>, words: &str, ui: &mut Ui) -> el::Div {
    let l = ui.l;
    let words = ui.tr(words);
    kit::col()
        .flex_none()
        .child(kit::text(value, l.title, l.fg).font_weight(l.bold()))
        .child(kit::text(words, l.caption, l.dim))
}

/// Which colour an app has: the week's four most used have one each.
fn rank(app: &str, d: &Value) -> usize {
    d.list("week.top").iter().take(4).position(|a| a == app).map_or(0, |i| i + 1)
}

fn row(a: &Value, most: f64, d: &Value, ui: &mut Ui) -> el::Div {
    let l = ui.l;
    let id = a.text("app");
    let (name, time) = (app(id, ui), short(a.num("ms"), ui));
    let ink = match rank(id, d) {
        0 => l.dim.opacity(0.7),
        n => data(n, l),
    };
    let limit = a.num("limit_min") * 60_000.0;
    let over = limit > 0.0 && a.num("ms") >= limit;
    let share = (a.num("ms") / most.max(1.0)) as f32;
    let mut words = kit::row().gap(px(l.sm)).child(kit::text(name.clone(), l.label, l.fg).flex_1());
    if limit > 0.0 {
        let text = short(limit, ui);
        words = words.child(kit::text(text, l.caption, if over { l.warning } else { l.dim }));
    }
    kit::row().w_full().gap(px(l.sm)).child(app_icon(if id == "?" { "" } else { id }, &name, 22.0, l)).child(
        kit::col().flex_1().min_w_0().gap(px(3.0)).child(words.child(kit::text(time, l.label, l.fg))).child(
            div()
                .w_full()
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(l.high)
                .child(div().h_full().w(relative(share.clamp(0.02, 1.0))).rounded(px(2.0)).bg(ink)),
        ),
    )
}

fn list(day: &Value, limits: bool, d: &Value, at: &el::Entity<Panel>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let apps = day.list("apps");
    if apps.is_empty() {
        let text = ui.tr("mod-screentime.ui.empty");
        return note(text, ui);
    }
    let shown = at.read(ui.cx).open.clone();
    let most = apps[0].num("ms");
    let mut el = kit::col().w_full().gap(px(l.sm));
    for a in apps {
        let id = a.text("app").to_owned();
        let row = row(a, most, d, ui);
        if !limits || id == "?" {
            el = el.child(row);
            continue;
        }
        let pick = {
            let id = id.clone();
            put(at, move |p: &mut Panel| p.open = if p.open == id { String::new() } else { id.clone() })
        };
        el = el.child(
            kit::focusable(div().id(SharedString::from(format!("st-{id}"))).cursor_pointer(), l)
                .w_full()
                .rounded(px(l.r_sm))
                .child(row)
                .on_click(move |_, _, cx| pick(cx)),
        );
        if shown != id {
            continue;
        }
        let label = ui.tr("mod-screentime.ui.limit");
        let mut keys = kit::row().pl(px(30.0)).gap(px(l.xs)).child(kit::text(label, l.caption, l.dim));
        for min in [0, 30, 60, 120] {
            let label =
                if min == 0 { ui.tr("mod-screentime.ui.limit.off") } else { short(min as f64 * 60_000.0, ui) };
            let on = go("screentime", "screentime.limit", json!({ "app": id, "minutes": min }));
            keys = keys.child(
                kit::chip(SharedString::from(format!("limit-{min}")), label, a.int("limit_min") == min, l)
                    .on_click(move |_, _, cx| on(cx)),
            );
        }
        el = el.child(keys);
    }
    if day.num("others_ms") > 0.0 {
        let t = short(day.num("others_ms"), ui);
        let text = ui.trf("mod-screentime.ui.others", &[("t", &t)]);
        el = el.child(kit::text(text, l.caption, l.dim));
    }
    el.into_any_element()
}

/// A week's days as bars in the apps' colours; each opens its day.
fn week_bars(week: &Value, height: f32, at: Option<(&el::Entity<Panel>, &str)>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let days = week.list("days");
    let avg = week.num("avg_ms");
    let most = days.iter().map(|d| d.num("total_ms")).fold(avg, f64::max).max(60_000.0);
    let mut el = kit::row().w_full().items_end().gap(px(l.sm - 2.0)).relative();
    for d in days {
        let mut bar = kit::col().w_full().justify_end().h(px(height)).overflow_hidden();
        let mut segs: Vec<(f64, el::Hsla)> = vec![(d.num("rest_ms"), l.dim.opacity(0.5))];
        for (i, a) in d.list("apps").iter().enumerate().rev() {
            segs.push((a.num("ms"), data(i + 1, l)));
        }
        for (ms, ink) in segs.into_iter().filter(|(ms, _)| *ms > 0.0) {
            bar = bar.child(div().w_full().flex_none().h(px((ms / most) as f32 * height)).bg(ink));
        }
        if d.on("future") {
            bar = bar.child(div().w_full().h(px(2.0)).bg(l.line));
        }
        let (iso, name) = (d.text("date").to_owned(), short_weekday(d.text("date"), ui));
        let total = short(d.num("total_ms"), ui);
        let label = SharedString::from(format!("{}: {total}", date(&iso, ui)));
        let cell = kit::col()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(2.0))
            .child(bar.rounded(px(l.r_sm.min(4.0))))
            .child(kit::text(name, l.caption, l.dim));
        el = match at.filter(|_| !d.on("future")) {
            Some((at, today)) => {
                let on = turn_day(at, iso.clone(), today);
                el.child(
                    kit::focusable(div().id(SharedString::from(iso)).cursor_pointer(), l)
                        .flex_1()
                        .min_w_0()
                        .rounded(px(l.r_sm))
                        .aria_label(label)
                        .child(cell)
                        .on_click(move |_, _, cx| on(cx)),
                )
            }
            None => el.child(cell),
        };
    }
    if avg > 0.0 {
        let y = height - (avg / most) as f32 * height;
        el = el.child(div().absolute().left_0().right_0().top(px(y)).h(px(1.0)).bg(l.dim.opacity(0.6)));
    }
    el.into_any_element()
}

fn panel(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("screentime", ui);
    let mut top = title("mod-screentime.ui.name", ui);
    if !d.on("available") {
        let text = ui.tr("mod-screentime.ui.off");
        return kit::col().w_full().gap(px(l.md)).child(top).child(note(text, ui)).into_any_element();
    }
    let at = state::<Panel>("screentime-panel", ui);
    let today = d.text("today.date").to_owned();
    // What an action asked for shows once.
    let seq = d.int("view.seq");
    if at.read(ui.cx).seq != Some(seq) {
        let (week, date) = (d.text("view.tab") == "week", d.text("view.date").to_owned());
        let date = if date == today { String::new() } else { date };
        at.update(ui.cx, |p, _| (p.seq, p.week, p.date, p.offset) = (Some(seq), week, date.clone(), 0));
        if !date.is_empty() && !week {
            fetch(&at, false, json!({ "date": date }), ui.cx);
        }
    }
    let (week, shown, offset, other, past, forget, saved) = {
        let p = at.read(ui.cx);
        (p.week, p.date.clone(), p.offset, p.day.clone(), p.past.clone(), p.forget, p.saved.clone())
    };
    let hidden = d.text("hidden") == "manual";
    let paused = d.text("state") == "paused";
    let (name, label) =
        if paused { ("play_arrow", "mod-screentime.ui.resume") } else { ("pause", "mod-screentime.action.pause") };
    top = top.child(key("st-pause", name, label, go("screentime", "screentime.pause", json!({})), ui));
    let (name, label) = if hidden {
        ("visibility", "mod-screentime.ui.show_names")
    } else {
        ("visibility_off", "mod-screentime.action.privacy")
    };
    top = top.child(key("st-names", name, label, go("screentime", "screentime.privacy", json!({})), ui));
    top = top.child(key(
        "st-settings",
        "settings",
        "mod-screentime.ui.settings",
        settings("mods.screentime.daily_limit"),
        ui,
    ));
    let total = short(d.num("today.total_ms"), ui);
    let mut line = counting(&d, ui).to_string();
    if d.text("state") == "counting" && !d.text("app").is_empty() {
        line = format!("{line} · {}", app(d.text("app"), ui));
    }
    if d.on("awake") {
        line = format!("{line} · {}", ui.tr("mod-screentime.ui.awake_now"));
    }
    let mut now = kit::row()
        .w_full()
        .items_end()
        .gap(px(l.md))
        .child(kit::text(total, l.display * 1.3, l.fg).font_weight(l.bold()).flex_none());
    let mut words = kit::col().flex_1().min_w_0().pb(px(l.xs));
    if d.num("avg7_ms") > 0.0 {
        let avg = short(d.num("avg7_ms"), ui);
        let text = ui.trf("mod-screentime.ui.avg7", &[("t", &avg)]);
        words = words.child(kit::text(text, l.label, l.dim));
    }
    now = now.child(words.child(kit::text(line, l.label, l.dim)));
    let mut el = kit::col().w_full().gap(px(l.md)).child(top).child(now);
    let mut notes: Vec<String> = d.list("notes").iter().filter_map(Value::as_str).map(str::to_owned).collect();
    if d.has("history.error") {
        notes.push("history".into());
    }
    if d.has("hidden") {
        notes.push(format!("hidden.{}", d.text("hidden")));
    }
    for n in notes {
        let text = ui.tr(&format!("mod-screentime.ui.note.{n}"));
        el = el.child(note(text, ui));
    }
    let pick = at.clone();
    el = el.child(tabs(
        "st",
        usize::from(week),
        &[("day", "mod-screentime.ui.tab.day"), ("week", "mod-screentime.ui.tab.week")],
        move |i, cx| put(&pick, move |p: &mut Panel| p.week = i == 1)(cx),
        ui,
    ));
    let first = d.text("history.first").to_owned();
    if week {
        let w = if offset == 0 { d.at("week").cloned().unwrap_or_default() } else { past };
        let (from, to) = (date(w.text("from"), ui), date(w.text("to"), ui));
        let name = ui.trf("mod-screentime.ui.week_of", &[("from", &from), ("to", &to)]);
        let back = (w.text("from") > first.as_str() && w.has("from")).then(|| turn_week(&at, offset - 1));
        let on = (offset < 0).then(|| turn_week(&at, offset + 1));
        let (all, avg) = (short(w.num("total_ms"), ui), short(w.num("avg_ms"), ui));
        let mut figures = kit::row()
            .flex_wrap()
            .gap(px(l.lg))
            .child(figure(all, "mod-screentime.ui.fig.total", ui))
            .child(figure(avg, "mod-screentime.ui.fig.avg", ui));
        if let Some(pct) = w.maybe("change_pct") {
            let k = if pct == 0.0 {
                "same"
            } else if pct < 0.0 {
                "less"
            } else {
                "more"
            };
            let n = format!("{:.0}", pct.abs());
            let text = ui.trf(&format!("mod-screentime.ui.change.{k}"), &[("n", &n)]);
            figures = figures.child(kit::para(text, l.label, l.dim, 2).max_w(px(180.0)));
        }
        el = el
            .child(step("week", name, back, on, ui))
            .child(figures)
            .child(week_bars(&w, 110.0, Some((&at, &today)), ui))
            .child(list(&w, false, &d, &at, ui));
    } else {
        let here = if shown.is_empty() { today.clone() } else { shown.clone() };
        let day_doc = if shown.is_empty() { d.at("today").cloned().unwrap_or_default() } else { other };
        let shift = |n: i64| day(&here).map(|d| after(d, n).to_string());
        let back = (here > first).then(|| shift(-1)).flatten().map(|to| turn_day(&at, to, &today));
        let on = (!shown.is_empty()).then(|| shift(1)).flatten().map(|to| turn_day(&at, to, &today));
        let name = if shown.is_empty() { ui.tr("mod-screentime.ui.today") } else { date(&here, ui) };
        el = el.child(step("day", name, back, on, ui));
        if !shown.is_empty() {
            let t = short(day_doc.num("total_ms"), ui);
            let text = ui.trf("mod-screentime.ui.day_total", &[("t", &t)]);
            el = el.child(kit::text(text, l.label, l.dim));
        }
        let hours: Vec<f32> = day_doc.list("hours").iter().map(|v| v.as_f64().unwrap_or(0.0) as f32).collect();
        let names: Vec<SharedString> =
            (0..hours.len()).map(|h| if h % 6 == 0 { h.to_string().into() } else { " ".into() }).collect();
        el = el.child(kit::bars(&hours, &names, 64.0, l.accent, usize::MAX, l));
        let mut row = kit::row()
            .flex_wrap()
            .gap(px(l.lg))
            .child(figure(day_doc.int("pickups").to_string(), "mod-screentime.ui.fig.pickups", ui))
            .child(figure(day_doc.int("unlocks").to_string(), "mod-screentime.ui.fig.unlocks", ui));
        for (k, words) in [("first_ms", "first"), ("last_ms", "last")] {
            if let Some(v) = day_doc.maybe(k) {
                row = row.child(figure(hhmm(v), &format!("mod-screentime.ui.fig.{words}"), ui));
            }
        }
        for k in ["longest", "awake", "bare"] {
            let v = day_doc.num(&format!("{k}_ms"));
            if v > 0.0 {
                let v = short(v, ui);
                row = row.child(figure(v, &format!("mod-screentime.ui.fig.{k}"), ui));
            }
        }
        if day_doc.num("private_ms") > 0.0 {
            let v = short(day_doc.num("private_ms"), ui);
            row = row.child(figure(v, "mod-screentime.ui.private", ui));
        }
        el = el.child(row).child(list(&day_doc, true, &d, &at, ui));
    }
    let mut parts = Vec::new();
    for (k, words) in [("uptime.boot_ms", "up"), ("uptime.session_ms", "session")] {
        if let Some(v) = d.maybe(k) {
            let t = ago(v, ui);
            parts.push(ui.trf(&format!("mod-screentime.ui.{words}"), &[("t", &t)]));
        }
    }
    let keep = d.int("history.keep_days");
    parts.push(if keep > 0 {
        ui.trf("mod-screentime.ui.kept", &[("n", &keep.to_string())])
    } else {
        ui.tr("mod-screentime.ui.kept_all")
    });
    el = el.child(note(parts.join(" · ").into(), ui));
    let export: Do = {
        let at = at.clone();
        std::rc::Rc::new(move |cx| {
            let at = at.downgrade();
            store::act_then(
                "screentime.export",
                json!({ "format": "csv" }),
                move |reply, cx| {
                    let text = match reply {
                        Ok(v) => {
                            let path = [v.text("data.path"), v.text("path")]
                                .into_iter()
                                .find(|p| !p.is_empty())
                                .unwrap_or("")
                                .to_owned();
                            store::trf("mod-screentime.ui.exported", &[("path", &path)], cx)
                        }
                        Err(f) => crate::ui::refusal(&f, "quick.options.refused", cx),
                    };
                    let _ = at.update(cx, |p, cx| {
                        p.saved = text;
                        cx.notify();
                    });
                },
                cx,
            );
        })
    };
    if forget {
        let (yes, no) = (ui.tr("mod-screentime.ui.forget_sure"), ui.tr("mod-screentime.ui.keep"));
        let question = ui.tr("mod-screentime.action.forget");
        let close = put(&at, |p: &mut Panel| p.forget = false);
        let (done, all) = (close.clone(), go("screentime", "screentime.forget", json!({})));
        let on: Do = std::rc::Rc::new(move |cx| {
            all(cx);
            done(cx);
        });
        el = el.child(sure("st-forget", question, yes, no, on, close, ui));
    } else {
        let ask = put(&at, |p: &mut Panel| p.forget = true);
        el = el.child(
            kit::row()
                .gap(px(l.sm))
                .child(button("st-export", "download", "mod-screentime.ui.export", false, export, ui))
                .child(button("st-forget", "delete", "mod-screentime.ui.forget", false, ask, ui)),
        );
    }
    el.when(!saved.is_empty(), |el| el.child(kit::para(saved, l.caption, l.dim, 3))).into_any_element()
}

fn slot(slot: &str, about: &str, ui: &mut Ui) -> Option<AnyElement> {
    if !slot.ends_with("daymark")
        || setting_on("mods.screentime.daymarks", ui.output, ui.cx).as_bool() != Some(true)
    {
        return None;
    }
    let min = own("screentime", ui).get("daymarks")?.get(about)?.as_f64()?;
    let w = (min / 480.0).clamp(0.1, 1.0) as f32 * 14.0;
    Some(div().w(px(w)).h(px(2.0)).rounded(px(1.0)).bg(data(1, ui.l)).into_any_element())
}

fn desk(ui: &mut Ui) -> Option<AnyElement> {
    let l = ui.l;
    let d = own("screentime", ui);
    if !d.on("available") || (d.num("today.total_ms") <= 0.0 && d.num("week.total_ms") <= 0.0) {
        return None;
    }
    let (total, state) = (short(d.num("today.total_ms"), ui), counting(&d, ui));
    let top = title("mod-screentime.ui.name", ui).child(kit::text(state, l.caption, l.dim));
    let week = d.at("week").cloned().unwrap_or_default();
    let mut el = kit::col()
        .w_full()
        .gap(px(l.sm))
        .child(top)
        .child(kit::text(total, l.display, l.fg).font_weight(l.bold()))
        .child(week_bars(&week, 56.0, None, ui));
    let apps = d.list("today.apps");
    for a in apps.iter().take(3) {
        el = el.child(row(a, apps[0].num("ms"), &d, ui));
    }
    let on = go("screentime", "screentime.show", json!({ "tab": "day" }));
    Some(
        kit::focusable(div().id("desk-screentime").cursor_pointer(), l)
            .w_full()
            .rounded(px(l.r_sm))
            .child(el)
            .on_click(move |_, _, cx| on(cx))
            .into_any_element(),
    )
}
