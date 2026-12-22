//! What the mods bring. Each part is drawn here, over the mod's own document and actions.

use gpui::{AnyElement, IntoElement, ParentElement, SharedString, Styled, px};
use kurashi_client::{Look as _, Value};

use crate::{kit, ui::Ui};

/// The entry of the `mods` document.
pub fn entry(id: &str, ui: &mut Ui) -> Value {
    let doc = ui.doc("mods");
    match doc.get("mods") {
        Some(Value::Array(list)) => list.iter().find(|m| m.text("id") == id).cloned().unwrap_or_default(),
        Some(Value::Object(map)) => map.get(id).cloned().unwrap_or_default(),
        _ => Value::Null,
    }
}

pub fn name(id: &str, ui: &mut Ui) -> SharedString {
    let key = format!("mod-{id}.name");
    if crate::store::strings(ui.cx).has(&key) {
        return ui.tr(&key);
    }
    match entry(id, ui).text("name") {
        "" => id.to_owned().into(),
        name => name.to_owned().into(),
    }
}

/// A mod's own card, `<mod>:<panel>`; or why there is none.
pub fn panel(part: &str, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let (id, panel) = part.split_once(':').unwrap_or((part, ""));
    let entry = entry(id, ui);
    let given =
        entry.list("provides").iter().any(|p| p.as_str().and_then(|p| p.strip_prefix("panel:")) == Some(panel));
    let why = match () {
        _ if entry.is_null() => "unknown",
        _ if !entry.on("running") && entry.text("state") != "enabled" => "off",
        _ if !entry.on("running") => "not_loaded",
        _ if !given && !panel.is_empty() => "no_panel",
        _ => "no_panel",
    };
    let name = name(id, ui);
    let line = ui.trf(&format!("sidebar.left.missing.{why}"), &[("name", &name)]);
    kit::empty("extension", line, l).into_any_element()
}

/// A mod's card on the desktop, `<mod>:<card>`.
pub fn desk(_part: &str, _ui: &mut Ui) -> Option<AnyElement> {
    None
}

/// What the clock's card says of the day's events.
pub fn agenda(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let (heading, none) = (ui.tr("island.clock.agenda"), ui.tr("island.clock.agenda.none"));
    kit::col()
        .gap(px(l.xs))
        .child(kit::heading(heading, l))
        .child(kit::para(none, l.label, l.dim, 3))
        .into_any_element()
}

pub fn face_icon(id: &str, ui: &mut Ui) -> String {
    match entry(id, ui).text("icon") {
        "" => "extension".into(),
        name => name.to_owned(),
    }
}
