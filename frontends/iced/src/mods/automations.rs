//! Rules the daemon runs by itself (docs/ux/automations.md of the main shell): what they wait for, whether they can run,
//! what they did. A rule is written as the text the daemon reads, which says at once what is wrong with it.

use el::{
    AnyElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div,
    prelude::FluentBuilder, px,
};
use kurashi_client::{Look as _, Value, json};

use super::{BASE, Do, Glance, Native, button, check, go, key, note, open, or, own, put, state, sure, tabs, title};
use crate::{
    icons::icon,
    kit, schema, store,
    ui::{Ui, now_ms},
};

pub const MOD: Native = Native { id: "automations", width: 640.0, glance, panel: Some(panel), ..BASE };

fn t(part: &str) -> String {
    format!("mod-automations-ui.{part}")
}

fn glance(ui: &mut Ui) -> Option<Glance> {
    let l = ui.l;
    let d = own("automations", ui);
    let (asking, on, paused) = (d.list("asking").len(), d.int("counts.on"), d.on("paused"));
    let text = match () {
        _ if asking > 0 => asking.to_string(),
        _ if paused || on == 0 => String::new(),
        _ => on.to_string(),
    };
    let mut g = Glance::new(
        if asking > 0 {
            "help"
        } else if paused {
            "pause_circle"
        } else {
            "bolt"
        },
        text,
        open("automations"),
        ui,
    );
    if asking > 0 {
        g.ink = l.warning;
    } else if paused || on == 0 {
        g.ink = l.dim;
    }
    let mut said = format!("{}, {}", ui.tr(&t("glance.name")), status(&d, ui));
    if asking > 0 {
        said += &format!(", {}", ui.trf(&t("glance.asking"), &[("n", &asking.to_string())]));
    }
    g.a11y = said.into();
    Some(g)
}

fn status(d: &Value, ui: &mut Ui) -> SharedString {
    if d.on("paused") {
        return ui.tr(&t("head.paused"));
    }
    let n = |k: &str| d.int(k).to_string();
    ui.trf(
        &t("head.counts"),
        &[("rules", &n("counts.rules")), ("on", &n("counts.on")), ("today", &n("counts.today"))],
    )
}

fn since(ms: f64, ui: &mut Ui) -> SharedString {
    if ms <= 0.0 {
        return "".into();
    }
    let m = ((now_ms() - ms) / 60_000.0).round().max(0.0) as i64;
    let (k, n) = match m {
        0 => return ui.tr(&t("ago.now")),
        1..60 => ("ago.min", m),
        60..1440 => ("ago.h", (m as f64 / 60.0).round() as i64),
        _ => ("ago.d", (m as f64 / 1440.0).round() as i64),
    };
    ui.trf(&t(k), &[("n", &n.to_string())])
}

const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

fn fact(f: &Value, ui: &mut Ui) -> String {
    let kind = f.text("kind");
    let of = |k: &str| match f.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(v) if !v.is_null() => v.to_string(),
        _ => String::new(),
    };
    let value = match kind {
        "time" if f.has("to") => format!("{}–{}", of("from"), of("to")),
        "time" => of("from"),
        "weekday" | "month" => {
            let names: &[&str] = if kind == "month" { &MONTHS } else { &DAYS };
            let days = f.list("days").iter().filter_map(|n| names.get((n.as_u64()? as usize).checked_sub(1)?));
            days.map(|n| ui.tr(&t(&format!("short.{n}"))).to_string()).collect::<Vec<_>>().join(", ")
        }
        "pomodoro" => ui.tr(&t(&format!("phase.{}", f.text("value")))).to_string(),
        "doc" if f.has("op") => format!("{} {} {} {}", of("doc"), of("path"), of("op"), of("value")),
        "doc" => format!("{} {}", of("doc"), of("path")),
        _ if of("value").is_empty() => ui.tr(&t("sentence.nothing")).to_string(),
        _ => of("value"),
    };
    let values = [("value", value.as_str()), ("op", f.text("op")), ("n", &of("n"))];
    let not = t(&format!("fact.{kind}.not_words"));
    if f.on("not") && store::strings(ui.cx).has(&not) {
        return ui.trf(&not, &values).to_string();
    }
    let s = ui.trf(&t(&format!("fact.{kind}.words")), &values);
    if f.on("not") { ui.trf(&t("fact.not"), &[("fact", &s)]).to_string() } else { s.to_string() }
}

fn facts(part: Option<&Value>, text: &str, ui: &mut Ui) -> String {
    let Some(part) = part.filter(|p| p.at("editable").and_then(Value::as_bool) != Some(false)) else {
        return text.to_owned();
    };
    let list: Vec<String> = part.list("facts").iter().map(|f| fact(f, ui)).collect();
    list.join(&ui.tr(&t(if part.text("join") == "or" { "join.or_words" } else { "join.and_words" })))
}

fn steps(list: &[Value], labels: &Value, ui: &mut Ui) -> String {
    let mut out = Vec::new();
    for s in list {
        out.push(match s.text("kind") {
            "wait" => ui.trf(&t("step.wait.words"), &[("n", &s.int("secs").to_string())]).to_string(),
            "launch" => {
                let on =
                    if s.has("on") { ui.trf(&t("step.launch.on"), &[("output", s.text("on"))]) } else { "".into() };
                let app = s.text("app").trim_end_matches(".desktop");
                format!("{}{on}", ui.trf(&t("step.launch.words"), &[("app", app)]))
            }
            _ => {
                let words = match labels.get(s.text("action")).and_then(Value::as_str) {
                    Some(label) => ui.tr(label).to_string(),
                    None => s.text("action").to_owned(),
                };
                let args: Vec<String> = s
                    .get("args")
                    .and_then(Value::as_object)
                    .into_iter()
                    .flatten()
                    .map(|(_, v)| match v {
                        Value::Bool(on) => ui.tr(&t(if *on { "on" } else { "off" })).to_string(),
                        Value::String(s) => s.clone(),
                        v => v.to_string(),
                    })
                    .collect();
                if args.is_empty() { words } else { format!("{words} ({})", args.join(", ")) }
            }
        });
    }
    out.join(&ui.tr(&t("sentence.then_join")))
}

/// The rule as one sentence.
fn sentence(r: &Value, labels: &Value, ui: &mut Ui) -> SharedString {
    let nothing = ui.tr(&t("sentence.nothing")).to_string();
    let or_nothing = |s: String| if s.is_empty() { nothing.clone() } else { s };
    let when = or_nothing(facts(r.at("parts.when"), r.text("text.when"), ui));
    let only = facts(r.at("parts.only_if"), r.text("text.only_if"), ui);
    let then = or_nothing(steps(r.list("parts.then"), labels, ui));
    let last = steps(r.list("parts.else"), labels, ui);
    let mut out = ui.trf(&t("sentence.when"), &[("facts", &when)]).to_string();
    if !only.is_empty() {
        out += &ui.trf(&t("sentence.only_if"), &[("facts", &only)]);
    }
    out += &ui.trf(&t("sentence.then"), &[("steps", &then)]);
    if !last.is_empty() {
        out += &ui.trf(&t("sentence.else"), &[("steps", &last)]);
    }
    out.into()
}

#[derive(Default)]
struct Panel {
    tab: usize,
    asked: Option<i64>,
    /// The rule that is written, as the daemon takes it.
    draft: Option<Value>,
    /// What the daemon says of it: `{ok, problem?, text?}`.
    seen: Value,
    turn: u64,
    dropping: bool,
    said: SharedString,
}

fn draft(rule: Option<&Value>) -> Value {
    match rule {
        Some(r) => json!({
            "id": r["id"], "name": r["name"], "enabled": r["enabled"], "ask": r.on("ask"), "ask_forced": r.on("ask_forced"),
            "when": r.text("text.when"), "only_if": r.text("text.only_if"), "then": r.text("text.then"), "else": r.text("text.else"),
        }),
        None => {
            json!({ "id": "", "name": "", "enabled": true, "ask": false, "when": "", "only_if": "", "then": "", "else": "" })
        }
    }
}

fn edit(at: &el::Entity<Panel>, rule: Option<&Value>) -> Do {
    let draft = draft(rule);
    put(at, move |p: &mut Panel| {
        p.draft = Some(draft.clone());
        p.seen = Value::Null;
        p.dropping = false;
        p.said = "".into();
    })
}

const TABS: [(&str, &str); 2] = [("rules", "mod-automations-ui.tab.rules"), ("log", "mod-automations-ui.tab.log")];

fn panel(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("automations", ui);
    if !d.on("available") {
        let text = ui.tr(&t("loading"));
        return note(text, ui);
    }
    let at = state::<Panel>("automations", ui);
    let n = d.int("editor_ask.n");
    if at.read(ui.cx).asked != Some(n) {
        let fresh = n > 0 && now_ms() - d.num("editor_ask.at_ms") < 8000.0;
        let rule = d.list("rules").iter().find(|r| r.text("id") == d.text("editor_ask.rule"));
        let new = draft(rule);
        at.update(ui.cx, |p, _| {
            p.asked = Some(n);
            if fresh {
                p.draft = Some(new);
            }
        });
    }
    if let Some(draft) = at.read(ui.cx).draft.clone() {
        return editor(&draft, &at, ui);
    }
    let paused = d.on("paused");
    let line = status(&d, ui);
    let pause = go("automations", "automations.pause", json!({ "on": !paused }));
    let (glyph, label) = if paused { ("play_arrow", t("head.resume_all")) } else { ("pause", t("head.pause_all")) };
    let mut el = kit::col()
        .w_full()
        .gap(px(l.md))
        .child(title("mod-automations.name", ui).child(button("auto-pause", glyph, &label, false, pause, ui)))
        .child(kit::text(line, l.label, if paused { l.warning } else { l.dim }));
    for a in d.list("asking") {
        let run = a["run"].clone();
        let text = ui.trf(&t("ask.line"), &[("name", or(a, "name", a.text("rule")))]);
        let (yes, no) = (ui.tr("mod-automations.ask.run"), ui.tr("mod-automations.ask.skip"));
        let answer = |yes: bool| go("automations", "automations.answer", json!({ "run": run, "yes": yes }));
        el = el.child(sure(&format!("ask-{run}"), text, yes, no, answer(true), answer(false), ui));
    }
    let tab = at.read(ui.cx).tab;
    let pick = at.clone();
    el = el.child(tabs("auto", tab, &TABS, move |i, cx| put(&pick, move |p: &mut Panel| p.tab = i)(cx), ui));
    el.child(if tab == 1 { log(&d, ui) } else { rules(&d, &at, ui) }).into_any_element()
}

fn rules(d: &Value, at: &el::Entity<Panel>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let list = d.list("rules");
    let labels = d.at("labels").cloned().unwrap_or_default();
    let mut el = kit::col().w_full().gap(px(l.sm)).child(kit::row().child(button(
        "auto-new",
        "add",
        &t("rules.new"),
        true,
        edit(at, None),
        ui,
    )));
    for r in list {
        let id = r.text("id").to_owned();
        let part = |of: &str| SharedString::from(format!("{of}-{id}"));
        let on = r.on("enabled");
        let name = r.text("name").to_owned();
        let trouble = matches!(r.text("state"), "inert" | "held" | "waiting");
        let mut words = ui.tr(&t(&format!("state.{}", r.text("state")))).to_string();
        if r.has("reason") && trouble {
            words += &format!(" — {}", ui.trf(r.text("reason"), &[("what", r.text("detail"))]));
        }
        if r.on("ask") || r.on("ask_forced") {
            words += &format!(" · {}", ui.tr(&t("rules.asks")));
        }
        if r.has("last.outcome") {
            let (what, ago) =
                (ui.tr(&t(&format!("outcome.{}", r.text("last.outcome")))), since(r.num("last.at_ms"), ui));
            words += &format!(" · {}", ui.trf(&t("rules.last"), &[("outcome", &what), ("ago", &ago)]));
        }
        if r.int("today") > 0 {
            words += &format!(" · {}", ui.trf(&t("rules.today"), &[("n", &r.int("today").to_string())]));
        }
        let flip = ui.trf(&t(if on { "rules.switch_off" } else { "rules.switch_on" }), &[("name", &name)]);
        let toggle = go("automations", "automations.toggle", json!({ "rule": id, "on": !on }));
        let line = sentence(r, &labels, ui);
        let mut keys = kit::row().flex_none().gap(px(2.0));
        if matches!(r.text("state"), "held") {
            keys = keys.child(key(
                part("resume"),
                "resume",
                &t("rules.resume"),
                go("automations", "automations.resume", json!({ "rule": id })),
                ui,
            ));
        }
        let (test, change) =
            (ui.trf(&t("rules.test"), &[("name", &name)]), ui.trf(&t("rules.edit"), &[("name", &name)]));
        let (run, write) = (go("automations", "automations.run", json!({ "rule": id })), edit(at, Some(r)));
        keys = keys
            .child(
                kit::icon_button(part("run"), "play_arrow", test, 28.0, false, l).on_click(move |_, _, cx| run(cx)),
            )
            .child(
                kit::icon_button(part("edit"), "edit", change, 28.0, false, l).on_click(move |_, _, cx| write(cx)),
            );
        el = el.child(
            kit::block(l).w_full().p(px(l.sm)).when(!on, |el| el.opacity(0.72)).child(
                kit::row()
                    .w_full()
                    .items_start()
                    .gap(px(l.sm))
                    .child(check(part("on"), on, flip, ui).on_click(move |_, _, cx| toggle(cx)))
                    .child(
                        kit::col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.0))
                            .child(kit::text(name, l.body, l.fg).font_weight(l.medium()))
                            .child(kit::para(line, l.label, l.fg, 4))
                            .child(kit::para(words, l.caption, if trouble { l.warning } else { l.dim }, 3)),
                    )
                    .child(keys),
            ),
        );
    }
    if list.is_empty() {
        let text = ui.tr(&t("rules.empty"));
        el = el.child(note(text, ui));
        for p in d.list("presets") {
            let add = go("automations", "automations.preset", json!({ "preset": p["id"] }));
            let name = ui.tr(p.text("name"));
            let help = ui.tr(&format!("{}.help", p.text("name")));
            let a11y = ui.trf(&t("rules.add_preset_a11y"), &[("name", &name)]);
            let label = ui.tr(&t("rules.add_preset"));
            el = el.child(
                kit::block(l).w_full().p(px(l.md)).child(
                    kit::row()
                        .w_full()
                        .gap(px(l.sm))
                        .child(icon(or(p, "icon", "bolt"), l.icon + 2.0, l.accent, false, l))
                        .child(
                            kit::col()
                                .flex_1()
                                .min_w_0()
                                .child(kit::text(name, l.body, l.fg).font_weight(l.medium()))
                                .child(kit::para(help, l.caption, l.dim, 3)),
                        )
                        .child(
                            kit::icon_label(
                                SharedString::from(format!("preset-{}", p.text("id"))),
                                "add",
                                label,
                                false,
                                l,
                            )
                            .aria_label(a11y)
                            .on_click(move |_, _, cx| add(cx)),
                        ),
                ),
            );
        }
    }
    // What the shell's own settings do by themselves, written the same way.
    let made = ui.doc("runtime.automatic");
    let made: Vec<Value> = made.list("rules").iter().filter(|r| r.on("on")).cloned().collect();
    if !made.is_empty() {
        el = el.child(super::head("automatic.title", ui));
    }
    for r in &made {
        let mut say = |w: Option<&Value>| match w.filter(|w| w.has("key")) {
            Some(w) => {
                let args: Vec<(String, String)> = w
                    .get("args")
                    .and_then(Value::as_object)
                    .into_iter()
                    .flatten()
                    .map(|(k, v)| (k.clone(), v.as_str().map_or_else(|| v.to_string(), str::to_owned)))
                    .collect();
                let args: Vec<(&str, &str)> = args.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
                ui.trf(w.text("key"), &args).to_string()
            }
            None => String::new(),
        };
        let then = match r.get("then").filter(|t| !t.is_null()) {
            Some(then) => say(Some(then)),
            None => r.list("steps").iter().map(|s| say(Some(s))).collect::<Vec<_>>().join(", "),
        };
        let mut line = format!("{}, {then}", say(r.get("when")));
        let (until, unless) = (say(r.get("until")), say(r.get("unless")));
        if !until.is_empty() {
            line += &format!(" {until}");
        }
        if !unless.is_empty() {
            line += &format!(" ({unless})");
        }
        let setting = r.text("setting").to_owned();
        let what = format!(
            "{} › {}",
            ui.tr(&format!("automatic.rule.{}", r.text("id"))),
            ui.tr(&format!("config.{setting}.label"))
        );
        let by = ui.trf("automatic.made_by", &[("setting", &what)]);
        let change: Do = std::rc::Rc::new(move |cx| {
            store::act("ui.close", json!({}), cx);
            store::act("settings.open", json!({ "key": setting }), cx);
        });
        el = el.child(
            kit::row()
                .w_full()
                .gap(px(l.sm))
                .child(icon(or(r, "icon", "settings"), l.icon, l.dim, false, l))
                .child(
                    kit::col()
                        .flex_1()
                        .min_w_0()
                        .child(kit::para(line, l.label, l.fg, 3))
                        .child(kit::text(by, l.caption, l.dim)),
                )
                .child(key(
                    SharedString::from(format!("made-{}", r.text("id"))),
                    "settings",
                    "automatic.edit",
                    change,
                    ui,
                )),
        );
    }
    el.into_any_element()
}

fn log(d: &Value, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let following: Vec<&str> = d.list("following").iter().filter_map(Value::as_str).collect();
    let line = match following.is_empty() {
        true => ui.tr(&t("log.following_none")),
        false => ui.trf(&t("log.following"), &[("docs", &following.join(", "))]),
    };
    let list = d.list("log");
    let mut top = kit::row().w_full().gap(px(l.sm)).child(kit::para(line, l.caption, l.dim, 2).flex_1());
    if !list.is_empty() {
        top = top.child(button(
            "log-clear",
            "delete_sweep",
            &t("log.clear"),
            false,
            go("automations", "automations.clear_log", json!({})),
            ui,
        ));
    }
    let mut el = kit::col().w_full().gap(px(l.sm)).child(top);
    if list.is_empty() {
        let text = ui.tr(&t("log.empty"));
        el = el.child(note(text, ui));
    }
    for e in list.iter().take(50) {
        let bad = matches!(e.text("outcome"), "failed" | "loop" | "held" | "inert");
        let (what, kind) =
            (ui.tr(&t(&format!("outcome.{}", e.text("outcome")))), ui.tr(&t(&format!("kind.{}", e.text("kind")))));
        let ago = since(e.num("at_ms"), ui);
        let line = ui.trf(
            &t("log.line"),
            &[("name", or(e, "name", e.text("rule"))), ("outcome", &what), ("kind", &kind), ("ago", &ago)],
        );
        let by: Vec<&str> = e.list("cause.by").iter().filter_map(Value::as_str).collect();
        let mut why = match e.text("cause.kind") {
            "" => "".into(),
            "change" if !by.is_empty() => ui.trf(&t("cause.by"), &[("rules", &by.join(" → "))]),
            "change" => ui.trf(&t("cause.change"), &[("doc", e.text("cause.doc"))]),
            kind => ui.tr(&t(&format!("cause.{kind}"))),
        }
        .to_string();
        if e.has("detail") {
            let (key, what) = e.text("detail").split_once(':').unwrap_or((e.text("detail"), ""));
            why += &format!(" · {}", ui.trf(key, &[("what", what)]));
        }
        let mut one = kit::col()
            .w_full()
            .child(kit::para(line, l.label, if bad { l.error } else { l.fg }, 2))
            .child(kit::para(why, l.caption, l.dim, 2));
        for s in e.list("steps") {
            let error = if s.has("error") { format!(" — {}", ui.tr(s.text("error"))) } else { String::new() };
            let line = format!("{} {}{error}", if s.on("ok") { "✓" } else { "✗" }, s.text("text"));
            one = one.child(kit::para(line, l.caption, if s.on("ok") { l.dim } else { l.error }, 2).pl(px(l.md)));
        }
        el = el.child(one);
    }
    el.into_any_element()
}

/// Asks the daemon how it reads the draft, once the user pauses.
fn look_over(at: &el::Entity<Panel>, cx: &mut el::App) {
    let turn = at.update(cx, |p, _| {
        p.turn += 1;
        p.turn
    });
    let this = at.downgrade();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(std::time::Duration::from_millis(250)).await;
        cx.update(|cx| {
            let Some(at) = this.upgrade() else { return };
            let Some(rule) = at.read_with(cx, |p, _| p.draft.clone().filter(|_| p.turn == turn)) else { return };
            store::act_then(
                "automations.preview",
                json!({ "rule": rule }),
                move |reply, cx| {
                    let _ = this.update(cx, |p, cx| {
                        if p.turn == turn {
                            p.seen =
                                reply.ok().and_then(|v| v.get("data").cloned().or(Some(v))).unwrap_or_default();
                            cx.notify();
                        }
                    });
                },
                cx,
            );
        });
    })
    .detach();
}

fn editor(d: &Value, at: &el::Entity<Panel>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let (seen, dropping, said, turn) = {
        let p = at.read(ui.cx);
        (p.seen.clone(), p.dropping, p.said.clone(), p.turn)
    };
    if turn == 0 {
        look_over(at, ui.cx);
    }
    let bad = seen.at("ok").and_then(Value::as_bool) == Some(false);
    let ed = own("automations.editor", ui);
    let heading = if d.text("id").is_empty() {
        ui.tr(&t("rules.new"))
    } else {
        ui.trf(&t("rules.edit"), &[("name", d.text("name"))])
    };
    let mut el = kit::col().w_full().gap(px(l.md)).child(kit::text(heading, l.title, l.fg).font_weight(l.bold()));
    for part in ["name", "when", "only_if", "then", "else"] {
        let this = at.clone();
        let hint = match part {
            "name" => ui.tr(&t("editor.name_hint")),
            "when" => "app steam and not app discord".into(),
            "only_if" => "time 22:00-07:00".into(),
            "then" => "launch discord.desktop; wait 5; wallpaper.next".into(),
            _ => "notify.dnd {\"on\":false}".into(),
        };
        let input = schema::input(
            &format!("auto-{part}"),
            hint,
            d.text(part),
            std::rc::Rc::new(move |text, _, cx| {
                let text = text.to_owned();
                this.update(cx, |p, cx| {
                    if let Some(draft) = &mut p.draft {
                        draft[part] = json!(text);
                    }
                    cx.notify();
                });
                look_over(&this, cx);
            }),
            ui,
        );
        let label = ui.tr(&t(&format!("editor.{part}")));
        let mut one = kit::col()
            .w_full()
            .gap(px(2.0))
            .child(kit::text(label, l.label, l.fg).font_weight(l.medium()))
            .child(input);
        if part != "name" {
            let problem = bad && seen.text("problem.field") == part;
            let text = match problem {
                true => ui.trf(seen.text("problem.key"), &[("at", seen.text("problem.at"))]),
                false => ui.tr(&t(&format!("editor.{part}_help"))),
            };
            one = one.child(kit::para(text, l.caption, if problem { l.error } else { l.dim }, 3));
        }
        el = el.child(one);
    }
    // The words the facts and the steps are made of.
    let kinds: Vec<&str> = ed.list("facts").iter().map(|f| f.text("kind")).filter(|k| !k.is_empty()).collect();
    if !kinds.is_empty() {
        let name = ui.tr(&t("editor.fact_kind"));
        el = el.child(kit::para(format!("{name}: {}", kinds.join(", ")), l.caption, l.dim, 3));
    }
    let forced = d.on("ask_forced");
    let ask = d.on("ask") || forced;
    let flip = put(at, move |p: &mut Panel| {
        if let Some(draft) = p.draft.as_mut().filter(|_| !forced) {
            draft["ask"] = json!(!ask);
        }
    });
    let label = ui.tr(&t("editor.ask"));
    let help = ui.tr(&t(if forced { "editor.ask_forced" } else { "editor.ask_help" }));
    el = el.child(
        kit::row()
            .w_full()
            .gap(px(l.sm))
            .child(check("auto-ask", ask, label.clone(), ui).on_click(move |_, _, cx| flip(cx)))
            .child(
                kit::col()
                    .flex_1()
                    .min_w_0()
                    .child(kit::text(label, l.label, l.fg))
                    .child(kit::para(help, l.caption, l.dim, 2)),
            ),
    );
    let back = put(at, |p: &mut Panel| (p.draft, p.turn) = (None, 0));
    let id = d.text("id").to_owned();
    let told = |action: &'static str, args: Value, back: Option<Do>, done: Option<&'static str>| -> Do {
        let this = at.downgrade();
        std::rc::Rc::new(move |cx| {
            let (this, back) = (this.clone(), back.clone());
            store::act_then(
                action,
                args.clone(),
                move |reply, cx| {
                    let text = match reply {
                        Err(f) => crate::ui::refusal(&f, "mod-automations.error.write", cx),
                        Ok(_) => {
                            if let Some(back) = back {
                                return back(cx);
                            }
                            done.map_or_else(|| "".into(), |k| store::tr(k, cx))
                        }
                    };
                    let _ = this.update(cx, |p, cx| {
                        p.said = text;
                        cx.notify();
                    });
                },
                cx,
            );
        })
    };
    let mut keys = kit::row().flex_wrap().gap(px(l.sm));
    let save = told("automations.save", json!({ "rule": d }), Some(back.clone()), None);
    let nothing: Do = std::rc::Rc::new(|_| {});
    keys = keys.child(
        button("auto-save", "save", &t("editor.save"), true, if bad { nothing } else { save }, ui)
            .when(bad, |el| el.opacity(crate::ink::faded(0.5))),
    );
    if !id.is_empty() {
        let test = told("automations.run", json!({ "rule": id }), None, Some("mod-automations-ui.editor.tested"));
        keys = keys.child(button("auto-test", "play_arrow", &t("editor.test"), false, test, ui));
        let drop = match dropping {
            true => told("automations.delete", json!({ "rule": id }), Some(back.clone()), None),
            false => put(at, |p: &mut Panel| p.dropping = true),
        };
        keys = keys.child(button(
            "auto-drop",
            "delete",
            &t(if dropping { "editor.delete_sure" } else { "editor.delete" }),
            false,
            drop,
            ui,
        ));
    }
    keys = keys.child(button("auto-back", "", &t("editor.cancel"), false, back, ui));
    el.child(keys)
        .when(!said.is_empty(), |el| el.child(div().child(kit::para(said, l.label, l.fg, 3))))
        .into_any_element()
}
