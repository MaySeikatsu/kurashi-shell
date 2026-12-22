//! Projects that are open in a multiplexer, and where they open (docs/ux/sessions.md of the main shell).

use el::{
    AnyElement, FocusHandle, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div,
    layer_shell::{Anchor, KeyboardInteractivity, Layer},
    prelude::FluentBuilder,
    px,
};
use kurashi_client::{Look as _, Value, json};

use super::{BASE, Glance, Native, PLAIN, Surface, ask, entry, go, key, note, open, or, own, put, state};
use crate::{
    kit, local,
    ui::Ui,
    windows::{self, Spec},
};

pub const MOD: Native = Native {
    id: "sessions",
    width: 460.0,
    glance,
    panel: Some(panel),
    surfaces: &[Surface {
        name: "kurashi-sessions-chooser",
        doc: "mod.sessions",
        spec: |d, out, cx| {
            let choosing = d.get("choosing").filter(|c| !c.is_null())?;
            let here = match choosing.text("output") {
                "" => windows::focused(cx).is_some_and(|on| on == out.name),
                on => on == &*out.name,
            };
            here.then(|| Spec {
                layer: Layer::Overlay,
                anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
                width: 0.0,
                height: 0.0,
                margin: [0.0; 4],
                zone: -1.0,
                keys: KeyboardInteractivity::Exclusive,
            })
        },
        draw: chooser,
        ..PLAIN
    }],
    ..BASE
};

fn missing(d: &Value) -> bool {
    d.text("noren.state") == "missing"
}

fn glance(ui: &mut Ui) -> Option<Glance> {
    let d = own("sessions", ui);
    let name = d.text("current.name").to_owned();
    let mut g = Glance::new("work", if missing(&d) { String::new() } else { name.clone() }, open("sessions"), ui);
    g.dim = missing(&d);
    g.a11y = match () {
        _ if missing(&d) => ui.tr("sessions.widget.missing"),
        _ if name.is_empty() => ui.tr("sessions.widget.none"),
        _ => ui.trf("sessions.widget", &[("name", &name)]),
    };
    Some(g)
}

#[derive(Default)]
struct Seen {
    read: bool,
}

fn panel(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("sessions", ui);
    let seen = state::<Seen>("sessions", ui);
    if !d.is_null() && !missing(&d) && !seen.read(ui.cx).read {
        seen.update(ui.cx, |s, _| s.read = true);
        ask("sessions", "sessions.refresh", json!({}), ui.cx);
    }
    let desk = d.on("desk.available");
    let project = d.text("current.project").to_owned();
    let current = d.text("current.name").to_owned();
    let saved = d.get("desks").and_then(|s| s.get(&project)).filter(|_| !project.is_empty()).cloned();
    let mut top = super::title("sessions.panel.title", ui);
    if !missing(&d) {
        if desk && !project.is_empty() {
            let a11y = ui.trf("sessions.panel.save.a11y", &[("name", &current)]);
            let save = go("sessions", "sessions.desk.save", json!({ "project": project }));
            top = top.child(
                kit::icon_button("sessions-save", "save", a11y, 28.0, false, l).on_click(move |_, _, cx| save(cx)),
            );
            if saved.is_some() && !d.on("restoring") {
                let back = go("sessions", "sessions.desk.restore", json!({ "project": project }));
                top = top.child(key("sessions-restore", "restore", "sessions.panel.restore", back, ui));
            }
        }
        top = top.child(key(
            "sessions-read",
            "refresh",
            "sessions.panel.refresh",
            go("sessions", "sessions.refresh", json!({})),
            ui,
        ));
    }
    let line = match () {
        _ if missing(&d) => ui.tr(or(&d, "noren.reason", "sessions.state.missing")),
        _ if d.on("restoring") => ui.tr("sessions.panel.restoring"),
        _ if d.has("notice.key") => ui.trf(d.text("notice.key"), &[("detail", d.text("notice.detail"))]),
        _ if !desk && d.has("desk.reason") => ui.tr(d.text("desk.reason")),
        _ if !current.is_empty() => {
            let mut line = ui.trf("sessions.panel.current", &[("name", &current)]).to_string();
            if let Some(saved) = &saved {
                line +=
                    &format!(" · {}", ui.trf("sessions.panel.desk", &[("n", &saved.int("windows").to_string())]));
            }
            line.into()
        }
        _ => ui.tr("sessions.panel.no_current"),
    };
    let mut el = kit::col().w_full().gap(px(l.sm)).child(top).child(kit::para(line, l.label, l.dim, 4));
    let list = d.list("entries");
    if d.text("noren.state") == "loading" && list.is_empty() {
        let text = ui.tr("sessions.state.loading");
        el = el.child(note(text, ui));
    } else if !missing(&d) && list.is_empty() {
        let (text, sub) = (ui.tr("sessions.panel.empty"), ui.tr("sessions.panel.empty.sub"));
        el = el.child(kit::empty("work", text, l).child(kit::para(sub, l.label, l.dim, 2)));
    }
    for e in list {
        let id = e.text("key").to_owned();
        let part = |of: &str| SharedString::from(format!("{of}-{id}"));
        let session = e.text("kind") == "session";
        let live = matches!(e.text("state"), "attached" | "running");
        let gone = e.on("missing");
        let glyph = match e.text("state") {
            _ if e.on("pinned") => "push_pin",
            "attached" => "terminal",
            "running" => "play_arrow",
            "exited" => "history",
            _ if e.text("kind") == "config" => "settings",
            _ => "folder",
        };
        let word = match e.text("state") {
            _ if gone => ui.tr("sessions.launcher.missing_dir"),
            "idle" if e.text("kind") == "config" => ui.tr("sessions.state.config"),
            "idle" => ui.tr("sessions.state.folder"),
            state => ui.tr(&format!("sessions.state.{state}")),
        };
        let detail = if e.has("dir") { format!("{word} · {}", e.text("dir")) } else { word.to_string() };
        let args = json!({ "key": id, "output": ui.output });
        let project = json!({ "project": match e.text("path") { "" => format!("session:{}", e.text("name")), p => p.to_owned() } });
        let mut keys = kit::row().flex_none();
        if e.on("desk") && desk {
            keys = keys.child(key(
                part("desk"),
                "restore",
                "sessions.panel.restore",
                go("sessions", "sessions.desk.restore", project.clone()),
                ui,
            ));
        }
        let of = json!({ "key": id });
        let label = if e.on("pinned") { "sessions.panel.unpin" } else { "sessions.panel.pin" };
        keys = keys.child(key(
            part("pin"),
            if e.on("pinned") { "keep_off" } else { "push_pin" },
            label,
            go("sessions", "sessions.pin", of.clone()),
            ui,
        ));
        if session && e.text("state") != "idle" {
            keys = keys.child(key(
                part("snap"),
                "backup",
                "sessions.panel.snapshot",
                go("sessions", "sessions.snapshot", of.clone()),
                ui,
            ));
        }
        if session && live {
            let armed = local::of(ui.cx).armed == "sessions-kill" && seen_kill(&id, ui);
            let a11y = ui.tr(if armed { "sessions.panel.kill.confirm" } else { "sessions.panel.kill" });
            let (this, of) = (id.clone(), of.clone());
            let last = state::<String>("sessions-kill", ui);
            keys = keys.child(kit::icon_button(part("kill"), "stop_circle", a11y, 28.0, armed, l).on_click(
                move |_, _, cx| {
                    let same = *last.read(cx) == this;
                    last.update(cx, |last, _| *last = this.clone());
                    // (a press on another session is that one's first)
                    if !same {
                        local::change(cx, |l| l.armed = Default::default());
                    }
                    if local::armed("sessions-kill", cx) {
                        ask("sessions", "sessions.kill", of.clone(), cx);
                    }
                },
            ));
        }
        if e.has("open_in") {
            keys = keys.child(key(
                part("ask"),
                "history",
                "sessions.panel.ask_again",
                go("sessions", "sessions.forget", project),
                ui,
            ));
        }
        let line = kit::line(part("open"), Some(glyph), e.text("name").to_owned(), detail, false, l)
            .flex_1()
            .when(gone, |el| el.opacity(crate::ink::faded(0.55)))
            .when(!gone, |el| el.on_click(move |_, _, cx| ask("sessions", "sessions.open", args.clone(), cx)));
        el = el.child(kit::row().w_full().child(line).child(keys));
    }
    el.into_any_element()
}

fn seen_kill(id: &str, ui: &mut Ui) -> bool {
    state::<String>("sessions-kill", ui).read(ui.cx) == id
}

#[derive(Default)]
struct Choice {
    focus: Option<FocusHandle>,
    of: String,
    remember: bool,
    desk: bool,
}

/// "Open in…": a card in the middle of the output that asks where a project goes.
fn chooser(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("sessions", ui);
    let c = d["choosing"].clone();
    let at = state::<Choice>("chooser", ui);
    if at.read(ui.cx).focus.is_none() {
        let focus = ui.cx.focus_handle();
        ui.window.focus(&focus, ui.cx);
        at.update(ui.cx, |c, _| c.focus = Some(focus));
    }
    if at.read(ui.cx).of != c.text("key") {
        at.update(ui.cx, |s, _| {
            s.of = c.text("key").to_owned();
            s.remember = false;
            s.desk = c.on("restore");
        });
    }
    let (focus, remember, desk) = {
        let c = at.read(ui.cx);
        (c.focus.clone(), c.remember, c.desk)
    };
    let shell = entry("terminal", ui).text("state") == "enabled";
    let choose = |via: &str| {
        let mut args = json!({ "via": via, "remember": remember });
        if c.on("desk") {
            args["desk"] = json!(desk);
        }
        args
    };
    let mut rows = kit::col().w_full();
    let mut ways: Vec<Value> = Vec::new();
    for (i, t) in d.list("targets").iter().enumerate() {
        let id = t.text("id");
        let mut on = !t.has("reason");
        let (glyph, sub) = match id {
            "kurashi" => {
                on = shell;
                (
                    "terminal",
                    ui.tr(if shell { "sessions.target.kurashi.sub" } else { "sessions.target.kurashi.off" }),
                )
            }
            "window" if t.has("reason") => ("open_in_new", ui.tr(t.text("reason"))),
            "window" => ("open_in_new", ui.trf("sessions.target.window.sub", &[("program", t.text("program"))])),
            _ => ("desktop_windows", ui.trf("sessions.target.other.sub", &[("program", id)])),
        };
        let label = ui.tr(t.text("label"));
        let args = choose(id);
        ways.push(if on { args.clone() } else { Value::Null });
        let row = kit::line(("way", i), Some(glyph), label, sub, false, l)
            .child(kit::text((i + 1).to_string(), l.caption, l.dim).flex_none());
        rows = rows.child(match on {
            true => row.on_click(move |_, _, cx| ask("sessions", "sessions.choose", args.clone(), cx)),
            false => row.opacity(crate::ink::faded(0.5)),
        });
    }
    let mut ticks = vec![("remember", "sessions.step.remember", remember)];
    if c.on("desk") {
        ticks.push(("desk", "sessions.step.desk", desk));
    }
    rows = rows.child(div().h(px(l.xs))).child(kit::separator(l)).child(div().h(px(l.xs)));
    for (id, label, on) in ticks {
        let label = ui.tr(label);
        let flip = put(&at, move |c: &mut Choice| match id {
            "desk" => c.desk = !on,
            _ => c.remember = !on,
        });
        rows = rows.child(
            kit::line(id, Some(if on { "check_box" } else { "check_box_outline_blank" }), label, "", false, l)
                .role(el::Role::CheckBox)
                .on_click(move |_, _, cx| flip(cx)),
        );
    }
    let title = ui.trf("sessions.step.title", &[("name", c.text("name"))]);
    let keys = ui.tr("sessions.step.keys");
    let shared = (c.text("state") == "attached").then(|| ui.tr("sessions.step.shared"));
    let cancel =
        key("way-close", "close", "sessions.step.cancel", go("sessions", "sessions.cancel", json!({})), ui);
    let (ground, _) = ui.ground("popup.bg", l.surface);
    let p = ui.m.enter("chooser", 0.0, 1.0, kurashi_client::Role::Effects).clamp(0.0, 1.0);
    let card = kit::col()
        .id("chooser")
        .role(el::Role::Dialog)
        .aria_label(title.clone())
        .w(px(460.0))
        .p(px(l.lg))
        .gap(px(l.xs))
        .rounded(px(l.r_lg))
        .bg(ground)
        .border_1()
        .border_color(l.c("popup.border", l.line))
        .opacity(p)
        .on_mouse_down(el::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(kit::text(title, l.title, l.fg).font_weight(l.bold()))
        .when(c.has("dir"), |el| el.child(kit::text(c.text("dir").to_owned(), l.caption, l.dim)))
        .children(shared.map(|text| kit::para(text, l.caption, l.dim, 2)))
        .child(div().h(px(l.xs)))
        .child(rows)
        .child(kit::row().w_full().child(kit::text(keys, l.caption, l.dim).flex_1()).child(cancel));
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .when_some(focus, |el, focus| el.track_focus(&focus))
        .on_key_down(move |e, window, cx| match e.keystroke.key.as_str() {
            "escape" => ask("sessions", "sessions.cancel", json!({}), cx),
            key => match key.parse::<usize>().ok().and_then(|n| ways.get(n.checked_sub(1)?)) {
                Some(args) if !args.is_null() => ask("sessions", "sessions.choose", args.clone(), cx),
                _ => crate::keys::tab(e, window, cx),
            },
        })
        .on_mouse_down(el::MouseButton::Left, |_, _, cx| ask("sessions", "sessions.cancel", json!({}), cx))
        .child(card)
        .into_any_element()
}
