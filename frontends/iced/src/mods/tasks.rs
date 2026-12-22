//! The user's tasks file and note (docs/ux/tasks.md of the main shell).

use std::rc::Rc;

use el::{
    AnyElement, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    div, prelude::FluentBuilder, px,
};
use kurashi_client::{Look as _, Value, json};

use super::{
    BASE, Glance, Native, ask, button, check, day, field, go, head, key, note, open, or, own, short_day, state,
    tabs, title, today,
};
use crate::{
    icons::icon,
    kit, schema,
    ui::{Ui, setting_on},
};

pub const MOD: Native = Native { id: "tasks", glance, panel: Some(panel), desk, ..BASE };

#[derive(Default)]
struct Panel {
    notes: bool,
    editing: String,
}

fn glance(ui: &mut Ui) -> Option<Glance> {
    let d = own("tasks", ui);
    let n = d.int("open");
    let failed = d.text("state") == "error";
    let count = setting_on("mods.tasks.bar_count", ui.output, ui.cx).as_bool() == Some(true) && d.has("state");
    let text = match (count, failed) {
        (false, _) => String::new(),
        (_, true) => "!".into(),
        _ => n.to_string(),
    };
    let mut g = Glance::new("checklist", text, open("tasks"), ui);
    g.a11y = if failed {
        ui.tr(or(&d, "reason", "mod-tasks.error.read"))
    } else {
        ui.trf("mod-tasks.a11y.widget", &[("n", &n.to_string())])
    };
    Some(g)
}

/// The due day in words, and its ink.
fn due(t: &Value, ui: &mut Ui) -> Option<AnyElement> {
    let l = ui.l;
    let on = day(t.text("due"))?;
    let away = (on - today()).get_days();
    let label = match away {
        0 => ui.tr("mod-tasks.due.today"),
        1 => ui.tr("mod-tasks.due.tomorrow"),
        -1 => ui.tr("mod-tasks.due.yesterday"),
        _ => short_day(on, ui).into(),
    };
    let ink = match away {
        _ if t.on("done") => l.dim,
        ..=-1 => l.error,
        0 => l.accent,
        _ => l.dim,
    };
    Some(
        div()
            .px(px(l.sm))
            .py(px(1.0))
            .rounded(px(l.r_sm))
            .bg(l.high)
            .child(kit::text(label, l.caption, ink))
            .into_any_element(),
    )
}

fn mark(t: &Value, ui: &Ui) -> Option<AnyElement> {
    let (mark, ink) = match t.int("priority") {
        _ if t.on("done") => return None,
        1 => ("!!!", ui.l.error),
        2 => ("!!", ui.l.warning),
        3 => ("!", ui.l.dim),
        _ => return None,
    };
    Some(kit::text(mark, ui.l.label, ink).font_weight(ui.l.bold()).into_any_element())
}

fn tick(t: &Value, fixed: bool, ui: &mut Ui) -> AnyElement {
    let (id, on) = (t.text("id").to_owned(), t.on("done"));
    let k = if on { "mod-tasks.a11y.undone" } else { "mod-tasks.a11y.done" };
    let label = ui.trf(k, &[("text", t.text("text"))]);
    let el = check(format!("tick-{id}"), on, label, ui);
    if fixed {
        return el.opacity(crate::ink::faded(0.45)).into_any_element();
    }
    el.on_click(move |_, _, cx| ask("tasks", "tasks.toggle", json!({ "id": id }), cx)).into_any_element()
}

fn panel(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("tasks", ui);
    let at = state::<Panel>("tasks-panel", ui);
    let (notes, editing) = {
        let at = at.read(ui.cx);
        (at.notes, at.editing.clone())
    };
    let pick = at.clone();
    let tabs = tabs(
        "tasks",
        usize::from(notes),
        &[("tasks", "mod-tasks.tab.tasks"), ("notes", "mod-tasks.tab.notes")],
        move |i, cx| {
            pick.update(cx, |p, cx| {
                p.notes = i == 1;
                cx.notify();
            })
        },
        ui,
    );
    let mut el = kit::col().w_full().gap(px(l.md)).child(title("mod-tasks.panel.title", ui).child(tabs));
    if !d.has("state") {
        let text = ui.tr("mod-tasks.loading");
        return el.child(note(text, ui)).into_any_element();
    }
    if notes {
        return el.child(notes_tab(&d, ui)).into_any_element();
    }
    let failed = d.text("state") == "error";
    let fixed = d.text("reason") == "mod-tasks.read_only";
    if failed || fixed {
        let text = ui.tr(or(&d, "reason", "mod-tasks.error.read"));
        el = el.child(kit::para(text, l.label, if failed { l.error } else { l.dim }, 3));
    }
    if failed {
        return el.into_any_element();
    }
    if !fixed {
        el = el.child(field(
            "tasks-add",
            "mod-tasks.add.hint",
            |text, cx| ask("tasks", "tasks.add", json!({ "text": text }), cx),
            ui,
        ));
    }
    let list = d.list("tasks");
    if list.is_empty() {
        let text = ui.tr("mod-tasks.empty");
        el = el.child(kit::empty("task_alt", text, l));
        if d.text("state") == "missing" {
            let text = ui.tr("mod-tasks.missing.hint");
            el = el.child(note(text, ui));
        }
    }
    let mut section = "";
    let mut rows = kit::col().w_full().gap(px(2.0));
    for t in list {
        if !t.text("section").is_empty() && t.text("section") != section {
            section = t.text("section");
            rows = rows.child(kit::heading(section.to_owned(), l));
        }
        let id = t.text("id").to_owned();
        let box_ = tick(t, fixed, ui);
        let mut row = kit::row().w_full().gap(px(l.sm)).py(px(2.0)).child(box_);
        if editing == id && !fixed {
            let (this, task, before) = (at.clone(), id.clone(), t.text("text").to_owned());
            let hint = ui.tr("mod-tasks.edit.hint");
            let input = schema::input(
                &format!("edit-{id}"),
                hint,
                t.text("text"),
                Rc::new(move |text, done, cx| {
                    if !done {
                        return;
                    }
                    if !text.trim().is_empty() && text.trim() != before {
                        ask("tasks", "tasks.edit", json!({ "id": task, "text": text.trim() }), cx);
                    }
                    this.update(cx, |p, cx| {
                        p.editing.clear();
                        cx.notify();
                    });
                }),
                ui,
            );
            rows = rows.child(row.child(div().flex_1().child(input)));
            continue;
        }
        let done = t.on("done");
        let (this, task) = (at.clone(), id.clone());
        row = row
            .child(
                kit::focusable(div().id(SharedString::from(format!("task-{id}"))), l)
                    .flex_1()
                    .min_w_0()
                    .rounded(px(l.r_sm))
                    .child(
                        kit::para(t.text("text").to_owned(), l.body, if done { l.dim } else { l.fg }, 3)
                            .when(done, |el| el.line_through()),
                    )
                    .when(!fixed, |el| {
                        el.cursor_text().on_click(move |_, _, cx| {
                            this.update(cx, |p, cx| {
                                p.editing = task.clone();
                                cx.notify();
                            })
                        })
                    }),
            )
            .children(mark(t, ui))
            .children(due(t, ui));
        if !fixed {
            let label = ui.trf("mod-tasks.a11y.remove", &[("text", t.text("text"))]);
            row = row.child(
                kit::icon_button(SharedString::from(format!("del-{id}")), "close", label, 24.0, false, l)
                    .on_click(move |_, _, cx| ask("tasks", "tasks.remove", json!({ "id": id }), cx)),
            );
        }
        rows = rows.child(row);
    }
    let counts =
        ui.trf("mod-tasks.counts", &[("open", &d.int("open").to_string()), ("done", &d.int("done").to_string())]);
    let mut foot = kit::row().w_full().gap(px(l.sm)).child(kit::text(counts, l.label, l.dim).flex_1());
    if !fixed && d.int("done") > 0 {
        foot = foot.child(button(
            "clear",
            "",
            "mod-tasks.clear_done",
            false,
            go("tasks", "tasks.clear_done", json!({})),
            ui,
        ));
    }
    let file = ui.trf("mod-tasks.file", &[("path", &short(d.text("file")))]);
    el.child(rows).child(kit::separator(l)).child(foot).child(kit::text(file, l.caption, l.dim)).into_any_element()
}

/// A long path with its middle elided.
fn short(path: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    let path = match path.strip_prefix(&home).filter(|_| !home.is_empty()) {
        Some(rest) if rest.starts_with('/') => format!("~{rest}"),
        _ => path.to_owned(),
    };
    let chars: Vec<char> = path.chars().collect();
    if chars.len() <= 44 {
        return path;
    }
    let (head, tail) = (&chars[..18], &chars[chars.len() - 24..]);
    head.iter().chain(&['…']).chain(tail).collect()
}

fn notes_tab(d: &Value, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let n = d.at("notes").cloned().unwrap_or_default();
    if n.text("state") == "error" {
        let why = ui.tr(or(&n, "reason", "mod-tasks.error.read"));
        return kit::para(why, l.label, l.error, 3).into_any_element();
    }
    let mut page = kit::block(l).w_full().gap(px(2.0));
    let mut any = false;
    for line in n.text("text").lines() {
        any |= !line.trim().is_empty();
        page =
            page.child(kit::para(if line.is_empty() { " ".to_owned() } else { line.to_owned() }, l.body, l.fg, 6));
    }
    let add = field(
        "notes-add",
        "mod-tasks.notes.hint",
        |text, cx| ask("tasks", "tasks.notes.add", json!({ "text": text }), cx),
        ui,
    );
    let file = ui.trf("mod-tasks.file", &[("path", &short(n.text("file")))]);
    kit::col()
        .w_full()
        .gap(px(l.md))
        .when(any, |el| el.child(page))
        .child(add)
        .child(kit::text(file, l.caption, l.dim))
        .into_any_element()
}

/// The note's first lines, without Markdown's marks.
fn lines(text: &str, most: usize) -> Vec<String> {
    text.lines()
        .map(|line| {
            let line = line.trim_start();
            let line = line.trim_start_matches('#').trim_start_matches(['-', '*', '+', '>']).trim_start();
            ["[ ] ", "[x] ", "[X] "].iter().find_map(|b| line.strip_prefix(b)).unwrap_or(line).trim().to_owned()
        })
        .filter(|line| !line.is_empty())
        .take(most)
        .collect()
}

fn desk(card: &str, ui: &mut Ui) -> Option<AnyElement> {
    let l = ui.l;
    let d = own("tasks", ui);
    if card == "notes" {
        let n = d.at("notes").cloned().unwrap_or_default();
        let lines = lines(n.text("text"), 6);
        let failed = n.text("state") == "error";
        if lines.is_empty() && !failed {
            return None;
        }
        let mut el = kit::col().w_full().gap(px(l.xs)).child(head("mod-tasks.notes.title", ui));
        if failed {
            let why = ui.tr(or(&n, "reason", "mod-tasks.error.read"));
            el = el.child(kit::para(why, l.label, l.error, 3));
        }
        for line in lines {
            el = el.child(kit::para(line, l.body, l.fg, 2));
        }
        let on = open("tasks");
        let label = ui.tr("mod-tasks.notes.open");
        return Some(
            kit::focusable(div().id("desk-note").cursor_pointer(), l)
                .aria_label(label)
                .rounded(px(l.r_sm))
                .child(el)
                .on_click(move |_, _, cx| on(cx))
                .into_any_element(),
        );
    }
    if !d.has("state") {
        return None;
    }
    let failed = d.text("state") == "error";
    let fixed = d.text("reason") == "mod-tasks.read_only";
    let count = ui.trf("mod-tasks.open_count", &[("n", &d.int("open").to_string())]);
    let mut top = kit::row().w_full().child(head("mod-tasks.title", ui).flex_1());
    if !failed {
        top = top.child(kit::text(count, l.caption, l.dim));
        if !fixed {
            top = top.child(key("desk-add", "add", "mod-tasks.add", open("tasks"), ui));
        }
    }
    let mut el = kit::col().w_full().gap(px(l.sm)).child(top);
    if failed {
        let why = ui.tr(or(&d, "reason", "mod-tasks.error.read"));
        return Some(el.child(kit::para(why, l.label, l.error, 3)).into_any_element());
    }
    let mut list: Vec<&Value> = d.list("tasks").iter().collect();
    list.sort_by_key(|t| t.on("done"));
    if list.is_empty() {
        let text = ui.tr("mod-tasks.empty");
        el = el.child(
            kit::row()
                .gap(px(l.sm))
                .child(icon("task_alt", 24.0, l.accent, false, l))
                .child(kit::text(text, l.body, l.fg)),
        );
    }
    for t in list.iter().take(7) {
        let done = t.on("done");
        let row = kit::row().w_full().gap(px(l.sm)).child(tick(t, fixed, ui)).child(
            kit::text(t.text("text").to_owned(), l.body, if done { l.dim } else { l.fg })
                .flex_1()
                .when(done, |el| el.line_through()),
        );
        el = el.child(row.children(mark(t, ui)).children(due(t, ui)));
    }
    if list.len() > 7 {
        let more = ui.trf("mod-tasks.more", &[("n", &(list.len() - 7).to_string())]);
        el = el.child(kit::text(more, l.label, l.dim));
    }
    Some(el.into_any_element())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_note_loses_its_marks() {
        let text = "# Head\n\n- one\n- [x] two\n> three";
        assert_eq!(super::lines(text, 9), ["Head", "one", "two", "three"]);
        assert_eq!(super::lines(text, 2).len(), 2);
    }
}
