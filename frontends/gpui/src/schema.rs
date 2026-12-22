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
    records, store,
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

/// The entry of the config document: `{value, source, forced_by?, reason?}`; the chosen output's own where it has one.
pub fn entry(key: &str, ui: &mut Ui) -> Value {
    let scope = local::of(ui.cx).scope.clone();
    let config = ui.doc("config");
    let own = config.get("outputs").and_then(|o| o.get(&*scope)).and_then(|o| o.get(key));
    own.or_else(|| config.get("values")?.get(key)).cloned().unwrap_or(Value::Null)
}

/// An edit of a setting, for the output Settings is on where the setting can have one value per output.
pub fn op(mut op: Value, key: &str, cx: &mut App) -> Value {
    let scope = local::of(cx).scope.clone();
    if !scope.is_empty() {
        let schema = store::doc("schema.settings", cx);
        if rows(&schema, |_, _, r| r.text("key") == key).first().is_some_and(|r| r.on("per_output")) {
            op["output"] = json!(&*scope);
        }
    }
    op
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

pub fn write(key: &str, value: Value, cx: &mut App) {
    let op = op(json!({ "set": key, "value": value }), key, cx);
    local::apply(json!([op]), key, "quick.options.refused", cx);
}

/// A style or a look is taken on by its action, which says what else of it takes effect; anything else is a value.
fn choose(from: &str, key: &str, value: Value, cx: &mut App) {
    let action = match from {
        "styles" => "theme.style.apply",
        "looks" => "theme.look.apply",
        _ => return write(key, value, cx),
    };
    if value == "none" {
        return write(key, value, cx);
    }
    local::request(key, action, json!({ "name": value }), "settings.appearance.refused", cx);
}

/// The rows whose choices are a gallery: they stand open on their page.
fn gallery(row: &Value) -> bool {
    matches!(row.text("choices_from"), "styles" | "looks" | "palettes" | "motion.profiles")
}

/// The choices of a row; a font row has the installed ones of the row that lists them.
fn choices(row: &Value, cx: &mut App) -> Vec<Value> {
    if row.text("control") != "font" || row.has("choices") {
        return row.list("choices").to_vec();
    }
    let schema = store::doc("schema.settings", cx);
    let from = rows(&schema, |_, _, r| r.text("choices_from") == "fonts.installed");
    from.first().map(|r| r.list("choices").to_vec()).unwrap_or_default()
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
        "select" | "action_binding" | "font" | "curve" if row.has("choices") || row.text("control") == "font" => {
            let list = choices(row, ui.cx);
            let now = match value {
                Value::Array(list) => list.first().cloned().unwrap_or_default(),
                v => v.clone(),
            };
            let on = list.iter().find(|c| c.get("value") == Some(&now));
            let text = match on {
                Some(choice) => label_of(choice, ui),
                None if shown(&now).is_empty() => ui.tr("settings.ui.not_set"),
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
            let (u, open) = (key.clone(), local::of(ui.cx).unfolded == key);
            let mix = label.clone();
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
                .child(
                    kit::press(SharedString::from(format!("{key}-mix")), swatch, swatch, swatch, l)
                        .role(A11y::Button)
                        .aria_label(mix)
                        .size(px(24.0))
                        .flex_none()
                        .rounded(px(l.r_sm))
                        .border_1()
                        .border_color(l.line)
                        .when(!inert, |el| {
                            el.on_click(move |_, _, cx| {
                                let u = if open { "".into() } else { u.clone() };
                                local::change(cx, |l| l.unfolded = u)
                            })
                        }),
                )
                .child(div().w(px(110.0)).when(inert, |el| el.opacity(0.5)).child(field))
                .into_any_element()
        }
        "pick_list" | "list" | "records" => {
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
        "shortcut" => {
            let on = local::of(ui.cx).recording == key;
            let combo = shown(value);
            let text = match (on, combo.is_empty()) {
                (true, _) => ui.tr("keys.recorder.prompt"),
                (_, true) => ui.tr("keys.recorder.none"),
                _ => combo.replace('+', " + ").into(),
            };
            let name = ui.trf("keys.recorder.name", &[("label", &label), ("combo", &text)]);
            let k = key.clone();
            kit::press(SharedString::from(format!("{key}-rec")), l.high, l.highest, l.highest, l)
                .role(A11y::Button)
                .aria_label(name)
                .h(px(30.0))
                .min_w(px(120.0))
                .px(px(l.sm))
                .gap(px(l.xs))
                .rounded(px(l.r_sm))
                .relative()
                .when(inert, |el| el.opacity(0.5))
                .when(on, |el| el.border_1().border_color(l.accent))
                .children(crate::decor::over("button", l.r_sm, on, l))
                .child(icon("keyboard", l.icon, if on { l.accent } else { l.dim }, false, l))
                .child(kit::text(text, l.label, if inert || combo.is_empty() { l.dim } else { l.fg }))
                .when(!inert, |el| {
                    el.on_click(move |_, _, cx| {
                        let k = k.clone();
                        local::change(cx, |l| {
                            l.notice = "".into();
                            l.taken = None;
                            l.recording = if l.recording == k { "".into() } else { k };
                        })
                    })
                })
                .into_any_element()
        }
        // text, and a curve without a list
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
    match row.text("control") {
        "records" => return Some(records::editor(row, value, ui)),
        "color" => return Some(mixer(key, value, ui)),
        _ => {}
    }
    let choices = choices(row, ui.cx);
    let from = row.text("choices_from").to_owned();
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
            let (k, from) = (key.clone(), from.clone());
            el = el.child(
                kit::line((key.clone(), i), Some(if on { "check" } else { "" }), label, "", on, l).on_click(
                    move |_, _, cx| {
                        let v = if list { json!([v]) } else { v.clone() };
                        choose(&from, &k, v, cx);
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

/// A colour's three sliders: hue, saturation, lightness.
fn mixer(key: SharedString, value: &Value, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let now = Rgba::parse(&shown(value)).map_or(l.accent, hsla);
    let mut el = kit::col().gap(px(l.xs)).py(px(l.xs));
    let hue = ui.tr("palettes.picker.hue");
    let pct = |v: f32| (v * 100.0).round().to_string();
    let square = ui.trf("palettes.picker.square_value", &[("s", &pct(now.s)), ("l", &pct(now.l))]);
    let parts = [("palette", hue, now.h), ("water_drop", square.clone(), now.s), ("light_mode", square, now.l)];
    for (i, (name, label, part)) in parts.into_iter().enumerate() {
        let k = key.clone();
        let set: kit::OnValue = Rc::new(move |v, _, cx| {
            let mut c = now;
            match i {
                0 => c.h = v,
                1 => c.s = v,
                _ => c.l = v,
            }
            let c = c.to_rgb();
            let byte = |v: f32| (v * 255.0).round() as u8;
            write(&k, json!(format!("#{:02x}{:02x}{:02x}", byte(c.r), byte(c.g), byte(c.b))), cx);
        });
        let slider =
            kit::slider(SharedString::from(format!("{key}-{name}")), part, false, label, set, l, ui.window, ui.cx);
        el = el.child(kit::row().gap(px(l.sm)).child(icon(name, l.icon, l.dim, false, l)).child(slider));
    }
    el.into_any_element()
}

/// The choices of a gallery, in their categories: what is in effect is lit.
fn cards(row: &Value, value: &Value, inert: bool, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let key: SharedString = row.text("key").to_owned().into();
    let from = row.text("choices_from").to_owned();
    let mut el = kit::col().w_full().gap(px(l.sm)).when(inert, |el| el.opacity(0.5));
    let mut group = "";
    let mut chips = kit::row().flex_wrap().gap(px(l.xs));
    let list = row.list("choices");
    // (a group stands where its first choice does; the list has them in the order they were made)
    let mut groups: Vec<&str> = Vec::new();
    for choice in list {
        if !groups.contains(&choice.text("group")) {
            groups.push(choice.text("group"));
        }
    }
    let of = |g: &str| groups.iter().position(|other| *other == g);
    let mut sorted: Vec<(usize, &Value)> = list.iter().enumerate().collect();
    sorted.sort_by_key(|(_, choice)| of(choice.text("group")));
    for (i, choice) in sorted {
        if choice.text("group") != group {
            group = choice.text("group");
            el = el.child(std::mem::replace(&mut chips, kit::row().flex_wrap().gap(px(l.xs))));
            let name = format!("appearance.category.{group}");
            if store::strings(ui.cx).has(&name) {
                let name = ui.tr(&name);
                el = el.child(kit::heading(name, l));
            }
        }
        let v = choice.get("value").cloned().unwrap_or_default();
        let (label, k, from) = (label_of(choice, ui), key.clone(), from.clone());
        chips = chips.child(
            kit::chip((key.clone(), i), label, v == *value, l)
                .when(!inert, |el| el.on_click(move |_, _, cx| choose(&from, &k, v.clone(), cx))),
        );
    }
    el.child(chips).into_any_element()
}

/// Where a value comes from, in words.
pub fn source(key: &str, entry: &Value, ui: &mut Ui) -> SharedString {
    let name = entry.text("source.name").to_owned();
    let nix = |ui: &mut Ui| ui.trf("settings.source.nix", &[("path", &format!("programs.kurashi.settings.{key}"))]);
    match entry.text("source.kind") {
        kind @ ("default" | "user") => ui.tr(&format!("settings.source.{kind}")),
        "profile" => ui.trf("settings.source.profile", &[("name", &name)]),
        "theme" if name.is_empty() => ui.tr("settings.source.theme_plain"),
        "theme" => match name.split_once(':') {
            Some((pack @ ("style" | "look"), of)) => {
                let label = ui.tr(&format!("config.choice.{pack}.{of}"));
                ui.trf(&format!("settings.source.{pack}"), &[("name", &label)])
            }
            _ => ui.trf("settings.source.theme", &[("name", &name)]),
        },
        "nix" => nix(ui),
        "forced" if name == "nix" => nix(ui),
        "forced" => {
            let by = format!("settings.source.by.{name}");
            if store::strings(ui.cx).has(&by) {
                ui.tr(&by)
            } else {
                ui.trf("settings.source.forced", &[("name", &name)])
            }
        }
        kind => kind.to_owned().into(),
    }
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
    let open = help && gallery(row);
    let (control, under) = if open {
        (gpui::Empty.into_any_element(), Some(cards(row, &value, inert, ui)))
    } else {
        (control(row, &value, inert, ui), unfolded(row, &value, ui))
    };
    let from = help.then(|| source(key, &entry, ui));
    let marks: Vec<SharedString> =
        [(help && row.on("restart"), "restart"), (help && row.on("per_output"), "per_output")]
            .into_iter()
            .filter(|(on, _)| *on)
            .map(|(_, name)| ui.tr(&format!("settings.ui.{name}")))
            .collect();
    let extra = (row.text("control") == "shortcut").then(|| recorder(key, ui)).flatten();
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
                        .children(about.map(|t| kit::para(t, l.caption, l.dim, 12)))
                        .children(from.map(|t| {
                            let t = marks.iter().fold(t.to_string(), |t, mark| format!("{t} · {mark}"));
                            kit::text(t, l.caption, if own { l.accent } else { l.dim.opacity(0.8) })
                        })),
                )
                .when(help && own && !inert, |el| {
                    el.child(
                        kit::icon_button(SharedString::from(format!("{k}-reset")), "undo", reset, 26.0, false, l)
                            .on_click(move |_, _, cx| {
                                let op = op(json!({ "reset": k }), &k, cx);
                                local::apply(json!([op]), &k, "quick.options.refused", cx)
                            }),
                    )
                })
                .child(control),
        )
        .when(inert, |el| el.child(kit::para(why, l.caption, l.dim, 2)))
        .children(failed.map(|why| kit::para(why, l.caption, l.error, 12)))
        .children(extra)
        .children(under)
        .into_any_element()
}

/// Under the shortcut that is being recorded: what the keys do, or whose the pressed combination already is.
fn recorder(key: &str, ui: &mut Ui) -> Option<AnyElement> {
    let l = ui.l;
    let state = local::of(ui.cx);
    if let Some((_, combo, other)) = state.taken.clone().filter(|(k, ..)| k == key) {
        let schema = ui.doc("schema.settings");
        let label = rows(&schema, |_, _, r| r.text("key") == &*other).first().map(|r| r.text("label").to_owned());
        let action = ui.tr(&label.unwrap_or_else(|| other.to_string()));
        let text = ui.trf("keys.recorder.taken", &[("combo", &combo), ("action", &action)]);
        let (replace, cancel) = (ui.tr("keys.recorder.replace"), ui.tr("keys.recorder.cancel"));
        let k = key.to_owned();
        return Some(
            kit::row()
                .gap(px(l.sm))
                .child(kit::para(text, l.caption, l.fg, 12).flex_1())
                .child(kit::button("rec-replace", replace, true, l).on_click(move |_, _, cx| {
                    let ops = json!([{ "set": k, "value": &*combo }, { "set": &*other, "value": "" }]);
                    local::apply(ops, &k, "quick.options.refused", cx);
                    local::change(cx, |l| l.taken = None);
                }))
                .child(
                    kit::button("rec-cancel", cancel, false, l)
                        .on_click(|_, _, cx| local::change(cx, |l| l.taken = None)),
                )
                .into_any_element(),
        );
    }
    if state.recording != key {
        return None;
    }
    let notice = state.notice.clone();
    let text = if notice.is_empty() { ui.tr("keys.recorder.hint") } else { notice };
    Some(kit::para(text, l.caption, l.dim, 2).into_any_element())
}

/// A key pressed while a shortcut is recorded. False when none is.
pub fn record(e: &gpui::KeyDownEvent, cx: &mut App) -> bool {
    let key = local::of(cx).recording.clone();
    if key.is_empty() {
        return false;
    }
    let m = e.keystroke.modifiers;
    let bare = !(m.control || m.alt || m.shift || m.platform);
    let name = key_name(&e.keystroke.key);
    match (&*name, bare) {
        ("Escape", true) => local::change(cx, |l| l.recording = "".into()),
        ("BackSpace", true) => {
            local::change(cx, |l| l.recording = "".into());
            write(&key, json!(""), cx);
        }
        _ if !(m.control || m.alt || m.platform) && name.chars().count() == 1 => {
            let notice = store::trf("keys.recorder.needs_modifier", &[("key", &name)], cx);
            local::change(cx, |l| l.notice = notice);
        }
        _ => {
            let held = [(m.platform, "Mod"), (m.control, "Ctrl"), (m.alt, "Alt"), (m.shift, "Shift")];
            let combo =
                held.iter().filter(|(on, _)| *on).map(|(_, n)| *n).chain([&*name]).collect::<Vec<_>>().join("+");
            local::change(cx, |l| l.recording = "".into());
            let canon = combo.to_lowercase();
            let binds = store::doc("svc.keys", cx);
            let other = binds
                .list("binds")
                .iter()
                .find(|b| b.text("canon") == canon && b.text("key") != &*key)
                .map(|b| SharedString::from(b.text("key").to_owned()));
            match other {
                Some(other) => local::change(cx, |l| l.taken = Some((key, combo.into(), other))),
                None => write(&key, json!(combo), cx),
            }
        }
    }
    true
}

/// gpui's name of a key as xkb, and with it the daemon, writes it.
fn key_name(key: &str) -> String {
    match key {
        "enter" => "Return",
        "escape" => "Escape",
        "backspace" => "BackSpace",
        "delete" => "Delete",
        "insert" => "Insert",
        "tab" => "Tab",
        "space" | " " => "Space",
        "left" => "Left",
        "right" => "Right",
        "up" => "Up",
        "down" => "Down",
        "home" => "Home",
        "end" => "End",
        "pageup" => "Page_Up",
        "pagedown" => "Page_Down",
        "," => "Comma",
        "." => "Period",
        "/" => "Slash",
        ";" => "Semicolon",
        "'" => "Apostrophe",
        "-" => "Minus",
        "=" => "Equal",
        "[" => "BracketLeft",
        "]" => "BracketRight",
        "\\" => "Backslash",
        "`" => "Grave",
        other => return other.to_uppercase(),
    }
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::key_name;

    #[test]
    fn keys_are_named_as_the_config_names_them() {
        for (key, name) in [("a", "A"), ("enter", "Return"), ("f5", "F5"), ("pageup", "Page_Up"), ("/", "Slash")] {
            assert_eq!(key_name(key), name);
        }
    }
}
