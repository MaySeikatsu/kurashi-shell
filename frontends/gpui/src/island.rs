//! The island: the face the daemon says is relevant now, and what else runs beside it.

use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyElement, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Role as A11y, SharedString,
    Size, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};
use kurashi_client::{Look as _, Role, Value, json};

use crate::{
    controls::{battery_icon, percent},
    icons::icon,
    kit,
    modules::{Form, Place},
    showcase, store,
    ui::{self, Ui, measure},
};

pub struct Face {
    pub icon: String,
    pub text: SharedString,
    pub lit: bool,
    pub level: Option<f32>,
    /// A share drawn as a ring in the icon's place, and its colour.
    pub ring: Option<(f32, gpui::Hsla)>,
    pub art: String,
}

/// A face's line, from its own document; a face only a mod knows has the daemon's line for it.
pub fn face(name: &str, ui: &mut Ui) -> Face {
    let island = ui.doc("runtime.island.main");
    let detail = island.get("detail").and_then(|d| d.get(name)).and_then(Value::as_str).unwrap_or("").to_owned();
    let mut face =
        Face { icon: String::new(), text: detail.into(), lit: false, level: None, ring: None, art: String::new() };
    match name {
        "clock" => {
            let d = ui.doc("svc.clock");
            let part = |k| if d.has(k) { d.text(k).to_owned() } else { "--".into() };
            face.text = format!("{}:{} · {}", part("hh"), part("mm"), d.text("weekday")).into();
        }
        "media" => {
            let d = ui.doc("svc.media");
            let title = if d.on("available") { d.text("title") } else { "" };
            let paused = !title.is_empty() && !d.on("playing");
            face.icon = if paused { "pause" } else { "music_note" }.into();
            face.lit = !title.is_empty();
            face.text = match (title, d.text("artist")) {
                ("", _) => ui.tr("island.media.idle"),
                (title, "") => title.to_owned().into(),
                (title, artist) => format!("{title} — {artist}").into(),
            };
            face.art = d.text("art_url").to_owned();
        }
        "notifications" => {
            let d = ui.doc("svc.notifications");
            let unread = d.int("unread");
            face.icon = match (d.on("dnd"), unread > 0) {
                (true, _) => "notifications_off",
                (_, true) => "notifications_active",
                _ => "notifications",
            }
            .into();
            face.lit = unread > 0;
            face.text = if unread > 0 {
                ui.trf("island.notifications.unread", &[("n", &unread.to_string())])
            } else {
                ui.tr("island.notifications.none")
            };
        }
        "volume" => {
            let d = ui.doc("svc.audio");
            face.icon = if d.on("muted") { "volume_off" } else { "volume_up" }.into();
            face.level = Some(if d.on("muted") { 0.0 } else { d.num("volume") as f32 });
            if face.text.is_empty() {
                face.text =
                    if d.on("muted") { ui.tr("island.volume.muted") } else { percent(d.num("volume") as f32) };
            }
        }
        "brightness" => {
            let v = ui.doc("svc.brightness").num("percent") as f32 / 100.0;
            face.icon = "light_mode".into();
            face.level = Some(v);
            if face.text.is_empty() {
                face.text = percent(v);
            }
        }
        "power" => {
            let d = ui.doc("svc.power");
            face.icon = battery_icon(&d);
            face.lit = d.text("state") == "charging";
            if face.text.is_empty() {
                face.text = percent(d.num("percent") as f32 / 100.0);
            }
        }
        "bluetooth" => {
            face.icon = "bluetooth_connected".into();
            face.lit = true;
            if face.text.is_empty() {
                face.text = ui.tr("island.face.bluetooth");
            }
        }
        _ => {
            face.lit = true;
            if face.text.is_empty() {
                face.text = face_name(name, ui);
            }
            crate::mods::face(name, &mut face, ui);
        }
    }
    face
}

pub fn face_name(name: &str, ui: &mut Ui) -> SharedString {
    let key = format!("island.face.{name}");
    let mod_key = format!("mod-{name}.name");
    let strings = store::strings(ui.cx);
    if strings.has(&key) {
        ui.tr(&key)
    } else if strings.has(&mod_key) {
        ui.tr(&mod_key)
    } else {
        name.to_owned().into()
    }
}

fn dispatch(slot: &'static str, cx: &mut gpui::App) {
    store::act("input.dispatch", json!({ "component": "island.main", "slot": slot }), cx);
}

pub fn island(at: Place, ui: &mut Ui) -> Option<AnyElement> {
    let doc = ui.doc("runtime.island.main");
    let name = doc.text("face").to_owned();
    if name.is_empty() {
        return None;
    }
    let l = ui.l;
    let side = at.edge.is_side();
    let f = face(&name, ui);
    let open = ui.doc("runtime.ui").text("panel") == "island";
    // (in the showcase the open one is a block of ink, as every open word of the bar)
    let block = showcase::on() && open;
    let fg = if block { l.on_accent } else { l.c("island.fg", l.fg) };
    let dim = if block { l.on_accent } else { l.dim };
    let lit = if block { l.on_accent } else { l.accent };
    let seen = ui.m.enter(("island-face", &name), 0.0, 1.0, Role::Effects);
    let mut inside =
        if side { kit::col().items_center() } else { kit::row() }.flex_none().relative().gap(px(l.sm - 2.0));
    if let Some(art) = ui::picture(&f.art, at.thick - 14.0, l.r_sm.min(6.0)) {
        inside = inside.child(art);
    }
    // (the words beside it say what it is)
    let words = showcase::on() && !side && !f.text.is_empty();
    let glyph = if f.icon.is_empty() && side { "schedule" } else { f.icon.as_str() };
    if let Some((v, ink)) = f.ring {
        inside = inside.child(kit::ring(v, l.icon, 2.5, ink, l));
    } else if !glyph.is_empty() && !words {
        inside = inside.child(icon(glyph, l.icon, if f.lit { lit } else { dim }, f.lit, l));
    }
    if let Some(v) = f.level.filter(|_| !side) {
        let v = ui.m.to(("island-level", &name), v, Role::Fast);
        inside = inside.child(kit::meter(v, 72.0, 4.0, lit, l));
    }
    if !side {
        let most = if at.form == Form::Tight { 80.0 } else { 320.0 };
        inside = inside.child(kit::text(f.text.clone(), l.body, fg).max_w(px(most)).font_weight(l.medium()));
        // (what a face shows may be older than now: it says so)
        if let Some(at) = doc.get("stale_at").and_then(|s| s.get(&name)).and_then(Value::as_f64) {
            let note = ui.trf("island.stale", &[("t", &ui::hhmm(at))]);
            inside = inside.child(kit::text(note, l.caption, dim));
        }
    }
    let second = doc.text("secondary").to_owned();
    if !second.is_empty() {
        let s = face(&second, ui);
        if showcase::on() && !side {
            inside = inside.child(kit::text(face_name(&second, ui), l.body, dim));
        } else {
            let name = if s.icon.is_empty() { "circle".into() } else { s.icon };
            inside = inside.child(icon(&name, l.icon - 2.0, l.secondary, true, l));
        }
    }
    let more = doc.int("overflow");
    if more > 0 {
        inside = inside.child(kit::text(format!("+{more}"), l.caption, dim).font_weight(l.bold()));
    }

    // The pill's width follows its content on the look's spring; one that is only measured has its own at once.
    let tight = at.form == Form::Tight;
    let size: gpui::Entity<Rc<Cell<Size<Pixels>>>> =
        ui.window
            .use_keyed_state(if tight { "island-size-tight" } else { "island-size" }, ui.cx, |_, _| Rc::default());
    let size = size.read(ui.cx).clone();
    let natural = f32::from(if side { size.get().height } else { size.get().width });
    let pad = l.md;
    let shown = (natural > 0.0 && at.form != Form::Loose)
        .then(|| ui.m.to(("island-w", tight), natural + 2.0 * pad, Role::Auto));
    let ground = l.c("island.bg", l.container);
    // (a word on the bar's line, not a pill in it)
    let ground = if showcase::on() { ground.opacity(0.0) } else { ground };
    let a11y = SharedString::from(format!("{}: {}", face_name(&name, ui), f.text));
    let (rest, hover) = if block { (l.accent, l.accent) } else { (if open { l.selected } else { ground }, l.high) };
    let el = kit::press("island", rest, hover, if block { l.accent } else { l.highest }, l)
        .role(A11y::Button)
        .aria_label(a11y)
        .justify_center()
        .overflow_hidden()
        .rounded(px(((at.thick - 6.0) / 2.0).min(l.r_full).min(l.t.num("island.radius", 999.0))))
        .map(|el| {
            if side {
                el.w(px(at.thick - 6.0)).when_some(shown, |el, h| el.h(px(h)))
            } else {
                el.h(px(at.thick - 6.0))
                    .when_some(shown, |el, w| el.w(px(w)))
                    .when(shown.is_none(), |el| el.px(px(pad)))
            }
        })
        .child(div().flex_none().child(inside.opacity(seen.clamp(0.0, 1.0)).child(measure(size))))
        .on_click(|_, _, cx| dispatch("left", cx))
        .on_mouse_down(MouseButton::Middle, |_, _, cx| dispatch("middle", cx))
        .on_scroll(|e, _, cx| {
            let y = f32::from(e.delta.pixel_delta(px(16.0)).y);
            if y != 0.0 {
                dispatch(if y > 0.0 { "scroll_up" } else { "scroll_down" }, cx);
            }
        });
    Some(el.into_any_element())
}
