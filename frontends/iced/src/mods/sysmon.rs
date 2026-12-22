//! What the machine is doing, and who does it (docs/ux/sysmon.md of the main shell).

use el::{
    AnyElement, Hsla, InteractiveElement, IntoElement, ParentElement, Role as A11y, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};
use kurashi_client::{Look as _, Value, json};

use super::{
    BASE, Do, Glance, Native, Tile, button, fact, gauge, go, key, note, open, or, own, put, settings, state, sure,
    tabs,
};
use crate::{
    icons::icon,
    island::Face,
    kit,
    ui::{Ui, app_icon, setting_on},
};

pub const MOD: Native = Native {
    id: "sysmon",
    width: 460.0,
    glance,
    panel: Some(panel),
    face,
    expanded: Some(expanded),
    desk: |_, ui| desk(ui),
    tile,
    peek,
    ..BASE
};

/// A stat as it is drawn: its share, its level and its figure.
struct Stat {
    share: Option<f32>,
    level: String,
    text: String,
}

fn pct(v: f64) -> String {
    format!("{v:.0}%")
}

fn stat(d: &Value, which: &str) -> Stat {
    let level = or(d, &format!("{which}.level"), "normal").to_owned();
    let of = |v: Option<f64>, most: f64, text: fn(f64) -> String| Stat {
        share: v.map(|v| (v / most) as f32),
        level,
        text: v.map_or("—".into(), text),
    };
    match which {
        "temp" => of(d.maybe("temp.c"), 100.0, |v| format!("{v:.0}°")),
        "load" => of(d.maybe("load1"), d.num("cpu.cores").max(1.0), |v| format!("{v:.1}")),
        "gpu" => {
            let gpu = gpu(d).filter(|g| g.text("state") == "awake").and_then(|g| g.maybe("util"));
            of(gpu, 100.0, pct)
        }
        _ => of(d.maybe(&format!("{which}.pct")), 100.0, pct),
    }
}

fn gpu(d: &Value) -> Option<&Value> {
    crate::ui::first(d.list("gpus"), "primary").or(d.list("gpus").first())
}

fn ink(level: &str, ui: &Ui) -> Hsla {
    match level {
        "critical" => ui.l.error,
        "activity" => ui.l.warning,
        _ => ui.l.accent,
    }
}

fn glyph(stat: &str) -> &'static str {
    match stat {
        "mem" => "memory_alt",
        "temp" => "device_thermostat",
        "load" => "speed",
        _ => "memory",
    }
}

fn verdict(d: &Value) -> &'static str {
    let level = |k: &str| d.text(&format!("{k}.level")).to_owned();
    match () {
        _ if !d.has("available") || d.on("loading") => "loading",
        _ if d.on("paused") => "paused",
        _ if !d.on("available") => "none",
        _ if d.at("trouble").is_some_and(|t| !t.is_null()) => "trouble",
        _ if ["cpu", "mem", "temp"].iter().any(|k| matches!(level(k).as_str(), "activity" | "critical")) => "busy",
        _ => "fine",
    }
}

/// How long, from seconds.
fn since(s: f64, ui: &mut Ui) -> SharedString {
    let s = s.max(0.0) as i64;
    match s {
        ..60 => ui.trf("sysmon.time.s", &[("n", &s.to_string())]),
        60..3600 => ui.trf("sysmon.time.m", &[("n", &(s / 60).to_string())]),
        _ => ui.trf("sysmon.time.hm", &[("h", &(s / 3600).to_string()), ("m", &(s % 3600 / 60).to_string())]),
    }
}

fn culprit(t: &Value) -> Option<String> {
    let c = t.at("culprit").filter(|c| !c.is_null())?;
    let (name, app) = (c.text("name"), c.text("app_name"));
    Some(if app.is_empty() || app == name { name.to_owned() } else { format!("{name} ({app})") })
}

fn trouble_line(t: &Value, ui: &mut Ui) -> SharedString {
    let kind = ui.tr(&format!("sysmon.face.kind.{}", t.text("kind")));
    let time = since(t.num("since"), ui);
    ui.trf("sysmon.verdict.trouble_line", &[("kind", &kind), ("time", &time)])
}

fn headline(d: &Value, ui: &mut Ui) -> SharedString {
    match verdict(d) {
        "loading" => ui.tr("sysmon.panel.loading"),
        "paused" if d.text("paused_by") == "settings" => ui.tr("sysmon.verdict.paused_settings"),
        "paused" => ui.tr("sysmon.verdict.paused"),
        "none" => ui.tr("sysmon.verdict.none"),
        "trouble" => trouble_line(&d.at("trouble").cloned().unwrap_or_default(), ui),
        "busy" => {
            let busiest = ["critical", "activity"]
                .iter()
                .find_map(|level| {
                    ["cpu", "mem", "temp"].into_iter().find(|k| d.text(&format!("{k}.level")) == *level)
                })
                .unwrap_or("cpu");
            let kind = ui.tr(&format!("sysmon.face.kind.{busiest}"));
            ui.trf("sysmon.verdict.busy_line", &[("kind", &kind), ("value", &stat(d, busiest).text)])
        }
        _ => ui.tr("sysmon.verdict.fine"),
    }
}

fn glance(ui: &mut Ui) -> Option<Glance> {
    let d = own("sysmon", ui);
    let l = ui.l;
    let look = or(&d, "glance", "rings").to_owned();
    let bar: Vec<String> = match d.list("bar") {
        [] => vec!["cpu".into(), "mem".into()],
        list => list.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
    };
    let mut lead = kit::row().gap(px(l.sm - 2.0));
    let mut words = Vec::new();
    for which in &bar {
        let s = stat(&d, which);
        let ink = ink(&s.level, ui);
        let mut cell = kit::row().gap(px(l.xs));
        cell = match look.as_str() {
            "rings" => cell.child(
                div()
                    .size(px(l.icon + 2.0))
                    .relative()
                    .child(kit::ring(s.share.unwrap_or(0.0).min(1.0), l.icon + 2.0, 2.5, ink, l))
                    .child(div().absolute().inset_0().flex().items_center().justify_center().child(icon(
                        if s.level == "critical" { "priority_high" } else { glyph(which) },
                        (l.icon + 2.0) * 0.56,
                        ink,
                        true,
                        l,
                    ))),
            ),
            "sparks" if which != "load" => {
                let values = d.list(&format!("{which}.history"));
                let values = values[values.len().saturating_sub(30)..]
                    .iter()
                    .map(|v| v.as_f64().map(|v| v as f32))
                    .collect();
                cell.child(div().w(px(30.0)).h(px(l.icon)).child(kit::spark(values, (0.0, 100.0), l.icon, ink)))
            }
            _ => cell.child(icon(glyph(which), l.icon - 2.0, ink, true, l)),
        };
        lead = lead.child(cell.child(kit::text(s.text.clone(), l.label, l.c("bar.fg", l.fg))));
        words.push(format!("{} {}", ui.tr(&format!("sysmon.panel.{which}")), s.text));
    }
    let mut g = Glance::new("", "", open("sysmon"), ui);
    if verdict(&d) == "none" {
        g.icon = "monitoring".into();
        g.a11y = ui.tr("sysmon.panel.unavailable");
        g.dim = true;
        return Some(g);
    }
    g.lead = Some(lead.into_any_element());
    g.a11y = words.join(", ").into();
    g.dim = d.on("paused");
    Some(g)
}

fn face(f: &mut Face, ui: &mut Ui) {
    let r = own("sysmon.trouble", ui);
    let Some(t) = r.at("trouble").filter(|t| !t.is_null()) else { return };
    let kind = ui.tr(&format!("sysmon.face.kind.{}", t.text("kind")));
    f.icon = "error".into();
    f.text =
        format!("{kind} {} · {}", figure(t), culprit(t).unwrap_or_else(|| ui.tr("sysmon.face.no_culprit").into()))
            .into();
}

fn figure(t: &Value) -> String {
    if t.text("kind") == "temp" { format!("{:.0}°", t.num("value")) } else { pct(t.num("value")) }
}

fn tile(ui: &mut Ui) -> Option<Tile> {
    let r = own("sysmon.trouble", ui);
    let on = setting_on("mods.sysmon.watch", ui.output, ui.cx).as_bool() == Some(true);
    let line = match r.at("trouble").filter(|t| !t.is_null()) {
        Some(t) => {
            let kind = ui.tr(&format!("sysmon.bar.{}", t.text("kind")));
            let name = t.text("culprit.name");
            ui.trf("sysmon.tile.trouble", &[("kind", &kind), ("value", &figure(t)), ("name", name)])
        }
        None if !r.on("available") => ui.tr(if on { "sysmon.tile.on" } else { "sysmon.tile.off" }),
        None => {
            let (cpu, mem) = (ui.tr("sysmon.bar.cpu"), ui.tr("sysmon.bar.mem"));
            format!("{cpu} {} · {mem} {}", pct(r.num("cpu")), pct(r.num("mem"))).into()
        }
    };
    Some(Tile {
        id: "sysmon",
        icon: "monitoring".into(),
        label: ui.tr("sysmon.tile.label"),
        line,
        on,
        press: go("sysmon", "sysmon.watch", json!({ "on": !on })),
        page: go("sysmon", "sysmon.show", json!({})),
    })
}

fn peek(ui: &mut Ui) -> Vec<SharedString> {
    let d = own("sysmon", ui);
    let mut out = vec![headline(&d, ui)];
    let cores: Vec<f64> = d.list("cpu.per_core").iter().filter_map(Value::as_f64).collect();
    if !cores.is_empty() {
        let most = cores.iter().copied().fold(0.0, f64::max);
        let avg = cores.iter().sum::<f64>() / cores.len() as f64;
        out.push(ui.trf("sysmon.bar.peek.cores", &[("max", &format!("{most:.0}")), ("avg", &format!("{avg:.0}"))]));
    }
    out
}

/// What an ask in the panel is about: an app or one of its processes.
#[derive(Clone)]
struct Ask {
    app: bool,
    id: Value,
    start: Value,
    name: String,
    n: i64,
    kill: bool,
}

#[derive(Default)]
struct Panel {
    chart: usize,
    open: String,
    ask: Option<Ask>,
}

impl Ask {
    fn send(&self) -> Do {
        let signal = if self.kill { "kill" } else { "term" };
        if self.app {
            return go("sysmon", "sysmon.app.end", json!({ "app": self.id, "signal": signal }));
        }
        let action = if self.kill { "sysmon.process.kill" } else { "sysmon.process.term" };
        go("sysmon", action, json!({ "pid": self.id, "start": self.start }))
    }

    fn draw(&self, at: &el::Entity<Panel>, ui: &mut Ui) -> AnyElement {
        let form = if self.app && self.n > 1 { "apps" } else { "panel" };
        let how = if self.kill { "force" } else { "end" };
        let k = format!("sysmon.{form}.confirm_{how}");
        let question = ui.trf(&k, &[("name", &self.name), ("n", &self.n.to_string())]);
        let yes = ui.tr(if self.kill { "sysmon.panel.force" } else { "sysmon.panel.end" });
        let no = ui.tr("sysmon.panel.cancel");
        let (send, close) = (self.send(), put(at, |p: &mut Panel| p.ask = None));
        let done = close.clone();
        let yes_do: Do = std::rc::Rc::new(move |cx| {
            send(cx);
            done(cx);
        });
        sure("sysmon-ask", question, yes, no, yes_do, close, ui).into_any_element()
    }
}

fn hero(d: &Value, ui: &mut Ui) -> el::Div {
    let l = ui.l;
    let v = verdict(d);
    let (name, ink) = match v {
        "trouble" => ("error", l.error),
        "busy" => ("warning", l.warning),
        "paused" => ("pause_circle", l.dim),
        "fine" => ("check", l.tertiary),
        _ => ("help", l.dim),
    };
    let detail = match v {
        "fine" => ui.tr("sysmon.verdict.fine_detail"),
        "busy" => {
            let procs = own("sysmon.procs", ui);
            match procs.list("apps").first() {
                Some(a) => {
                    ui.trf("sysmon.verdict.busy_detail", &[("name", a.text("name")), ("pct", &pct(a.num("cpu")))])
                }
                None => "".into(),
            }
        }
        "trouble" if d.at("trouble").and_then(culprit).is_none() => ui.tr("sysmon.verdict.trouble_none"),
        "paused" if d.text("paused_by") == "settings" => ui.tr("sysmon.panel.paused_settings"),
        "paused" => ui.tr("sysmon.panel.stale"),
        "none" => ui.tr("sysmon.panel.unavailable"),
        _ => "".into(),
    };
    let title = headline(d, ui);
    kit::row()
        .w_full()
        .gap(px(l.md))
        .child(
            div()
                .size(px(40.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(20.0_f32.min(l.r_full)))
                .bg(ink.opacity(0.18))
                .child(icon(name, 24.0, ink, true, l)),
        )
        .child(
            kit::col()
                .flex_1()
                .min_w_0()
                .child(kit::text(title, l.title, l.fg).font_weight(l.bold()))
                .when(!detail.is_empty(), |el| el.child(kit::para(detail, l.label, l.dim, 3))),
        )
}

/// Who makes the trouble, with the way to end it.
fn who(t: &Value, at: Option<&el::Entity<Panel>>, ui: &mut Ui) -> Option<AnyElement> {
    let l = ui.l;
    let name = culprit(t)?;
    let c = t.at("culprit")?;
    let n = c.int("n").max(1);
    let k = if n > 1 { "sysmon.hero.culprit_line" } else { "sysmon.hero.culprit_line_one" };
    let line = ui.trf(
        k,
        &[
            ("app", or(c, "app_name", c.text("name"))),
            ("n", &n.to_string()),
            ("cpu", &pct(c.num("cpu"))),
            ("mem", &pct(c.num("mem"))),
        ],
    );
    let mut el = kit::block(l).w_full().gap(px(l.sm)).child(
        kit::row().gap(px(l.sm)).child(app_icon(c.text("app_id"), &name, 32.0, l)).child(
            kit::col()
                .flex_1()
                .min_w_0()
                .child(kit::text(name.clone(), l.body, l.fg).font_weight(l.medium()))
                .child(kit::text(line, l.caption, l.dim)),
        ),
    );
    if !c.on("can_end") {
        if !c.text("end_reason").is_empty() {
            let why = ui.tr(c.text("end_reason"));
            el = el.child(note(why, ui));
        }
        return Some(el.into_any_element());
    }
    let at = at?;
    let ask = |kill: bool| {
        let ask = Ask { app: true, id: json!(c.text("app")), start: Value::Null, name: name.clone(), n, kill };
        put(at, move |p: &mut Panel| p.ask = Some(ask.clone()))
    };
    let label = ui.trf("sysmon.hero.end", &[("name", c.text("name"))]);
    let (end, kill) = (ask(false), ask(true));
    el = el.child(
        kit::row()
            .gap(px(l.sm))
            .child(kit::icon_label("culprit-end", "close", label, true, l).on_click(move |_, _, cx| end(cx)))
            .child(button("culprit-kill", "", "sysmon.panel.force", false, kill, ui)),
    );
    Some(el.into_any_element())
}

fn bytes(v: f64) -> String {
    const UNITS: [&str; 5] = ["B", "kB", "MB", "GB", "TB"];
    let (mut v, mut i) = (v, 0);
    while v >= 1000.0 && i < 4 {
        v /= 1024.0;
        i += 1;
    }
    if v < 10.0 && i > 1 { format!("{v:.1} {}", UNITS[i]) } else { format!("{v:.0} {}", UNITS[i]) }
}

fn rate(v: f64) -> String {
    format!("{}/s", bytes(v))
}

fn apps(at: &el::Entity<Panel>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("sysmon.procs", ui);
    let by_mem = d.text("sort") == "mem";
    let shown = at.read(ui.cx).open.clone();
    let total = ui.trf("sysmon.apps.total", &[("n", &d.int("total").to_string())]);
    let sorts = tabs(
        "sort",
        usize::from(by_mem),
        &[("cpu", "sysmon.panel.sort_cpu"), ("mem", "sysmon.panel.sort_mem")],
        |i, cx| super::ask("sysmon", "sysmon.sort", json!({ "by": if i == 1 { "mem" } else { "cpu" } }), cx),
        ui,
    );
    let heading = super::head("sysmon.apps.title", ui);
    let mut el = kit::col().w_full().gap(px(2.0)).child(
        kit::row()
            .w_full()
            .gap(px(l.sm))
            .child(heading)
            .child(kit::text(total, l.caption, l.dim).flex_1())
            .child(sorts),
    );
    if let Some(q) = d.at("ask").filter(|q| !q.is_null()) {
        let close = go("sysmon", "sysmon.app.ask", json!({ "app": "" }));
        let ok = ui.tr("sysmon.apps.ask_dismiss");
        let block = kit::block(l).w_full().gap(px(l.sm));
        el = el.child(if q.text("id").is_empty() {
            let text = ui.trf("sysmon.apps.ask_none", &[("query", q.text("query"))]);
            block
                .child(kit::para(text, l.label, l.fg, 3))
                .child(kit::button("ask-ok", ok, false, l).on_click(move |_, _, cx| close(cx)))
        } else if q.at("can_end").and_then(Value::as_bool) == Some(false) {
            let why = ui.tr(or(q, "end_reason", "sysmon.error.protected"));
            block
                .child(kit::text(q.text("name").to_owned(), l.body, l.fg))
                .child(kit::para(why, l.label, l.dim, 3))
                .child(kit::button("ask-ok", ok, false, l).on_click(move |_, _, cx| close(cx)))
        } else {
            let n = q.int("n").max(1);
            let k = if n > 1 { "sysmon.apps.confirm_end" } else { "sysmon.panel.confirm_end" };
            let question = ui.trf(k, &[("name", q.text("name")), ("n", &n.to_string())]);
            let mut args = json!({ "app": q.get("id"), "signal": "term" });
            if !q.text("program").is_empty() {
                args["program"] = json!(q.text("program"));
            }
            let (yes, no) = (ui.tr("sysmon.panel.end"), ui.tr("sysmon.panel.cancel"));
            sure("launcher-ask", question, yes, no, go("sysmon", "sysmon.app.end", args), close, ui)
        });
    }
    let list = d.list("apps");
    if list.is_empty() && !d.on("loading") {
        let text = ui.tr("sysmon.panel.no_procs");
        el = el.child(note(text, ui));
    }
    for a in list {
        let (id, name, n) = (a.text("id").to_owned(), a.text("name").to_owned(), a.int("n").max(1));
        let opened = shown == id;
        let share = if by_mem { a.num("mem") } else { a.num("cpu") } as f32 / 100.0;
        let words = if n > 1 { ui.trf("sysmon.apps.n", &[("n", &n.to_string())]) } else { "".into() };
        let toggle = {
            let id = id.clone();
            put(at, move |p: &mut Panel| {
                p.open = if p.open == id { String::new() } else { id.clone() };
                p.ask = None;
            })
        };
        el = el.child(
            kit::press(
                SharedString::from(format!("app-{id}")),
                if opened { l.high } else { l.high.opacity(0.0) },
                l.high,
                l.highest,
                l,
            )
            .role(A11y::Button)
            .aria_label(SharedString::from(format!("{name}, {}, {}", pct(a.num("cpu")), bytes(a.num("mem_bytes")))))
            .w_full()
            .gap(px(l.sm))
            .px(px(l.xs))
            .py(px(l.xs))
            .rounded(px(l.r_sm))
            .child(app_icon(a.text("icon"), &name, 24.0, l))
            .child(
                kit::col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.0))
                    .child(
                        kit::row()
                            .gap(px(l.sm))
                            .child(kit::text(name.clone(), l.label, l.fg))
                            .child(kit::text(words, l.caption, l.dim)),
                    )
                    .child(kit::meter(share.min(1.0), 220.0, 3.0, l.accent, l)),
            )
            .child(kit::text(pct(a.num("cpu")), l.label, if by_mem { l.dim } else { l.fg }).w(px(44.0)).flex_none())
            .child(
                kit::text(bytes(a.num("mem_bytes")), l.label, if by_mem { l.fg } else { l.dim })
                    .w(px(62.0))
                    .flex_none(),
            )
            .on_click(move |_, _, cx| toggle(cx)),
        );
        if !opened {
            continue;
        }
        let mut inside = kit::col().w_full().pl(px(32.0)).gap(px(l.xs));
        for m in a.list("members").iter().take(8) {
            let what = (m.get("pid").cloned().unwrap_or_default(), m.get("start").cloned().unwrap_or_default());
            let mut row = kit::row()
                .w_full()
                .gap(px(l.sm))
                .child(
                    kit::col()
                        .flex_1()
                        .min_w_0()
                        .child(kit::text(format!("{} · {}", m.text("name"), what.0), l.label, l.fg))
                        .child(kit::text(m.text("cmd").to_owned(), l.caption, l.dim)),
                )
                .child(kit::text(pct(m.num("cpu")), l.caption, l.dim).flex_none());
            if m.on("can_end") {
                let ask = Ask {
                    app: false,
                    id: what.0.clone(),
                    start: what.1,
                    name: m.text("name").into(),
                    n: 1,
                    kill: false,
                };
                let on = put(at, move |p: &mut Panel| p.ask = Some(ask.clone()));
                row = row.child(key(format!("end-{}", what.0), "close", "sysmon.panel.end", on, ui));
            }
            inside = inside.child(row);
        }
        if a.on("can_end") {
            let ask = |kill: bool| {
                let ask = Ask { app: true, id: json!(id), start: Value::Null, name: name.clone(), n, kill };
                put(at, move |p: &mut Panel| p.ask = Some(ask.clone()))
            };
            let (end, kill) = (ask(false), ask(true));
            let label = ui.trf("sysmon.apps.end", &[("name", &name)]);
            inside = inside.child(
                kit::row()
                    .gap(px(l.sm))
                    .child(kit::icon_label("app-end", "close", label, false, l).on_click(move |_, _, cx| end(cx)))
                    .child(button("app-kill", "", "sysmon.panel.force", false, kill, ui)),
            );
        } else if !a.text("end_reason").is_empty() {
            let why = ui.tr(a.text("end_reason"));
            inside = inside.child(note(why, ui));
        }
        el = el.child(inside);
    }
    el.into_any_element()
}

fn panel(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("sysmon", ui);
    let at = state::<Panel>("sysmon-panel", ui);
    let (chart, ask) = {
        let p = at.read(ui.cx);
        (p.chart, p.ask.clone())
    };
    let live = d.on("available") && !d.on("loading");
    let paused = d.on("paused");
    let mut top = hero(&d, ui);
    if d.text("paused_by") != "settings" {
        let (name, label) =
            if paused { ("play_arrow", "sysmon.panel.resume") } else { ("pause", "sysmon.panel.pause") };
        top = top.child(key(
            "sysmon-pause",
            name,
            label,
            go("sysmon", "sysmon.pause", json!({ "paused": !paused })),
            ui,
        ));
    }
    top = top.child(key(
        "sysmon-settings",
        "tune",
        "sysmon.panel.menu.settings",
        settings("mods.sysmon.interval"),
        ui,
    ));
    let mut el = kit::col().w_full().gap(px(l.md)).child(top);
    if let Some(t) = d.at("trouble").filter(|t| !t.is_null()) {
        el = el.children(who(t, Some(&at), ui));
    }
    if let Some(ask) = ask {
        el = el.child(ask.draw(&at, ui));
    }
    if !live {
        return el.into_any_element();
    }
    if !d.text("host").is_empty() {
        let text = ui.tr(&format!("sysmon.panel.host.{}", d.text("host")));
        el = el.child(note(text, ui));
    }
    let mut gauges = kit::row().w_full().items_start().gap(px(l.sm));
    let mut which = vec!["cpu", "mem", "temp"];
    if gpu(&d).is_some() {
        which.push("gpu");
    }
    for k in which {
        let s = stat(&d, k);
        let word: SharedString = match k {
            "cpu" => ui.trf("sysmon.panel.cores_n", &[("n", &d.int("cpu.cores").to_string())]),
            "mem" => format!("{} / {}", bytes(d.num("mem.used")), bytes(d.num("mem.total"))).into(),
            "temp" if d.has("temp") => d.text("temp.source").to_owned().into(),
            "temp" => ui.tr("sysmon.bar.no_sensor"),
            _ => {
                let g = gpu(&d).cloned().unwrap_or_default();
                match () {
                    _ if g.text("state") != "awake" => ui.tr("sysmon.panel.gpu_asleep_short"),
                    _ if g.has("vram") => {
                        format!("{} / {}", bytes(g.num("vram.used")), bytes(g.num("vram.total"))).into()
                    }
                    _ => or(&g, "vendor", g.text("id")).to_owned().into(),
                }
            }
        };
        let name = ui.tr(&format!("sysmon.panel.{k}"));
        let ink = ink(&s.level, ui);
        gauges = gauges.child(gauge(s.share, s.text, name, word, ink, 72.0, l));
    }
    el = el.child(gauges.when(paused, |el| el.opacity(crate::ink::faded(0.6))));
    if let Some(search) = d.at("temp_search").filter(|_| !d.has("temp")) {
        let join = |k: &str| search.list(k).iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
        let (wanted, found) = (join("wanted"), join("found"));
        let k = if found.is_empty() { "sysmon.panel.searched.none" } else { "sysmon.panel.searched" };
        let text =
            format!("{} {}", ui.tr("sysmon.panel.no_sensor"), ui.trf(k, &[("wanted", &wanted), ("found", &found)]));
        el = el.child(note(text.into(), ui));
    }
    el = el.child(apps(&at, ui));

    // One history at a time, on the scale it is judged by.
    let charts: &[(&str, &str)] =
        &[("cpu", "sysmon.panel.cpu"), ("mem", "sysmon.panel.mem"), ("temp", "sysmon.panel.temp")];
    let charts = &charts[..if d.has("temp") { 3 } else { 2 }];
    let which = charts[chart.min(charts.len() - 1)].0;
    let pick = at.clone();
    let names = tabs("chart", chart, charts, move |i, cx| put(&pick, move |p: &mut Panel| p.chart = i)(cx), ui);
    let history: Vec<f32> =
        d.list(&format!("{which}.history")).iter().filter_map(Value::as_f64).map(|v| v as f32).collect();
    let ink_now = ink(&stat(&d, which).level, ui);
    let top = history.iter().copied().fold(0.0, f32::max);
    let time = since(history.len() as f64 * d.num("interval_s").max(1.0), ui);
    let most = if which == "temp" { format!("{top:.0}°") } else { pct(top as f64) };
    let caption = ui.trf("sysmon.panel.history_caption", &[("time", &time), ("max", &most)]);
    el = el.child(
        kit::col()
            .w_full()
            .gap(px(l.xs))
            .child(names)
            .child(chart_of(history, &d, which, 64.0, ink_now, ui))
            .child(kit::text(caption, l.caption, l.dim)),
    );
    let cores = d.list("cpu.per_core");
    if which == "cpu" && (2..=64).contains(&cores.len()) {
        let mut row = kit::row().w_full().items_end().gap(px(2.0)).h(px(28.0));
        for c in cores {
            let v = c.as_f64().unwrap_or(0.0);
            let level = match v {
                v if v >= d.num("cpu.levels.critical") => "critical",
                v if v >= d.num("cpu.levels.activity") => "activity",
                _ => "normal",
            };
            let ink = ink(level, ui);
            row = row.child(div().flex_1().h(px((v as f32 * 0.28).max(2.0))).rounded(px(1.0)).bg(ink));
        }
        el = el.child(row);
    }
    el.child(facts(&d, ui)).children(foot(&d, ui)).into_any_element()
}

/// A history with the levels it is judged by as lines.
fn chart_of(values: Vec<f32>, d: &Value, which: &str, height: f32, ink: Hsla, ui: &Ui) -> AnyElement {
    let l = ui.l;
    let mut el = div().w_full().h(px(height)).relative().rounded(px(l.r_sm)).bg(l.low).overflow_hidden();
    for (k, ink) in [("activity", l.warning), ("critical", l.error)] {
        if let Some(v) = d.maybe(&format!("{which}.levels.{k}")) {
            let y = height * (1.0 - (v as f32 / 100.0).clamp(0.0, 1.0));
            el = el.child(div().absolute().left_0().right_0().top(px(y)).h(px(1.0)).bg(ink.opacity(0.4)));
        }
    }
    el.child(kit::spark(values.into_iter().map(Some).collect(), (0.0, 100.0), height, ink)).into_any_element()
}

fn facts(d: &Value, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let mut row = kit::row().w_full().items_stretch().flex_wrap().gap(px(l.sm));
    if let Some(load) = d.maybe("load1") {
        let word = ui.trf("sysmon.panel.load_of", &[("n", &d.int("cpu.cores").to_string())]);
        let name = ui.tr("sysmon.panel.load");
        let share = (load / d.num("cpu.cores").max(1.0)) as f32;
        row = row.child(fact("speed", name, format!("{load:.1}"), word, Some((share, l.secondary)), l));
    }
    if let Some(v) = d.maybe("pressure.memory.some") {
        let name = ui.tr("sysmon.panel.pressure_mem");
        let word = format!(
            "{} {} · IO {}",
            ui.tr("sysmon.bar.cpu"),
            pct(d.num("pressure.cpu.some")),
            pct(d.num("pressure.io.some"))
        );
        let ink = if v >= 10.0 { l.warning } else { l.secondary };
        row = row.child(fact("compress", name, pct(v), word, Some(((v / 100.0) as f32, ink)), l));
    }
    if d.num("mem.swap.total") > 0.0 {
        let name = ui.tr("sysmon.panel.swap");
        let mut word = ui.trf("sysmon.panel.of", &[("total", &bytes(d.num("mem.swap.total")))]).to_string();
        if let Some(r) = d.maybe("mem.zram.ratio") {
            word = format!("{word} · {}", ui.trf("sysmon.panel.zram", &[("r", &format!("{r:.1}"))]));
        }
        let share = (d.num("mem.swap.used") / d.num("mem.swap.total")) as f32;
        row =
            row.child(fact("swap_horiz", name, bytes(d.num("mem.swap.used")), word, Some((share, l.secondary)), l));
    }
    if d.has("disk") {
        let name = ui.tr("sysmon.panel.disk");
        let word = ui.trf("sysmon.panel.write", &[("r", &rate(d.num("disk.write_bps")))]);
        row = row.child(fact("hard_drive", name, rate(d.num("disk.read_bps")), word, None, l));
    }
    if d.has("net") {
        let name = ui.tr("sysmon.panel.net");
        let word = format!("↑ {}", rate(d.num("net.tx_bps")));
        row = row.child(fact("swap_vert", name, format!("↓ {}", rate(d.num("net.rx_bps"))), word, None, l));
    }
    if d.has("battery") {
        let name = ui.tr("sysmon.panel.battery");
        let mut word = ui.tr(&format!("sysmon.battery.state.{}", or(d, "battery.state", "unknown"))).to_string();
        if let Some(m) = d.maybe("battery.minutes_left") {
            let m = m as i64;
            let left = if m < 60 {
                ui.trf("sysmon.battery.left.m", &[("m", &m.to_string())])
            } else {
                ui.trf("sysmon.battery.left.hm", &[("h", &(m / 60).to_string()), ("m", &(m % 60).to_string())])
            };
            word = format!("{word} · {left}");
        }
        let v = d.maybe("battery.watts").map_or_else(|| pct(d.num("battery.percent")), |w| format!("{w:.1} W"));
        let share = d.maybe("battery.percent").map(|p| ((p / 100.0) as f32, l.secondary));
        row = row.child(fact("battery_5_bar", name, v, word, share, l));
    }
    row.into_any_element()
}

fn foot(d: &Value, ui: &mut Ui) -> Vec<AnyElement> {
    let mut out = Vec::new();
    let main = gpu(d).map(|g| g.text("id").to_owned());
    for g in d.list("gpus").iter().filter(|g| Some(g.text("id")) != main.as_deref()) {
        let state = match g.maybe("util") {
            _ if g.text("state") != "awake" => ui.tr("sysmon.panel.gpu_asleep"),
            Some(v) => pct(v).into(),
            None => ui.tr("sysmon.panel.gpu_no_util"),
        };
        let text = format!("{} {} · {state}", ui.tr("sysmon.panel.gpu"), g.text("id"));
        out.push(note(text.into(), ui));
    }
    if d.text("temp.kind") == "control" {
        let text = ui.tr("sysmon.panel.temp.control");
        out.push(note(text, ui));
    }
    let s = d.num("interval_s").to_string();
    let mut parts =
        vec![ui.trf(if d.on("light") { "sysmon.panel.footer_light" } else { "sysmon.panel.footer" }, &[("s", &s)])];
    if let Some(v) = d.maybe("cost.share") {
        let v = if v < 0.1 { "<0.1".to_owned() } else { format!("{v:.1}") };
        parts.push(ui.trf("sysmon.panel.cost", &[("pct", &v)]));
    }
    parts.push(ui.tr(if d.on("watching") { "sysmon.panel.watching" } else { "sysmon.panel.not_watching" }));
    out.push(note(parts.join(" · ").into(), ui));
    out
}

fn expanded(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let r = own("sysmon.trouble", ui);
    let d = own("sysmon", ui);
    let mut el = kit::col().w_full().gap(px(l.md));
    match r.at("trouble").filter(|t| !t.is_null()) {
        None => {
            let (title, detail) = (ui.tr("sysmon.verdict.over"), ui.tr("sysmon.verdict.over_detail"));
            el = el.child(kit::text(title, l.title, l.fg).font_weight(l.bold())).child(note(detail, ui));
        }
        Some(t) => {
            let title = trouble_line(t, ui);
            let line = ui.trf("sysmon.face.reading", &[("value", &figure(t))]);
            let at = state::<Panel>("sysmon-face", ui);
            let kind = t.text("kind").to_owned();
            let values =
                d.list(&format!("{kind}.history")).iter().filter_map(Value::as_f64).map(|v| v as f32).collect();
            el = el
                .child(kit::text(title, l.title, l.fg).font_weight(l.bold()))
                .child(kit::text(line, l.label, l.dim))
                .children(who(t, Some(&at), ui));
            if let Some(ask) = at.read(ui.cx).ask.clone() {
                el = el.child(ask.draw(&at, ui));
            }
            el = el.child(chart_of(values, &d, &kind, 56.0, l.error, ui));
        }
    }
    el.child(button("sysmon-open", "monitoring", "sysmon.face.open", false, open("sysmon"), ui)).into_any_element()
}

fn desk(ui: &mut Ui) -> Option<AnyElement> {
    let l = ui.l;
    let d = own("sysmon", ui);
    if !d.on("available") || d.on("loading") {
        return None;
    }
    let mut gauges = kit::row().w_full().items_start().gap(px(l.xs));
    let mut which = vec!["cpu", "mem", "temp"];
    if stat(&d, "gpu").share.is_some() {
        which.push("gpu");
    }
    for k in which {
        let s = stat(&d, k);
        let name = ui.tr(&format!("sysmon.panel.{k}"));
        let ink = ink(&s.level, ui);
        gauges = gauges.child(gauge(s.share, s.text, name, "".into(), ink, 52.0, l));
    }
    let line = headline(&d, ui);
    let on = open("sysmon");
    let ink = match verdict(&d) {
        "trouble" => l.error,
        "busy" => l.warning,
        _ => l.dim,
    };
    let el = kit::focusable(div().id("desk-sysmon").cursor_pointer(), l)
        .w_full()
        .rounded(px(l.r_sm))
        .flex()
        .flex_col()
        .gap(px(l.md))
        .when(d.on("paused"), |el| el.opacity(crate::ink::faded(0.6)))
        .child(kit::text(line, l.label, ink))
        .child(gauges)
        .on_click(move |_, _, cx| on(cx));
    Some(el.into_any_element())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_figure_has_its_unit() {
        assert_eq!(super::bytes(33_564_332_032.0), "31 GB");
        assert_eq!(super::bytes(1_431_527_424.0), "1.3 GB");
        assert_eq!(super::bytes(512.0), "512 B");
    }
}
