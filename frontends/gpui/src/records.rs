//! The editor of a setting that is a list of records (`control: records`): its entries, and a form for one of them.

use std::rc::Rc;

use gpui::{
    AnyElement, App, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div,
    prelude::FluentBuilder, px,
};
use kurashi_client::{Look as _, Value, json};

use crate::{field::OnText, kit, local, schema, store, ui::Ui};

type Change = Rc<dyn Fn(&mut Vec<Value>)>;

fn save(key: &str, list: Vec<Value>, cx: &mut App) {
    schema::write(key, json!(list), cx);
}

/// Opens the form, or the editor the setting's mod brings for its entries.
fn open(spec: &Value, key: &SharedString, at: usize, entry: Option<&Value>, cx: &mut App) {
    if spec.has("editor") {
        let unique = entry.map(|e| e.text(spec.text("unique")).to_owned());
        let args = unique.map_or(json!({ "new": true }), |rule| json!({ "rule": rule }));
        return store::act(spec.text("editor"), args, cx);
    }
    let blank = || {
        let fields = spec.list("fields").iter();
        Value::Object(fields.filter_map(|f| Some((f.text("key").to_owned(), f.get("default")?.clone()))).collect())
    };
    let draft = (key.clone(), at, entry.cloned().unwrap_or_else(blank));
    local::change(cx, |l| l.draft = Some(draft));
}

pub fn editor(row: &Value, value: &Value, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let key: SharedString = row.text("key").to_owned().into();
    let spec = row.get("record").cloned().unwrap_or_default();
    let list: Vec<Value> = value.as_array().cloned().unwrap_or_default();
    let named = match spec.text("item_label") {
        "" => spec.list("fields").first().map(|f| f.text("key")).unwrap_or_default().to_owned(),
        name => name.to_owned(),
    };
    let mut el = kit::col().w_full().gap(px(2.0));
    let draft = local::of(ui.cx).draft.clone().filter(|(k, ..)| *k == key);
    if list.is_empty() && draft.is_none() {
        let empty = ui.tr("settings.records.empty");
        el = el.child(kit::text(empty, l.label, l.dim));
    }
    let edit = |f: Change| {
        let (key, list) = (key.clone(), list.clone());
        move |_: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut App| {
            let mut list = list.clone();
            f(&mut list);
            save(&key, list, cx);
        }
    };
    for (i, entry) in list.iter().enumerate() {
        if let Some((_, at, fields)) = draft.as_ref().filter(|(_, at, _)| *at == i) {
            el = el.child(form(&key, &spec, *at, fields, &list, ui));
            continue;
        }
        let name: SharedString = match entry.text(&named) {
            "" => ui.tr("settings.records.untitled"),
            name => name.to_owned().into(),
        };
        let say = |what: &str, ui: &mut Ui| ui.trf(&format!("settings.records.{what}"), &[("item", &name)]);
        let (up, down, change, remove) = (say("up", ui), say("down", ui), say("edit_for", ui), say("remove", ui));
        let (s, k, e) = (spec.clone(), key.clone(), entry.clone());
        let button = |n: usize, icon: &str, label: SharedString| {
            kit::icon_button((key.clone(), i * 4 + n), icon, label, 26.0, false, l)
        };
        el = el.child(
            kit::row()
                .w_full()
                .px(px(l.sm))
                .gap(px(2.0))
                .rounded(px(l.r_sm))
                .bg(l.high.opacity(0.5))
                .child(kit::text(format!("{}.  {name}", i + 1), l.body, l.fg).flex_1())
                .when(i > 0, |el| {
                    el.child(button(0, "arrow_upward", up).on_click(edit(Rc::new(move |list| list.swap(i, i - 1)))))
                })
                .when(i + 1 < list.len(), |el| {
                    el.child(
                        button(1, "arrow_downward", down).on_click(edit(Rc::new(move |list| list.swap(i, i + 1)))),
                    )
                })
                .child(button(2, "edit", change).on_click(move |_, _, cx| open(&s, &k, i, Some(&e), cx)))
                .child(button(3, "close", remove).on_click(edit(Rc::new(move |list| {
                    list.remove(i);
                })))),
        );
    }
    let n = list.len();
    match draft {
        Some((_, at, fields)) if at >= n => el = el.child(form(&key, &spec, at, &fields, &list, ui)),
        None => {
            let add = ui.tr("settings.records.add");
            let k = key.clone();
            el = el.child(
                kit::row().pt(px(l.xs)).child(
                    kit::button(SharedString::from(format!("{key}-add")), add, false, l)
                        .on_click(move |_, _, cx| open(&spec, &k, n, None, cx)),
                ),
            );
        }
        _ => {}
    }
    el.into_any_element()
}

fn form(key: &SharedString, spec: &Value, at: usize, fields: &Value, list: &[Value], ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let new = at >= list.len();
    let title = ui.tr(if new { "settings.records.add_title" } else { "settings.records.edit_title" });
    let put = |name: String| {
        move |value: Option<Value>, cx: &mut App| {
            local::change(cx, |l| {
                if let Some((_, _, fields)) = &mut l.draft
                    && let Some(fields) = fields.as_object_mut()
                {
                    match value {
                        Some(value) => fields.insert(name.clone(), value),
                        None => fields.remove(&name),
                    };
                }
            })
        }
    };
    let done: Rc<dyn Fn(&mut App)> = {
        let (key, list) = (key.clone(), list.to_vec());
        Rc::new(move |cx| {
            let Some((_, at, fields)) = local::of(cx).draft.clone() else { return };
            let mut list = list.clone();
            if at < list.len() {
                list[at] = fields;
            } else {
                list.push(fields);
            }
            save(&key, list, cx);
        })
    };
    let mut el = kit::block(l).w_full().child(kit::text(title, l.body, l.fg).font_weight(l.medium()));
    for field in spec.list("fields") {
        let name = field.text("key").to_owned();
        let label = ui.tr(match field.text("label") {
            "" => &name,
            label => label,
        });
        let put = put(name.clone());
        let id = SharedString::from(format!("{key}.{name}"));
        let control = match field.text("type") {
            "bool" => {
                let on = fields.on(&name);
                let p = ui.m.on(("record", &id), on);
                kit::toggle(id, on, p, false, label.clone(), l)
                    .on_click(move |_, _, cx| put(Some(json!(!on)), cx))
                    .into_any_element()
            }
            "enum" => {
                let mut chips = kit::row().flex_wrap().gap(px(l.xs));
                for (i, choice) in field.list("choices").iter().enumerate() {
                    let v = choice.get("value").cloned().unwrap_or_else(|| choice.clone());
                    let text = match choice.text("label") {
                        "" => v.as_str().unwrap_or_default().to_owned(),
                        label => label.to_owned(),
                    };
                    let (text, put) = (ui.tr(&text), put.clone());
                    chips = chips.child(
                        kit::chip((id.clone(), i), text, fields.get(&name) == Some(&v), l)
                            .on_click(move |_, _, cx| put(Some(v.clone()), cx)),
                    );
                }
                chips.into_any_element()
            }
            kind => {
                let number = kind == "int";
                let text = match fields.get(&name) {
                    Some(Value::String(s)) => s.clone(),
                    None | Some(Value::Null) => String::new(),
                    Some(v) => v.to_string(),
                };
                let done = done.clone();
                let on: OnText = Rc::new(move |text, enter, cx| {
                    let value = match text.trim().parse::<i64>() {
                        _ if text.is_empty() => None,
                        Ok(n) if number => Some(json!(n)),
                        _ => Some(json!(text)),
                    };
                    put(value, cx);
                    if enter {
                        done(cx);
                    }
                });
                let field = schema::input(&id, label.clone(), &text, on, ui);
                div().w(px(320.0)).child(field).into_any_element()
            }
        };
        el = el.child(kit::col().gap(px(2.0)).child(kit::text(label, l.caption, l.dim)).child(control));
    }
    let (save, cancel, hint) =
        (ui.tr("settings.records.save"), ui.tr("settings.records.cancel"), ui.tr("settings.records.hint"));
    el.child(
        kit::row()
            .gap(px(l.sm))
            .child(kit::button("record-save", save, true, l).on_click(move |_, _, cx| done(cx)))
            .child(
                kit::button("record-cancel", cancel, false, l)
                    .on_click(|_, _, cx| local::change(cx, |l| l.draft = None)),
            )
            .child(kit::text(hint, l.caption, l.dim).flex_1()),
    )
    .into_any_element()
}
