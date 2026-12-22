//! Speaking instead of typing, voice commands and memos (docs/ux/voice.md of the main shell). The microphone is the
//! daemon's; while it is open, a mark on every screen says so.

use gpui::{
    AnyElement, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement,
    Styled, div,
    layer_shell::{Anchor, KeyboardInteractivity, Layer},
    prelude::FluentBuilder,
    px,
};
use kurashi_client::{Look as _, Role, Value, json};

use super::{
    BASE, Do, Glance, Native, PLAIN, Surface, Tile, ask, button, field, go, head, key, note, open, or, own, put,
    settings, state, sure, tabs, tick,
};
use crate::{
    icons::icon,
    island::Face,
    kit, store,
    ui::{Ui, hhmm, now_ms},
    windows::Spec,
};

pub const MOD: Native = Native {
    id: "voice",
    width: 560.0,
    glance,
    panel: Some(panel),
    face,
    expanded: Some(expanded),
    tile,
    peek,
    surfaces: &[Surface {
        name: "kurashi-voice-mic",
        doc: "mod.voice",
        spec: |d, _, cx| {
            let look = store::look(cx);
            d.on("mic.live").then(|| Spec {
                layer: Layer::Overlay,
                anchor: Anchor::TOP | Anchor::RIGHT,
                width: 2.0 * look.body + 3.0 * look.sm,
                height: look.body + 8.0,
                margin: [look.sm / 2.0, look.lg, 0.0, 0.0],
                zone: 0.0,
                keys: KeyboardInteractivity::None,
            })
        },
        draw: mark,
        ..PLAIN
    }],
    ..BASE
};

fn clock(ms: f64) -> String {
    let s = (ms / 1000.0).max(0.0) as i64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn recorded(rec: &Value) -> f64 {
    rec.num("before_ms") + rec.maybe("since_ms").map_or(0.0, |s| (now_ms() - s).max(0.0))
}

fn played(p: &Value) -> f64 {
    let at = p.num("offset_ms") + p.maybe("since_ms").map_or(0.0, |s| (now_ms() - s).max(0.0));
    p.maybe("duration_ms").map_or(at, |d| at.min(d))
}

fn said(say: Option<&Value>, ui: &mut Ui) -> SharedString {
    let Some(say) = say.filter(|s| s.has("key")) else { return "".into() };
    let fields: Vec<(String, String)> = say
        .get("fields")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(k, v)| (k.clone(), v.as_str().map_or_else(|| v.to_string(), str::to_owned)))
        .collect();
    let fields: Vec<(&str, &str)> = fields.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    ui.trf(&format!("mod-voice.did.{}", say.text("key")), &fields)
}

fn phase(d: &Value, ui: &mut Ui) -> SharedString {
    match or(d, "phase", "idle") {
        "listening" => ui.tr(&format!("mod-voice.ui.phase.listening.{}", or(d, "mode", "dictate"))),
        p => ui.tr(&format!("mod-voice.ui.phase.{p}")),
    }
}

fn busy(d: &Value) -> bool {
    matches!(d.text("phase"), "transcribing" | "cleaning" | "thinking")
}

fn ink(d: &Value, ui: &Ui) -> Hsla {
    let l = ui.l;
    match d.text("phase") {
        _ if d.on("mic.live") => l.error,
        "asking" => l.warning,
        "failed" => l.error,
        _ if d.has("speaking.level") || d.on("speaking") => l.secondary,
        _ => l.accent,
    }
}

/// What the turn came to, or what it asks.
fn outcome(d: &Value, ui: &mut Ui) -> SharedString {
    match d.text("phase") {
        "asking" => match said(d.at("asking.say"), ui) {
            s if s.is_empty() => ui.tr("mod-voice.ui.ask.generic"),
            s => s,
        },
        "done" | "failed" => match said(d.at("outcome.say"), ui) {
            s if s.is_empty() && d.has("outcome.reason") => ui.tr(d.text("outcome.reason")),
            s => s,
        },
        _ => "".into(),
    }
}

fn glyph(d: &Value) -> &'static str {
    match d.text("phase") {
        "asking" => "help",
        "done" => "check",
        "failed" => "error",
        _ if d.on("mic.live") => "mic",
        _ if busy(d) => "graphic_eq",
        _ => "mic",
    }
}

/// The disc that answers the voice: it swells with the level.
fn orb(d: &Value, side: f32, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let level = if d.on("mic.live") { d.num("mic.level") } else { d.num("speaking.level") }.clamp(0.0, 1.0) as f32;
    let level = ui.m.to("voice-level", level, Role::Fast);
    let ink = ink(d, ui);
    let s = side * (0.62 + 0.38 * level);
    div()
        .size(px(side))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(side / 2.0))
        .bg(ink.opacity(0.12))
        .child(
            div()
                .size(px(s))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(s / 2.0))
                .bg(ink.opacity(0.28))
                .border_2()
                .border_color(ink)
                .child(icon(glyph(d), side * 0.3, ink, true, l)),
        )
        .into_any_element()
}

fn mark(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let memo = own("voice", ui).text("mic.use") == "record";
    let name = ui.tr(if memo { "mod-voice.ui.mic.recording" } else { "mod-voice.ui.mic.on" });
    let tall = l.body + 8.0;
    kit::row()
        .id("mic")
        .role(gpui::Role::Status)
        .aria_label(name)
        .size_full()
        .justify_center()
        .gap(px(l.xs))
        .rounded(px(tall / 2.0))
        .border_1()
        .border_color(l.error)
        .bg(l.surface.opacity(0.92))
        .child(div().size(px(l.body * 0.6)).rounded(px(l.body * 0.3)).bg(l.error))
        .child(icon(if memo { "fiber_manual_record" } else { "mic" }, l.body, l.error, true, l))
        .into_any_element()
}

fn glance(ui: &mut Ui) -> Option<Glance> {
    let l = ui.l;
    let d = own("voice", ui);
    let live = d.on("mic.live");
    let memo = d.text("mic.use") == "record";
    let ready = d.at("ready").and_then(Value::as_bool) != Some(false);
    let mut text = String::new();
    if memo {
        let rec = own("voice.recordings", ui);
        text = clock(recorded(&rec["recording"]));
        if rec.has("recording.since_ms") {
            tick(ui);
        }
    }
    let press = match () {
        _ if memo => go("voice", "voice.record.stop", json!({})),
        _ if d.text("phase") == "asking" => open("voice"),
        _ if live => go("voice", "voice.stop", json!({})),
        _ => go("voice", "voice.listen", json!({ "mode": "dictate" })),
    };
    let name = match () {
        _ if memo => "fiber_manual_record",
        _ if live => "mic",
        _ if busy(&d) => "graphic_eq",
        _ if ready => "mic_none",
        _ => "mic_off",
    };
    let mut g = Glance::new(name, text.clone(), press, ui);
    if live || memo {
        (g.ink, g.filled) = (l.error, true);
    }
    g.dim = !ready;
    g.a11y = match () {
        _ if memo => ui.trf("mod-voice.ui.glance.recording", &[("time", &text)]),
        _ if live => format!("{}, {}", ui.tr("mod-voice.ui.mic.on"), phase(&d, ui)).into(),
        _ if ready => ui.tr("mod-voice.ui.glance.idle"),
        _ => ui.tr("mod-voice.ui.glance.setup"),
    };
    g.middle = Some(open("voice"));
    Some(g)
}

fn face(f: &mut Face, ui: &mut Ui) {
    let d = own("voice", ui);
    let rec = own("voice.recordings", ui);
    let memo = d.text("mic.use") == "record" || (or(&d, "phase", "idle") == "idle" && rec.has("recording"));
    if memo && d.text("phase") != "asking" {
        let word =
            ui.tr(if rec.on("recording.paused") { "mod-voice.ui.rec.paused" } else { "mod-voice.ui.rec.on" });
        f.icon = "fiber_manual_record".into();
        f.text = format!("{word}  {}", clock(recorded(&rec["recording"]))).into();
        if rec.has("recording.since_ms") {
            tick(ui);
        }
        return;
    }
    f.icon = glyph(&d).into();
    let line = outcome(&d, ui);
    f.text = match () {
        _ if !line.is_empty() => line,
        _ if busy(&d) && d.has("heard") => d.text("heard").to_owned().into(),
        _ if d.has("speaking") => ui.tr("mod-voice.ui.phase.speaking"),
        _ => phase(&d, ui),
    };
}

fn tile(ui: &mut Ui) -> Option<Tile> {
    let d = own("voice", ui);
    let live = d.on("mic.live");
    let memo = d.text("mic.use") == "record";
    let press: Do = match () {
        _ if memo => go("voice", "voice.record.stop", json!({})),
        _ if live => go("voice", "voice.stop", json!({})),
        _ => std::rc::Rc::new(|cx| {
            store::act("ui.close", json!({}), cx);
            ask("voice", "voice.listen", json!({ "mode": "dictate" }), cx);
        }),
    };
    let line = match () {
        _ if memo => ui.tr("mod-voice.ui.rec.on"),
        _ if live || or(&d, "phase", "idle") != "idle" => phase(&d, ui),
        _ if d.at("ready").and_then(Value::as_bool) == Some(false) && d.has("reason") => ui.tr(d.text("reason")),
        _ => ui.tr("mod-voice.tile.idle"),
    };
    Some(Tile {
        id: "voice",
        icon: "mic".into(),
        label: ui.tr("mod-voice.tile.label"),
        line,
        on: live,
        press,
        page: open("voice"),
    })
}

fn peek(ui: &mut Ui) -> Vec<SharedString> {
    let d = own("voice", ui);
    if !d.on("available") {
        return Vec::new();
    }
    let word = phase(&d, ui);
    let mut out =
        vec![if d.on("mic.live") { format!("{} · {word}", ui.tr("mod-voice.ui.mic.on")).into() } else { word }];
    if d.has("reason") {
        out.push(ui.tr(d.text("reason")));
    }
    if let Some(h) = d.list("history").first() {
        if h.has("heard") {
            out.push(format!("“{}”", h.text("heard").chars().take(60).collect::<String>()).into());
        }
        out.push(said(h.get("say"), ui));
    }
    out.push(if d.text("setup.recognizer.kind") == "cloud" {
        ui.trf("mod-voice.ui.peek.cloud", &[("host", d.text("setup.recognizer.host"))])
    } else {
        ui.trf("mod-voice.ui.peek.local", &[("model", d.text("setup.recognizer.model"))])
    });
    out.push(ui.tr("mod-voice.ui.peek.how"));
    out.retain(|line| !line.is_empty());
    out
}

const MODES: [(&str, &str); 3] = [
    ("dictate", "mod-voice.ui.mode.dictate"),
    ("command", "mod-voice.ui.mode.command"),
    ("ask", "mod-voice.ui.mode.ask"),
];

fn listen(mode: &str) -> Do {
    let target = if mode == "ask" { "ai" } else { "window" };
    go("voice", "voice.listen", json!({ "mode": mode, "target": target }))
}

/// Yes and no to a command that is asked about first.
fn answer(ui: &mut Ui) -> gpui::Div {
    let l = ui.l;
    let yes = go("voice", "voice.confirm", json!({ "yes": true }));
    let no = go("voice", "voice.confirm", json!({ "yes": false }));
    kit::row()
        .gap(px(l.sm))
        .child(button("voice-yes", "check", "mod-voice.ui.ask.yes", true, yes, ui))
        .child(button("voice-no", "close", "mod-voice.ui.ask.no", false, no, ui))
}

fn expanded(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("voice", ui);
    let rec = own("voice.recordings", ui);
    let (live, asking) = (d.on("mic.live"), d.text("phase") == "asking");
    let memo = rec.has("recording") && !asking;
    let mut words = kit::col().flex_1().min_w_0().gap(px(l.xs));
    if memo {
        let word =
            ui.tr(if rec.on("recording.paused") { "mod-voice.ui.rec.paused" } else { "mod-voice.ui.rec.on" });
        if rec.has("recording.since_ms") {
            tick(ui);
        }
        words = words.child(kit::text(word, l.title, l.fg).font_weight(l.bold())).child(kit::text(
            clock(recorded(&rec["recording"])),
            l.display,
            l.error,
        ));
    } else {
        let line = outcome(&d, ui);
        let word = if asking { line.clone() } else { phase(&d, ui) };
        let failed = d.text("phase") == "failed";
        words = words
            .child(kit::para(word, l.title, if failed { l.error } else { l.fg }, 3).font_weight(l.bold()))
            .when(d.has("heard"), |el| el.child(kit::para(format!("“{}”", d.text("heard")), l.body, l.dim, 4)))
            .when(!asking && !line.is_empty(), |el| {
                el.child(kit::para(line, l.body, if failed { l.error } else { l.fg }, 3))
            });
        if live && d.at("setup.recognizer.local").and_then(Value::as_bool) == Some(false) {
            let text = ui.trf("mod-voice.ui.cloud.sent", &[("host", d.text("setup.recognizer.host"))]);
            words = words.child(kit::para(text, l.caption, l.warning, 2));
        }
    }
    let mut el = kit::col()
        .w_full()
        .gap(px(l.md))
        .child(kit::row().w_full().gap(px(l.lg)).child(orb(&d, 112.0, ui)).child(words));
    if !memo && !asking {
        let at = MODES.iter().position(|m| m.0 == d.text("mode")).unwrap_or(0);
        el = el.child(tabs(
            "voice-mode",
            at,
            &MODES,
            move |i, cx| {
                if live {
                    ask("voice", "voice.cancel", json!({}), cx);
                }
                listen(MODES[i].0)(cx);
            },
            ui,
        ));
    }
    let mut keys = kit::row().gap(px(l.sm));
    if asking {
        keys = answer(ui);
    } else if memo {
        let label = if rec.on("recording.paused") { "mod-voice.ui.rec.resume" } else { "mod-voice.ui.rec.pause" };
        keys = keys
            .child(button(
                "voice-keep",
                "stop_circle",
                "mod-voice.ui.rec.stop",
                true,
                go("voice", "voice.record.stop", json!({})),
                ui,
            ))
            .child(button("voice-pause", "pause", label, false, go("voice", "voice.record.pause", json!({})), ui));
    } else if live || busy(&d) {
        if live {
            keys = keys.child(button(
                "voice-stop",
                "stop_circle",
                "mod-voice.ui.stop",
                true,
                go("voice", "voice.stop", json!({})),
                ui,
            ));
        }
        keys = keys.child(button(
            "voice-cancel",
            "close",
            "mod-voice.ui.cancel",
            false,
            go("voice", "voice.cancel", json!({})),
            ui,
        ));
    }
    keys = keys.child(button("voice-open", "", "mod-voice.ui.open", false, open("voice"), ui));
    el.child(keys).children(super::failed("voice", ui)).into_any_element()
}

#[derive(Default)]
struct Panel {
    tab: usize,
    asked: Option<i64>,
    mode: usize,
    /// The recording that is renamed, and the one a deletion is asked about.
    naming: String,
    dropping: String,
    /// The model a download is asked about: its kind and name.
    want: Option<(&'static str, String)>,
}

const TABS: [(&str, &str); 3] = [
    ("talk", "mod-voice.ui.tab.talk"),
    ("recordings", "mod-voice.ui.tab.recordings"),
    ("setup", "mod-voice.ui.tab.setup"),
];

fn panel(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("voice", ui);
    let at = state::<Panel>("voice-panel", ui);
    if !d.on("available") {
        let text = ui.tr("mod-voice.ui.loading");
        return note(text, ui);
    }
    let asked = d.int("tab.n");
    if at.read(ui.cx).asked != Some(asked) {
        let want = TABS.iter().position(|t| t.0 == d.text("tab.name"));
        let setup = d.at("ready").and_then(Value::as_bool) == Some(false) && !d.on("mic.live");
        let mode = MODES.iter().position(|m| m.0 == d.text("mode")).unwrap_or(0);
        at.update(ui.cx, |p, _| {
            let first = p.asked.replace(asked).is_none();
            p.tab = want.unwrap_or(if first && setup { 2 } else { p.tab });
            if first {
                p.mode = mode;
            }
        });
    }
    let tab = at.read(ui.cx).tab;
    let pick = at.clone();
    let row = tabs("voice-tab", tab, &TABS, move |i, cx| put(&pick, move |p: &mut Panel| p.tab = i)(cx), ui);
    let body = match tab {
        1 => recordings(&d, &at, ui),
        2 => setup(&d, &at, ui),
        _ => talk(&d, &at, ui),
    };
    kit::col().w_full().gap(px(l.md)).child(row).child(body).into_any_element()
}

fn talk(d: &Value, at: &gpui::Entity<Panel>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let live = d.on("mic.live") && d.text("mic.use") != "record";
    let mode = at.read(ui.cx).mode;
    let asking = d.text("phase") == "asking";
    let line = outcome(d, ui);
    let word = match or(d, "phase", "idle") {
        "asking" => line.clone(),
        "idle" if !d.has("speaking") => ui.tr("mod-voice.ui.talk.hint"),
        _ => phase(d, ui),
    };
    let press = if live { go("voice", "voice.stop", json!({})) } else { listen(MODES[mode].0) };
    let name = ui.tr(if live { "mod-voice.ui.talk.stop" } else { "mod-voice.ui.talk.start" });
    let orb = orb(d, 128.0, ui);
    let mut el = kit::col().w_full().items_center().gap(px(l.sm)).child(
        kit::focusable(div().id("voice-talk").cursor_pointer().rounded(px(64.0)), l)
            .role(gpui::Role::Button)
            .aria_label(name)
            .child(orb)
            .on_click(move |_, _, cx| press(cx)),
    );
    el = el
        .child(kit::para(word, l.body, l.fg, 3))
        .when(d.has("heard") && d.text("phase") != "idle", |el| {
            el.child(kit::para(format!("“{}”", d.text("heard")), l.label, l.dim, 3))
        })
        .when(!asking && !line.is_empty(), |el| el.child(kit::para(line, l.label, l.fg, 3)));
    if asking {
        el = el.child(answer(ui));
    }
    let pick = at.clone();
    let row = tabs("voice-kind", mode, &MODES, move |i, cx| put(&pick, move |p: &mut Panel| p.mode = i)(cx), ui);
    let hint = ui.tr(&format!("mod-voice.ui.mode.{}.hint", MODES[mode].0));
    el = el.child(row).child(kit::text(hint, l.caption, l.dim));
    if mode == 1 {
        let mut tries = kit::row().flex_wrap().justify_center().gap(px(l.xs));
        for name in ["timer", "dnd", "open", "task", "search", "lock"] {
            let text = ui.tr(&format!("mod-voice.ui.try.{name}"));
            tries = tries.child(div().px(px(l.sm)).py(px(2.0)).rounded(px(l.r_sm)).bg(l.high).child(kit::text(
                format!("“{text}”"),
                l.caption,
                l.dim,
            )));
        }
        el = el.child(tries);
    }
    let turns = d.list("history");
    if !turns.is_empty() {
        let mut list = kit::col().w_full().gap(px(l.xs)).child(head("mod-voice.ui.history", ui));
        for turn in turns.iter().take(3) {
            let id = turn["id"].clone();
            let glyph = match turn.text("mode") {
                "command" => "record_voice_over",
                "ask" => "voice_chat",
                _ => "keyboard_voice",
            };
            let text = or(turn, "text", turn.text("heard")).to_owned();
            let did = said(turn.get("say"), ui);
            let copy = go("voice", "voice.copy", json!({ "turn": id }));
            let mut row = kit::row()
                .w_full()
                .gap(px(l.sm))
                .child(icon(glyph, l.icon, l.dim, false, l))
                .child(
                    kit::col()
                        .flex_1()
                        .min_w_0()
                        .child(kit::para(text, l.label, l.fg, 2))
                        .child(kit::text(did, l.caption, l.dim)),
                )
                .child(key(
                    SharedString::from(format!("copy-{id}")),
                    "content_copy",
                    "mod-voice.action.copy",
                    copy,
                    ui,
                ));
            if turn.text("mode") == "dictate" && turn.has("text") {
                let again: Do = std::rc::Rc::new(move |cx| {
                    store::act("ui.close", json!({}), cx);
                    ask("voice", "voice.repeat", json!({ "turn": id }), cx);
                });
                row = row.child(key(
                    SharedString::from(format!("again-{}", turn["id"])),
                    "replay",
                    "mod-voice.action.repeat",
                    again,
                    ui,
                ));
            }
            list = list.child(kit::block(l).w_full().p(px(l.sm)).child(row));
        }
        el = el.child(list);
    }
    el.into_any_element()
}

fn size(bytes: f64, ui: &mut Ui) -> String {
    if bytes >= 1_048_576.0 {
        format!("{:.1} {}", bytes / 1_048_576.0, ui.tr("mod-voice.ui.unit.mb"))
    } else {
        format!("{:.0} {}", (bytes / 1024.0).max(1.0), ui.tr("mod-voice.ui.unit.kb"))
    }
}

fn recordings(d: &Value, at: &gpui::Entity<Panel>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let doc = own("voice.recordings", ui);
    let rec = doc.get("recording").filter(|r| !r.is_null());
    let (naming, dropping) = {
        let p = at.read(ui.cx);
        (p.naming.clone(), p.dropping.clone())
    };
    let name = ui.tr(if rec.is_some() { "mod-voice.ui.rec.stop" } else { "mod-voice.ui.rec.start" });
    let level = ui.m.to("voice-memo", d.num("mic.level") as f32, Role::Fast);
    let line = match rec {
        Some(rec) => {
            if rec.has("since_ms") {
                tick(ui);
            }
            clock(recorded(rec)).into()
        }
        None => name.clone(),
    };
    let hint = ui.tr("mod-voice.ui.rec.hint");
    let mut top = kit::row()
        .w_full()
        .gap(px(l.md))
        .child(
            kit::focusable(div().id("voice-record").cursor_pointer(), l)
                .role(gpui::Role::Button)
                .aria_label(name)
                .size(px(48.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(24.0))
                .border_2()
                .border_color(l.error)
                .child(match rec {
                    Some(_) => div().size(px(18.0)).rounded(px(3.0)).bg(l.error),
                    None => div().size(px(32.0)).rounded(px(16.0)).bg(l.error),
                })
                .on_click(|_, _, cx| ask("voice", "voice.record", json!({}), cx)),
        )
        .child(
            kit::col()
                .flex_1()
                .min_w_0()
                .gap(px(l.xs))
                .child(kit::text(line, l.title, l.fg).font_weight(l.medium()))
                .child(match rec {
                    Some(_) => kit::meter(level, 240.0, 4.0, l.error, l),
                    None => kit::para(hint, l.caption, l.dim, 2),
                }),
        );
    if let Some(rec) = rec {
        let label = if rec.on("paused") { "mod-voice.ui.rec.resume" } else { "mod-voice.ui.rec.pause" };
        let on = go("voice", "voice.record.pause", json!({}));
        top = top.child(button(
            "voice-hold",
            if rec.on("paused") { "fiber_manual_record" } else { "pause" },
            label,
            false,
            on,
            ui,
        ));
    }
    let mut el = kit::col().w_full().gap(px(l.md)).child(kit::block(l).w_full().child(top));
    let list = doc.list("list");
    if list.is_empty() && rec.is_none() {
        let text = ui.tr("mod-voice.ui.rec.empty");
        el = el.child(kit::empty("graphic_eq", text, l));
    }
    for r in list {
        let id = r.text("id").to_owned();
        let part = |of: &str| SharedString::from(format!("{of}-{id}"));
        let playing = doc.get("playing").filter(|p| p.text("id") == id);
        let runs = playing.is_some_and(|p| p.has("since_ms"));
        if runs {
            ui.tick = Some(200);
        }
        let long = r.num("duration_ms");
        let made = super::day_of(r.num("created_ms") / 1000.0);
        let when = format!("{}, {}", super::short_day(made, ui), hhmm(r.num("created_ms")));
        let named = r.has("title");
        let title = if named { r.text("title").to_owned() } else { when.clone() };
        let length = playing.map_or_else(|| clock(long), |p| format!("{} / {}", clock(played(p)), clock(long)));
        let bytes = size(r.num("bytes"), ui);
        let meta = ui.trf(
            "mod-voice.ui.rec.meta",
            &[("when", if named { &when } else { "" }), ("length", &length), ("size", &bytes)],
        );
        let meta = meta.trim_start_matches(" · ").to_owned();
        let press = if runs {
            go("voice", "voice.pause", json!({}))
        } else {
            go("voice", "voice.play", json!({ "id": id }))
        };
        let act = |action: &'static str| go("voice", action, json!({ "id": id }));
        let words: AnyElement = if naming == id {
            let (this, of) = (at.clone(), id.clone());
            let field = field(
                "voice-name",
                "mod-voice.action.rename",
                move |text, cx| {
                    ask("voice", "voice.rename", json!({ "id": of, "title": text }), cx);
                    put(&this, |p: &mut Panel| p.naming.clear())(cx);
                },
                ui,
            );
            field.into_any_element()
        } else {
            kit::text(title, l.body, l.fg).font_weight(l.medium()).into_any_element()
        };
        let mut keys = kit::row().gap(px(2.0)).flex_none();
        if r.has("transcript") {
            keys = keys
                .child(key(part("copy"), "content_copy", "mod-voice.action.copy_text", act("voice.copy_text"), ui))
                .child(key(part("share"), "smart_toy", "mod-voice.action.share", act("voice.share"), ui));
        } else if !r.on("transcribing") {
            keys = keys.child(key(
                part("words"),
                "subtitles",
                "mod-voice.action.transcribe",
                act("voice.transcribe"),
                ui,
            ));
        }
        let (a, b) = (id.clone(), id.clone());
        keys = keys
            .child(key(
                part("name"),
                "edit",
                "mod-voice.action.rename",
                put(at, move |p: &mut Panel| p.naming = a.clone()),
                ui,
            ))
            .child(key(
                part("drop"),
                "delete",
                "mod-voice.action.delete",
                put(at, move |p: &mut Panel| p.dropping = b.clone()),
                ui,
            ));
        // The wave: a press plays from there.
        let peaks: Vec<f64> = r.list("peaks").iter().filter_map(Value::as_f64).collect();
        let done = playing.map_or(-1.0, |p| played(p) / long.max(1.0));
        let mut wave = kit::row().w_full().h(px(32.0)).gap(px(1.0));
        for (i, peak) in peaks.iter().enumerate() {
            let share = i as f64 / peaks.len() as f64;
            let from = json!({ "id": id, "from_ms": (share * long).round() });
            wave = wave.child(
                div()
                    .id(SharedString::from(format!("wave-{id}-{i}")))
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .child(
                        div()
                            .w_full()
                            .h(px((peak * 32.0).clamp(2.0, 32.0) as f32))
                            .rounded(px(1.0))
                            .bg(l.accent.opacity(if share <= done { 1.0 } else { 0.5 })),
                    )
                    .on_click(move |_, _, cx| ask("voice", "voice.play", from.clone(), cx)),
            );
        }
        let mut card = kit::block(l).w_full().p(px(l.sm)).gap(px(l.xs)).child(
            kit::row()
                .w_full()
                .gap(px(l.sm))
                .child(key(
                    part("play"),
                    if runs { "pause" } else { "play_arrow" },
                    if runs { "mod-voice.action.pause" } else { "mod-voice.action.play" },
                    press,
                    ui,
                ))
                .child(kit::col().flex_1().min_w_0().child(words).child(kit::text(meta, l.caption, l.dim)))
                .child(keys),
        );
        if !peaks.is_empty() {
            card = card.child(wave);
        }
        if r.on("transcribing") {
            let text = ui.tr("mod-voice.ui.rec.transcribing");
            card = card.child(note(text, ui));
        } else if r.has("transcript") {
            card = card.child(kit::para(r.text("transcript").to_owned(), l.label, l.dim, 6));
        }
        if dropping == id {
            let (question, yes, no) = (
                ui.tr("mod-voice.ui.rec.delete_ask"),
                ui.tr("mod-voice.action.delete"),
                ui.tr("mod-voice.ui.cancel"),
            );
            card = card.child(sure(
                "voice-drop",
                question,
                yes,
                no,
                act("voice.delete"),
                put(at, |p: &mut Panel| p.dropping.clear()),
                ui,
            ));
        }
        el = el.child(card);
    }
    if !list.is_empty() {
        let (n, days) = (doc.int("count"), doc.int("keep_days"));
        let k = format!(
            "mod-voice.ui.rec.footer{}{}",
            if n == 1 { ".one" } else { "" },
            if days > 0 { ".keep" } else { "" }
        );
        let bytes = size(doc.num("total_bytes"), ui);
        let text = ui.trf(&k, &[("n", &n.to_string()), ("size", &bytes), ("days", &days.to_string())]);
        el = el.child(kit::text(text, l.caption, l.dim));
    }
    el.into_any_element()
}

fn setup(d: &Value, at: &gpui::Entity<Panel>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let status = |name: &str, ok: bool, line: SharedString, ui: &mut Ui| {
        let title = ui.tr(name);
        kit::row()
            .w_full()
            .items_start()
            .gap(px(l.sm))
            .child(icon(
                if ok { "check_circle" } else { "error" },
                l.icon,
                if ok { l.success } else { l.warning },
                true,
                l,
            ))
            .child(
                kit::col()
                    .flex_1()
                    .min_w_0()
                    .child(kit::text(title, l.body, l.fg).font_weight(l.medium()))
                    .child(kit::para(line, l.caption, l.dim, 4)),
            )
    };
    let r = d.at("setup.recognizer").cloned().unwrap_or_default();
    let (model, mb, pct) = (r.text("model").to_owned(), r.int("mb").to_string(), r.int("progress").to_string());
    let line = match r.text("state") {
        _ if r.text("kind") == "cloud" => ui.trf("mod-voice.ui.setup.cloud", &[("host", r.text("host"))]),
        "no_program" => ui.tr("mod-voice.error.no_whisper"),
        "fetching" => ui.trf("mod-voice.ui.setup.fetching", &[("model", &model), ("pct", &pct)]),
        "failed" => ui.tr(or(&r, "reason", "mod-voice.error.fetch")),
        "no_model" => ui.trf("mod-voice.ui.setup.no_model", &[("model", &model), ("mb", &mb)]),
        _ => ui.trf("mod-voice.ui.setup.local", &[("model", &model)]),
    };
    let mut el = kit::col().w_full().gap(px(l.md)).child(status(
        "mod-voice.ui.setup.recognizer",
        r.text("state") == "ready",
        line,
        ui,
    ));
    if let Some((kind, name)) = at.read(ui.cx).want.clone() {
        let question = if kind == "voice" {
            ui.trf("mod-voice.ui.setup.consent_voice", &[("voice", &name)])
        } else {
            let mb = d.list("models").iter().find(|m| m.text("id") == name).map_or(0, |m| m.int("mb")).to_string();
            ui.trf("mod-voice.ui.setup.consent", &[("model", &name), ("mb", &mb)])
        };
        let (yes, no) = (ui.tr("mod-voice.ui.setup.download"), ui.tr("mod-voice.ui.setup.not_now"));
        let close = put(at, |p: &mut Panel| p.want = None);
        let (get, done) = (go("voice", "voice.fetch", json!({ "kind": kind, "name": name })), close.clone());
        let on: Do = std::rc::Rc::new(move |cx| {
            get(cx);
            done(cx);
        });
        el = el.child(sure("voice-get", question, yes, no, on, close, ui));
    }
    if r.text("kind") != "cloud" {
        let mut list = kit::col().w_full().gap(px(2.0));
        for m in d.list("models") {
            let id = m.text("id").to_owned();
            let (have, on) = (m.on("have"), m.on("active"));
            let mut words = format!("{id}  ·  {} {}", m.int("mb"), ui.tr("mod-voice.ui.unit.mb"));
            if m.on("english") {
                words += &format!("  ·  {}", ui.tr("mod-voice.ui.setup.english"));
            }
            if m.has("progress") {
                words += &format!("  ·  {} %", m.int("progress"));
            }
            let part = |of: &str| SharedString::from(format!("{of}-{id}"));
            let of = json!({ "kind": "model", "name": id });
            let mut row = kit::row()
                .w_full()
                .gap(px(l.xs))
                .child(kit::text(words, l.label, if on { l.fg } else { l.dim }).flex_1());
            row = match () {
                _ if m.has("progress") => row.child(button(
                    part("stop"),
                    "close",
                    "mod-voice.ui.cancel",
                    false,
                    go("voice", "voice.fetch.cancel", of),
                    ui,
                )),
                _ if on && have => {
                    let text = ui.tr("mod-voice.ui.setup.in_use");
                    row.child(icon("check", l.icon, l.accent, false, l))
                        .child(kit::text(text, l.label, l.fg).flex_none())
                }
                _ if have => row
                    .child(button(
                        part("use"),
                        "",
                        "mod-voice.ui.setup.use",
                        false,
                        go("voice", "voice.model", json!({ "name": id })),
                        ui,
                    ))
                    .child(key(
                        part("drop"),
                        "delete",
                        "mod-voice.ui.setup.remove",
                        go("voice", "voice.forget", of),
                        ui,
                    )),
                _ => {
                    let name = id.clone();
                    let want = put(at, move |p: &mut Panel| p.want = Some(("model", name.clone())));
                    row.child(button(part("get"), "download", "mod-voice.ui.setup.get", false, want, ui))
                }
            };
            list = list.child(row);
        }
        el = el.child(list);
    }
    let sp = d.at("setup.speech").cloned().unwrap_or_default();
    let (voice, pct) = (sp.text("voice").to_owned(), sp.int("progress").to_string());
    let lacks = matches!(sp.text("state"), "no_voice" | "failed");
    let line = match sp.text("state") {
        "no_program" => ui.tr("mod-voice.error.no_piper"),
        "fetching" => ui.trf("mod-voice.ui.setup.fetching", &[("model", &voice), ("pct", &pct)]),
        _ if lacks => ui.trf("mod-voice.ui.setup.no_voice", &[("voice", &voice)]),
        _ => ui.trf("mod-voice.ui.setup.voice", &[("voice", &voice)]),
    };
    el = el.child(status("mod-voice.ui.setup.speech", sp.text("state") == "ready", line, ui));
    if lacks {
        let want = put(at, move |p: &mut Panel| p.want = Some(("voice", voice.clone())));
        el = el.child(kit::row().child(button(
            "voice-voice",
            "download",
            "mod-voice.ui.setup.get_voice",
            false,
            want,
            ui,
        )));
    }
    let typing = or(d, "setup.typing.state", "ready").to_owned();
    let line = ui.tr(&format!("mod-voice.ui.setup.typing.{typing}"));
    el = el.child(status("mod-voice.ui.setup.typing", typing == "ready", line, ui));
    let (mic, name) = (or(d, "setup.microphone.state", "unknown"), d.text("setup.microphone.name"));
    let mic = match mic {
        "ready" if name.is_empty() => "unknown",
        "muted" if name.is_empty() => "none",
        mic => mic,
    };
    let line = ui.trf(&format!("mod-voice.ui.setup.mic.{mic}"), &[("name", name)]);
    el = el.child(status("mod-voice.ui.setup.microphone", matches!(mic, "ready" | "unknown"), line, ui));
    let text = ui.tr("mod-voice.ui.setup.privacy");
    el.child(kit::para(text, l.caption, l.dim, 6))
        .child(kit::row().child(button(
            "voice-settings",
            "settings",
            "mod-voice.ui.setup.settings",
            false,
            settings("mods.voice.language"),
            ui,
        )))
        .into_any_element()
}
