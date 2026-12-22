//! Timers, the pomodoro and what was focused on (docs/ux/timer.md of the main shell). The document carries the end of each
//! timer, so the time left is right whenever it is drawn.

use gpui::{
    AnyElement, Hsla, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div,
    prelude::FluentBuilder, px,
};
use kurashi_client::{Look as _, Value, json};

use super::{
    BASE, Glance, Native, Tile, ask, button, field, go, head, key, length, open, own, tick, title, weekday,
};
use crate::{
    island::Face,
    kit,
    ui::{Ui, hhmm, now_ms},
};

pub const MOD: Native = Native {
    id: "timer",
    width: 400.0,
    glance,
    panel: Some(panel),
    face,
    expanded: Some(panel),
    desk: |_, ui| Some(desk(ui)),
    tile,
    peek,
    ..BASE
};

/// "mm:ss", or "h:mm" from an hour up; rounded up, so it reads 00:00 only once the time is up.
fn clock(ms: f64) -> String {
    let s = (ms / 1000.0).ceil().max(0.0) as i64;
    if s >= 3600 { format!("{}:{:02}", s / 3600, s % 3600 / 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

fn left(t: &Value) -> f64 {
    match t.text("state") {
        "running" => (t.num("ends_at_ms") - now_ms()).max(0.0),
        "paused" => t.num("remaining_ms"),
        _ => 0.0,
    }
}

fn share(t: &Value) -> f32 {
    let all = t.num("duration_ms");
    if all > 0.0 { (left(t) / all).clamp(0.0, 1.0) as f32 } else { 0.0 }
}

fn focus(t: &Value) -> bool {
    t.text("kind") == "focus" || (t.text("kind") == "pomodoro" && t.text("phase") == "focus")
}

fn ink(t: &Value, ui: &Ui) -> Hsla {
    let l = ui.l;
    match () {
        _ if t.text("state") == "paused" => l.dim,
        _ if focus(t) => l.accent,
        _ if t.text("kind") == "pomodoro" => l.tertiary,
        _ => l.secondary,
    }
}

fn name(t: &Value, ui: &mut Ui) -> SharedString {
    match t.text("label").trim() {
        "" => ui.tr(match t.text("kind") {
            "pomodoro" => "mod-timer.name.pomodoro",
            "focus" => "mod-timer.name.focus",
            _ => "mod-timer.name.timer",
        }),
        label => label.to_owned().into(),
    }
}

fn phase(t: &Value, ui: &mut Ui) -> SharedString {
    ui.tr(match t.text("phase") {
        "short_break" => "mod-timer.phase.name.short",
        "long_break" => "mod-timer.phase.name.long",
        _ => "mod-timer.phase.name.focus",
    })
}

/// The session a focus card speaks for.
fn session(d: &Value) -> Option<&Value> {
    d.list("timers").iter().find(|t| matches!(t.text("kind"), "pomodoro" | "focus"))
}

fn runs(d: &Value, ui: &mut Ui) {
    if d.list("timers").iter().any(|t| t.text("state") == "running") {
        tick(ui);
    }
}

fn glance(ui: &mut Ui) -> Option<Glance> {
    let d = own("timer", ui);
    runs(&d, ui);
    let Some(t) = d.list("timers").first() else {
        let idle = ui.tr("mod-timer.widget.a11y.idle");
        let mut g = Glance::new("timer", "", go("timer", "timer.start", json!({})), ui);
        g.a11y = idle;
        return Some(g);
    };
    let id = t.get("id").cloned().unwrap_or_default();
    let name = name(t, ui);
    let mut g = if t.text("state") == "ended" {
        let mut g = Glance::new("alarm", "", open("timer"), ui);
        g.a11y = ui.tr("mod-timer.face.ended");
        (g.ink, g.filled) = (ui.l.accent, true);
        g
    } else {
        let time = clock(left(t));
        let a11y = ui.trf("mod-timer.widget.a11y.running", &[("label", &name), ("time", &time)]);
        let mut g = Glance::new("", time, open("timer"), ui);
        g.a11y = a11y;
        g.lead = Some(kit::ring(share(t), ui.l.icon, 2.5, ink(t, ui), ui.l).into_any_element());
        g
    };
    g.wheel = Some(std::rc::Rc::new(move |up, cx| {
        ask("timer", "timer.add", json!({ "id": id, "minutes": if up { 1 } else { -1 } }), cx)
    }));
    Some(g)
}

fn face(f: &mut Face, ui: &mut Ui) {
    let d = own("timer", ui);
    runs(&d, ui);
    f.lit = true;
    let list = d.list("timers");
    // (an end speaks for twelve seconds, as long as the daemon keeps the face up for it)
    if list.iter().any(|t| t.text("state") == "ended" && now_ms() - t.num("ended_at_ms") <= 12_000.0) {
        f.icon = "alarm".into();
        f.text = ui.tr("mod-timer.face.ended");
    } else if let Some(t) = list.iter().find(|t| t.text("state") == "running") {
        f.text = clock(left(t)).into();
        f.ring = Some((share(t), ink(t, ui)));
    }
}

fn tile(ui: &mut Ui) -> Option<Tile> {
    let d = own("timer", ui);
    runs(&d, ui);
    let t = d.list("timers").first();
    let id = t.and_then(|t| t.get("id")).cloned().unwrap_or_default();
    let at = |k: &str, t: &Value, ui: &mut Ui| ui.trf(k, &[("time", &clock(left(t)))]);
    let (line, action, args) = match t.map(|t| t.text("state")) {
        None => (ui.tr("mod-timer.tile.idle"), "timer.start", json!({})),
        Some("running") => (at("mod-timer.tile.running", t?, ui), "timer.pause", json!({ "id": id })),
        Some("paused") => (at("mod-timer.tile.paused", t?, ui), "timer.resume", json!({ "id": id })),
        Some(_) => (ui.tr("mod-timer.tile.ended"), "timer.stop", json!({ "id": id })),
    };
    Some(Tile {
        id: "timer",
        icon: "timer".into(),
        label: ui.tr("mod-timer.tile.label"),
        line,
        on: t.is_some_and(|t| t.text("state") == "running"),
        press: go("timer", action, args),
        page: open("timer"),
    })
}

fn peek(ui: &mut Ui) -> Vec<SharedString> {
    let d = own("timer", ui);
    let mut out = Vec::new();
    for t in d.list("timers").iter().take(4) {
        let name = name(t, ui);
        let (time, ends) = (clock(left(t)), hhmm(t.num("ends_at_ms")));
        let values = [("label", &*name), ("time", &*time), ("ends", &*ends)];
        out.push(match t.text("state") {
            "running" => ui.trf("mod-timer.peek.line", &values),
            "paused" => ui.trf("mod-timer.peek.line.paused", &values),
            _ => ui.trf("mod-timer.peek.line.ended", &values),
        });
    }
    if d.at("stats").is_some_and(|s| s.int("total") > 0) {
        out.push(today(&d, ui));
    }
    if d.on("quiet") {
        out.push(ui.tr("mod-timer.panel.quiet"));
    }
    out
}

fn today(d: &Value, ui: &mut Ui) -> SharedString {
    let (n, goal) = (d.int("stats.today.sessions"), d.int("stats.goal").max(1));
    let time = length(d.num("stats.today.focus_ms") / 60000.0, "mod-timer.unit.h", "mod-timer.unit.min", ui);
    let k = if n >= goal { "mod-timer.stats.goal_met" } else { "mod-timer.stats.today" };
    ui.trf(k, &[("n", &n.to_string()), ("goal", &goal.to_string()), ("time", &time)])
}

/// The cycle in its parts, filled up to where the session is.
fn cycle(d: &Value, t: Option<&Value>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let rounds = d.int("pomodoro.rounds").clamp(1, 12);
    let ms = |k: &str| d.num(&format!("pomodoro.{k}")).max(60_000.0) as f32;
    let at = t
        .filter(|t| t.text("kind") == "pomodoro")
        .map(|t| (t.int("round").max(1) - 1) * 2 + i64::from(t.text("phase") != "focus"));
    let done = t.map_or(0.0, |t| if t.text("state") == "ended" { 1.0 } else { 1.0 - share(t) });
    let mut row = kit::row().w_full().gap(px(3.0));
    for i in 0..rounds * 2 {
        let rest = i % 2 == 1;
        let (weight, ink) = match (rest, i == rounds * 2 - 1) {
            (false, _) => (ms("focus_ms"), l.accent),
            (_, false) => (ms("short_ms"), l.tertiary),
            _ => (ms("long_ms"), l.tertiary),
        };
        let fill = at.map_or(0.0, |at| {
            if i < at {
                1.0
            } else if i == at {
                done
            } else {
                0.0
            }
        });
        let mut part = div().h(px(8.0)).rounded(px(4.0_f32.min(l.r_sm))).bg(ink.opacity(0.22)).overflow_hidden();
        part.style().flex_grow = Some(weight / 60_000.0);
        part.style().flex_basis = Some(px(0.0).into());
        row = row.child(part.child(div().h_full().w(gpui::relative(fill)).bg(ink)));
    }
    row.into_any_element()
}

fn stats(d: &Value, full: bool, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    if d.int("stats.total") == 0 {
        let text = ui.tr("mod-timer.stats.empty");
        return kit::para(text, l.label, l.dim, 3).into_any_element();
    }
    let (n, goal) = (d.int("stats.today.sessions"), d.int("stats.goal").clamp(1, 24));
    let mut dots = kit::row().flex_wrap().gap(px(l.xs));
    for i in 0..goal {
        let on = i < n;
        dots = dots.child(
            div()
                .size(px(8.0))
                .rounded(px(4.0))
                .border_1()
                .border_color(if on { l.accent } else { l.line })
                .when(on, |el| el.bg(l.accent)),
        );
    }
    let line = today(d, ui);
    let mut el = kit::col().w_full().gap(px(l.sm)).child(dots).child(kit::text(line, l.label, l.fg));
    let streak = d.int("stats.streak");
    if streak > 0 {
        let k = if streak == 1 { "mod-timer.stats.streak_one" } else { "mod-timer.stats.streak" };
        let text = ui.trf(k, &[("n", &streak.to_string())]);
        el = el.child(
            kit::row()
                .gap(px(l.xs))
                .child(crate::icons::icon("local_fire_department", l.icon, l.warning, true, l))
                .child(kit::text(text, l.label, l.dim)),
        );
    }
    let week = d.list("stats.week");
    let values: Vec<f32> = week.iter().map(|w| w.num("focus_ms") as f32).collect();
    let names: Vec<SharedString> = week.iter().map(|w| weekday(w.text("date"), ui)).collect();
    if !values.is_empty() {
        el = el.child(kit::bars(&values, &names, 44.0, l.accent, values.len() - 1, l));
    }
    if full && !d.list("stats.intents").is_empty() {
        let label = ui.tr("mod-timer.stats.intents");
        el = el.child(kit::heading(label, l));
        for it in d.list("stats.intents") {
            let time = length(it.num("focus_ms") / 60000.0, "mod-timer.unit.h", "mod-timer.unit.min", ui);
            el = el.child(kit::text(format!("{} · {time}", it.text("label")), l.label, l.fg));
        }
    }
    el.into_any_element()
}

/// The next event a focus could run up to: a quarter of an hour to four hours away.
fn next_event(ui: &mut Ui) -> Option<(String, f64)> {
    let cal = own("calendar", ui);
    let now = now_ms();
    let days = cal.get("days")?.as_object()?;
    days.values()
        .filter_map(Value::as_array)
        .flatten()
        .filter(|e| !e.on("all_day"))
        .map(|e| (e.text("title").to_owned(), e.num("start") * 1000.0))
        .filter(|(_, at)| (900_000.0..14_400_000.0).contains(&(at - now)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

fn panel(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("timer", ui);
    runs(&d, ui);
    let mut top = title("mod-timer.panel.title", ui);
    if d.on("quiet") {
        let text = ui.tr("mod-timer.panel.quiet");
        top = top.child(kit::text(text, l.caption, l.accent));
    }
    let mut card = kit::block(l).w_full().gap(px(l.md));
    match session(&d) {
        None => {
            let intent = field(
                "timer-intent",
                "mod-timer.panel.intent",
                |text, cx| ask("timer", "timer.pomodoro.start", json!({ "label": text }), cx),
                ui,
            );
            // What is written is the name of whichever focus is started.
            let with =
                |action: &'static str, args: Value, intent: &gpui::Entity<crate::field::Field>| -> super::Do {
                    let intent = intent.clone();
                    std::rc::Rc::new(move |cx| {
                        let mut args = args.clone();
                        let label = intent.read(cx).text().trim().to_owned();
                        if !label.is_empty() {
                            args["label"] = json!(label);
                        }
                        intent.update(cx, |f, cx| f.set("", cx));
                        ask("timer", action, args, cx);
                    })
                };
            let idle = ui.trf(
                "mod-timer.panel.pomodoro.idle",
                &[
                    ("focus", &((d.num("pomodoro.focus_ms") / 60000.0).round() as i64).to_string()),
                    ("rounds", &d.int("pomodoro.rounds").to_string()),
                ],
            );
            let start = with("timer.pomodoro.start", json!({}), &intent);
            let fifty = with("timer.focus", json!({ "minutes": 50 }), &intent);
            let mut keys = kit::row().flex_wrap().gap(px(l.sm)).child(button(
                "pomodoro",
                "self_improvement",
                "mod-timer.panel.pomodoro.start",
                true,
                start,
                ui,
            ));
            let label = ui.trf("mod-timer.panel.focus_for", &[("min", "50")]);
            keys = keys
                .child(kit::icon_label("focus50", "target", label, false, l).on_click(move |_, _, cx| fifty(cx)));
            if let Some((name, at)) = next_event(ui) {
                let label = ui.trf("mod-timer.panel.focus_until", &[("title", &name), ("time", &hhmm(at))]);
                let own = ui.trf("mod-timer.panel.focus_until.label", &[("title", &name)]);
                let until = with("timer.focus", json!({ "until_ms": at, "label": &*own }), &intent);
                keys = keys
                    .child(kit::icon_label("until", "event", label, false, l).on_click(move |_, _, cx| until(cx)));
            }
            let name = head("mod-timer.panel.pomodoro", ui);
            let cycle = cycle(&d, None, ui);
            card =
                card.child(name).child(intent).child(cycle).child(kit::para(idle, l.label, l.dim, 3)).child(keys);
        }
        Some(t) => {
            let ended = t.text("state") == "ended";
            let paused = t.text("state") == "paused";
            let (color, name) = (ink(t, ui), name(t, ui));
            let word = if paused { ui.tr("mod-timer.panel.paused") } else { phase(t, ui) };
            let ring = div()
                .size(px(112.0))
                .flex_none()
                .relative()
                .child(kit::ring(if ended { 0.0 } else { share(t) }, 112.0, 6.0, color, l))
                .child(
                    kit::col()
                        .absolute()
                        .inset_0()
                        .items_center()
                        .justify_center()
                        .child(kit::text(clock(left(t)), l.display, l.fg).font_weight(l.bold()))
                        .child(kit::text(word, l.caption, l.dim)),
                );
            let mut words = kit::col()
                .flex_1()
                .min_w_0()
                .gap(px(2.0))
                .child(kit::para(name, l.title, l.fg, 2).font_weight(l.medium()));
            if t.text("kind") == "pomodoro" {
                let n = [("n", &*t.int("round").to_string()), ("rounds", &*t.int("rounds").to_string())];
                let round = ui.trf("mod-timer.panel.round", &n);
                words = words.child(kit::text(round, l.label, l.dim));
            }
            let ends = match t.text("state") {
                "ended" => ui.tr("mod-timer.panel.ended"),
                "running" => ui.trf("mod-timer.panel.ends", &[("time", &hhmm(t.num("ends_at_ms")))]),
                _ => "".into(),
            };
            words = words.child(kit::text(ends, l.label, l.dim));
            card = card.child(kit::row().gap(px(l.lg)).child(ring).child(words));
            if t.text("kind") == "pomodoro" {
                card = card.child(cycle(&d, Some(t), ui));
            }
            card = card.child(keys(t, ui));
        }
    }
    let mut el =
        kit::col().w_full().gap(px(l.md)).child(top).child(card).child(head("mod-timer.panel.running", ui));
    let list: Vec<&Value> = d.list("timers").iter().filter(|t| t.text("kind") == "countdown").collect();
    if list.is_empty() {
        let text = ui.tr("mod-timer.panel.empty");
        el = el.child(kit::para(text, l.label, l.dim, 2));
    }
    for t in list {
        el = el.child(row(t, ui));
    }
    let mut starts = kit::row().flex_wrap().gap(px(l.sm));
    for min in d.list("presets") {
        let label = ui.trf("mod-timer.panel.preset", &[("min", &min.to_string())]);
        let on = go("timer", "timer.start", json!({ "minutes": min }));
        starts = starts.child(
            kit::button(SharedString::from(format!("preset-{min}")), label, false, l)
                .on_click(move |_, _, cx| on(cx)),
        );
    }
    let custom = field(
        "timer-custom",
        "mod-timer.panel.custom.placeholder",
        |text, cx| match length_of(&text) {
            Some(args) => ask("timer", "timer.start", args, cx),
            None => {
                let why = crate::store::tr("mod-timer.panel.custom.invalid", cx);
                crate::local::fail("mod:timer", why, cx);
            }
        },
        ui,
    );
    starts = starts.child(div().w(px(130.0)).child(custom));
    let stats = stats(&d, true, ui);
    el.child(starts).child(head("mod-timer.stats.title", ui)).child(stats).into_any_element()
}

/// "25" or "2:30" as the arguments of `timer.start`.
fn length_of(text: &str) -> Option<Value> {
    let (min, sec) = match text.split_once(':') {
        Some((min, sec)) => (min.parse::<u32>().ok()?, Some(sec.parse::<u32>().ok().filter(|s| *s < 60)?)),
        None => (text.parse::<u32>().ok()?, None),
    };
    let total = min * 60 + sec.unwrap_or(0);
    if !(1..=86_400).contains(&total) || min > 1440 {
        return None;
    }
    Some(match sec {
        Some(_) => json!({ "seconds": total }),
        None => json!({ "minutes": min }),
    })
}

/// The keys of a session.
fn keys(t: &Value, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let id = json!({ "id": t.get("id") });
    let state = t.text("state");
    let mut row = kit::row().flex_wrap().gap(px(l.sm));
    if state != "ended" {
        let (name, label, action) = if state == "paused" {
            ("play_arrow", "mod-timer.panel.resume", "timer.resume")
        } else {
            ("pause", "mod-timer.panel.pause", "timer.pause")
        };
        row = row.child(button("hold", name, label, state == "paused", go("timer", action, id.clone()), ui));
        if focus(t) {
            let on = go("timer", "timer.add", json!({ "id": t.get("id"), "minutes": 5 }));
            row = row.child(button("add5", "", "mod-timer.panel.add5", false, on, ui));
        }
    }
    if t.text("kind") == "pomodoro" {
        let resting = t.text("phase") != "focus" && state != "ended";
        let label = if resting { "mod-timer.panel.skip_break" } else { "mod-timer.panel.skip" };
        row = row.child(button(
            "skip",
            "skip_next",
            label,
            state == "ended",
            go("timer", "timer.skip", id.clone()),
            ui,
        ));
    }
    row.child(button("stop", "stop", "mod-timer.panel.stop", false, go("timer", "timer.stop", id), ui))
        .into_any_element()
}

/// One countdown.
fn row(t: &Value, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let id = t.get("id").cloned().unwrap_or_default();
    let of = |s: &str| SharedString::from(format!("{s}-{id}"));
    let state = t.text("state");
    let time = clock(left(t));
    let line: SharedString = match state {
        "ended" => ui.trf("mod-timer.panel.ended_at", &[("time", &hhmm(t.num("ended_at_ms")))]),
        "paused" => format!("{time} · {}", ui.tr("mod-timer.panel.paused")).into(),
        _ => {
            let left = ui.trf("mod-timer.panel.left", &[("time", &time)]);
            let ends = ui.trf("mod-timer.panel.ends", &[("time", &hhmm(t.num("ends_at_ms")))]);
            format!("{left} · {ends}").into()
        }
    };
    let name = name(t, ui);
    let mut el = kit::block(l)
        .flex_row()
        .items_center()
        .w_full()
        .p(px(l.sm))
        .child(kit::ring(share(t), 30.0, 3.0, ink(t, ui), l))
        .child(kit::col().flex_1().min_w_0().child(kit::text(name, l.body, l.fg)).child(kit::text(
            line,
            l.caption,
            if state == "ended" { l.accent } else { l.dim },
        )));
    if state != "ended" {
        let (name, label, action) = if state == "paused" {
            ("play_arrow", "mod-timer.panel.resume", "timer.resume")
        } else {
            ("pause", "mod-timer.panel.pause", "timer.pause")
        };
        el = el.child(key(of("hold"), name, label, go("timer", action, json!({ "id": id })), ui));
    }
    let more = go("timer", "timer.add", json!({ "id": id, "minutes": 1 }));
    el.child(button(of("more"), "", "mod-timer.panel.add", false, more, ui))
        .child(key(of("stop"), "stop", "mod-timer.panel.stop", go("timer", "timer.stop", json!({ "id": id })), ui))
        .into_any_element()
}

fn desk(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("timer", ui);
    runs(&d, ui);
    let mut el = kit::col().w_full().gap(px(l.md)).child(head("mod-timer.desk.title", ui));
    match session(&d).or(d.list("timers").first()) {
        Some(t) => {
            let ended = t.text("state") == "ended";
            let word = match (t.text("state"), t.text("kind")) {
                ("paused", _) => ui.tr("mod-timer.panel.paused"),
                (_, "countdown") => name(t, ui),
                _ => phase(t, ui),
            };
            let ring = div()
                .size(px(92.0))
                .flex_none()
                .relative()
                .child(kit::ring(if ended { 0.0 } else { share(t) }, 92.0, 6.0, ink(t, ui), l))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(kit::text(clock(left(t)), l.title, l.fg).font_weight(l.bold())),
                );
            let mut words = kit::col().flex_1().min_w_0().child(kit::text(word, l.body, l.fg));
            if t.text("kind") != "countdown" && !t.text("label").is_empty() {
                words = words.child(kit::para(t.text("label").to_owned(), l.label, l.dim, 2));
            }
            if t.text("kind") == "pomodoro" {
                let n = [("n", &*t.int("round").to_string()), ("rounds", &*t.int("rounds").to_string())];
                let round = ui.trf("mod-timer.panel.round", &n);
                words = words.child(kit::text(round, l.label, l.dim));
            }
            el = el.child(kit::row().gap(px(l.md)).child(ring).child(words));
            if t.text("kind") == "pomodoro" {
                el = el.child(cycle(&d, Some(t), ui));
            }
        }
        None => {
            let start = go("timer", "timer.pomodoro.start", json!({}));
            let mut row = kit::row().flex_wrap().gap(px(l.sm)).child(button(
                "desk-focus",
                "self_improvement",
                "mod-timer.desk.focus",
                true,
                start,
                ui,
            ));
            for min in d.list("presets") {
                let label = ui.trf("mod-timer.panel.preset", &[("min", &min.to_string())]);
                let on = go("timer", "timer.start", json!({ "minutes": min }));
                row = row.child(
                    kit::button(SharedString::from(format!("desk-{min}")), label, false, l)
                        .on_click(move |_, _, cx| on(cx)),
                );
            }
            el = el.child(row);
        }
    }
    let stats = stats(&d, false, ui);
    el.child(stats).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{clock, length_of};
    use kurashi_client::json;

    #[test]
    fn a_time_is_rounded_up_and_a_length_has_two_forms() {
        assert_eq!(clock(61_001.0), "01:02");
        assert_eq!(clock(0.0), "00:00");
        assert_eq!(clock(3_660_000.0), "1:01");
        assert_eq!(length_of("25"), Some(json!({ "minutes": 25 })));
        assert_eq!(length_of("2:30"), Some(json!({ "seconds": 150 })));
        assert_eq!((length_of("0"), length_of("2:75"), length_of("x")), (None, None, None));
    }
}
