//! The context menus (`runtime.ui.tray`): a tray item's own menu, and the ones of a module, a bar and the desktop, which are
//! made of the settings that belong to them and what the mods add.

use el::{
    AnyElement, App, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div,
    prelude::FluentBuilder, px,
};
use kurashi_client::{Look as _, Value, json};

use crate::{
    icons::icon,
    kit, local, schema, store,
    ui::{self, Ui, open_settings},
};

fn close_then(cx: &mut App, f: impl FnOnce(&mut App) + 'static) {
    store::act_then("ui.close", json!({}), move |_, cx| f(cx), cx);
}

pub fn card(target: &str, ui: &mut Ui) -> AnyElement {
    if let Some(id) = target.strip_prefix("module:") {
        return module(id, ui);
    }
    if target == "desktop" || target.starts_with("desktop:") {
        return desktop(ui);
    }
    if let Some(bar) = target.strip_prefix("bar:") {
        let edge = bar.rsplit('/').next().unwrap_or("top").to_owned();
        return bar_menu(&edge, ui);
    }
    tray(target, ui)
}

fn title(text: SharedString, ui: &Ui) -> el::Div {
    kit::text(text, ui.l.title, ui.l.fg).font_weight(ui.l.bold())
}

/// Rows a person would change from here: no tuning knobs, no lists of their own page.
fn usual(row: &Value) -> bool {
    !row.on("advanced") && matches!(row.text("control"), "toggle" | "slider" | "select" | "pick_list")
}

fn entry(id: &str, name: &str, label: SharedString, ui: &Ui) -> el::Stateful<el::Div> {
    kit::line(SharedString::from(id.to_owned()), Some(name), label, "", false, ui.l)
}

/// The actions mods add to a place (`mods[].menus`).
fn mod_rows(at: &str, only: Option<&str>, ui: &mut Ui) -> Vec<AnyElement> {
    let mods = ui.doc("mods");
    let mut out = Vec::new();
    for m in mods.list("mods").iter().filter(|m| m.on("running") && only.is_none_or(|id| m.text("id") == id)) {
        for (i, menu) in m.list("menus").iter().filter(|e| e.text("at") == at).enumerate() {
            let label = ui.tr(menu.text("label"));
            let (action, mut args) =
                (menu.text("action").to_owned(), menu.get("args").cloned().unwrap_or(json!({})));
            if at == "desktop" && args.get("output").is_none() && menu.on("output") {
                args["output"] = json!(ui.output);
            }
            let id = format!("mod-{}-{i}", m.text("id"));
            let row = entry(&id, menu.text("icon"), label, ui).on_click(move |_, _, cx| {
                let (action, args) = (action.clone(), args.clone());
                close_then(cx, move |cx| store::act(&action, args, cx));
            });
            out.push(row.into_any_element());
        }
    }
    out
}

fn module(id: &str, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let schema_doc = ui.doc("schema.settings");
    let of_mod = id.strip_prefix("mod:").map(|m| m.split(':').next().unwrap_or(m).to_owned());
    let name = match &of_mod {
        Some(m) => match schema_doc.list("pages").iter().find(|p| p.text("mod") == m) {
            Some(page) => ui.tr(page.text("label")),
            None => m.clone().into(),
        },
        None => ui.tr(&format!("layout.module.{id}")),
    };
    let list = schema::rows(&schema_doc, |page, _, row| {
        usual(row)
            && match &of_mod {
                Some(m) => page.text("mod") == m,
                None => row.list("modules").iter().any(|m| m == id),
            }
    });
    let mut el = kit::col().gap(px(l.xs)).child(title(name, ui));
    if id == "island" {
        el = el.child(pins(ui));
    }
    let own = of_mod.as_ref().map(|m| mod_rows("module", Some(m), ui)).unwrap_or_default();
    let some = !own.is_empty() || !list.is_empty() || id == "island";
    el = el.children(own);
    for row in &list {
        el = el.child(schema::row(row, &schema_doc, false, ui));
    }
    if !some && !schema_doc.is_null() {
        let none = ui.tr("frontend.module.none");
        el = el.child(kit::text(none, l.label, l.dim));
    }
    let all = ui.tr("frontend.module.settings");
    let page = match &of_mod {
        Some(m) => json!({ "page": format!("mod:{m}") }),
        None => match list.first() {
            Some(row) => json!({ "key": row.text("key") }),
            None => json!({ "page": "layout" }),
        },
    };
    el.child(kit::separator(l))
        .child(entry("menu-all", "settings", all, ui).on_click(move |_, _, cx| {
            let page = page.clone();
            close_then(cx, move |cx| store::act("settings.open", page, cx));
        }))
        .into_any_element()
}

/// The island's faces: the pinned one, and one to pin.
fn pins(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = ui.doc("runtime.island.main");
    let pinned = if d.on("pinned") { d.text("face") } else { "" }.to_owned();
    let heading = ui.tr(if pinned.is_empty() { "frontend.module.pin_face" } else { "frontend.module.pinned" });
    let mut row = kit::row().flex_wrap().gap(px(l.xs));
    for face in d.list("faces").iter().filter_map(Value::as_str) {
        let label = crate::island::face_name(face, ui);
        let args = json!({ "face": face });
        row = row.child(
            kit::chip(SharedString::from(format!("pin-{face}")), label, face == pinned, l)
                .on_click(ui::act("island.pin", args)),
        );
    }
    kit::col().gap(px(l.xs)).child(kit::heading(heading, l)).child(row).into_any_element()
}

fn desktop(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let schema_doc = ui.doc("schema.settings");
    let name = ui.tr("menus.desktop");
    let mut el = kit::col().gap(px(l.xs)).child(title(name, ui)).children(mod_rows("desktop", None, ui));
    if let Some(dark) = crate::controls::control("darkmode", ui) {
        el = el.child(crate::quick::switch_row(&dark, ui));
    }
    for row in schema::rows(&schema_doc, |page, _, row| {
        page.text("id") == "desktop" && usual(row) && row.text("control") != "pick_list"
    }) {
        el = el.child(schema::row(row, &schema_doc, false, ui));
    }
    el = el.child(kit::separator(l));
    for (label, page, name) in
        [("menus.desktop.settings", "desktop", "settings"), ("menus.desktop.appearance", "appearance", "palette")]
    {
        let label = ui.tr(label);
        el = el.child(
            entry(page, name, label, ui)
                .on_click(move |_, _, cx| close_then(cx, move |cx| open_settings(page, cx))),
        );
    }
    el.into_any_element()
}

fn bar_menu(edge: &str, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let schema_doc = ui.doc("schema.settings");
    let name = ui.tr(&format!("menus.bar.{edge}"));
    let prefix = format!("edges.{edge}.");
    let mut el = kit::col().gap(px(l.xs)).child(title(name, ui));
    for row in schema::rows(&schema_doc, |_, _, row| {
        let key = row.text("key");
        usual(row) && row.text("control") != "pick_list" && (key.starts_with(&prefix) || key.starts_with("bar."))
    }) {
        el = el.child(schema::row(row, &schema_doc, false, ui));
    }
    let edit = ui.tr("menus.bar.edit_layout");
    el.child(kit::separator(l))
        .child(
            entry("bar-edit", "edit", edit, ui)
                .on_click(|_, _, cx| close_then(cx, |cx| open_settings("layout", cx))),
        )
        .into_any_element()
}

/// Asks for a tray item's menu; the answer to an older question is dropped.
pub fn load(id: SharedString, cx: &mut App) {
    if id.starts_with("module:") || id.starts_with("desktop") || id.starts_with("bar:") {
        return;
    }
    local::change(cx, |l| l.menu = None);
    let asked = id.clone();
    store::act_then(
        "tray.menu",
        json!({ "id": &*id }),
        move |reply, cx| {
            let open = store::doc("runtime.ui", cx).text("tray") == &*asked;
            if !open {
                return;
            }
            let menu = match reply {
                Ok(v) => Ok(v),
                Err(failure) => Err(ui::refusal(&failure, "frontend.tray.failed", cx)),
            };
            local::change(cx, |l| l.menu = Some((asked, menu)));
        },
        cx,
    );
}

fn tray(id: &str, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let doc = ui.doc("svc.tray");
    let item = doc.list("items").iter().find(|i| i.text("id") == id);
    let name = match item.map(|i| i.text("title")) {
        Some(name) if !name.is_empty() => name.to_owned().into(),
        _ => ui.tr("frontend.tray.menu"),
    };
    let head = kit::col().gap(px(l.xs)).child(title(name, ui));
    let menu = local::of(ui.cx).menu.clone().filter(|(of, _)| of == id);
    match menu {
        None => {
            let line = ui.tr("frontend.tray.loading");
            head.child(kit::text(line, l.label, l.dim)).into_any_element()
        }
        Some((_, Err(why))) => head.child(kit::para(why, l.label, l.error, 3)).into_any_element(),
        Some((_, Ok(tree))) => {
            if tree.list("children").is_empty() {
                let line = ui.tr("frontend.tray.empty");
                return head.child(kit::text(line, l.label, l.dim)).into_any_element();
            }
            head.child(entries(id, tree.list("children"), 0, ui)).into_any_element()
        }
    }
}

fn entries(id: &str, list: &[Value], depth: usize, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let mut el = kit::col().w_full();
    for e in list {
        if e.on("separator") {
            el = el.child(div().py(px(l.xs)).child(kit::separator(l)));
            continue;
        }
        let n = e.int("id");
        let able = e.at("enabled") != Some(&Value::Bool(false));
        let children = e.list("children");
        let fold = SharedString::from(format!("tray-{n}"));
        let open = local::of(ui.cx).unfolded.split('/').any(|f| f == &*fold);
        let mark = match (e.text("toggle"), e.on("checked")) {
            ("checkmark", true) => "check",
            ("radio", true) => "radio_button_checked",
            ("radio", false) => "radio_button_unchecked",
            _ => "",
        };
        // (dbusmenu marks the letter of a key with an underscore)
        let label = e.text("label").replacen('_', "", 1);
        let mut row = kit::line(("tray-row", n as usize), Some(mark), label, "", false, l)
            .pl(px(l.sm + 16.0 * depth as f32))
            .when(!children.is_empty(), |el| {
                el.child(icon(if open { "expand_less" } else { "chevron_right" }, l.icon, l.dim, false, l))
            });
        row = if !able {
            row.opacity(crate::ink::faded(0.45))
        } else if children.is_empty() {
            let args = json!({ "id": id, "item": n });
            row.on_click(move |_, _, cx| {
                store::act("tray.menu_event", args.clone(), cx);
                store::act("ui.close", json!({}), cx);
            })
        } else {
            row.on_click(move |_, _, cx| {
                let fold = fold.clone();
                local::change(cx, |l| {
                    l.unfolded = if open {
                        l.unfolded.split('/').filter(|f| *f != &*fold).collect::<Vec<_>>().join("/").into()
                    } else {
                        format!("{}/{fold}", l.unfolded).into()
                    }
                })
            })
        };
        el = el.child(row);
        if open {
            el = el.child(entries(id, children, depth + 1, ui));
        }
    }
    el.into_any_element()
}

/// One part of the look (`appearance:<pane>`): the settings the schema files under it.
pub fn appearance(pane: &str, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let schema_doc = ui.doc("schema.settings");
    let name = ui.tr("settings.page.appearance");
    let mut el = kit::col().gap(px(l.xs)).child(title(name, ui));
    let rows = schema::rows(&schema_doc, |_, _, row| {
        row.list("appearance").iter().any(|p| p == pane) || (pane.is_empty() && row.has("appearance"))
    });
    for row in rows {
        el = el.child(schema::row(row, &schema_doc, false, ui));
    }
    let all = ui.tr("menus.desktop.appearance");
    el.child(kit::separator(l))
        .child(
            entry("look-all", "settings", all, ui)
                .on_click(|_, _, cx| close_then(cx, |cx| open_settings("appearance", cx))),
        )
        .into_any_element()
}
