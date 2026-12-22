//! What stands on a bar: one function per module of `runtime.layout`. A module draws from its document and sends its
//! action; which modules there are, and where, is the daemon's.

use std::{cell::Cell, rc::Rc, time::Instant};

use gpui::{
    AnyElement, App, Bounds, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point,
    Role as A11y, SharedString, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};
use kurashi_client::{Edge, Look as _, Role, Value, json, layout::Module};

use crate::{
    controls::{self, control},
    icons::icon,
    kit,
    local::{self, Press},
    peek::Peek,
    showcase, store,
    ui::{self, Ui, act, app_icon, placed},
};

/// How much room a module may take.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Full,
    /// All of it too, only to be measured beside the short one: nothing of it is on its way.
    Loose,
    /// Its glyph without its words.
    Tight,
}

/// The bar a module stands on.
#[derive(Clone, Copy)]
pub struct Place {
    pub edge: Edge,
    pub thick: f32,
    /// Where the bar's window starts on its output.
    pub origin: Point<Pixels>,
    pub form: Form,
}

/// Whether a module has a short form.
pub fn shortens(id: &str) -> bool {
    !(matches!(id, "workspaces" | "clock" | "keyboard" | "quick" | "tray" | "session" | "launcher")
        || id.starts_with("sidebar_"))
}

/// Those whose length is whatever there is to say give way before the others lose their words.
pub fn elastic(id: &str) -> bool {
    matches!(id, "island" | "windows") || id.strip_prefix("mod:").is_some_and(crate::mods::elastic)
}

impl Place {
    fn side(&self) -> bool {
        self.edge.is_side()
    }

    fn tight(&self) -> bool {
        self.form == Form::Tight
    }
}

pub fn module(m: &Module, at: Place, ui: &mut Ui) -> Option<AnyElement> {
    let id = m.id.as_str();
    let inner = match id {
        "island" => crate::island::island(at, ui),
        "workspaces" => workspaces(at, ui),
        "windows" => windows(at, ui),
        "clock" => clock(at, ui),
        "keyboard" => keyboard(at, ui),
        "recorder" => recorder(at, ui),
        "quick" => quick(at, ui),
        "tray" => tray(at, ui),
        "session" => session(at, ui),
        "volume_level" | "brightness_level" => level(id, at, ui),
        "launcher" => Some(key("launcher", "apps", "layout.module.launcher", false, at, ui, |_, cx| {
            store::act("launcher.toggle", json!({}), cx)
        })),
        _ if id.starts_with("mod:") => crate::mods::module(&id[4..], at, ui),
        _ => match id.strip_prefix("sidebar_") {
            Some(side) => Some(sidebar(side, at, ui)),
            None => switch(id, at, ui),
        },
    }?;
    Some(slot(id, inner, at, ui))
}

/// The module's place: a press is remembered with its rectangle, a right press opens the module's menu.
fn slot(id: &str, inner: AnyElement, at: Place, ui: &Ui) -> AnyElement {
    let rect = Rc::new(Cell::new(Bounds::default()));
    let id = SharedString::from(id.to_owned());
    let note = {
        let (rect, output) = (rect.clone(), SharedString::from(ui.output.to_owned()));
        move |cx: &mut App| {
            let rect = rect.get();
            let press = Press {
                output: output.clone(),
                edge: at.edge,
                rect: Bounds::new(rect.origin + at.origin, rect.size),
                at: Instant::now(),
            };
            local::note(press, cx);
        }
    };
    let (menu, by_key) = (note.clone(), note.clone());
    let peek = {
        let (rect, id) = (rect.clone(), id.clone());
        let output = SharedString::from(ui.output.to_owned());
        move |over: bool, cx: &mut App| {
            let rect = rect.get();
            let rect = Bounds::new(rect.origin + at.origin, rect.size);
            crate::peek::rest(Peek { id: id.clone(), output: output.clone(), edge: at.edge, rect }, over, cx);
        }
    };
    div()
        .id(SharedString::from(format!("slot-{id}")))
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .map(|el| if at.side() { el.w(px(at.thick)) } else { el.h(px(at.thick)) })
        .child(inner)
        .child(placed(rect))
        .on_hover(move |over, _, cx| peek(*over, cx))
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            crate::peek::hide(cx);
            note(cx);
        })
        .on_key_down(move |e, _, cx| {
            if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                by_key(cx);
            }
        })
        .on_mouse_down(MouseButton::Right, move |_, _, cx| {
            crate::peek::hide(cx);
            menu(cx);
            store::act("tray.menu.open", json!({ "id": format!("module:{id}") }), cx);
        })
        .into_any_element()
}

/// One glyph to press.
fn key(
    id: &'static str,
    name: &str,
    label: &str,
    lit: bool,
    at: Place,
    ui: &mut Ui,
    then: impl Fn(&gpui::ClickEvent, &mut App) + 'static,
) -> AnyElement {
    let label = ui.tr(if showcase::on() && id == "launcher" { "launcher.search" } else { label });
    if showcase::on() && !at.side() {
        let l = ui.l;
        return word(id, label.clone(), lit, at, l)
            .child(kit::text(label, l.body, if lit { l.on_accent } else { l.c("bar.fg", l.fg) }))
            .on_click(move |e, _, cx| then(e, cx))
            .into_any_element();
    }
    kit::icon_button(id, name, label, at.thick - 6.0, lit, ui.l)
        .on_click(move |e, _, cx| then(e, cx))
        .into_any_element()
}

/// A module set in words: the ground they stand on.
fn word(
    id: &'static str,
    a11y: SharedString,
    lit: bool,
    at: Place,
    l: &crate::look::Look,
) -> gpui::Stateful<gpui::Div> {
    let clear = l.high.opacity(0.0);
    kit::press(id, if lit { l.accent } else { clear }, if lit { l.accent } else { l.high }, l.highest, l)
        .role(A11y::Button)
        .aria_label(a11y)
        .h(px(at.thick - 6.0))
        .px(px(l.sm))
        .rounded(px(l.r_sm))
}

/// A switch or a page of quick settings as a glyph with its value.
fn switch(id: &str, at: Place, ui: &mut Ui) -> Option<AnyElement> {
    let c = control(id, ui)?;
    let l = ui.l;
    let mode = ui.setting(&format!("quick.click.{}", c.id));
    let default = if c.id == "volume" { "switch" } else { "card" };
    let toggles = mode.as_str().unwrap_or(default) == "switch" && c.toggles;
    let with_value =
        ui.setting(&format!("quick.value.{}", c.id)) != Value::Bool(false) && !at.side() && !at.tight();
    let value: SharedString = match c.id {
        "volume" if !c.inert() => {
            let doc = ui.doc("svc.audio");
            controls::percent(doc.num("volume") as f32)
        }
        "power" if ui.doc("svc.power").on("present") => c.value.clone(),
        "wifi" if c.on && !c.inert() => c.value.clone(),
        _ => "".into(),
    };
    let open = ui.doc("runtime.ui").text("panel") == "quick" && {
        let local = local::of(ui.cx);
        local.page == c.page && local.by == id
    };
    let failed = local::failed(c.id, ui.cx).is_some();
    let busy = local::pending(c.id, ui.cx);
    let fg = match () {
        _ if open => l.on_accent,
        _ if failed => l.error,
        _ if c.inert() => l.dim,
        _ => l.c("bar.fg", l.fg),
    };
    let muted = c.id == "volume" && !c.on;
    let clear = l.high.opacity(0.0);
    let a11y = SharedString::from(format!("{}: {}", c.label, c.line(ui.cx)));
    let (page, by) = (c.page, SharedString::from(id.to_owned()));
    let able = c.can_switch() && toggles;
    let turn = c.switch();
    let lit = c.on && !c.inert();
    let el = kit::press(
        SharedString::from(format!("ctl-{id}")),
        if open { l.accent } else { clear },
        if open { l.accent } else { l.high },
        l.highest,
        l,
    )
    .role(A11y::Button)
    .aria_label(a11y)
    .h(px(at.thick - 6.0))
    .min_w(px(at.thick - 6.0))
    .justify_center()
    .gap(px(l.xs))
    .px(px((at.thick - 6.0 - l.icon) / 2.0))
    .rounded(px(l.r_sm))
    .when(busy, |el| el.opacity(0.5))
    .map(|el| {
        if showcase::on() && !at.side() {
            return el.child(kit::text(c.label.clone(), l.body, fg));
        }
        el.child(icon(&c.glance, l.icon, fg, lit || open, l))
    })
    .when(with_value && !value.is_empty(), |el| {
        let color = if muted && !open { l.dim } else { fg };
        el.child(kit::text(value, l.caption, color).font_weight(l.bold()).max_w(px(140.0)))
    })
    .on_click(move |_, _, cx| if able { turn(cx) } else { local::page(page, by.clone(), cx) });
    Some(match c.id {
        "volume" if !c.inert() => {
            let v = controls::level(&ui.doc("svc.audio"));
            el.on_scroll(wheel("audio.volume", v)).into_any_element()
        }
        "brightness" if !c.inert() => {
            let v = ui.doc("svc.brightness").num("percent") as f32 / 100.0;
            el.on_scroll(wheel("brightness.set", v)).into_any_element()
        }
        _ => el.into_any_element(),
    })
}

fn wheel(intent: &'static str, v: f32) -> impl Fn(&gpui::ScrollEvent, &mut gpui::Window, &mut App) + 'static {
    move |e, _, cx| {
        let y = f32::from(e.delta.pixel_delta(px(16.0)).y);
        if y != 0.0 {
            store::intent(intent, (v + if y > 0.0 { 0.05 } else { -0.05 }).clamp(0.0, 1.0) as f64, cx);
        }
    }
}

/// The level itself on the bar: a glyph and its slider.
fn level(id: &str, at: Place, ui: &mut Ui) -> Option<AnyElement> {
    let sound = id == "volume_level";
    let c = control(if sound { "volume" } else { "brightness" }, ui)?;
    if at.side() || at.tight() {
        // (a slider lies; in a column, or where there is no room, the glyph takes the wheel)
        return switch(if sound { "volume" } else { "brightness" }, at, ui);
    }
    let (v, intent) = if sound {
        (controls::level(&ui.doc("svc.audio")), "audio.volume")
    } else {
        ((ui.doc("svc.brightness").num("percent") / 100.0) as f32, "brightness.set")
    };
    let l = ui.l;
    let set: kit::OnValue = Rc::new(move |v, _, cx| store::intent(intent, v as f64, cx));
    let name = ui.tr(&format!("layout.module.{id}"));
    let id = SharedString::from(id.to_owned());
    let turn = c.switch();
    Some(
        kit::row()
            .gap(px(l.xs))
            .px(px(l.xs))
            .child(
                kit::icon_button(
                    SharedString::from(format!("{id}-key")),
                    &c.glance,
                    c.label.clone(),
                    at.thick - 6.0,
                    false,
                    l,
                )
                .on_click(move |_, _, cx| turn(cx)),
            )
            .child(div().w(px(110.0)).flex().child(kit::slider(id, v, c.inert(), name, set, l, ui.window, ui.cx)))
            .into_any_element(),
    )
}

/// The workspaces as their numbers alone: the one in front in full weight, the empty ones in the quiet ink.
fn numerals(pills: &[&Value], at: Place, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let mut row = if at.side() { kit::col().items_center() } else { kit::row() }.id("workspaces");
    for pill in pills {
        let (id, focused, idx) = (pill.int("id"), pill.on("focused"), pill.int("idx").to_string());
        let lit = ui.m.on(("ws-lit", id), focused);
        let ink = if focused || pill.on("occupied") { l.c("bar.fg", l.fg) } else { l.dim };
        // (a weight of the type for each step on the way)
        let weight = 300.0 + (lit * 5.0).round() * 100.0;
        row = row.child(
            kit::press(("ws", id as usize), l.high.opacity(0.0), l.high, l.highest, l)
                .role(A11y::Button)
                .aria_label(idx.clone())
                .aria_selected(focused)
                .justify_center()
                .size(px(at.thick - 10.0))
                .rounded(px(l.r_sm))
                .child(kit::text(idx, l.title, ink).font_weight(gpui::FontWeight(weight)))
                .on_click(act("workspace.focus", json!({ "id": id }))),
        );
    }
    row.into_any_element()
}

fn workspaces(at: Place, ui: &mut Ui) -> Option<AnyElement> {
    let doc = ui.doc("svc.workspaces");
    let l = ui.l;
    let empty = ui.setting("modules.workspaces.empty") != Value::Bool(false);
    let marks = ui.setting("modules.workspaces.marks");
    let scrolls = ui.setting("modules.workspaces.scroll") == Value::Bool(true);
    let outputs = doc.get("outputs")?;
    let pills = outputs.get(ui.output).or_else(|| outputs.get("*"))?.as_array()?;
    let pills: Vec<&Value> = pills.iter().filter(|p| empty || p.on("focused") || p.on("occupied")).collect();
    let numbers = match marks.as_str() {
        Some("numbers") => true,
        Some("dots") => false,
        _ => l.t.on("chrome.groups"),
    };
    let r = l.r_full;
    if showcase::on() {
        return Some(numerals(&pills, at, ui));
    }
    let row = if at.side() { kit::col().items_center() } else { kit::row() };
    let mut row = row.id("workspaces").gap(px(if numbers { 4.0 } else { 6.0 })).p(px(l.sm));
    for pill in &pills {
        let (id, focused, occupied) = (pill.int("id"), pill.on("focused"), pill.on("occupied"));
        let long = ui.m.to(("ws", id), if focused { 1.0 } else { 0.0 }, Role::Auto);
        let lit = ui.m.on(("ws-lit", id), focused);
        let (wide, thick) = if numbers { (22.0 + 12.0 * long, 20.0) } else { (8.0 + 16.0 * long, 8.0 + 2.0 * lit) };
        let rest = match (occupied, numbers) {
            (true, false) => l.fg,
            (true, true) => l.high,
            _ => l.high.opacity(0.0),
        };
        let mark = div()
            .flex()
            .items_center()
            .justify_center()
            .map(|el| if at.side() { el.w(px(thick)).h(px(wide)) } else { el.w(px(wide)).h(px(thick)) })
            .rounded(px((thick / 2.0).min(r)))
            .bg(rest.blend(l.accent.opacity(lit.clamp(0.0, 1.0))))
            .when(!focused && !occupied, |el| el.border_1().border_color(l.dim))
            .when(numbers, |el| {
                let ink = if focused {
                    l.on_accent
                } else if occupied {
                    l.fg
                } else {
                    l.dim
                };
                el.child(kit::text(pill.int("idx").to_string(), l.caption, ink).font_weight(l.bold()))
            });
        row = row.child(
            // (the pressable part is larger than the dot)
            kit::focusable(div().id(("ws", id as usize)).cursor_pointer(), l)
                .rounded(px(l.r_sm))
                .role(A11y::Button)
                .aria_label(pill.int("idx").to_string())
                .aria_selected(focused)
                .py(px(if at.side() { 0.0 } else { 5.0 }))
                .px(px(if at.side() { 5.0 } else { 0.0 }))
                .child(mark)
                .on_click(act("workspace.focus", json!({ "id": id }))),
        );
    }
    if scrolls {
        let ids: Vec<i64> = pills.iter().map(|p| p.int("id")).collect();
        let now = pills.iter().position(|p| p.on("focused"));
        row = row.on_scroll(move |e, _, cx| {
            let y = f32::from(e.delta.pixel_delta(px(16.0)).y);
            let Some(now) = now.filter(|_| y != 0.0) else { return };
            let to = if y < 0.0 { (now + 1).min(ids.len() - 1) } else { now.saturating_sub(1) };
            if to != now {
                store::act("workspace.focus", json!({ "id": ids[to] }), cx);
            }
        });
    }
    Some(row.into_any_element())
}

/// The windows of the output's workspace.
fn windows(at: Place, ui: &mut Ui) -> Option<AnyElement> {
    let doc = ui.doc("svc.workspaces");
    let l = ui.l;
    let tasks = doc.get("tasks")?;
    let tasks = tasks.get(ui.output).or_else(|| tasks.get("*"))?.as_array().filter(|t| !t.is_empty())?;
    let side = (at.thick - 10.0).min(26.0);
    let mut row = if at.side() { kit::col().items_center() } else { kit::row() }.gap(px(2.0));
    let most = if at.tight() { 3 } else { 12 };
    for task in tasks.iter().take(most) {
        let (id, app, focused) = (task.int("id"), task.text("app_id"), task.on("focused"));
        let lit = ui.m.on(("task", id), focused);
        let mark = if task.on("urgent") { l.error } else { l.accent };
        row = row.child(
            kit::press(("task", id as usize), l.high.opacity(0.7 * lit), l.high, l.highest, l)
                .role(A11y::Button)
                .aria_label(app.to_owned())
                .aria_selected(focused)
                .relative()
                .size(px(at.thick - 6.0))
                .justify_center()
                .rounded(px(l.r_sm))
                .child(app_icon(app, "", side - 6.0, l))
                .when(focused || task.on("urgent"), |el| {
                    let w = 4.0 + 8.0 * lit;
                    el.child(
                        div()
                            .absolute()
                            .bottom(px(0.0))
                            .left(px((at.thick - 6.0 - w) / 2.0))
                            .w(px(w))
                            .h(px(2.0))
                            .rounded(px(1.0))
                            .bg(mark),
                    )
                })
                .on_click(act("window.focus", json!({ "id": id })))
                .on_mouse_down(MouseButton::Middle, move |_, _, cx| {
                    store::act("window.close", json!({ "id": id }), cx)
                }),
        );
    }
    if tasks.len() > most {
        row = row.child(kit::text(format!("+{}", tasks.len() - most), l.caption, l.dim).font_weight(l.bold()));
    }
    Some(row.into_any_element())
}

fn clock(at: Place, ui: &mut Ui) -> Option<AnyElement> {
    let d = ui.doc("svc.clock");
    let l = ui.l;
    let part = |k| if d.has(k) { d.text(k).to_owned() } else { "--".into() };
    let (hh, mm) = (part("hh"), part("mm"));
    let a11y = ui.trf(
        "edge-modules.clock.a11y",
        &[("time", &format!("{hh}:{mm}")), ("weekday", d.text("weekday")), ("date", d.text("date"))],
    );
    let fg = l.c("bar.fg", l.fg);
    if showcase::on() && !at.side() {
        let time = showcase::figures("bar-clock", &format!("{hh}:{mm}"), l.title + 3.0, 800.0, fg, ui);
        let open = act("island.expand", json!({ "face": "clock" }));
        return Some(word("clock", a11y, false, at, l).child(time).on_click(open).into_any_element());
    }
    let el = kit::press("clock", l.high.opacity(0.0), l.high, l.highest, l)
        .role(A11y::Button)
        .aria_label(a11y)
        .rounded(px(l.r_sm))
        .justify_center();
    let el = if at.side() {
        el.flex_col()
            .w(px(at.thick - 6.0))
            .py(px(l.xs))
            .child(kit::text(hh, l.body, fg))
            .child(kit::text(mm, l.body, fg))
    } else {
        el.h(px(at.thick - 6.0))
            .px(px(l.sm))
            .child(kit::text(format!("{hh}:{mm}"), l.body, fg).font_weight(l.bold()))
    };
    Some(el.on_click(act("island.expand", json!({ "face": "clock" }))).into_any_element())
}

fn keyboard(at: Place, ui: &mut Ui) -> Option<AnyElement> {
    let d = ui.doc("svc.keyboard");
    let layouts = d.list("layouts");
    // One layout is nothing to switch.
    if layouts.len() < 2 {
        return None;
    }
    let l = ui.l;
    let now = layouts.get(d.int("current").max(0) as usize)?;
    let short: String = now.text("short").to_uppercase().chars().take(if at.side() { 3 } else { 8 }).collect();
    let a11y = ui.trf("power.bar.layout", &[("name", now.text("name"))]);
    Some(
        kit::press("keyboard", l.high.opacity(0.0), l.high, l.highest, l)
            .role(A11y::Button)
            .aria_label(a11y)
            .h(px(at.thick - 6.0))
            .px(px(l.sm))
            .rounded(px(l.r_sm))
            .child(kit::text(short, l.caption, l.c("bar.fg", l.fg)).font_weight(l.bold()))
            .on_click(act("keyboard.next", json!({})))
            .into_any_element(),
    )
}

/// Only there while the screen is recorded: what runs, and the press that stops it.
fn recorder(at: Place, ui: &mut Ui) -> Option<AnyElement> {
    let d = ui.doc("svc.recorder");
    if !d.on("recording") {
        return None;
    }
    ui.tick = Some(1000);
    let l = ui.l;
    let since = d.maybe("since_ms").unwrap_or_else(ui::now_ms);
    let a11y = ui.tr("power.bar.recording");
    Some(
        kit::press("recorder", l.error.opacity(0.16), l.error.opacity(0.26), l.error.opacity(0.3), l)
            .role(A11y::Button)
            .aria_label(a11y)
            .h(px(at.thick - 8.0))
            .px(px(l.sm))
            .gap(px(l.xs))
            .rounded(px(l.r_sm))
            .child(div().size(px(8.0)).rounded(px(4.0)).bg(l.error))
            .when(!at.side() && !at.tight(), |el| {
                el.child(
                    kit::text(ui::span((ui::now_ms() - since) / 1000.0), l.caption, l.fg).font_weight(l.bold()),
                )
            })
            .on_click(act("recorder.stop", json!({})))
            .into_any_element(),
    )
}

/// Quick settings behind one key: the network, the sound and the battery as they are.
fn quick(at: Place, ui: &mut Ui) -> Option<AnyElement> {
    let l = ui.l;
    let doc = ui.doc("runtime.ui");
    let from_bar = ui.setting("sidebar.from_bar") == Value::Bool(true);
    let open = if from_bar {
        doc.text("sidebar") == "right" && matches!(doc.text("sidebar_output"), o if o.is_empty() || o == ui.output)
    } else {
        doc.text("panel") == "quick" && local::of(ui.cx).by.is_empty()
    };
    let fg = if open { l.on_accent } else { l.c("bar.fg", l.fg) };
    if showcase::on() && !at.side() {
        return Some(said(open, from_bar, at, ui));
    }
    let mut glyphs = Vec::new();
    for id in ["wifi", "bluetooth", "volume", "power"] {
        let Some(c) = control(id, ui) else { continue };
        if c.inert() || (id == "bluetooth" && !c.on) || (id == "power" && !ui.doc("svc.power").on("present")) {
            continue;
        }
        glyphs.push(icon(&c.glance, l.icon, fg, false, l));
    }
    if glyphs.is_empty() {
        glyphs.push(icon("tune", l.icon, fg, false, l));
    }
    let output = ui.output.to_owned();
    let a11y = ui.tr("frontend.quick.open");
    let (rest, hover) = if open { (l.accent, l.accent) } else { (l.high.opacity(0.0), l.high) };
    let el = kit::press("quick", rest, hover, l.highest, l).role(A11y::Button).aria_label(a11y).rounded(px(l.r_sm));
    let el = if at.side() {
        el.flex_col().w(px(at.thick - 6.0)).py(px(l.sm))
    } else {
        el.h(px(at.thick - 6.0)).px(px(l.sm))
    };
    Some(el.gap(px(l.sm)).children(glyphs).on_click(open_quick(from_bar, output)).into_any_element())
}

fn open_quick(from_bar: bool, output: String) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut App) + 'static {
    move |_, _, cx| {
        if from_bar {
            store::act("sidebar.toggle", json!({ "side": "right", "output": output }), cx);
        } else {
            local::change(cx, |l| {
                l.page = "".into();
                l.by = "".into();
            });
            store::act("quick.toggle", json!({}), cx);
        }
    }
}

/// Quick settings in words: each service by its name and what it says.
fn said(open: bool, from_bar: bool, at: Place, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let fg = if open { l.on_accent } else { l.c("bar.fg", l.fg) };
    let quiet = if open { l.on_accent } else { l.dim };
    let a11y = ui.tr("frontend.quick.open");
    let mut row = word("quick", a11y.clone(), open, at, l).gap(px(l.lg));
    let mut some = false;
    for id in ["wifi", "bluetooth", "volume", "power"] {
        let Some(c) = control(id, ui) else { continue };
        if c.inert() || (id == "bluetooth" && !c.on) || (id == "power" && !ui.doc("svc.power").on("present")) {
            continue;
        }
        some = true;
        let value = if id == "volume" && c.on {
            controls::percent(ui.doc("svc.audio").num("volume") as f32)
        } else {
            c.value.clone()
        };
        row = row.child(
            kit::row()
                .gap(px(l.xs + 2.0))
                .child(kit::text(c.label.clone(), l.body, quiet))
                .child(kit::text(value, l.body, fg).font_weight(l.bold()).max_w(px(160.0))),
        );
    }
    if !some {
        row = row.child(kit::text(a11y, l.body, fg));
    }
    row.on_click(open_quick(from_bar, ui.output.to_owned())).into_any_element()
}

fn sidebar(side: &str, at: Place, ui: &mut Ui) -> AnyElement {
    let doc = ui.doc("runtime.ui");
    let open =
        doc.text("sidebar") == side && matches!(doc.text("sidebar_output"), o if o.is_empty() || o == ui.output);
    let (id, name) = match side {
        "left" => ("sidebar_left", "left_panel_open"),
        "right" => ("sidebar_right", "right_panel_open"),
        "top" => ("sidebar_top", "top_panel_open"),
        _ => ("sidebar_bottom", "bottom_panel_open"),
    };
    let args = json!({ "side": side, "output": ui.output });
    key(id, name, &format!("layout.module.{id}"), open, at, ui, move |_, cx| {
        store::act("sidebar.toggle", args.clone(), cx)
    })
}

fn tray(at: Place, ui: &mut Ui) -> Option<AnyElement> {
    let d = ui.doc("svc.tray");
    let l = ui.l;
    let items: Vec<&Value> = d.list("items").iter().filter(|i| i.text("status") != "Passive").collect();
    if !d.on("available") || items.is_empty() {
        return None;
    }
    let mut row = if at.side() { kit::col().items_center() } else { kit::row() };
    for (i, item) in items.into_iter().enumerate() {
        let id = item.text("id").to_owned();
        let title = SharedString::from(item.text("title").to_owned());
        let side = l.icon;
        let theme = item.text("icon_theme_path");
        let own = ["svg", "png"]
            .iter()
            .map(|ext| format!("{theme}/{}.{ext}", item.text("icon_name")))
            .find(|p| !theme.is_empty() && std::path::Path::new(p).exists());
        let face = own
            .and_then(|p| ui::picture(&p, side, 0.0))
            .or_else(|| {
                ui::icon_path(item.text("icon_name")).map(|_| app_icon(item.text("icon_name"), &title, side, l))
            })
            .or_else(|| ui::png(item.text("icon_pixmap.png_base64"), side).filter(|_| item.has("icon_pixmap")))
            .unwrap_or_else(|| app_icon("", &title, side, l));
        let menu = item.on("item_is_menu");
        let (left, right, middle, scroll) = (id.clone(), id.clone(), id.clone(), id);
        row = row.child(
            kit::press(("tray", i), l.high.opacity(0.0), l.high, l.highest, l)
                .role(A11y::Button)
                .aria_label(title)
                .size(px(at.thick - 6.0))
                .justify_center()
                .rounded(px(l.r_sm))
                .child(face)
                .on_click(move |e, _, cx| {
                    if menu {
                        store::act("tray.menu.open", json!({ "id": left }), cx);
                    } else {
                        let p = e.position() + at.origin;
                        let (x, y) = (f32::from(p.x) as i64, f32::from(p.y) as i64);
                        store::act("tray.activate", json!({ "id": left, "x": x, "y": y }), cx);
                    }
                })
                .on_mouse_down(MouseButton::Middle, move |e, _, cx| {
                    let p = e.position + at.origin;
                    let (x, y) = (f32::from(p.x) as i64, f32::from(p.y) as i64);
                    store::act("tray.secondary", json!({ "id": middle, "x": x, "y": y }), cx);
                })
                .on_mouse_up(MouseButton::Right, move |_, _, cx| {
                    store::act("tray.menu.open", json!({ "id": right }), cx)
                })
                .on_scroll(move |e, _, cx| {
                    let d = e.delta.pixel_delta(px(16.0));
                    let (delta, way) =
                        if d.y != px(0.0) { (f32::from(d.y), "vertical") } else { (f32::from(d.x), "horizontal") };
                    if delta != 0.0 {
                        let delta = if delta > 0.0 { 120 } else { -120 };
                        store::act("tray.scroll", json!({ "id": scroll, "delta": delta, "orientation": way }), cx);
                    }
                }),
        );
    }
    Some(row.into_any_element())
}

fn session(at: Place, ui: &mut Ui) -> Option<AnyElement> {
    let ok = ui.doc("svc.session").on("available");
    let mut row = if at.side() { kit::col() } else { kit::row() };
    if ok {
        row = row.child(key("s-lock", "lock", "island.quick.session.lock", false, at, ui, |_, cx| {
            store::act("session.lock", json!({}), cx)
        }));
        let armed = local::of(ui.cx).armed == "session.suspend";
        let label = if armed { "frontend.session.confirm.suspend" } else { "island.quick.session.suspend" };
        row = row.child(key("s-suspend", "bedtime", label, armed, at, ui, |_, cx| {
            if local::armed("session.suspend", cx) {
                store::act("session.suspend", json!({ "confirm": true }), cx);
            }
        }));
    }
    let menu = key("s-menu", "power_settings_new", "island.quick.session.power_menu", false, at, ui, |_, cx| {
        store::act("session.menu", json!({}), cx)
    });
    Some(row.child(menu).into_any_element())
}
