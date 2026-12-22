//! The watch's figures: sleep, stress, training, and the small nudges that follow from them (docs/ux/health.md of the main
//! shell). They are the user's own: while the screen is shared the daemon hides them, and so does every view here.

use el::{
    AnyElement, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement,
    Styled, canvas, div, point, prelude::FluentBuilder, px, relative,
};
use kurashi_client::{Look as _, Value, json};

use super::{
    BASE, Do, Glance, Native, Tile, ask, button, data, day, entry, field, go, key, note, open, or, own, put, state,
    sure, tabs, title,
};
use crate::{
    icons::icon,
    island::Face,
    kit,
    look::Look,
    store,
    ui::{Ui, hhmm, now_ms, setting_on},
};

pub const MOD: Native = Native {
    id: "health",
    width: 560.0,
    glance,
    panel: Some(panel),
    face,
    expanded: Some(expanded),
    desk: |_, ui| desk(ui),
    tile,
    peek,
    slot,
    ..BASE
};

const DOTS: &str = "•••";

fn k(part: &str) -> String {
    format!("mod-health.{part}")
}

fn hidden(ui: &mut Ui) -> bool {
    own("health.live", ui).on("privacy.hidden")
}

fn symbol(id: &str) -> &'static str {
    match id {
        "hr" => "favorite",
        "resting_hr" => "ecg_heart",
        "body_battery" => "battery_charging_full",
        "stress" => "psychology",
        "sleep_score" | "sleep_duration" => "bedtime",
        "steps" => "footprint",
        "vo2max" => "sprint",
        "spo2" => "water_drop",
        "respiration" => "air",
        "training_status" => "exercise",
        "last_activity" => "directions_run",
        _ => "monitor_heart",
    }
}

fn hue(id: &str, l: &Look) -> Hsla {
    let i = match id {
        "hr" | "resting_hr" => 4,
        "stress" => 3,
        "body_battery" | "steps" | "vo2max" | "training_status" | "last_activity" => 2,
        _ => 1,
    };
    data(i, l)
}

/// "12 345"
fn group(v: f64) -> String {
    let digits = format!("{:.0}", v.abs());
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

fn num(v: f64) -> String {
    if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v:.1}") }
}

fn long(min: f64, ui: &mut Ui) -> SharedString {
    let m = min.max(0.0).round() as i64;
    if m < 60 {
        return ui.trf("mod-health.ui.dur.m", &[("m", &m.to_string())]);
    }
    ui.trf("mod-health.ui.dur.hm", &[("h", &(m / 60).to_string()), ("m", &(m % 60).to_string())])
}

fn clock(s: f64) -> String {
    let t = s.max(0.0).round() as i64;
    if t >= 3600 {
        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    } else {
        format!("{}:{:02}", t / 60, t % 60)
    }
}

fn minutes(v: f64) -> String {
    let m = v.max(0.0).round() as i64;
    format!("{:02}:{:02}", m / 60 % 24, m % 60)
}

fn date(on: jiff::civil::Date, ui: &mut Ui) -> SharedString {
    let month = ui.tr(&format!("mod-health.ui.month.{}", on.month()));
    let (d, y) = (on.day().to_string(), on.year().to_string());
    let k = if on.year() == super::today().year() { "mod-health.ui.date" } else { "mod-health.ui.date.year" };
    ui.trf(k, &[("d", &d), ("month", &month), ("year", &y)])
}

fn date_of(iso: &str, ui: &mut Ui) -> SharedString {
    day(iso).map_or_else(|| "".into(), |on| date(on, ui))
}

fn ago(ms: f64, ui: &mut Ui) -> SharedString {
    if ms <= 0.0 {
        return "".into();
    }
    let min = ((now_ms() - ms) / 60_000.0).floor().max(0.0) as i64;
    match min {
        0 => return ui.tr("mod-health.ui.age.now"),
        ..60 => return ui.trf("mod-health.ui.age.min", &[("n", &min.to_string())]),
        60..720 => return ui.trf("mod-health.ui.age.h", &[("n", &(min / 60).to_string())]),
        _ => {}
    }
    let on = super::day_of(ms / 1000.0);
    let time = hhmm(ms);
    match (super::today() - on).get_days() {
        0 => ui.trf("mod-health.ui.age.today", &[("time", &time)]),
        1 => ui.trf("mod-health.ui.age.yesterday", &[("time", &time)]),
        _ => date(on, ui),
    }
}

/// A figure's own document; a running heart rate comes from the watch itself.
fn metric(id: &str, d: &Value, live: &Value) -> Value {
    if id == "hr" && live.on("live.on") {
        return match live.text("live.state") {
            "on" => {
                json!({ "v": live.num("live.hr"), "live": true, "zone": live.num("live.zone"), "at_ms": live.num("live.at_ms") })
            }
            _ => Value::Null,
        };
    }
    d.at(&format!("metrics.{id}")).cloned().unwrap_or_default()
}

fn value(id: &str, m: &Value, ui: &mut Ui) -> SharedString {
    if m.get("v").is_none_or(Value::is_null) {
        return "—".into();
    }
    match id {
        "sleep_duration" => {
            let v = m.num("v") as i64;
            format!("{}:{:02}", v / 60, v % 60).into()
        }
        "steps" => group(m.num("v")).into(),
        "vo2max" | "respiration" => format!("{:.1}", m.num("v")).into(),
        "training_status" => ui.tr(&format!("mod-health.ui.training.{}", m.text("v"))),
        "last_activity" => ui.tr(&format!("mod-health.ui.kind.{}", m.text("v"))),
        _ => num(m.num("v")).into(),
    }
}

fn unit(id: &str, ui: &mut Ui) -> SharedString {
    let unit = match id {
        "hr" | "resting_hr" => "bpm",
        "hrv" => "ms",
        "spo2" => "pct",
        "respiration" => "brpm",
        "sleep_duration" => "h",
        "vo2max" => "vo2",
        _ => return "".into(),
    };
    ui.tr(&format!("mod-health.ui.unit.{unit}"))
}

fn zone(n: f64, ui: &mut Ui) -> SharedString {
    if n > 0.0 {
        ui.trf("mod-health.ui.zone", &[("n", &format!("{n:.0}"))])
    } else {
        ui.tr("mod-health.ui.zone.rest")
    }
}

/// What a figure means.
fn word(id: &str, m: &Value, ui: &mut Ui) -> SharedString {
    let band = m.text("band");
    match id {
        "stress" if !band.is_empty() => ui.tr(&format!("mod-health.band.stress.{band}")),
        "body_battery" if !band.is_empty() => ui.tr(&format!("mod-health.band.battery.{band}")),
        "sleep_score" if !band.is_empty() => ui.tr(&format!("mod-health.band.sleep.{band}")),
        "hrv" if m.has("status") => ui.tr(&format!("mod-health.hrv.{}", m.text("status"))),
        "hr" if m.has("zone") => zone(m.num("zone"), ui),
        "steps" if m.num("goal") > 0.0 => {
            let pct = format!("{:.0}", 100.0 * m.num("v") / m.num("goal"));
            ui.trf("mod-health.ui.of_goal", &[("pct", &pct)])
        }
        "last_activity" if m.num("distance_m") > 0.0 => {
            let km = format!("{:.1}", m.num("distance_m") / 1000.0);
            ui.trf("mod-health.ui.km", &[("km", &km)])
        }
        _ => "".into(),
    }
}

fn share(id: &str, m: &Value) -> Option<f32> {
    let v = m.maybe("v")?;
    let part = match id {
        "body_battery" | "stress" | "sleep_score" => v / 100.0,
        "steps" if m.num("goal") > 0.0 => v / m.num("goal"),
        "hr" if m.has("zone") => (m.num("zone") / 5.0).max(0.08),
        "sleep_duration" => v / 540.0,
        _ => return None,
    };
    Some(part.clamp(0.0, 1.0) as f32)
}

/// Pairs of a minute and a value over a day, or plain values, as an even row of samples.
fn samples(list: &[Value], most: f32) -> Vec<Option<f32>> {
    if most <= 0.0 || !list.first().is_some_and(Value::is_array) {
        return list.iter().map(|v| v.as_f64().map(|v| v as f32)).collect();
    }
    let n = 96;
    let mut out = vec![None; n];
    for pair in list.iter().filter_map(Value::as_array) {
        let of = |i: usize| pair.get(i).and_then(Value::as_f64);
        if let (Some(x), Some(v)) = (of(0), of(1)) {
            out[((x as f32 / most * n as f32) as usize).min(n - 1)] = Some(v as f32);
        }
    }
    // A sample every quarter of an hour or half an hour: what lies between two near ones is on their line.
    let known: Vec<usize> = (0..n).filter(|i| out[*i].is_some()).collect();
    for pair in known.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b - a <= 8 {
            let (from, to) = (out[a].unwrap_or(0.0), out[b].unwrap_or(0.0));
            for (i, slot) in out.iter_mut().enumerate().take(b).skip(a + 1) {
                *slot = Some(from + (to - from) * (i - a) as f32 / (b - a) as f32);
            }
        }
    }
    out
}

fn range(values: &[Option<f32>]) -> (f32, f32) {
    let known = || values.iter().flatten().copied();
    let (low, high) = (known().fold(f32::MAX, f32::min), known().fold(f32::MIN, f32::max));
    if low > high {
        return (0.0, 1.0);
    }
    let pad = ((high - low) * 0.08).max(0.5);
    (low - pad, high + pad)
}

fn line(values: Vec<Option<f32>>, height: f32, ink: Hsla) -> impl IntoElement {
    let range = range(&values);
    kit::spark(values, range, height, ink)
}

fn series(id: &str, d: &Value) -> Vec<Option<f32>> {
    match id {
        "hr" | "stress" | "body_battery" | "steps" => samples(d.list(&format!("today.{id}")), 1440.0),
        "sleep_duration" => samples(d.list("trends.sleep_hours"), 0.0),
        "sleep_score" | "resting_hr" | "hrv" | "vo2max" => samples(d.list(&format!("trends.{id}")), 0.0),
        _ => Vec::new(),
    }
}

/// A figure with its name, its trace and a word.
fn figure(id: &str, d: &Value, live: &Value, width: f32, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let m = metric(id, d, live);
    let has = m.get("v").is_some_and(|v| !v.is_null());
    let (label, shown, unit) = (ui.tr(&format!("mod-health.metric.{id}")), value(id, &m, ui), unit(id, ui));
    let words = match () {
        _ if !has => ui.tr("mod-health.ui.no_data"),
        _ if m.on("stale") => {
            let age = ago(m.num("at_ms"), ui);
            ui.trf("mod-health.ui.from", &[("age", &age)])
        }
        _ => word(id, &m, ui),
    };
    let ink = hue(id, l);
    let trace = series(id, d);
    let words = if words.is_empty() { SharedString::from(" ") } else { words };
    let size = if matches!(id, "training_status" | "last_activity") { l.title } else { l.display };
    kit::col()
        .w(px(width))
        .flex_none()
        .gap(px(2.0))
        .when(m.on("stale"), |el| el.opacity(crate::ink::faded(0.6)))
        .child(
            kit::row()
                .gap(px(l.xs))
                .child(icon(symbol(id), l.label + 2.0, ink, true, l))
                .child(kit::text(label, l.caption, l.dim)),
        )
        .child(
            kit::row()
                .items_end()
                .gap(px(3.0))
                .child(kit::text(shown, size, l.fg).font_weight(l.bold()))
                .when(has && !unit.is_empty(), |el| {
                    el.child(kit::text(unit, l.caption, l.dim).pb(px(3.0)).flex_none())
                }),
        )
        .child(match share(id, &m) {
            _ if trace.iter().flatten().count() > 1 => {
                div().w_full().child(line(trace, 22.0, ink)).into_any_element()
            }
            Some(v) => kit::meter(v, width, 3.0, ink, l).into_any_element(),
            None => div().h(px(3.0)).into_any_element(),
        })
        .child(kit::text(words, l.caption, l.dim))
        .into_any_element()
}

fn glance(ui: &mut Ui) -> Option<Glance> {
    let l = ui.l;
    let d = own("health", ui);
    let live = own("health.live", ui);
    let hide = live.on("privacy.hidden");
    let mut g = Glance::new("monitor_heart", "", open("health"), ui);
    let ids: Vec<String> = d.list("glance").iter().take(3).filter_map(Value::as_str).map(str::to_owned).collect();
    let name = ui.tr("mod-health.ui.name");
    g.a11y = name.clone();
    if !d.on("available") || ids.is_empty() {
        g.dim = !d.on("available");
        return Some(g);
    }
    let mut row = kit::row().gap(px(l.sm));
    let mut said = vec![name.to_string()];
    for id in &ids {
        let m = metric(id, &d, &live);
        let text = if hide { DOTS.into() } else { value(id, &m, ui) };
        said.push(if hide {
            let name = ui.tr(&format!("mod-health.metric.{id}"));
            ui.trf("mod-health.ui.a11y.hidden", &[("name", &name)]).to_string()
        } else {
            format!("{} {text} {}", ui.tr(&format!("mod-health.metric.{id}")), unit(id, ui))
        });
        row = row.child(
            kit::row()
                .gap(px(3.0))
                .when(m.on("stale"), |el| el.opacity(crate::ink::faded(0.6)))
                .child(icon(symbol(id), l.icon - 2.0, hue(id, l), true, l))
                .child(kit::text(text, l.body, l.c("bar.fg", l.fg))),
        );
    }
    if d.on("demo") {
        // Invented figures are marked wherever they show.
        said.push(ui.tr("mod-health.ui.demo").to_string());
        row = row.child(div().size(px(5.0)).rounded(px(1.0)).border_1().border_color(l.dim));
    }
    g.lead = Some(row.into_any_element());
    g.a11y = said.join(", ").into();
    Some(g)
}

fn mode(live: &Value) -> &'static str {
    match () {
        _ if live.on("breath.active") => "breath",
        _ if live.on("brk.due") => "break",
        _ if live.on("brief.due") => "brief",
        _ if live.on("walk.due") => "walk",
        _ if live.on("winddown.due") => "winddown",
        _ => "live",
    }
}

/// Where a guided breath is: the phase, its seconds left, the round, and how full the disc is.
struct Breath {
    phase: usize,
    left: f64,
    round: i64,
    done: bool,
    fill: f32,
}

fn breath(b: &Value, now: f64) -> Breath {
    let phases: Vec<f64> = match b.list("phases") {
        [] => vec![5.0, 0.0, 6.0, 0.0],
        list => list.iter().filter_map(Value::as_f64).collect(),
    };
    let rounds = b.maybe("rounds").unwrap_or(6.0) as i64;
    let cycle: f64 = phases.iter().sum();
    let t = ((now - b.num("started_ms")) / 1000.0).max(0.0);
    let round = if cycle > 0.0 { (t / cycle) as i64 } else { rounds };
    if round >= rounds {
        return Breath { phase: 3, left: 0.0, round: rounds, done: true, fill: 0.0 };
    }
    let mut x = t - round as f64 * cycle;
    for (i, len) in phases.iter().copied().enumerate() {
        if len > 0.0 && x < len {
            let e = (0.5 - 0.5 * (std::f64::consts::PI * x / len).cos()) as f32;
            let fill = [e, 1.0, 1.0 - e, 0.0][i.min(3)];
            return Breath { phase: i, left: (len - x).ceil(), round: round + 1, done: false, fill };
        }
        x -= len;
    }
    Breath { phase: 0, left: 0.0, round: round + 1, done: false, fill: 0.0 }
}

fn phase(b: &Breath, ui: &mut Ui) -> SharedString {
    if b.done {
        ui.tr("mod-health.ui.breath.done")
    } else {
        ui.tr(&format!("mod-health.ui.breath.phase.{}", b.phase))
    }
}

fn face(f: &mut Face, ui: &mut Ui) {
    let live = own("health.live", ui);
    let hide = live.on("privacy.hidden");
    let min = |k: &str| live.int(k).to_string();
    (f.icon, f.text) = match mode(&live) {
        "breath" => {
            let b = breath(&live["breath"], now_ms());
            ui.tick = Some(((b.left - 1.0).max(0.0) * 1000.0) as u64 + 120);
            ("self_improvement".into(), phase(&b, ui))
        }
        "break" => {
            let k = format!("mod-health.ui.face.break.{}", or(&live, "brk.signal", "stress"));
            ("self_improvement".into(), ui.trf(&k, &[("minutes", &min("brk.minutes"))]))
        }
        "brief" if live.has("brief.sleep.score") && !hide => {
            ("wb_twilight".into(), ui.trf("mod-health.ui.face.brief", &[("score", &min("brief.sleep.score"))]))
        }
        "brief" => ("wb_twilight".into(), ui.tr("mod-health.ui.face.brief.plain")),
        "walk" => {
            let steps = if hide { DOTS.into() } else { group(live.num("walk.steps")) };
            ("directions_walk".into(), ui.trf("mod-health.ui.face.walk", &[("steps", &steps)]))
        }
        "winddown" => {
            ("bedtime".into(), ui.trf("mod-health.ui.face.winddown", &[("lead", &min("winddown.lead_min"))]))
        }
        _ => {
            let text = match or(&live, "live.state", "off") {
                "on" if hide => DOTS.into(),
                "on" => min("live.hr").into(),
                "off" => f.text.clone(),
                state => ui.tr(&format!("mod-health.ui.live.state.{state}")),
            };
            ("favorite".into(), text)
        }
    };
}

fn tile(ui: &mut Ui) -> Option<Tile> {
    let live = own("health.live", ui);
    let on = live.on("live.on");
    let line = match or(&live, "live.state", "off") {
        "on" if live.on("privacy.hidden") => DOTS.into(),
        "on" => ui.trf("mod-health.ui.tile.bpm", &[("n", &live.int("live.hr").to_string())]),
        state => ui.tr(&format!("mod-health.ui.live.state.{state}")),
    };
    Some(Tile {
        id: "health",
        icon: "favorite".into(),
        label: ui.tr("mod-health.action.live"),
        line,
        on,
        press: go("health", "health.live", json!({ "on": !on })),
        page: open("health"),
    })
}

fn peek(ui: &mut Ui) -> Vec<SharedString> {
    let d = own("health", ui);
    let live = own("health.live", ui);
    if live.on("privacy.hidden") {
        return vec![ui.tr("mod-health.ui.hidden")];
    }
    let mut out = Vec::new();
    for id in d.list("card").iter().filter_map(Value::as_str) {
        let m = metric(id, &d, &live);
        let (name, v) = (ui.tr(&format!("mod-health.metric.{id}")), value(id, &m, ui));
        let word = word(id, &m, ui);
        out.push(if word.is_empty() { format!("{name} {v}") } else { format!("{name} {v} · {word}") }.into());
    }
    let age = ago(d.num("source.synced_ms"), ui);
    let synced = ui.trf("mod-health.ui.synced", &[("age", &age)]);
    out.push(if d.on("demo") { format!("{} · {synced}", ui.tr("mod-health.ui.demo")).into() } else { synced });
    out
}

/// A sentence the daemon found worth saying, with its values in the user's words.
fn sentence(n: &Value, ui: &mut Ui) -> SharedString {
    let key = n.text("k").to_owned();
    let mut values: Vec<(String, String)> = Vec::new();
    for (name, v) in n.get("a").and_then(Value::as_object).into_iter().flatten() {
        let text = match (name.as_str(), v) {
            ("band", Value::String(b)) => {
                let kind = ["battery", "stress"].into_iter().find(|k| key.contains(k)).unwrap_or("sleep");
                ui.tr(&format!("mod-health.band.{kind}.{b}")).to_string()
            }
            ("weekday", v) => ui.tr(&format!("mod-health.ui.weekday.{v}")).to_string(),
            ("what", Value::String(w)) => ui.tr(&format!("mod-health.ui.what.{w}")).to_string(),
            ("steps", v) => group(v.as_f64().unwrap_or(0.0)),
            (_, Value::String(s)) => s.clone(),
            (_, v) => v.as_f64().map(num).unwrap_or_default(),
        };
        values.push((name.clone(), text));
    }
    let values: Vec<(&str, &str)> = values.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    ui.trf(&key, &values)
}

fn notes(list: &[Value], ink: Hsla, ui: &mut Ui) -> el::Div {
    let l = ui.l;
    let mut el = kit::col().w_full().gap(px(l.xs));
    for n in list {
        let text = sentence(n, ui);
        el = el.child(
            kit::row()
                .w_full()
                .items_start()
                .gap(px(l.sm))
                .child(div().mt(px(6.0)).size(px(6.0)).flex_none().rounded(px(3.0)).bg(ink))
                .child(kit::para(text, l.label, l.fg, 4).flex_1()),
        );
    }
    el
}

fn head(name: &str, aside: impl Into<SharedString>, ui: &mut Ui) -> el::Div {
    let l = ui.l;
    let heading = super::head(&k(name), ui);
    kit::row().w_full().child(heading.flex_1()).child(kit::text(aside, l.caption, l.dim).flex_none())
}

fn live_row(live: &Value, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let st = or(live, "live.state", "off");
    let on = st == "on";
    let hide = live.on("privacy.hidden");
    let words = match st {
        "on" => {
            let zone = zone(live.num("live.zone"), ui);
            format!("{} · {zone}", ui.tr("mod-health.ui.unit.bpm")).into()
        }
        "pending" => ui.tr(or(live, "live.reason", "mod-health.source.pending")),
        st => ui.tr(&format!("mod-health.ui.live.state.{st}")),
    };
    let figure = match (on, hide) {
        (true, true) => DOTS.to_owned(),
        (true, _) => live.int("live.hr").to_string(),
        _ => "—".into(),
    };
    let beats = samples(live.list("live.beats"), 0.0);
    let ink = data(4, l);
    let label = ui.tr("mod-health.action.live");
    let turned = live.on("live.on");
    let p = ui.m.on("health-live", turned);
    kit::row()
        .w_full()
        .gap(px(l.sm))
        .child(icon("favorite", l.icon + 4.0, if on { ink } else { l.dim }, on, l))
        .child(kit::text(figure, l.title, l.fg).font_weight(l.bold()).flex_none())
        .child(kit::para(words, l.caption, l.dim, 2).flex_1())
        .when(on && !hide && beats.len() > 1, |el| el.child(div().w(px(110.0)).child(line(beats, 24.0, ink))))
        .child(
            kit::toggle("health-live", turned, p, false, label, l)
                .on_click(move |_, _, cx| ask("health", "health.live", json!({ "on": !turned }), cx)),
        )
        .into_any_element()
}

#[derive(Default)]
struct Panel {
    seen: Option<String>,
    tab: usize,
    picked: String,
    garmin: bool,
    forget: bool,
    /// What an ask or an export answered.
    said: SharedString,
}

const TABS: [(&str, &str); 5] = [
    ("today", "mod-health.ui.tab.today"),
    ("sleep", "mod-health.ui.tab.sleep"),
    ("training", "mod-health.ui.tab.training"),
    ("trends", "mod-health.ui.tab.trends"),
    ("week", "mod-health.ui.tab.week"),
];

const KEYS: [&str; 4] = [
    "mod-health.garmin.no_key",
    "mod-health.garmin.key_rejected",
    "mod-health.garmin.keyring",
    "mod-health.garmin.no_secret_tool",
];

fn panel(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("health", ui);
    let live = own("health.live", ui);
    let at = state::<Panel>("health-panel", ui);
    let asked = format!("{}/{}", live.text("view.tab"), live.text("view.activity"));
    if at.read(ui.cx).seen.as_deref() != Some(&asked) {
        let tab = TABS.iter().position(|t| t.0 == live.text("view.tab"));
        let activity = live.text("view.activity").to_owned();
        at.update(ui.cx, |p, _| {
            p.seen = Some(asked);
            p.tab = tab.unwrap_or(p.tab);
            if !activity.is_empty() {
                p.picked = activity;
            }
        });
    }
    let (tab, garmin) = {
        let p = at.read(ui.cx);
        (p.tab, p.garmin)
    };
    let ok = d.on("available");
    let hide = live.on("privacy.hidden");
    let of_garmin = d.text("source.id") == "garmin";
    let needs =
        ok && of_garmin && (d.text("source.garmin.key") == "missing" || KEYS.contains(&d.text("source.reason")));
    let failed = d.text("source.state") == "error";
    let error = |ui: &mut Ui| {
        let why = ui.tr(or(&d, "source.reason", "mod-health.ui.state.unknown"));
        ui.trf("mod-health.ui.state.error", &[("reason", &why)])
    };

    let mut top = title("mod-health.ui.name", ui);
    if d.on("demo") {
        let text = ui.tr("mod-health.ui.demo");
        top = top.child(
            div()
                .px(px(l.sm))
                .rounded(px(l.r_sm))
                .border_1()
                .border_color(l.dim)
                .child(kit::text(text, l.caption, l.dim)),
        );
    }
    if ok && of_garmin {
        let on = put(&at, |p: &mut Panel| p.garmin = !p.garmin);
        top = top.child(key("health-key", "key", "mod-health.ui.garmin.title", on, ui));
    }
    top = top.child(key(
        "health-sync",
        "sync",
        "mod-health.action.refresh",
        go("health", "health.refresh", json!({})),
        ui,
    ));
    let (name, label) = if hide {
        ("visibility", "mod-health.ui.show_figures")
    } else {
        ("visibility_off", "mod-health.action.privacy")
    };
    top = top.child(key("health-hide", name, label, go("health", "health.privacy", json!({ "on": !hide })), ui));
    let status = match d.text("source.state") {
        _ if !ok => ui.tr("mod-health.ui.state.off"),
        "error" => error(ui),
        "loading" => ui.tr("mod-health.ui.state.loading"),
        _ => {
            let age = ago(d.num("source.synced_ms"), ui);
            ui.trf("mod-health.ui.synced", &[("age", &age)])
        }
    };
    let mut line = vec![status];
    if d.int("history.days") > 0 {
        let from = date_of(d.text("history.from"), ui);
        line.push(ui.trf("mod-health.ui.history", &[("n", &d.int("history.days").to_string()), ("from", &from)]));
    }
    if d.int("history.backfill_left") > 0 {
        line.push(ui.trf("mod-health.ui.backfill", &[("n", &d.int("history.backfill_left").to_string())]));
    }
    let mut el = kit::col().w_full().gap(px(l.md)).child(top).child(kit::para(
        line.join(" · "),
        l.caption,
        if failed { l.error } else { l.dim },
        3,
    ));
    if live.on("privacy.auto") && live.at("privacy.sharing_known").and_then(Value::as_bool) == Some(false) && !hide
    {
        let text = ui.tr("mod-health.ui.sharing_unknown");
        el = el.child(note(text, ui));
    }
    if ok && d.on("demo") && !garmin {
        let on = put(&at, |p: &mut Panel| p.garmin = true);
        el =
            el.child(kit::row().child(button("health-garmin", "watch", "mod-health.ui.garmin.use", false, on, ui)));
    }
    if garmin || needs {
        el = el.child(connect(&d, &at, ui));
    }
    let pick = at.clone();
    el = el.child(tabs("health", tab, &TABS, move |i, cx| put(&pick, move |p: &mut Panel| p.tab = i)(cx), ui));
    let blank = match () {
        _ if !ok => Some(ui.tr("mod-health.ui.state.off")),
        _ if hide && live.text("privacy.reason") == "sharing" => Some(ui.tr("mod-health.ui.hidden.sharing")),
        _ if hide => Some(ui.tr("mod-health.ui.hidden")),
        _ if tab == 0 && !d.has("today.date") => Some(match d.text("source.state") {
            "loading" => ui.tr("mod-health.ui.state.loading"),
            _ if needs => ui.tr("mod-health.ui.garmin.first"),
            "error" => error(ui),
            _ => ui.tr("mod-health.ui.no_today"),
        }),
        _ => None,
    };
    if let Some(text) = blank {
        el = el.child(note(text, ui));
        if ok && hide {
            let on = go("health", "health.privacy", json!({ "on": false }));
            el = el.child(kit::row().child(button("health-show", "", "mod-health.ui.show_figures", false, on, ui)));
        } else if failed && !needs {
            let on = go("health", "health.refresh", json!({}));
            el = el.child(kit::row().child(button("health-retry", "", "mod-health.ui.retry", false, on, ui)));
        }
        return el.into_any_element();
    }
    el.child(match tab {
        1 => sleep(&d, &live, ui),
        2 => training(&d, &at, ui),
        3 => trends(&d, ui),
        4 => week(&d, &at, ui),
        _ => today(&d, &live, ui),
    })
    .into_any_element()
}

/// The key of Garmin Connect, which the daemon keeps in the keyring.
fn connect(d: &Value, at: &el::Entity<Panel>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let set = d.text("source.garmin.key") == "set" && d.text("source.reason") != "mod-health.garmin.key_rejected";
    let steps = ui.tr("mod-health.ui.garmin.steps");
    let wip = ui.tr("mod-health.ui.garmin.wip");
    let mut el = kit::block(l).w_full().gap(px(l.sm)).child(
        kit::row()
            .w_full()
            .child(super::head("mod-health.ui.garmin.title", ui).flex_1())
            .child(kit::text(wip, l.caption, l.dim)),
    );
    if set {
        let text = ui.tr("mod-health.ui.garmin.key_set");
        el = el.child(note(text, ui)).child(
            kit::row()
                .gap(px(l.sm))
                .child(button(
                    "garmin-test",
                    "",
                    "mod-health.ui.garmin.test",
                    false,
                    go("health", "health.garmin.test", json!({})),
                    ui,
                ))
                .child(button(
                    "garmin-forget",
                    "",
                    "mod-health.ui.garmin.forget",
                    false,
                    go("health", "health.garmin.forget_key", json!({})),
                    ui,
                )),
        );
    } else {
        el = el.child(note(steps, ui));
    }
    let input = field(
        "garmin-key",
        "mod-health.ui.garmin.placeholder",
        |text, cx| ask("health", "health.garmin.key", json!({ "key": text }), cx),
        ui,
    );
    input.update(ui.cx, |f, _| f.secret = true);
    let text = ui.tr("mod-health.ui.garmin.unverified");
    let close = put(at, |p: &mut Panel| p.garmin = false);
    el.child(input)
        .child(note(text, ui))
        .child(kit::row().child(button("garmin-close", "", "mod-health.ui.garmin.close", false, close, ui)))
        .into_any_element()
}

/// The day as a band: sleep, busy hours and activities, with stress and the battery above.
fn ribbon(d: &Value, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let t = d.at("today").cloned().unwrap_or_default();
    let part = |from: f64, to: f64, ink: Hsla| {
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(relative((from / 1440.0) as f32))
            .w(relative(((to - from) / 1440.0).max(0.003) as f32))
            .rounded(px(2.0))
            .bg(ink)
    };
    let mut band = div().relative().w_full().h(px(12.0)).rounded(px(l.r_sm.min(4.0))).bg(l.high).overflow_hidden();
    if let Some(wake) = t.maybe("wake_min") {
        band = band.child(part(0.0, wake, data(1, l)));
    }
    for pair in t.list("busy").iter().filter_map(Value::as_array) {
        let of = |i: usize| pair.get(i).and_then(Value::as_f64).unwrap_or(0.0);
        band = band.child(part(of(0), of(1), l.dim.opacity(0.6)));
    }
    let mut names =
        vec![("mod-health.ui.ribbon.sleep", data(1, l)), ("mod-health.ui.ribbon.busy", l.dim.opacity(0.6))];
    names.push(("mod-health.ui.ribbon.stress", data(3, l)));
    names.push(("mod-health.ui.ribbon.battery", data(2, l)));
    let now = {
        let t = jiff::Zoned::now();
        t.hour() as f32 * 60.0 + t.minute() as f32
    };
    let mut legend = kit::row().flex_wrap().gap(px(l.md));
    for (k, ink) in names {
        let name = ui.tr(k);
        legend = legend.child(
            kit::row()
                .gap(px(l.xs))
                .child(div().size(px(8.0)).rounded(px(2.0)).bg(ink))
                .child(kit::text(name, l.caption, l.dim)),
        );
    }
    kit::col()
        .w_full()
        .gap(px(l.xs))
        .child(
            div()
                .relative()
                .w_full()
                .h(px(44.0))
                .child(div().absolute().inset_0().child(kit::spark(
                    samples(t.list("stress"), 1440.0),
                    (0.0, 100.0),
                    44.0,
                    data(3, l),
                )))
                .child(div().absolute().inset_0().child(kit::spark(
                    samples(t.list("body_battery"), 1440.0),
                    (0.0, 100.0),
                    44.0,
                    data(2, l),
                )))
                .child(div().absolute().top_0().bottom_0().w(px(1.0)).left(relative(now / 1440.0)).bg(l.accent)),
        )
        .child(band)
        .child(
            kit::row()
                .w_full()
                .justify_between()
                .children(["0", "6", "12", "18", "24"].map(|h| kit::text(h, l.caption, l.dim))),
        )
        .child(legend)
        .into_any_element()
}

fn today(d: &Value, live: &Value, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let mut grid = kit::row().w_full().items_start().flex_wrap().gap(px(l.lg));
    for id in d.list("card").iter().filter_map(Value::as_str) {
        grid = grid.child(figure(id, d, live, 150.0, ui));
    }
    let mut el = kit::col().w_full().gap(px(l.lg)).child(ribbon(d, ui)).child(grid);
    let list = d.list("today.notes");
    if !list.is_empty() {
        el = el.child(kit::col().w_full().gap(px(l.xs)).child(head("ui.notes.today", "", ui)).child(notes(
            list,
            data(2, l),
            ui,
        )));
    }
    let hours = live.list("live.hours");
    let aside = if live.text("live.why") == "hours" && hours.len() == 2 {
        let of = |i: usize| minutes(hours[i].as_f64().unwrap_or(0.0));
        ui.trf("mod-health.ui.live.hours", &[("from", &of(0)), ("to", &of(1))])
    } else {
        "".into()
    };
    el.child(kit::col().w_full().gap(px(l.xs)).child(head("action.live", aside, ui)).child(live_row(live, ui)))
        .into_any_element()
}

/// Bars for days or nights: a value over each, its name under it.
fn days(values: &[(Option<f64>, SharedString, SharedString)], most: f64, ink: Hsla, l: &Look) -> AnyElement {
    let mut row = kit::row().w_full().items_end().gap(px(l.sm));
    for (v, over, under) in values {
        let h = v.map_or(2.0, |v| (v / most * 56.0).max(3.0)) as f32;
        row = row.child(
            kit::col()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(2.0))
                .child(kit::text(over.clone(), l.caption, l.fg))
                .child(div().w_full().h(px(h)).rounded(px(3.0)).bg(if v.is_some() { ink } else { l.line }))
                .child(kit::text(under.clone(), l.caption, l.dim)),
        );
    }
    row.into_any_element()
}

fn sleep(d: &Value, live: &Value, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let mut el = kit::col().w_full().gap(px(l.lg));
    let Some(s) = d.at("sleep").filter(|s| !s.is_null()) else {
        let text = ui.tr("mod-health.ui.no_sleep");
        return note(text, ui);
    };
    let time = long(s.num("asleep_min"), ui);
    let line_ = ui.trf(
        "mod-health.ui.sleep.line",
        &[("time", &time), ("from", &hhmm(s.num("start_ms"))), ("to", &hhmm(s.num("end_ms")))],
    );
    let band = ui.tr(&format!("mod-health.band.sleep.{}", or(s, "band", "fair")));
    let ink = data(1, l);
    el = el.child(
        kit::row()
            .gap(px(l.md))
            .child(kit::text(s.int("score").to_string(), l.display * 1.4, l.fg).font_weight(l.bold()).flex_none())
            .child(
                kit::col()
                    .flex_1()
                    .min_w_0()
                    .child(kit::text(band, l.title, ink).font_weight(l.medium()))
                    .child(kit::text(line_, l.label, l.dim)),
            ),
    );
    // The night on four lanes.
    let kinds = ["awake", "rem", "light", "deep"];
    let color = |k: &str| match k {
        "awake" => data(3, l),
        "rem" => data(2, l),
        "light" => ink.opacity(0.6),
        _ => ink,
    };
    let stages = s.list("stages");
    let of = |v: &Value, i: usize| v.get(i).and_then(Value::as_f64).unwrap_or(0.0);
    let all = stages.last().map_or(1.0, |v| of(v, 2)).max(1.0);
    let mut lanes = kit::col().w_full().gap(px(3.0));
    for kind in kinds {
        let name = ui.tr(&format!("mod-health.ui.stage.{kind}"));
        let mut lane = div().relative().flex_1().h(px(14.0)).rounded(px(3.0)).bg(l.high.opacity(0.5));
        for part in stages.iter().filter(|v| v.get(0).and_then(Value::as_str) == Some(kind)) {
            let (a, b) = (of(part, 1), of(part, 2));
            lane = lane.child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(relative((a / all) as f32))
                    .w(relative(((b - a) / all).max(0.003) as f32))
                    .rounded(px(2.0))
                    .bg(color(kind)),
            );
        }
        lanes = lanes.child(
            kit::row()
                .w_full()
                .gap(px(l.sm))
                .child(kit::text(name, l.caption, l.dim).w(px(56.0)).flex_none())
                .child(lane),
        );
    }
    el = el.child(lanes);
    let total: f64 = kinds.iter().map(|k| s.num(&format!("totals.{k}"))).sum::<f64>().max(1.0);
    let mut row = kit::row().w_full().gap(px(l.md));
    for kind in ["deep", "light", "rem", "awake"] {
        let min = s.num(&format!("totals.{kind}"));
        let (name, time) = (ui.tr(&format!("mod-health.ui.stage.{kind}")), long(min, ui));
        row = row.child(
            kit::col()
                .flex_1()
                .min_w_0()
                .child(
                    kit::row()
                        .gap(px(l.xs))
                        .child(div().size(px(8.0)).rounded(px(2.0)).bg(color(kind)))
                        .child(kit::text(name, l.caption, l.dim)),
                )
                .child(kit::text(time, l.body, l.fg).font_weight(l.medium()))
                .child(kit::text(format!("{:.0} %", 100.0 * min / total), l.caption, l.dim)),
        );
    }
    el = el.child(row);
    let nights = s.list("week");
    if !nights.is_empty() {
        let last = super::today().weekday().to_monday_zero_offset() as i64;
        let n = nights.len() as i64;
        let bars: Vec<_> = nights
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let on = (last + 7 - (n - 1 - i as i64)).rem_euclid(7) + 1;
                let name = ui.tr(&format!("clock.weekday.{on}"));
                (v.as_f64(), v.as_f64().map_or("—".into(), |v| num(v).into()), name)
            })
            .collect();
        el = el.child(
            kit::col()
                .w_full()
                .gap(px(l.xs))
                .child(head("ui.sleep.week", "", ui))
                .child(days(&bars, 100.0, ink, l)),
        );
    }
    let mut row = kit::row().w_full().items_start().gap(px(l.lg));
    for id in ["resting_hr", "spo2", "respiration"] {
        row = row.child(figure(id, d, live, 150.0, ui));
    }
    el = el.child(row);
    if let Some(h) = d.at("hrv").filter(|h| !h.is_null()) {
        let status = ui.tr(&format!("mod-health.hrv.{}", or(h, "status", "balanced")));
        let words = ui.trf(
            "mod-health.ui.hrv.line",
            &[("week", &num(h.num("week"))), ("low", &num(h.num("low"))), ("high", &num(h.num("high")))],
        );
        el = el.child(
            kit::col()
                .w_full()
                .gap(px(l.xs))
                .child(head("metric.hrv", status, ui))
                .child(
                    kit::row()
                        .gap(px(l.sm))
                        .child(kit::text(num(h.num("last")), l.display, l.fg).font_weight(l.bold()).flex_none())
                        .child(kit::para(words, l.caption, l.dim, 2).flex_1()),
                )
                .child(line(samples(h.list("series"), 0.0), 40.0, ink)),
        );
    }
    let list = s.list("notes");
    if !list.is_empty() {
        el = el.child(
            kit::col().w_full().gap(px(l.xs)).child(head("ui.notes.night", "", ui)).child(notes(list, ink, ui)),
        );
    }
    el.into_any_element()
}

/// A run's route, each stretch in the colour of its heart-rate zone.
fn route(a: &Value, zones: &[f64], l: &Look) -> AnyElement {
    let of = |v: &Value, i: usize| v.get(i).and_then(Value::as_f64).unwrap_or(0.0) as f32;
    let points: Vec<(f32, f32)> = a.list("route").iter().map(|p| (of(p, 0), of(p, 1))).collect();
    let hr: Vec<f64> = a.list("hr").iter().filter_map(Value::as_f64).collect();
    let inks: Vec<Hsla> = (0..points.len())
        .map(|i| {
            let bpm = hr.get(i * hr.len() / points.len().max(1)).copied().unwrap_or(0.0);
            zone_ink(zones.iter().take(5).filter(|z| bpm >= **z).count(), l)
        })
        .collect();
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let side = b.size.width.min(b.size.height);
            let origin = b.origin + point((b.size.width - side) / 2.0, (b.size.height - side) / 2.0);
            let at = |p: (f32, f32)| origin + point(side * p.0, side * p.1);
            for i in 1..points.len() {
                let mut path = el::PathBuilder::stroke(px(3.0));
                path.move_to(at(points[i - 1]));
                path.line_to(at(points[i]));
                if let Ok(path) = path.build() {
                    window.paint_path(path, inks[i]);
                }
            }
        },
    )
    .size(px(170.0))
    .into_any_element()
}

fn zone_ink(z: usize, l: &Look) -> Hsla {
    match z {
        0 => l.dim,
        5 => l.error,
        z => data(z, l),
    }
}

fn training(d: &Value, at: &el::Entity<Panel>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let mut el = kit::col().w_full().gap(px(l.lg));
    if let Some(t) = d.at("training").filter(|t| !t.is_null()) {
        let vo2 = t.maybe("vo2max").map_or("—".into(), |v| format!("{v:.1}"));
        let delta = match t.maybe("vo2max_delta") {
            Some(v) => {
                let k = if v > 0.0 {
                    "up"
                } else if v < 0.0 {
                    "down"
                } else {
                    "same"
                };
                ui.trf(&format!("mod-health.ui.vo2.{k}"), &[("d", &format!("{:.1}", v.abs()))])
            }
            None => "".into(),
        };
        let status = if t.has("status") {
            ui.tr(&format!("mod-health.ui.training.{}", t.text("status")))
        } else {
            "—".into()
        };
        let rest = match t.maybe("recovery_until_ms").filter(|v| *v > now_ms()) {
            Some(ms) => {
                let on = super::day_of(ms / 1000.0);
                let mut when = hhmm(ms);
                if on != super::today() {
                    when = format!("{} {when}", super::weekday(&on.to_string(), ui));
                }
                ui.trf("mod-health.ui.recovery", &[("when", &when)])
            }
            None => ui.tr("mod-health.ui.recovered"),
        };
        let trace = samples(t.list("vo2_series"), 0.0);
        el = el.child(
            kit::row()
                .w_full()
                .items_start()
                .gap(px(l.lg))
                .child(
                    kit::col()
                        .flex_1()
                        .min_w_0()
                        .child(head("metric.vo2max", "", ui))
                        .child(kit::text(vo2, l.display, l.fg).font_weight(l.bold()))
                        .child(kit::text(delta, l.caption, l.dim))
                        .child(line(trace, 28.0, data(2, l))),
                )
                .child(
                    kit::col()
                        .flex_1()
                        .min_w_0()
                        .child(head("metric.training_status", "", ui))
                        .child(kit::text(status, l.title, l.fg).font_weight(l.bold()))
                        .child(kit::text(rest, l.caption, l.dim)),
                ),
        );
    }
    let list = d.list("activities");
    el = el.child(head("ui.activities", if list.is_empty() { String::new() } else { list.len().to_string() }, ui));
    if list.is_empty() {
        let text = ui.tr("mod-health.ui.no_activities");
        return el.child(note(text, ui)).into_any_element();
    }
    let picked = at.read(ui.cx).picked.clone();
    let shown = list.iter().position(|a| a.text("id") == picked).unwrap_or(0);
    let units = ["km", "pace", "bpm"].map(|u| ui.tr(&format!("mod-health.ui.unit.{u}")));
    let km = |m: f64| if m >= 10_000.0 { format!("{:.1}", m / 1000.0) } else { format!("{:.2}", m / 1000.0) };
    let mut rows = kit::col().w_full().gap(px(2.0));
    for (i, a) in list.iter().enumerate() {
        let kind = ui.tr(&format!("mod-health.ui.kind.{}", or(a, "kind", "other")));
        let when = date(super::day_of(a.num("start_ms") / 1000.0), ui);
        let mut parts = Vec::new();
        if a.num("distance_m") > 0.0 {
            parts.push(format!("{} {}", km(a.num("distance_m")), units[0]));
        }
        parts.push(clock(a.num("duration_s")));
        if a.text("kind") == "run" && a.num("pace_s") > 0.0 {
            parts.push(format!("{} {}", clock(a.num("pace_s")), units[1]));
        }
        if a.num("avg_hr") > 0.0 {
            parts.push(format!("{} {}", a.int("avg_hr"), units[2]));
        }
        let glyph = match a.text("kind") {
            "run" => "directions_run",
            "ride" => "directions_bike",
            _ => "directions_walk",
        };
        let id = a.text("id").to_owned();
        let pick = {
            let id = id.clone();
            put(at, move |p: &mut Panel| p.picked = id.clone())
        };
        rows = rows.child(
            kit::press(
                SharedString::from(id),
                if i == shown { l.high } else { l.high.opacity(0.0) },
                l.high,
                l.highest,
                l,
            )
            .role(el::Role::Button)
            .aria_label(SharedString::from(format!("{kind} {when}")))
            .w_full()
            .h(px(32.0))
            .px(px(l.sm))
            .gap(px(l.sm))
            .rounded(px(l.r_sm))
            .child(icon(glyph, l.icon, if i == shown { l.accent } else { l.dim }, false, l))
            .child(kit::text(format!("{kind}  {when}"), l.label, l.fg).flex_1())
            .child(kit::text(parts.join("  ·  "), l.caption, l.dim).flex_none())
            .on_click(move |_, _, cx| pick(cx)),
        );
    }
    el = el.child(rows);
    let a = &list[shown];
    let kind = ui.tr(&format!("mod-health.ui.kind.{}", or(a, "kind", "other")));
    let when = date(super::day_of(a.num("start_ms") / 1000.0), ui);
    let effect = ui.trf("mod-health.ui.effect", &[("v", &format!("{:.1}", a.num("effect")))]);
    el = el.child(
        kit::row()
            .w_full()
            .child(kit::heading(format!("{kind} · {when} {}", hhmm(a.num("start_ms"))), l).flex_1())
            .child(kit::text(effect, l.caption, l.dim).flex_none()),
    );
    let mut row = kit::row().w_full().items_start().gap(px(l.md));
    let cells = [
        ("distance", km(a.num("distance_m")), units[0].clone()),
        ("time", clock(a.num("duration_s")), "".into()),
        ("pace", if a.num("pace_s") > 0.0 { clock(a.num("pace_s")) } else { "—".into() }, units[1].clone()),
        ("hr", format!("{} / {}", a.int("avg_hr"), a.int("max_hr")), units[2].clone()),
        ("kcal", a.int("calories").to_string(), "".into()),
    ];
    for (name, v, unit) in cells {
        let name = ui.tr(&format!("mod-health.ui.f.{name}"));
        row = row.child(
            kit::col()
                .flex_1()
                .min_w_0()
                .child(kit::text(name, l.caption, l.dim))
                .child(kit::text(v, l.title, l.fg).font_weight(l.bold()))
                .child(kit::text(unit, l.caption, l.dim)),
        );
    }
    el = el.child(row);
    let zones: Vec<f64> = d.list("zones").iter().filter_map(Value::as_f64).collect();
    if a.list("route").is_empty() {
        let text = ui.tr("mod-health.ui.route.kept");
        el = el.child(note(text, ui));
    } else {
        let splits: Vec<(f64, f64)> = a
            .list("splits")
            .iter()
            .map(|s| {
                (s.get(0).and_then(Value::as_f64).unwrap_or(0.0), s.get(1).and_then(Value::as_f64).unwrap_or(0.0))
            })
            .collect();
        let fast = splits.iter().map(|s| s.0).fold(f64::MAX, f64::min);
        let mut table = kit::col().flex_1().min_w_0().gap(px(2.0)).child(head("ui.splits", units[1].clone(), ui));
        for (i, (pace, bpm)) in splits.iter().enumerate().take(14) {
            let share = (fast / pace.max(1.0)) as f32;
            let ink = zone_ink(zones.iter().take(5).filter(|z| bpm >= *z).count(), l);
            table = table.child(
                kit::row()
                    .w_full()
                    .gap(px(l.sm))
                    .child(kit::text((i + 1).to_string(), l.caption, l.dim).w(px(18.0)).flex_none())
                    .child(
                        div()
                            .flex_1()
                            .child(div().h(px(8.0)).w(relative(share)).rounded(px(2.0)).bg(ink.opacity(0.8))),
                    )
                    .child(kit::text(clock(*pace), l.caption, l.fg).flex_none()),
            );
        }
        el = el.child(kit::row().w_full().items_start().gap(px(l.lg)).child(route(a, &zones, l)).child(table));
    }
    if !a.list("hr").is_empty() {
        let aside = ui.trf(
            "mod-health.ui.avg_max",
            &[("avg", &a.int("avg_hr").to_string()), ("max", &a.int("max_hr").to_string())],
        );
        let mut legend = kit::row().flex_wrap().gap(px(l.md));
        for (i, from) in zones.iter().take(5).enumerate() {
            let text = ui.trf("mod-health.ui.zone.range", &[("n", &(i + 1).to_string()), ("from", &num(*from))]);
            legend = legend.child(
                kit::row()
                    .gap(px(l.xs))
                    .child(div().size(px(8.0)).rounded(px(2.0)).bg(zone_ink(i + 1, l)))
                    .child(kit::text(text, l.caption, l.dim)),
            );
        }
        el = el.child(
            kit::col()
                .w_full()
                .gap(px(l.xs))
                .child(head("ui.hr_along", aside, ui))
                .child(line(samples(a.list("hr"), 0.0), 48.0, data(4, l)))
                .child(legend),
        );
    }
    el.into_any_element()
}

fn shown(id: &str, v: Option<f64>) -> String {
    match (id, v) {
        (_, None) => "—".into(),
        ("steps", Some(v)) => group(v),
        ("sleep_hours" | "vo2max", Some(v)) => format!("{v:.1}"),
        (_, Some(v)) => num((v * 10.0).round() / 10.0),
    }
}

fn trends(d: &Value, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let t = d.at("trends").cloned().unwrap_or_default();
    let aside = format!("{} – {}", date_of(t.text("from"), ui), date_of(t.text("to"), ui));
    let mut grid = kit::row().w_full().flex_wrap().items_start().gap(px(l.lg));
    let now = ui.tr("mod-health.ui.today");
    for (id, hue) in [
        ("sleep_score", 1),
        ("sleep_hours", 1),
        ("resting_hr", 4),
        ("hrv", 1),
        ("stress", 3),
        ("body_battery", 2),
        ("steps", 2),
        ("vo2max", 2),
    ] {
        let list = t.list(id);
        let known = || list.iter().filter_map(Value::as_f64);
        let (low, high) = (known().reduce(f64::min), known().reduce(f64::max));
        let name = ui.tr(&format!("mod-health.ui.trend.{id}"));
        let span = ui.trf("mod-health.ui.trends.range", &[("low", &shown(id, low)), ("high", &shown(id, high))]);
        grid = grid.child(
            kit::col()
                .w(px(240.0))
                .gap(px(2.0))
                .child(kit::text(name, l.caption, l.dim))
                .child(kit::text(shown(id, known().next_back()), l.title, l.fg).font_weight(l.bold()))
                .child(line(samples(list, 0.0), 36.0, data(hue, l)))
                .child(
                    kit::row()
                        .w_full()
                        .child(kit::text(span, l.caption, l.dim).flex_1())
                        .child(kit::text(now.clone(), l.caption, l.dim).flex_none()),
                ),
        );
    }
    kit::col().w_full().gap(px(l.md)).child(head("ui.trends.title", aside, ui)).child(grid).into_any_element()
}

/// Sends an action and keeps what it answered under the tab.
fn told(
    at: &el::Entity<Panel>,
    action: &'static str,
    args: Value,
    say: fn(&Value, &mut el::App) -> SharedString,
) -> Do {
    let at = at.downgrade();
    std::rc::Rc::new(move |cx| {
        let at = at.clone();
        store::act_then(
            action,
            args.clone(),
            move |reply, cx| {
                let text = match reply {
                    Ok(v) => say(&v, cx),
                    Err(f) => crate::ui::refusal(&f, "mod-health.error.args", cx),
                };
                let _ = at.update(cx, |p, cx| {
                    p.said = text;
                    cx.notify();
                });
            },
            cx,
        );
    })
}

fn week(d: &Value, at: &el::Entity<Panel>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let w = d.at("week").cloned().unwrap_or_default();
    let aside = format!("{} – {}", date_of(w.text("from"), ui), date_of(w.text("to"), ui));
    let (now, before) = (ui.tr("mod-health.ui.week.now"), ui.tr("mod-health.ui.week.before"));
    let cell = |text: SharedString, ink: Hsla, w: f32| kit::text(text, l.label, ink).w(px(w)).flex_none();
    let mut table = kit::col().w_full().child(
        kit::row()
            .w_full()
            .child(div().flex_1())
            .child(kit::text(now, l.caption, l.dim).w(px(96.0)).flex_none())
            .child(kit::text(before, l.caption, l.dim).w(px(80.0)).flex_none())
            .child(div().w(px(120.0))),
    );
    for r in w.list("rows") {
        let id = r.text("id");
        let name = ui.tr(&format!("mod-health.ui.what.{id}"));
        let verdict = match r.text("verdict") {
            v @ ("better" | "worse") => v,
            _ => "same",
        };
        let ink = match verdict {
            "better" => l.success,
            "worse" => l.warning,
            _ => l.dim,
        };
        let arrow = match verdict {
            "same" => "=",
            _ if r.num("now") > r.num("before") => "↑",
            _ => "↓",
        };
        let word = ui.tr(&format!("mod-health.ui.week.{verdict}"));
        table = table.child(
            kit::row()
                .w_full()
                .h(px(28.0))
                .border_b_1()
                .border_color(l.line.opacity(0.4))
                .child(kit::text(name, l.label, l.fg).flex_1())
                .child(
                    cell(format!("{} {}", shown(id, r.maybe("now")), r.text("unit")).into(), l.fg, 96.0)
                        .font_weight(l.bold()),
                )
                .child(cell(shown(id, r.maybe("before")).into(), l.dim, 80.0))
                .child(cell(format!("{arrow} {word}").into(), ink, 120.0)),
        );
    }
    let mut el = kit::col()
        .w_full()
        .gap(px(l.lg))
        .child(kit::col().w_full().gap(px(l.xs)).child(head("ui.week.title", aside, ui)).child(table));
    if w.has("km") {
        let k = if w.int("runs") == 1 { "mod-health.ui.week.runs.one" } else { "mod-health.ui.week.runs" };
        let text = ui.trf(
            k,
            &[("n", &w.int("runs").to_string()), ("km", &num(w.num("km"))), ("before", &num(w.num("km_before")))],
        );
        el = el.child(note(text, ui));
    }
    let stress: Vec<_> = w
        .list("stress_by_weekday")
        .iter()
        .enumerate()
        .map(|(i, v)| {
            (
                v.as_f64(),
                v.as_f64().map_or("—".into(), |v| num(v).into()),
                ui.tr(&format!("clock.weekday.{}", i + 1)),
            )
        })
        .collect();
    let nights: Vec<_> = w
        .list("sleep")
        .iter()
        .map(|n| {
            let v = n.maybe("score");
            (v, v.map_or("—".into(), |v| num(v).into()), super::weekday(n.text("date"), ui))
        })
        .collect();
    el = el.child(
        kit::row()
            .w_full()
            .items_start()
            .gap(px(l.lg))
            .child(kit::col().flex_1().min_w_0().gap(px(l.xs)).child(head("ui.week.stress", "", ui)).child(days(
                &stress,
                100.0,
                data(3, l),
                l,
            )))
            .child(kit::col().flex_1().min_w_0().gap(px(l.xs)).child(head("ui.week.nights", "", ui)).child(days(
                &nights,
                100.0,
                data(1, l),
                l,
            ))),
    );
    if !w.list("notes").is_empty() {
        el = el.child(notes(w.list("notes"), data(3, l), ui));
    }
    let p = d.at("patterns").cloned().unwrap_or_default();
    let aside = ui.trf("mod-health.ui.patterns.days", &[("n", &p.int("days").to_string())]);
    let mut part = kit::col().w_full().gap(px(l.sm)).child(head("ui.patterns", aside, ui));
    if p.text("state") == "few_days" {
        let text = ui.trf(
            "mod-health.ui.patterns.few",
            &[("need", &p.int("need").to_string()), ("observed", &p.int("observed").to_string())],
        );
        part = part.child(note(text, ui));
    } else {
        for it in p.list("items") {
            let text = sentence(it, ui);
            let n = ui.trf(
                "mod-health.ui.patterns.n",
                &[("na", &it.int("a.na").to_string()), ("nb", &it.int("a.nb").to_string())],
            );
            part = part.child(
                kit::col().w_full().child(kit::para(text, l.label, l.fg, 4)).child(kit::text(n, l.caption, l.dim)),
            );
        }
        let text = ui.tr("mod-health.ui.patterns.caveat");
        part = part.child(note(text, ui));
    }
    el = el.child(part);
    let this = at.clone();
    let input = field(
        "health-ask",
        "mod-health.ui.ask.placeholder",
        move |text, cx| {
            told(&this, "health.ask", json!({ "text": text }), |_, cx| store::tr("mod-health.ui.ask.sent", cx))(cx)
        },
        ui,
    );
    el = el.child(kit::col().w_full().gap(px(l.xs)).child(head("action.ask", "", ui)).child(input));
    let kept = ui.trf("mod-health.ui.history.short", &[("n", &d.int("history.days").to_string())]);
    let save = |format: &str| {
        told(at, "health.export", json!({ "format": format }), |v, cx| {
            let path =
                [v.text("data.path"), v.text("path")].into_iter().find(|p| !p.is_empty()).unwrap_or("").to_owned();
            store::trf("mod-health.ui.export.saved", &[("path", &path)], cx)
        })
    };
    let (csv, js) = (save("csv"), save("json"));
    let (forget, said) = {
        let p = at.read(ui.cx);
        (p.forget, p.said.clone())
    };
    let ask_ = put(at, |p: &mut Panel| p.forget = true);
    el = el.child(head("ui.data", kept, ui)).child(
        kit::row()
            .gap(px(l.sm))
            .child(button("health-csv", "", "mod-health.ui.export.csv", false, csv, ui))
            .child(button("health-json", "", "mod-health.ui.export.json", false, js, ui))
            .child(button("health-forget", "", "mod-health.ui.forget", false, ask_, ui)),
    );
    if forget {
        let question = ui.trf("mod-health.ui.forget.confirm", &[("n", &d.int("history.days").to_string())]);
        let (yes, no) = (ui.tr("mod-health.ui.forget.yes"), ui.tr("mod-health.ui.cancel"));
        let close = put(at, |p: &mut Panel| p.forget = false);
        let (all, done) = (go("health", "health.forget", json!({})), close.clone());
        let on: Do = std::rc::Rc::new(move |cx| {
            all(cx);
            done(cx);
        });
        el = el.child(sure("health-forget", question, yes, no, on, close, ui));
    }
    el.when(!said.is_empty(), |el| el.child(kit::para(said, l.caption, l.dim, 3))).into_any_element()
}

/// The disc of a guided breath. It moves while the breath runs, and only then.
fn orb(b: &Breath, side: f32, l: &Look) -> AnyElement {
    let ink = data(1, l);
    let s = side * (0.34 + 0.66 * b.fill);
    div()
        .size(px(side))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(side / 2.0))
        .border_1()
        .border_color(ink.opacity(0.45))
        .child(div().size(px(s)).rounded(px(s / 2.0)).bg(ink.opacity(0.28)).border_2().border_color(ink))
        .into_any_element()
}

fn expanded(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let live = own("health.live", ui);
    let hide = live.on("privacy.hidden");
    let mode = mode(&live);
    let timer = entry("timer", ui).text("state") == "enabled";
    let act = |action: &'static str, args: Value| go("health", action, args);
    let show = act("health.show", json!({ "tab": "today" }));
    let breathe = act("health.breath.start", json!({ "pattern": "even", "rounds": 6 }));
    let head = |text: SharedString| kit::text(text, l.title, l.fg).font_weight(l.bold());
    let mut el = kit::col().w_full().gap(px(l.md));
    let mut keys = kit::row().flex_wrap().gap(px(l.sm));
    match mode {
        "breath" => {
            let b = breath(&live["breath"], now_ms());
            // Reduced motion: the disc stands still and the words count.
            let still = l.t.text("motion.profile", "calm");
            let still = matches!(still, "none" | "reduced");
            ui.tick = Some(if still { 1002 - (now_ms() as u64 % 1000) } else { 33 });
            let b = if still { Breath { fill: 0.5, ..b } } else { b };
            let word = phase(&b, ui);
            let word = if b.left > 0.0 { format!("{word}  {:.0}", b.left) } else { word.to_string() };
            let round = ui.trf(
                "mod-health.ui.breath.round",
                &[("n", &b.round.to_string()), ("of", &live.int("breath.rounds").to_string())],
            );
            el = el
                .items_center()
                .child(orb(&b, 160.0, l))
                .child(kit::text(word, l.title, l.fg).font_weight(l.medium()))
                .child(kit::text(round, l.label, l.dim));
            keys = keys.child(button(
                "breath-stop",
                "",
                "mod-health.action.breath_stop",
                false,
                act("health.breath.stop", json!({})),
                ui,
            ));
        }
        "break" => {
            let title = ui.tr("mod-health.notice.break_stress.title");
            let v = if hide { DOTS.to_owned() } else { num(live.num("brk.value")) };
            let text = ui.trf(
                &format!("mod-health.ui.break.{}", or(&live, "brk.signal", "stress")),
                &[
                    ("minutes", &num(live.num("brk.minutes"))),
                    ("value", &v),
                    ("resting", &num(live.num("brk.resting"))),
                ],
            );
            el = el.child(head(title)).child(kit::para(text, l.body, l.fg, 4));
            if let Some(at) = live.maybe("brk.next_free_ms") {
                let text = ui.trf("mod-health.ui.break.next_free", &[("time", &hhmm(at))]);
                el = el.child(note(text, ui));
            }
            keys = keys.child(button(
                "brk-breathe",
                "",
                "mod-health.notice.break_stress.breathe",
                true,
                breathe.clone(),
                ui,
            ));
            if timer {
                keys = keys.child(button(
                    "brk-pause",
                    "",
                    "mod-health.notice.break_stress.pause",
                    false,
                    act("health.break.pause", json!({})),
                    ui,
                ));
            }
            keys = keys
                .child(button(
                    "brk-later",
                    "",
                    "mod-health.notice.break_stress.later",
                    false,
                    act("health.break.snooze", json!({ "minutes": 60 })),
                    ui,
                ))
                .child(button(
                    "brk-off",
                    "",
                    "mod-health.notice.break_stress.off",
                    false,
                    act("health.break.off", json!({})),
                    ui,
                ));
        }
        "brief" => {
            let title = ui.tr("mod-health.ui.brief.title");
            el = el.child(head(title));
            let b = live["brief"].clone();
            let mut lines: Vec<(&str, SharedString)> = Vec::new();
            if b.has("sleep.score") {
                let (band, time) = (
                    ui.tr(&format!("mod-health.band.sleep.{}", b.text("sleep.band"))),
                    long(b.num("sleep.asleep_min"), ui),
                );
                let score = num(b.num("sleep.score"));
                lines.push((
                    "bedtime",
                    ui.trf("mod-health.ui.brief.sleep", &[("score", &score), ("band", &band), ("time", &time)]),
                ));
            }
            if b.has("hrv.last") {
                let status = ui.tr(&format!("mod-health.hrv.{}", b.text("hrv.status")));
                lines.push((
                    "monitor_heart",
                    ui.trf("mod-health.ui.brief.hrv", &[("v", &num(b.num("hrv.last"))), ("status", &status)]),
                ));
            }
            if b.has("battery.v") {
                let band = ui.tr(&format!("mod-health.band.battery.{}", b.text("battery.band")));
                lines.push((
                    "battery_charging_full",
                    ui.trf("mod-health.ui.brief.battery", &[("v", &num(b.num("battery.v"))), ("band", &band)]),
                ));
            }
            if hide {
                lines.iter_mut().for_each(|(_, text)| *text = DOTS.into());
            }
            if b.has("weather.temp") {
                let what = ui.tr(&format!("mod-weather.condition.{}", b.text("weather.code")));
                let unit = if b.text("weather.units") == "imperial" { "°F" } else { "°C" };
                let temp = format!("{:.0}", b.num("weather.temp"));
                lines.push((
                    "partly_cloudy_day",
                    ui.trf("mod-health.ui.brief.weather", &[("temp", &temp), ("unit", unit), ("what", &what)]),
                ));
            }
            if b.has("event.title") {
                let time = hhmm(b.num("event.start_ms"));
                lines.push((
                    "event",
                    ui.trf("mod-health.ui.brief.event", &[("time", &time), ("title", b.text("event.title"))]),
                ));
            }
            for (name, text) in lines {
                el = el.child(
                    kit::row()
                        .w_full()
                        .gap(px(l.sm))
                        .child(icon(name, l.icon, l.dim, false, l))
                        .child(kit::para(text, l.body, l.fg, 2).flex_1()),
                );
            }
            if b.has("note.k") && !hide {
                el = el.child(notes(std::slice::from_ref(&b["note"]), data(1, l), ui));
            }
            keys = keys
                .child(button(
                    "brief-ok",
                    "",
                    "mod-health.ui.brief.dismiss",
                    true,
                    act("health.brief.dismiss", json!({})),
                    ui,
                ))
                .child(button("brief-open", "", "mod-health.ui.open", false, show, ui));
        }
        "walk" => {
            let title = ui.tr("mod-health.notice.walk.title");
            let steps = if hide { DOTS.to_owned() } else { group(live.num("walk.steps")) };
            let text = match live.maybe("walk.dry_until_min") {
                Some(until) => ui.trf("mod-health.ui.walk.dry", &[("until", &minutes(until)), ("steps", &steps)]),
                None => ui.trf("mod-health.ui.walk.plain", &[("steps", &steps)]),
            };
            el = el.child(head(title)).child(kit::para(text, l.body, l.fg, 4));
            if timer {
                keys = keys.child(button(
                    "walk-go",
                    "",
                    "mod-health.notice.walk.go",
                    true,
                    act("health.walk.go", json!({})),
                    ui,
                ));
            }
            keys = keys.child(button(
                "walk-no",
                "",
                "mod-health.notice.walk.dismiss",
                false,
                act("health.walk.dismiss", json!({})),
                ui,
            ));
        }
        "winddown" => {
            let title =
                ui.trf("mod-health.notice.winddown.title", &[("lead", &num(live.num("winddown.lead_min")))]);
            let text = ui.trf("mod-health.notice.winddown.body", &[("bedtime", live.text("winddown.bedtime"))]);
            el = el.child(head(title)).child(kit::para(text, l.body, l.fg, 4));
            if !live.on("winddown.warm_light") {
                keys = keys.child(button(
                    "wd-warm",
                    "",
                    "mod-health.notice.winddown.warm",
                    true,
                    act("health.winddown.warm", json!({})),
                    ui,
                ));
            }
            keys = keys.child(button(
                "wd-ok",
                "",
                "mod-health.notice.winddown.dismiss",
                false,
                act("health.winddown.dismiss", json!({})),
                ui,
            ));
        }
        _ => {
            keys = keys.child(button("live-open", "", "mod-health.ui.open", false, show, ui)).child(button(
                "live-breathe",
                "",
                "mod-health.action.breath",
                false,
                breathe,
                ui,
            ));
        }
    }
    let (from, to) = (live.num("breath.last.hr_from"), live.num("breath.last.hr_to"));
    if mode != "breath" && from > 0.0 && to > 0.0 && !hide {
        let text = ui.trf("mod-health.ui.breath.after", &[("from", &num(from)), ("to", &num(to))]);
        el = el.child(note(text, ui));
    }
    let row = live_row(&live, ui);
    let el = el.child(keys).child(kit::separator(l)).child(row);
    el.children(super::failed("health", ui)).into_any_element()
}

fn slot(slot: &str, about: &str, ui: &mut Ui) -> Option<AnyElement> {
    if !slot.ends_with("daymark")
        || hidden(ui)
        || setting_on("mods.health.daymarks", ui.output, ui.cx).as_bool() != Some(true)
    {
        return None;
    }
    let mark = own("health", ui).get("daymarks")?.get(about)?.clone();
    let ink = match mark.text("band") {
        "poor" => ui.l.warning,
        "fair" => data(1, ui.l).opacity(0.5),
        _ => data(1, ui.l),
    };
    Some(div().size(px(5.0)).rounded(px(2.5)).bg(ink).into_any_element())
}

fn desk(ui: &mut Ui) -> Option<AnyElement> {
    let l = ui.l;
    let d = own("health", ui);
    let live = own("health.live", ui);
    if !d.on("available") || live.on("privacy.hidden") {
        return None;
    }
    let mut status = match d.text("source.state") {
        "loading" => ui.tr("mod-health.ui.state.loading"),
        "error" => ui.tr("mod-health.ui.state.error.short"),
        _ => ago(d.num("source.synced_ms"), ui),
    };
    if d.on("demo") {
        status = format!("{} · {status}", ui.tr("mod-health.ui.demo")).into();
    }
    let ink = if d.text("source.state") == "error" { l.error } else { l.dim };
    let top = title("mod-health.ui.name", ui).child(kit::text(status, l.caption, ink).flex_none());
    let mut grid = kit::row().w_full().items_start().flex_wrap().gap(px(l.md));
    for id in d.list("card").iter().filter_map(Value::as_str) {
        grid = grid.child(figure(id, &d, &live, 124.0, ui));
    }
    let on = open("health");
    Some(
        kit::focusable(div().id("desk-health").cursor_pointer(), l)
            .w_full()
            .rounded(px(l.r_sm))
            .child(kit::col().w_full().gap(px(l.md)).child(top).child(grid))
            .on_click(move |_, _, cx| on(cx))
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use kurashi_client::json;

    #[test]
    fn a_breath_is_where_the_clock_says() {
        let b = json!({ "started_ms": 1000.0, "phases": [4, 0, 6, 0], "rounds": 2 });
        let at = |ms: f64| super::breath(&b, 1000.0 + ms);
        assert_eq!((at(0.0).phase, at(0.0).left, at(0.0).round), (0, 4.0, 1));
        assert_eq!((at(4000.0).phase, at(4000.0).fill), (2, 1.0));
        assert_eq!(at(10_500.0).round, 2);
        assert!(at(20_000.0).done);
    }

    #[test]
    fn a_day_is_drawn_over_its_hours() {
        let row = super::samples(&[json!([0, 1]), json!([30, 3]), json!([720, 9])], 1440.0);
        assert_eq!((row[0], row[1], row[2]), (Some(1.0), Some(2.0), Some(3.0)));
        assert_eq!((row[20], row[48]), (None, Some(9.0)));
    }
}
