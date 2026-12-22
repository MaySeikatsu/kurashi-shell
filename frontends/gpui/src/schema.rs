//! Settings as the daemon describes them (`schema.settings`): a row is drawn by its control, its value and where that comes
//! from by the `config` document. Used by the Settings window, the context menus and the appearance card.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, ParentElement, Role as A11y, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};
use kurashi_client::{Look as _, Rgba, Value, json};

use crate::{
    field::{Field, OnText},
    icons::icon,
    kit, local,
    look::hsla,
    ui::Ui,
};

pub fn rows(schema: &Value, pick: impl Fn(&Value, &Value, &Value) -> bool) -> Vec<&Value> {
    let mut out = Vec::new();
    for page in schema.list("pages") {
        for section in page.list("sections") {
            out.extend(section.list("rows").iter().filter(|row| pick(page, section, row)));
        }
    }
    out
}

/// The entry of the config document: `{value, source, forced_by?, reason?}`.
pub fn entry(key: &str, ui: &mut Ui) -> Value {
    ui.doc("config").get("values").and_then(|v| v.get(key)).cloned().unwrap_or(Value::Null)
}

/// A one-line field that shows a value of the caller's, and tells it what is written.
pub fn input(id: &str, placeholder: SharedString, value: &str, on: OnText, ui: &mut Ui) -> Entity<Field> {
    let field = ui.window.use_keyed_state(SharedString::from(id.to_owned()), ui.cx, |_, cx| Field::new("", cx));
    let writing = gpui::Focusable::focus_handle(field.read(ui.cx), ui.cx).is_focused(ui.window);
    let value = value.to_owned();
    field.update(ui.cx, |field, cx| {
        field.on = Some(on);
        field.placeholder = placeholder;
        // What is being written is the user's until it is sent.
        if !writing {
            field.set(&value, cx);
        }
    });
    field
}

type Change = Rc<dyn Fn(&mut Vec<String>)>;

fn write(key: &str, value: Value, cx: &mut App) {
    local::set(key, value, key, "quick.options.refused", cx);
}

fn shown(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() != 0.0 => format!("{}", (f * 1000.0).round() / 1000.0),
            _ => n.to_string(),
        },
        Value::Array(list) => list.iter().map(shown).collect::<Vec<_>>().join(", "),
        v => v.to_string(),
    }
}

/// A choice's label: a key of ours, or text a mod or a font list gave as it is.
fn label_of(choice: &Value, ui: &mut Ui) -> SharedString {
    ui.tr(choice.text("label"))
}

/// The control of a row alone. `inert`: something else holds it.
pub fn control(row: &Value, value: &Value, inert: bool, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let key: SharedString = row.text("key").to_owned().into();
    let label = ui.tr(row.text("label"));
    match row.text("control") {
        "toggle" => {
            let on = value.as_bool().unwrap_or(false);
            let p = ui.m.on(("set", &key), on);
            let k = key.clone();
            kit::toggle(key.clone(), on, p, inert, label, l)
                .when(!inert, |el| el.on_click(move |_, _, cx| write(&k, json!(!on), cx)))
                .into_any_element()
        }
        "slider" | "number" => number(row, value, inert, ui),
        "select" | "action_binding" | "font" | "curve" if row.has("choices") => {
            let list = row.list("choices");
            let now = match value {
                Value::Array(list) => list.first().cloned().unwrap_or_default(),
                v => v.clone(),
            };
            let on = list.iter().find(|c| c.get("value") == Some(&now));
            let text = match on {
                Some(choice) => label_of(choice, ui),
                None => shown(&now).into(),
            };
            let open = local::of(ui.cx).unfolded == key;
            let k = key.clone();
            kit::press(SharedString::from(format!("{key}-pick")), l.high, l.highest, l.highest, l)
                .role(A11y::ComboBox)
                .aria_label(SharedString::from(format!("{label}: {text}")))
                .max_w(px(240.0))
                .h(px(30.0))
                .px(px(l.sm))
                .gap(px(l.xs))
                .rounded(px(l.r_sm))
                .relative()
                .children(crate::decor::over("button", l.r_sm, open, l))
                .child(kit::text(text, l.label, if inert { l.dim } else { l.fg }))
                .child(icon(if open { "expand_less" } else { "expand_more" }, l.icon, l.dim, false, l))
                .when(!inert, |el| {
                    el.on_click(move |_, _, cx| {
                        let k = k.clone();
                        local::change(cx, |l| l.unfolded = if l.unfolded == k { "".into() } else { k })
                    })
                })
                .into_any_element()
        }
        "color" => {
            let text = shown(value);
            let swatch = Rgba::parse(&text).map_or(l.high, hsla);
            let k = key.clone();
            let on: OnText = Rc::new(move |text, done, cx| {
                if done && Rgba::parse(text).is_some() {
                    write(&k, json!(text), cx);
                }
            });
            let field = input(&key, "#rrggbb".into(), &text, on, ui);
            kit::row()
                .gap(px(l.sm))
                .child(div().size(px(24.0)).rounded(px(l.r_sm)).bg(swatch).border_1().border_color(l.line))
                .child(div().w(px(110.0)).when(inert, |el| el.opacity(0.5)).child(field))
                .into_any_element()
        }
        "pick_list" | "list" => {
            let n = value.as_array().map_or(0, Vec::len);
            let open = local::of(ui.cx).unfolded == key;
            let k = key.clone();
            kit::press(SharedString::from(format!("{key}-list")), l.high, l.highest, l.highest, l)
                .role(A11y::Button)
                .aria_label(label)
                .h(px(30.0))
                .px(px(l.sm))
                .gap(px(l.xs))
                .rounded(px(l.r_sm))
                .relative()
                .children(crate::decor::over("button", l.r_sm, open, l))
                .child(kit::text(n.to_string(), l.label, if inert { l.dim } else { l.fg }))
                .child(icon(if open { "expand_less" } else { "expand_more" }, l.icon, l.dim, false, l))
                .when(!inert, |el| {
                    el.on_click(move |_, _, cx| {
                        let k = k.clone();
                        local::change(cx, |l| l.unfolded = if l.unfolded == k { "".into() } else { k })
                    })
                })
                .into_any_element()
        }
        "records" => kit::text(value.as_array().map_or(0, Vec::len).to_string(), l.label, l.dim).into_any_element(),
        // text, shortcut, and a font or a curve without a list
        _ => {
            let list = value.is_array();
            let k = key.clone();
            let on: OnText = Rc::new(move |text, done, cx| {
                if done {
                    let value = if list {
                        json!(text.split(',').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>())
                    } else {
                        json!(text)
                    };
                    write(&k, value, cx);
                }
            });
            let field = input(&key, "".into(), &shown(value), on, ui);
            div().w(px(220.0)).when(inert, |el| el.opacity(0.5)).child(field).into_any_element()
        }
    }
}

fn number(row: &Value, value: &Value, inert: bool, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let key: SharedString = row.text("key").to_owned().into();
    let now = value.as_f64().unwrap_or(0.0);
    let (min, max) = (row.maybe("min"), row.maybe("max"));
    let step = row.maybe("step").filter(|s| *s > 0.0).unwrap_or(1.0);
    let whole = row.text("type") == "int";
    let send = move |v: f64| if whole { json!(v.round() as i64) } else { json!((v * 10_000.0).round() / 10_000.0) };
    let unit = row.text("unit").to_owned();
    let text = if unit.is_empty() { shown(value) } else { format!("{} {unit}", shown(value)) };
    let (Some(min), Some(max)) = (min, max) else {
        let k = key.clone();
        let on: OnText = Rc::new(move |text, done, cx| {
            if done && let Ok(v) = text.trim().parse::<f64>() {
                write(&k, send(v), cx);
            }
        });
        let field = input(&key, "".into(), &shown(value), on, ui);
        return div().w(px(110.0)).child(field).into_any_element();
    };
    let k = key.clone();
    let set: kit::OnValue = Rc::new(move |v, _, cx| {
        let v = ((v as f64 * (max - min)) / step).round() * step + min;
        write(&k, send(v), cx);
    });
    let part = if max > min { ((now - min) / (max - min)) as f32 } else { 0.0 };
    let label = ui.tr(row.text("label"));
    let slider = kit::slider(key, part, inert, label, set, l, ui.window, ui.cx);
    kit::row()
        .w(px(190.0))
        .gap(px(l.sm))
        .child(slider)
        .child(kit::text(text, l.label, l.dim).w(px(52.0)).flex_none().text_right())
        .into_any_element()
}

/// What unfolds under a row: its choices, or its list with what can be added to it.
pub fn unfolded(row: &Value, value: &Value, ui: &mut Ui) -> Option<AnyElement> {
    let l = ui.l;
    let key: SharedString = row.text("key").to_owned().into();
    if local::of(ui.cx).unfolded != key {
        return None;
    }
    let choices = row.list("choices");
    let many = matches!(row.text("control"), "pick_list" | "list");
    let mut el =
        kit::col().id(SharedString::from(format!("{key}-open"))).w_full().max_h(px(280.0)).overflow_y_scroll();
    if !many {
        let list = value.is_array();
        let now = if list { value.get(0).cloned().unwrap_or_default() } else { value.clone() };
        for (i, choice) in choices.iter().enumerate() {
            let v = choice.get("value").cloned().unwrap_or_default();
            let on = v == now;
            let label = label_of(choice, ui);
            let k = key.clone();
            el = el.child(
                kit::line((key.clone(), i), Some(if on { "check" } else { "" }), label, "", on, l).on_click(
                    move |_, _, cx| {
                        let v = if list { json!([v]) } else { v.clone() };
                        write(&k, v, cx);
                        local::change(cx, |l| l.unfolded = "".into());
                    },
                ),
            );
        }
        return Some(el.into_any_element());
    }
    let list: Vec<String> = value.as_array().into_iter().flatten().map(shown).collect();
    let name = |v: &str, ui: &mut Ui| match choices.iter().find(|c| c.text("value") == v) {
        Some(c) => label_of(c, ui),
        None => v.to_owned().into(),
    };
    let edit = |f: Change| {
        let (key, list) = (key.clone(), list.clone());
        move |_: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut App| {
            let mut list = list.clone();
            f(&mut list);
            write(&key, json!(list), cx);
        }
    };
    for (i, v) in list.iter().enumerate() {
        let label = name(v, ui);
        let last = i + 1 == list.len();
        el = el.child(
            kit::row()
                .w_full()
                .px(px(l.sm))
                .gap(px(2.0))
                .child(kit::text(label.clone(), l.body, l.fg).flex_1())
                .when(i > 0, |el| {
                    el.child(
                        kit::icon_button((key.clone(), i * 3), "arrow_upward", label.clone(), 26.0, false, l)
                            .on_click(edit(Rc::new(move |list| list.swap(i, i - 1)))),
                    )
                })
                .when(!last, |el| {
                    el.child(
                        kit::icon_button((key.clone(), i * 3 + 1), "arrow_downward", label.clone(), 26.0, false, l)
                            .on_click(edit(Rc::new(move |list| list.swap(i, i + 1)))),
                    )
                })
                .child(
                    kit::icon_button((key.clone(), i * 3 + 2), "close", label.clone(), 26.0, false, l).on_click(
                        edit(Rc::new(move |list| {
                            list.remove(i);
                        })),
                    ),
                ),
        );
    }
    let mut more = kit::row().flex_wrap().gap(px(l.xs)).p(px(l.sm));
    for choice in choices.iter().filter(|c| !list.iter().any(|v| v == c.text("value"))) {
        let (label, v) = (label_of(choice, ui), choice.text("value").to_owned());
        more = more.child(
            kit::chip(SharedString::from(format!("{key}+{v}")), format!("+ {label}"), false, l)
                .on_click(edit(Rc::new(move |list| list.push(v.clone())))),
        );
    }
    if choices.is_empty() {
        let (k, had) = (key.clone(), list.clone());
        let on: OnText = Rc::new(move |text, done, cx| {
            if done && !text.trim().is_empty() {
                let mut list = had.clone();
                list.push(text.trim().to_owned());
                write(&k, json!(list), cx);
            }
        });
        let field = input(&format!("{key}-add"), "+".into(), "", on, ui);
        more = more.child(div().w(px(260.0)).child(field));
    }
    Some(el.child(more).into_any_element())
}

/// Why a row cannot be changed here, or empty: a layer above the user's, or another setting it needs.
pub fn held(row: &Value, entry: &Value, schema: &Value, ui: &mut Ui) -> SharedString {
    if entry.has("forced_by") {
        return ui.trf("settings.source.forced", &[("name", entry.text("forced_by"))]);
    }
    if entry.text("reason").is_empty() {
        return "".into();
    }
    if entry.text("reason") != "settings.inert.requires" {
        return ui.tr(entry.text("reason"));
    }
    let by = entry.text("inert_by");
    let Some(other) = rows(schema, |_, _, r| r.text("key") == by).first().copied() else {
        return ui.tr("frontend.module.held");
    };
    let mut text = ui.tr(other.text("label")).to_string();
    let coupling = row
        .list("couplings")
        .iter()
        .find(|c| c.text("key") == by && c.text("kind") == "requires" && c.text("op") == "eq");
    if let Some(choice) =
        coupling.and_then(|c| other.list("choices").iter().find(|o| o.get("value") == c.get("value")))
    {
        text = format!("{text}: {}", label_of(choice, ui));
    }
    ui.trf("frontend.module.needs", &[("key", &text)])
}

/// A row as a line of a list: its name, its control, and under it why it is held or what failed.
pub fn row(row: &Value, schema: &Value, help: bool, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let key = row.text("key");
    let entry = entry(key, ui);
    let value = entry.get("value").or_else(|| row.get("default")).cloned().unwrap_or_default();
    let why = held(row, &entry, schema, ui);
    let inert = !why.is_empty();
    let label = ui.tr(row.text("label"));
    let control = control(row, &value, inert, ui);
    let under = unfolded(row, &value, ui);
    let failed = local::failed(key, ui.cx);
    let own = matches!(entry.text("source.kind"), "user" | "gui");
    let reset = ui.tr("settings.reset");
    let k = key.to_owned();
    let about = (help && row.has("help")).then(|| ui.tr(row.text("help")));
    kit::col()
        .w_full()
        .gap(px(2.0))
        .child(
            kit::row()
                .w_full()
                .min_h(px(36.0))
                .gap(px(l.sm))
                .child(
                    kit::col()
                        .flex_1()
                        .min_w_0()
                        .child(kit::para(label, l.body, if inert { l.dim } else { l.fg }, 2))
                        .children(about.map(|t| kit::para(t, l.caption, l.dim, 3))),
                )
                .when(help && own && !inert, |el| {
                    el.child(
                        kit::icon_button(SharedString::from(format!("{k}-reset")), "undo", reset, 26.0, false, l)
                            .on_click(move |_, _, cx| {
                                local::apply(json!([{ "reset": k }]), &k, "quick.options.refused", cx)
                            }),
                    )
                })
                .child(control),
        )
        .when(inert, |el| el.child(kit::para(why, l.caption, l.dim, 2)))
        .children(failed.map(|why| kit::para(why, l.caption, l.error, 3)))
        .children(under)
        .into_any_element()
}
