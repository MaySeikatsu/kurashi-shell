//! Anki's cards, reviewed here (docs/ux/anki.md of the main shell). The daemon talks to Anki and turns a card's HTML into
//! blocks; this draws them.

use gpui::{
    AnyElement, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, img, prelude::FluentBuilder, px,
};
use kurashi_client::{Look as _, Value, json};

use super::{
    BASE, Glance, Native, after, ask, button, day, field, go, key, note, or, own, put, state, tabs, title, today,
};
use crate::{
    field::Field,
    icons::icon,
    island::Face,
    kit, schema,
    ui::{Ui, now_ms, setting_on},
};

pub const MOD: Native = Native {
    id: "anki",
    width: 600.0,
    glance,
    panel: Some(panel),
    face,
    expanded: Some(review),
    desk: |_, ui| Some(desk(ui)),
    peek,
    slot,
    ..BASE
};

fn ago(ms: f64, ui: &mut Ui) -> SharedString {
    if ms <= 0.0 {
        return ui.tr("mod-anki.ui.never");
    }
    let m = ((now_ms() - ms) / 60_000.0).round().max(0.0) as i64;
    let h = (m as f64 / 60.0).round() as i64;
    match (m, h) {
        (0, _) => ui.tr("mod-anki.ui.ago.now"),
        (..60, _) => ui.trf("mod-anki.ui.ago.min", &[("n", &m.to_string())]),
        (_, ..36) => ui.trf("mod-anki.ui.ago.h", &[("n", &h.to_string())]),
        _ => ui.trf("mod-anki.ui.ago.d", &[("n", &((h as f64 / 24.0).round() as i64).to_string())]),
    }
}

fn until(ms: f64, ui: &mut Ui) -> SharedString {
    let m = ((ms - now_ms()) / 60_000.0).round().max(1.0) as i64;
    if m < 60 {
        ui.trf("mod-anki.ui.in.min", &[("n", &m.to_string())])
    } else {
        ui.trf("mod-anki.ui.in.h", &[("n", &((m as f64 / 60.0).round() as i64).to_string())])
    }
}

/// New, learning and to review, each in its colour; the kind of the card under review is underlined.
fn counts(c: &Value, now: &str, ui: &Ui) -> gpui::Div {
    let l = ui.l;
    let mut row = kit::row().flex_none().gap(px(l.sm));
    for (k, i) in [("new", 1), ("learn", 4), ("review", 2)] {
        let ink = super::data(i, l);
        row = row.child(
            div()
                .child(kit::text(c.int(k).to_string(), l.label, ink).font_weight(l.bold()))
                .border_b_1()
                .border_color(if now == k { ink } else { ink.opacity(0.0) }),
        );
    }
    row
}

fn session(r: &Value) -> bool {
    matches!(r.text("state"), "question" | "answer" | "loading")
}

fn due(n: i64, ui: &mut Ui) -> SharedString {
    if n > 0 { ui.trf("mod-anki.ui.due", &[("n", &n.to_string())]) } else { ui.tr("mod-anki.ui.nothing_due") }
}

/// Where Anki is.
fn place(d: &Value, ui: &mut Ui) -> SharedString {
    if d.text("anki.state") != "ready" {
        return ui.tr(&format!("mod-anki.state.{}", or(d, "anki.state", "closed")));
    }
    let by = or(d, "anki.by", "user");
    let window = if by == "shell" { format!(".{}", or(d, "anki.window", "hidden")) } else { String::new() };
    ui.tr(&format!("mod-anki.ui.where.{by}{window}"))
}

fn glance(ui: &mut Ui) -> Option<Glance> {
    let d = own("anki", ui);
    let known = d.num("due.at_ms") > 0.0;
    let n = d.int("due.total");
    let text = if known { n.to_string() } else { String::new() };
    let mut g = Glance::new("style", text, go("anki", "anki.review", json!({})), ui);
    let name = ui.tr("mod-anki.ui.name");
    g.a11y = if known { format!("{name}, {}", due(n, ui)).into() } else { name };
    g.dim = d.text("anki.state") != "ready";
    if n > 0 {
        g.ink = ui.l.accent;
    }
    let days = d.int("streak.days");
    if d.on("glance.streak") && days > 0 {
        let l = ui.l;
        let ink = if d.on("streak.today") { l.warning } else { l.dim };
        g.lead = Some(
            kit::row()
                .gap(px(2.0))
                .child(icon("local_fire_department", l.icon - 2.0, ink, true, l))
                .child(kit::text(days.to_string(), l.label, l.c("bar.fg", l.fg)))
                .child(div().w(px(l.xs)))
                .child(icon("style", l.icon, g.ink, false, l))
                .into_any_element(),
        );
    }
    Some(g)
}

fn face(f: &mut Face, ui: &mut Ui) {
    let r = own("anki.review", ui);
    f.icon = "style".into();
    if session(&r) {
        let left = r.int("left.total");
        f.text = ui.trf("mod-anki.ui.left", &[("n", &left.to_string())]);
        let done = r.int("done");
        f.ring = (done + left > 0).then(|| (done as f32 / (done + left) as f32, ui.l.accent));
    } else {
        let n = own("anki", ui).int("due.total");
        f.text = due(n, ui);
    }
}

fn peek(ui: &mut Ui) -> Vec<SharedString> {
    let d = own("anki", ui);
    let today = d.int("today.reviewed").to_string();
    let mut out = vec![due(d.int("due.total"), ui), ui.trf("mod-anki.ui.today", &[("n", &today)]), streak(&d, ui)];
    out.push(place(&d, ui));
    out
}

fn streak(d: &Value, ui: &mut Ui) -> SharedString {
    let days = d.int("streak.days");
    let first = match (days, d.on("streak.today")) {
        (0, _) => ui.tr("mod-anki.ui.streak.none"),
        (n, true) => ui.trf("mod-anki.ui.streak.on", &[("n", &n.to_string())]),
        (n, _) => ui.trf("mod-anki.ui.streak.keep", &[("n", &n.to_string())]),
    };
    let best = ui.trf("mod-anki.ui.streak.best", &[("n", &d.int("streak.best").to_string())]);
    let year = ui.trf("mod-anki.ui.streak.year", &[("n", &d.int("streak.learned").to_string())]);
    format!("{first} · {best} · {year}").into()
}

/// The last weeks, a column each, darker where more was reviewed.
fn heat(d: &Value, weeks: i64, ui: &Ui) -> AnyElement {
    let l = ui.l;
    let now = day(d.text("today.date")).unwrap_or_else(today);
    let days = d.get("days");
    let of =
        |on: jiff::civil::Date| days.and_then(|d| d.get(on.to_string())).and_then(Value::as_f64).unwrap_or(0.0);
    let most =
        days.and_then(Value::as_object).into_iter().flatten().filter_map(|(_, v)| v.as_f64()).fold(1.0, f64::max);
    let start = after(now, -((weeks - 1) * 7 + now.weekday().to_monday_zero_offset() as i64));
    let mut row = kit::row().items_start().gap(px(2.0));
    for w in 0..weeks {
        let mut col = kit::col().gap(px(2.0));
        for i in 0..7 {
            let on = after(start, w * 7 + i);
            if on > now {
                break;
            }
            let level = (4.0 * of(on) / most).ceil().min(4.0) as f32;
            col = col.child(div().size(px(9.0)).rounded(px(2.0)).map(|el| {
                if level > 0.0 {
                    el.bg(super::data(2, l).opacity(0.25 + 0.1875 * level))
                } else {
                    el.border_1().border_color(l.line.opacity(0.5))
                }
            }));
        }
        row = row.child(col);
    }
    row.into_any_element()
}

fn px_of(base: f32, step: i64, small: bool) -> f32 {
    let f = match step {
        -1 => 0.8,
        1 => 1.25,
        2 => 1.6,
        3 => 2.1,
        _ => 1.0,
    };
    base * f * if small { 0.72 } else { 1.0 }
}

/// A line of runs, broken where a line may break: after a space, and between wide letters.
fn pieces(runs: &[Value]) -> Vec<(String, String, &Value)> {
    let wide = |c: char| matches!(c as u32, 0x2e80..=0x9fff | 0xac00..=0xd7af | 0xf900..=0xfaff | 0xff00..=0xffef);
    let mut out = Vec::new();
    for run in runs {
        if !run.text("r").is_empty() {
            out.push((run.text("t").to_owned(), run.text("r").to_owned(), run));
            continue;
        }
        let mut word = String::new();
        for c in run.text("t").chars() {
            if wide(c) && !word.is_empty() {
                out.push((std::mem::take(&mut word), String::new(), run));
            }
            word.push(c);
            if wide(c) || c == ' ' {
                out.push((std::mem::take(&mut word), String::new(), run));
            }
        }
        if !word.is_empty() {
            out.push((word, String::new(), run));
        }
    }
    out
}

fn blocks(list: &[Value], typed: Option<&Value>, answer: bool, base: f32, ui: &mut Ui) -> gpui::Div {
    let l = ui.l;
    let mut el = kit::col().w_full().gap(px(l.sm));
    for b in list {
        el = match b.text("k") {
            "p" => {
                let ruby = b.on("ruby");
                let mut row = kit::row().w_full().flex_wrap().items_end();
                row = match b.text("a") {
                    "l" => row,
                    "r" => row.justify_end(),
                    _ => row.justify_center(),
                };
                for (text, reading, run) in pieces(b.list("runs")) {
                    let size = px_of(base, run.int("s"), run.on("sm"));
                    let ink = if run.on("cz") { l.accent } else { l.fg };
                    let part = kit::text(text, size, ink)
                        .flex_none()
                        .when(run.on("b") || run.on("cz"), |el| el.font_weight(l.bold()))
                        .when(run.on("i"), |el| el.italic())
                        .when(run.on("u"), |el| el.underline())
                        .when(run.has("hl"), |el| el.bg(l.warning.opacity(0.25)));
                    row = row.child(if ruby {
                        kit::col()
                            .flex_none()
                            .items_center()
                            .child(kit::text(reading, base * 0.5, l.dim).h(px(base * 0.75)))
                            .child(part)
                    } else {
                        part
                    });
                }
                el.child(row)
            }
            "img" => {
                let src = b.text("src");
                let path = std::path::PathBuf::from(src.strip_prefix("file://").unwrap_or(src));
                if path.is_file() {
                    el.child(
                        kit::row().w_full().justify_center().child(img(path).max_h(px(base * 12.0)).max_w_full()),
                    )
                } else {
                    let text = ui.tr("mod-anki.card.missing_image");
                    el.child(note(text, ui))
                }
            }
            "hr" => el.child(kit::separator(l)),
            "sound" => {
                let n = b.int("n");
                let label = ui.trf("mod-anki.ui.play", &[("n", &(n + 1).to_string())]);
                let on = go("anki", "anki.replay", json!({ "n": n }));
                let id = SharedString::from(format!("sound-{n}"));
                el.child(kit::row().w_full().justify_center().child(
                    kit::icon_button(id, "volume_up", label, 32.0, false, l).on_click(move |_, _, cx| on(cx)),
                ))
            }
            "type" => match typed.filter(|_| answer) {
                Some(t) => {
                    let (typed, right) = (t.text("typed"), t.text("expected"));
                    let k = match (typed.is_empty(), t.on("ok")) {
                        (true, _) => "mod-anki.ui.type.answer",
                        (_, true) => "mod-anki.ui.type.right",
                        _ => "mod-anki.ui.type.wrong",
                    };
                    let text = ui.trf(k, &[("typed", typed), ("answer", right)]);
                    let ink = if t.on("ok") { l.success } else { l.fg };
                    el.child(kit::row().w_full().justify_center().child(kit::text(text, l.body, ink)))
                }
                None => el,
            },
            _ => {
                let text = ui.tr(b.text("key"));
                el.child(note(text, ui))
            }
        };
    }
    el
}

#[derive(Default)]
struct Panel {
    seq: Option<i64>,
    tab: usize,
    armed: bool,
    open: i64,
    deck: Option<String>,
    model: Option<String>,
    done: SharedString,
}

const TABS: [(&str, &str); 4] = [
    ("review", "mod-anki.ui.tab.review"),
    ("decks", "mod-anki.ui.tab.decks"),
    ("browse", "mod-anki.ui.tab.browse"),
    ("add", "mod-anki.ui.tab.add"),
];

fn panel(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("anki", ui);
    let at = state::<Panel>("anki-panel", ui);
    let seq = d.int("view.seq");
    if at.read(ui.cx).seq != Some(seq) {
        let tab = TABS.iter().position(|t| t.0 == d.text("view.tab")).unwrap_or(0);
        at.update(ui.cx, |p, _| (p.seq, p.tab) = (Some(seq), tab));
    }
    let tab = at.read(ui.cx).tab;
    let place = place(&d, ui);
    let mut fresh: Vec<SharedString> = Vec::new();
    match d.text("sync.state") {
        "syncing" => fresh.push(ui.tr("mod-anki.ui.syncing")),
        "failed" => fresh.push(ui.tr(or(&d, "sync.reason", "mod-anki.sync.failed"))),
        _ if d.num("sync.at_ms") > 0.0 => {
            let age = ago(d.num("sync.at_ms"), ui);
            fresh.push(ui.trf("mod-anki.ui.synced", &[("age", &age)]));
        }
        _ => {}
    }
    if let Some(at) = d.maybe("anki.closes_ms") {
        let when = until(at, ui);
        fresh.push(ui.trf("mod-anki.ui.closes", &[("when", &when)]));
    }
    if d.text("anki.state") != "ready" && d.num("due.at_ms") > 0.0 {
        let age = ago(d.num("due.at_ms"), ui);
        fresh.push(ui.trf("mod-anki.ui.counts_from", &[("age", &age)]));
    }
    let top = title("mod-anki.ui.name", ui)
        .child(key("anki-sync", "sync", "mod-anki.action.sync", go("anki", "anki.sync", json!({})), ui))
        .child(key(
            "anki-show",
            "open_in_new",
            "mod-anki.menu.show_anki",
            go("anki", "anki.start", json!({ "window": "shown" })),
            ui,
        ));
    let line = [place].into_iter().chain(fresh).collect::<Vec<_>>().join(" · ");
    let el = kit::col().w_full().gap(px(l.md)).child(top).child(kit::para(line, l.caption, l.dim, 2));
    if !d.on("available") {
        let text = ui.tr("mod-anki.ui.off");
        return el.child(note(text, ui)).into_any_element();
    }
    let pick = at.clone();
    let names = tabs("anki", tab, &TABS, move |i, cx| put(&pick, move |p: &mut Panel| p.tab = i)(cx), ui);
    let page = match tab {
        1 => decks(&d, ui),
        2 => browse(&d, &at, ui),
        3 => add(&d, &at, ui),
        _ => review(ui),
    };
    el.child(names).child(page).into_any_element()
}

/// Why there is nothing to review, and what helps.
fn stands(d: &Value, r: &Value, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let st = or(d, "anki.state", "closed").to_owned();
    let own_reason = format!("mod-anki.state.{st}");
    let why =
        if r.text("state") == "error" { or(r, "reason", &own_reason) } else { or(d, "anki.reason", &own_reason) };
    let how = match (st.as_str(), why) {
        ("missing", _) => ui.tr("mod-anki.state.missing.how"),
        (_, "mod-anki.error.no_answer") => ui.tr("mod-anki.state.no_connect.how"),
        (_, "mod-anki.error.hidden_wait") => ui.tr("mod-anki.error.hidden_wait.how"),
        _ => d.text("anki.detail").to_owned().into(),
    };
    let why = ui.tr(why);
    let mut el = kit::col().w_full().gap(px(l.sm)).items_start().child(kit::para(why, l.body, l.fg, 4));
    if !how.is_empty() {
        el = el.child(note(how, ui));
    }
    if matches!(st.as_str(), "closed" | "error") {
        el = el.child(
            kit::row()
                .gap(px(l.sm))
                .child(button(
                    "anki-start",
                    "play_arrow",
                    "mod-anki.ui.start_anki",
                    true,
                    go("anki", "anki.start", json!({})),
                    ui,
                ))
                .child(button(
                    "anki-shown",
                    "",
                    "mod-anki.ui.show_anki",
                    false,
                    go("anki", "anki.start", json!({ "window": "shown" })),
                    ui,
                )),
        );
    }
    if st == "key" {
        let input = field(
            "anki-key",
            "mod-anki.ui.key.placeholder",
            |text, cx| ask("anki", "anki.key", json!({ "key": text }), cx),
            ui,
        );
        input.update(ui.cx, |f, _| f.secret = true);
        el = el.child(div().w_full().child(input));
    }
    el.into_any_element()
}

fn review(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("anki", ui);
    let r = own("anki.review", ui);
    let at = state::<Panel>("anki-panel", ui);
    let armed = at.read(ui.cx).armed;
    let st = or(&r, "state", "idle").to_owned();
    let ready = d.text("anki.state") == "ready";
    let base = l.body + if d.on("view.large") { 14.0 } else { 8.0 };
    let act = |action: &'static str, args: Value| go("anki", action, args);
    let mut el = kit::col().w_full().gap(px(l.md));
    let typed = ui.window.use_keyed_state("anki-typed", ui.cx, |_, cx| Field::new("", cx));
    let wants = r.at("card.typein").is_some_and(|t| !t.is_null()) && st == "question";
    match st.as_str() {
        "loading" => {
            let k =
                if d.text("anki.state") == "starting" { "mod-anki.state.starting" } else { "mod-anki.ui.loading" };
            let text = ui.tr(k);
            el = el.child(note(text, ui));
        }
        "question" | "answer" => {
            let answer = st == "answer";
            let card = r.at("card").cloned().unwrap_or_default();
            let deck = card.text("deck").rsplit("::").next().unwrap_or("").to_owned();
            let done = ui.trf("mod-anki.ui.done_n", &[("n", &r.int("done").to_string())]);
            let left = r.at("left").cloned().unwrap_or_default();
            let mut top = kit::row()
                .w_full()
                .gap(px(l.sm))
                .child(kit::text(deck, l.label, l.dim))
                .child(counts(&left, card.text("kind"), ui))
                .child(kit::text(done, l.caption, l.dim).flex_1());
            if r.on("undo") {
                top = top.child(key("anki-undo", "undo", "mod-anki.action.undo", act("anki.undo", json!({})), ui));
            }
            let side = if answer { card.list("a") } else { card.list("q") };
            let page = blocks(side, card.at("typein"), answer, base, ui);
            el = el
                .child(top)
                .child(kit::block(l).w_full().min_h(px(140.0)).justify_center().p(px(l.lg)).child(page));
            if wants {
                let hint = ui.tr("mod-anki.ui.type.field");
                typed.update(ui.cx, |f, _| {
                    f.placeholder = hint;
                    f.on = Some(std::rc::Rc::new(|text, done, cx| {
                        if done {
                            ask("anki", "anki.reveal", json!({ "typed": text }), cx);
                        }
                    }));
                });
                el = el.child(typed.clone());
            }
            let mut keys = kit::row().w_full().gap(px(l.sm));
            if answer {
                let iv = card.list("intervals");
                for (i, k) in ["again", "hard", "good", "easy"].into_iter().enumerate() {
                    let on = act("anki.answer", json!({ "ease": i + 1 }));
                    let label = ui.tr(&format!("mod-anki.grade.{k}"));
                    let time = iv.get(i).and_then(Value::as_str).unwrap_or("").to_owned();
                    let good = i == 2;
                    let (ground, ink) = if good { (l.accent, l.on_accent) } else { (l.high, l.fg) };
                    keys = keys.child(
                        kit::press(
                            SharedString::from(k),
                            ground,
                            if good { ground } else { l.highest },
                            l.highest,
                            l,
                        )
                        .role(gpui::Role::Button)
                        .aria_label(SharedString::from(format!("{label}, {time}")))
                        .flex_1()
                        .flex_col()
                        .justify_center()
                        .py(px(l.xs + 2.0))
                        .rounded(px(l.r_sm))
                        .child(kit::text(label, l.label, ink).font_weight(l.medium()))
                        .child(kit::text(time, l.caption, ink.opacity(0.75)))
                        .on_click(move |_, _, cx| on(cx)),
                    );
                }
            } else {
                let field = typed.clone();
                let on: super::Do = std::rc::Rc::new(move |cx| {
                    let text = field.read(cx).text().to_owned();
                    let args = if wants { json!({ "typed": text }) } else { json!({}) };
                    ask("anki", "anki.reveal", args, cx);
                });
                keys =
                    keys.justify_center().child(button("anki-reveal", "", "mod-anki.ui.show_answer", true, on, ui));
            }
            let (hint, ink) = match (armed, answer) {
                (true, _) => ("mod-anki.ui.suspend.again", l.warning),
                (_, true) => ("mod-anki.ui.key.answer", l.dim),
                _ => ("mod-anki.ui.key.question", l.dim),
            };
            let hint = ui.tr(hint);
            el = el.child(keys).child(kit::para(hint, l.caption, ink, 2));
            if !r.text("reason").is_empty() {
                let why = ui.tr(r.text("reason"));
                el = el.child(kit::para(why, l.label, l.error, 3));
            }
        }
        "done" => {
            let title = ui.tr("mod-anki.ui.all_done");
            let n = [("n", &*r.int("done").to_string()), ("again", &*r.int("again").to_string())];
            let mut line = ui.trf("mod-anki.ui.session", &n).to_string();
            if let Some(at) = r.maybe("next_learn_ms") {
                let when = until(at, ui);
                line = format!("{line} · {}", ui.trf("mod-anki.ui.next_learn", &[("when", &when)]));
            }
            let mut keys = kit::row().gap(px(l.sm)).child(button(
                "anki-end",
                "",
                "mod-anki.ui.finish",
                true,
                act("anki.end", json!({})),
                ui,
            ));
            if r.on("undo") {
                keys = keys.child(button(
                    "anki-undo",
                    "undo",
                    "mod-anki.action.undo",
                    false,
                    act("anki.undo", json!({})),
                    ui,
                ));
            }
            let streak = streak(&d, ui);
            el = el
                .child(kit::text(title, l.title, l.fg).font_weight(l.medium()))
                .child(kit::para(line, l.body, l.dim, 3))
                .child(kit::para(streak, l.label, l.dim, 2))
                .child(keys);
        }
        _ if !ready || st == "error" => el = el.child(stands(&d, &r, ui)),
        _ => {
            let n = d.int("due.total");
            let text = due(n, ui);
            let mut line = kit::row().gap(px(l.md)).child(kit::text(text, l.title, l.fg).font_weight(l.medium()));
            if n > 0 {
                line = line.child(counts(&d.at("due").cloned().unwrap_or_default(), "", ui));
            }
            let all = ui.tr("mod-anki.deck.all");
            let on = act("anki.deck", json!({ "deck": "" }));
            let mut chips = kit::row()
                .flex_wrap()
                .gap(px(l.xs))
                .child(kit::chip("deck-all", all, d.text("deck").is_empty(), l).on_click(move |_, _, cx| on(cx)));
            let n_of = |x: &Value| x.int("new") + x.int("learn") + x.int("review");
            for x in d.list("decks").iter().filter(|x| x.int("depth") == 0 || n_of(x) > 0).take(8) {
                let name = x.text("name").to_owned();
                let label = if x.int("depth") > 0 { format!("› {}", x.text("short")) } else { name.clone() };
                let on = act("anki.deck", json!({ "deck": name }));
                chips = chips.child(
                    kit::chip(
                        SharedString::from(format!("deck-{name}")),
                        format!("{label} · {}", n_of(x)),
                        d.text("deck") == name,
                        l,
                    )
                    .on_click(move |_, _, cx| on(cx)),
                );
            }
            el = el.child(line).child(chips);
            if n > 0 {
                let on = act("anki.review", json!({ "open": false }));
                let hint = ui.tr("mod-anki.ui.key.start");
                el = el.child(
                    kit::row()
                        .gap(px(l.sm))
                        .child(button("anki-study", "play_arrow", "mod-anki.ui.start", true, on, ui))
                        .child(kit::text(hint, l.caption, l.dim)),
                );
            }
            let streak = streak(&d, ui);
            el = el.child(kit::para(streak, l.label, l.dim, 2));
        }
    }
    let focus: gpui::Entity<FocusHandle> = ui.window.use_keyed_state("anki-keys", ui.cx, |window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        focus
    });
    let focus = focus.read(ui.cx).clone();
    let undo = r.on("undo");
    let writing = typed.clone();
    div()
        .id("anki-review")
        .w_full()
        .track_focus(&focus)
        .on_key_down(move |e: &KeyDownEvent, window, cx| {
            // (what is typed into the answer's field is its own)
            if gpui::Focusable::focus_handle(writing.read(cx), cx).is_focused(window) {
                return;
            }
            let k = e.keystroke.key.as_str();
            let enter = matches!(k, "space" | "enter");
            let armed = at.read(cx).armed;
            let sent = match (st.as_str(), k) {
                ("question", _) if enter => Some(("anki.reveal", json!({}))),
                ("answer", _) if enter => Some(("anki.answer", json!({ "ease": 3 }))),
                ("answer", "1" | "2" | "3" | "4") => {
                    Some(("anki.answer", json!({ "ease": k.parse::<u8>().unwrap_or(3) })))
                }
                ("idle" | "done" | "error", _) if enter => Some(("anki.review", json!({ "open": false }))),
                (_, "u") if undo => Some(("anki.undo", json!({}))),
                ("question" | "answer", "r") => Some(("anki.replay", json!({}))),
                ("question" | "answer", "escape") => Some(("anki.end", json!({}))),
                ("question" | "answer", _) if e.keystroke.key_char.as_deref() == Some("@") => {
                    at.update(cx, |p, cx| {
                        p.armed = !armed;
                        cx.notify();
                    });
                    armed.then(|| ("anki.suspend", json!({})))
                }
                _ => None,
            };
            if let Some((action, args)) = sent {
                cx.stop_propagation();
                ask("anki", action, args, cx);
            }
        })
        .child(el)
        .into_any_element()
}

fn decks(d: &Value, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let mut el = kit::col().w_full().gap(px(2.0));
    let list: Vec<&Value> =
        d.list("decks").iter().filter(|x| x.text("name") != "Default" || x.int("cards") > 0).collect();
    if list.is_empty() {
        let text = ui.tr("mod-anki.ui.no_decks");
        el = el.child(note(text, ui));
    }
    for x in list {
        let name = x.text("name").to_owned();
        let on = go("anki", "anki.review", json!({ "deck": name }));
        el = el.child(
            kit::press(SharedString::from(format!("d-{name}")), l.high.opacity(0.0), l.high, l.highest, l)
                .role(gpui::Role::Button)
                .aria_label(SharedString::from(name))
                .w_full()
                .pl(px(l.sm + x.num("depth") as f32 * l.lg))
                .pr(px(l.sm))
                .h(px(34.0))
                .rounded(px(l.r_sm))
                .child(kit::text(x.text("short").to_owned(), l.body, l.fg).flex_1())
                .child(counts(x, "", ui))
                .on_click(move |_, _, cx| on(cx)),
        );
    }
    let streak = streak(d, ui);
    el.child(kit::para(streak, l.label, l.dim, 2)).child(heat(d, 40, ui)).into_any_element()
}

fn browse(d: &Value, at: &gpui::Entity<Panel>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let query = d.text("browse.query").to_owned();
    let hint = ui.tr("mod-anki.ui.search");
    let search = schema::input(
        "anki-search",
        hint,
        &query,
        std::rc::Rc::new(|text, done, cx| {
            if done {
                ask("anki", "anki.search", json!({ "query": text }), cx);
            }
        }),
        ui,
    );
    let notes = d.list("browse.notes");
    let total = d.int("browse.total");
    let line = match d.text("browse.state") {
        "loading" => ui.tr("mod-anki.ui.loading"),
        "error" => ui.tr(or(d, "browse.reason", "mod-anki.error.anki")),
        "ok" if total == 0 => ui.tr("mod-anki.ui.found.none"),
        "ok" => {
            let k = if total > notes.len() as i64 { "mod-anki.ui.found.some" } else { "mod-anki.ui.found" };
            ui.trf(k, &[("n", &total.to_string()), ("shown", &notes.len().to_string())])
        }
        _ => "".into(),
    };
    let open = at.read(ui.cx).open;
    let mut el = kit::col().w_full().gap(px(l.sm)).child(search).child(kit::text(line, l.caption, l.dim));
    for n in notes.iter().take(40) {
        let id = n.int("id");
        let fields = n.list("fields");
        let shown = open == id;
        let first = fields.first().map(|f| f.text("text").to_owned()).unwrap_or_default();
        let rest = fields
            .iter()
            .skip(1)
            .map(|f| f.text("text"))
            .filter(|t| !t.is_empty() && *t != first)
            .collect::<Vec<_>>()
            .join(" · ");
        let pick = put(at, move |p: &mut Panel| p.open = if p.open == id { 0 } else { id });
        el = el.child(
            kit::press(
                SharedString::from(format!("note-{id}")),
                if shown { l.high } else { l.high.opacity(0.0) },
                l.high,
                l.highest,
                l,
            )
            .role(gpui::Role::Button)
            .aria_label(SharedString::from(first.clone()))
            .w_full()
            .gap(px(l.sm))
            .px(px(l.sm))
            .py(px(l.xs))
            .rounded(px(l.r_sm))
            .child(kit::text(first, l.body, l.fg).font_weight(l.medium()).max_w(px(220.0)))
            .child(kit::text(rest, l.label, l.dim).flex_1())
            .on_click(move |_, _, cx| pick(cx)),
        );
        if shown {
            for f in fields {
                let name = f.text("name").to_owned();
                let value = f.text("value").to_owned();
                let (note_id, own) = (n.get("id").cloned().unwrap_or_default(), name.clone());
                // A field is saved at Enter, with the others as they are.
                let input = schema::input(
                    &format!("note-{id}-{name}"),
                    name.clone().into(),
                    &value,
                    std::rc::Rc::new(move |text, done, cx| {
                        if done {
                            let mut fields = json!({});
                            fields[own.as_str()] = json!(text);
                            ask("anki", "anki.note.save", json!({ "id": note_id, "fields": fields }), cx);
                        }
                    }),
                    ui,
                );
                el = el.child(
                    kit::col()
                        .w_full()
                        .pl(px(l.lg))
                        .gap(px(2.0))
                        .child(kit::text(name, l.caption, l.dim))
                        .child(input),
                );
            }
        }
    }
    el.into_any_element()
}

fn add(d: &Value, at: &gpui::Entity<Panel>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let models = d.list("models");
    if models.is_empty() {
        let text = ui.tr("mod-anki.ui.add.no_types");
        return note(text, ui);
    }
    let (deck, model, done) = {
        let p = at.read(ui.cx);
        (
            p.deck.clone().unwrap_or_else(|| d.text("add.deck").to_owned()),
            p.model.clone().unwrap_or_else(|| d.text("add.model").to_owned()),
            p.done.clone(),
        )
    };
    let (a, b, c) = (ui.tr("mod-anki.ui.add.deck"), ui.tr("mod-anki.ui.add.type"), ui.tr("mod-anki.ui.add.tags"));
    let mut el = kit::col().w_full().gap(px(l.sm)).child(kit::text(a, l.caption, l.dim));
    let mut row = kit::row().flex_wrap().gap(px(l.xs));
    for x in d.list("decks").iter().filter(|x| x.text("name") != "Default" || x.int("cards") > 0) {
        let name = x.text("name").to_owned();
        let pick = {
            let name = name.clone();
            put(at, move |p: &mut Panel| p.deck = Some(name.clone()))
        };
        row = row.child(
            kit::chip(SharedString::from(format!("to-{name}")), name.clone(), name == deck, l)
                .on_click(move |_, _, cx| pick(cx)),
        );
    }
    el = el.child(row).child(kit::text(b, l.caption, l.dim));
    let mut row = kit::row().flex_wrap().gap(px(l.xs));
    for x in models {
        let name = x.text("name").to_owned();
        let pick = {
            let name = name.clone();
            put(at, move |p: &mut Panel| p.model = Some(name.clone()))
        };
        row = row.child(
            kit::chip(SharedString::from(format!("as-{name}")), name.clone(), name == model, l)
                .on_click(move |_, _, cx| pick(cx)),
        );
    }
    el = el.child(row);
    let names: Vec<String> = models
        .iter()
        .find(|m| m.text("name") == model)
        .map(|m| m.list("fields").iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default();
    let mut inputs: Vec<(String, gpui::Entity<Field>)> = Vec::new();
    for (i, name) in names.iter().enumerate() {
        let id = SharedString::from(format!("add-{model}-{name}"));
        let first = if i == 0 { d.text("view.text").to_owned() } else { String::new() };
        let input = ui.window.use_keyed_state(id, ui.cx, |_, cx| {
            let mut f = Field::new("", cx);
            f.set(&first, cx);
            f
        });
        input.update(ui.cx, |f, _| f.placeholder = name.clone().into());
        inputs.push((name.clone(), input));
    }
    let tags = ui.window.use_keyed_state("add-tags", ui.cx, |_, cx| Field::new("", cx));
    tags.update(ui.cx, |f, _| f.placeholder = c);
    let send: super::Do = {
        let (at, inputs, tags) = (at.downgrade(), inputs.clone(), tags.clone());
        std::rc::Rc::new(move |cx| {
            let mut fields = json!({});
            for (name, input) in &inputs {
                fields[name.as_str()] = json!(input.read(cx).text());
            }
            let Some(word) =
                inputs.first().map(|(_, f)| f.read(cx).text().trim().to_owned()).filter(|w| !w.is_empty())
            else {
                return;
            };
            let args = json!({ "deck": deck, "model": model, "tags": tags.read(cx).text(), "fields": fields });
            let (at, inputs) = (at.clone(), inputs.clone());
            crate::store::act_then(
                "anki.add",
                args,
                move |reply, cx| match reply {
                    Ok(_) => {
                        for (_, input) in &inputs {
                            input.update(cx, |f, cx| f.set("", cx));
                        }
                        let text = crate::store::trf("mod-anki.ui.add.done", &[("word", &word)], cx);
                        let _ = at.update(cx, |p, cx| {
                            p.done = text;
                            cx.notify();
                        });
                    }
                    Err(f) => {
                        let why = crate::ui::refusal(&f, "mod-anki.error.anki", cx);
                        crate::local::fail("mod:anki", why, cx);
                    }
                },
                cx,
            );
        })
    };
    for (name, input) in inputs {
        el = el.child(kit::text(name, l.caption, l.dim)).child(input);
    }
    if d.at("add.check.ok").and_then(Value::as_bool) == Some(false) {
        let why = ui.tr(or(d, "add.check.reason", "mod-anki.add.refused"));
        el = el.child(kit::para(why, l.label, l.warning, 2));
    }
    el.child(tags)
        .child(
            kit::row()
                .gap(px(l.sm))
                .child(button("anki-add", "add_card", "mod-anki.ui.add.button", true, send, ui))
                .child(button(
                    "anki-paste",
                    "content_paste",
                    "mod-anki.ui.add.paste",
                    false,
                    go("anki", "anki.compose", json!({ "clipboard": true })),
                    ui,
                ))
                .child(kit::text(done, l.label, l.dim)),
        )
        .into_any_element()
}

fn slot(slot: &str, about: &str, ui: &mut Ui) -> Option<AnyElement> {
    if !slot.ends_with("daymark") || setting_on("mods.anki.daymarks", ui.output, ui.cx).as_bool() != Some(true) {
        return None;
    }
    let n = own("anki", ui).get("days")?.get(about)?.as_f64().filter(|n| *n > 0.0)?;
    let ink = super::data(2, ui.l).opacity(0.3 + 0.7 * (n / 100.0).min(1.0) as f32);
    Some(div().size(px(5.0)).rounded(px(1.0)).bg(ink).into_any_element())
}

fn desk(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("anki", ui);
    let line = if d.text("anki.state") == "ready" {
        ui.trf("mod-anki.ui.today", &[("n", &d.int("today.reviewed").to_string())])
    } else {
        place(&d, ui)
    };
    let top = title("mod-anki.ui.name", ui).child(kit::text(line, l.caption, l.dim).max_w(px(170.0)));
    let n = d.int("due.total");
    let streak = streak(&d, ui);
    let on = go("anki", "anki.review", json!({}));
    kit::focusable(div().id("desk-anki").cursor_pointer(), l)
        .w_full()
        .rounded(px(l.r_sm))
        .child(
            kit::col()
                .w_full()
                .gap(px(l.sm))
                .child(top)
                .child(
                    kit::row()
                        .gap(px(l.md))
                        .child(
                            kit::text(n.to_string(), l.display, if n > 0 { l.fg } else { l.dim })
                                .font_weight(l.medium()),
                        )
                        .child(counts(&d.at("due").cloned().unwrap_or_default(), "", ui)),
                )
                .child(kit::para(streak, l.caption, l.dim, 2))
                .child(heat(&d, 24, ui)),
        )
        .on_click(move |_, _, cx| on(cx))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use kurashi_client::json;

    #[test]
    fn a_line_breaks_after_a_space_and_between_wide_letters() {
        let runs = [json!({ "t": "to 猫と" }), json!({ "t": "犬", "r": "いぬ" })];
        let parts: Vec<_> = super::pieces(&runs).into_iter().map(|p| (p.0, p.1)).collect();
        let of = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(parts, [of("to ", ""), of("猫", ""), of("と", ""), of("犬", "いぬ")]);
    }
}
