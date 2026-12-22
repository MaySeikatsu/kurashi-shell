//! What the mods bring. Each part is drawn here, over the mod's own document and actions.

use gpui::{AnyElement, IntoElement, ParentElement, Styled, px};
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
