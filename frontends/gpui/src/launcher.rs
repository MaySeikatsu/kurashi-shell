//! The launcher: one field and what the daemon finds for it (`query launcher`). Its modes are the daemon's too, by the
//! first letter; this file knows how a kind of row looks and what Enter does with it.

use std::{cell::RefCell, rc::Rc};

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Entity, Focusable, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Pixels, Render, Role as A11y, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, StyledImage, Window, canvas, div, point, prelude::FluentBuilder, px, size,
};
use kurashi_client::{Look as _, Role, Value, json};

use crate::{
    bar, decor,
    field::Field,
    icons::icon,
    kit, local, showcase, store,
    store::Base,
    ui::{self, Ui, app_icon, picture},
    wall::{Entry, Wall},
    windows::{self, Kind, Spec},
};

const WIDTH: f32 = 640.0;
const EMOJI: usize = 11;

pub fn spec() -> Spec {
    crate::stage::over()
}

pub fn open(cx: &mut App) -> bool {
    store::doc("runtime.ui", cx).on("launcher")
}

pub struct Launcher {
    output: SharedString,
    base: Base,
    field: Entity<Field>,
    scroll: ScrollHandle,
    items: Vec<Value>,
    /// The words the list belongs to; None until the first answer.
    of: Option<String>,
    asked: u64,
    at: usize,
    error: Option<SharedString>,
    /// Clearing the clipboard's history waits for a second Enter.
    clearing: bool,
    /// What the daemon wants in the field (`runtime.ui.launcher_query`).
    given: String,
    /// The whole of a clipboard entry.
    peek: Option<(String, Result<Value, SharedString>)>,
    input: Vec<Bounds<Pixels>>,
    /// The showcase's: everything there is as running type.
    wall: Option<Set>,
}

struct Set {
    wall: Rc<RefCell<Wall>>,
    /// What there is without a word written, by mode; None until it was answered.
    all: [Option<Vec<Value>>; MODES.len()],
    /// How many of the items the words match.
    found: usize,
    /// The answers so far, by the mode they came from.
    parts: Vec<Vec<Value>>,
}

/// The modes whose rows stand on the wall beside the apps, with what has no mode first. (Not the clipboard: what was
/// copied is not put up unasked; not the keys: they cannot be taken.)
const MODES: [&str; 3] = ["", ">", ":"];

impl Launcher {
    pub fn new(output: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder = store::tr("launcher.placeholder", cx);
        let me = cx.weak_entity();
        let field = cx.new(|cx| {
            let mut field = Field::new(placeholder, cx);
            field.bare = true;
            field.on = Some(std::rc::Rc::new(move |text, done, cx| {
                let text = text.to_owned();
                let _ = me.update(cx, |me, cx| if done { me.run(me.at, cx) } else { me.ask(text, cx) });
            }));
            field
        });
        window.focus(&field.focus_handle(cx), cx);
        let mut launcher = Launcher {
            output,
            base: Base::default(),
            field,
            scroll: ScrollHandle::new(),
            items: Vec::new(),
            of: None,
            asked: 0,
            at: 0,
            error: None,
            clearing: false,
            given: "\0".into(),
            peek: None,
            input: Vec::new(),
            wall: showcase::on().then(|| Set {
                wall: Rc::default(),
                all: Default::default(),
                found: 0,
                parts: Vec::new(),
            }),
        };
        launcher.follow(cx);
        launcher
    }

    /// The query the launcher was opened with, once for each time it changes.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let doc = store::doc("runtime.ui", cx);
        if doc.on("launcher") && doc.text("launcher_query") != self.given {
            self.given = doc.text("launcher_query").to_owned();
            self.fill(&self.given.clone(), cx);
        }
    }

    fn fill(&mut self, text: &str, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.set(text, cx));
        self.ask(text.to_owned(), cx);
    }

    fn ask(&mut self, text: String, cx: &mut Context<Self>) {
        self.asked += 1;
        self.error = None;
        self.clearing = false;
        let turn = self.asked;
        if let Some(set) = &mut self.wall {
            set.parts.clear();
            return self.ask_mode(0, text, cx);
        }
        let me = cx.weak_entity();
        store::query(
            "launcher",
            &text.clone(),
            move |reply, cx| {
                let _ = me.update(cx, |me, cx| {
                    // An older question's answer.
                    if me.asked != turn {
                        return;
                    }
                    match reply {
                        Ok(v) => {
                            let same = me.of.as_ref() == Some(&text);
                            crate::apps::learn(&v, cx);
                            me.items = match v {
                                Value::Array(items) => items,
                                _ => Vec::new(),
                            };
                            if !same {
                                me.at = me.items.iter().position(chosen).unwrap_or(0);
                                me.scroll.set_offset(point(px(0.0), px(0.0)));
                            }
                            me.at = me.at.min(me.items.len().saturating_sub(1));
                            me.of = Some(text);
                        }
                        Err(failure) => me.error = Some(ui::refusal(&failure, "launcher.empty", cx)),
                    }
                    me.look(cx);
                    cx.notify();
                });
            },
            cx,
        );
    }

    /// The same words in each of the wall's modes, one after the other; what an answer brings is set at once.
    fn ask_mode(&mut self, mode: usize, text: String, cx: &mut Context<Self>) {
        let turn = self.asked;
        let me = cx.weak_entity();
        store::query(
            "launcher",
            &format!("{}{text}", MODES[mode]),
            move |reply, cx| {
                let _ = me.update(cx, |me, cx| {
                    let Some(set) = me.wall.as_mut().filter(|_| me.asked == turn) else { return };
                    let rows = match reply {
                        Ok(Value::Array(rows)) => rows,
                        Ok(_) => Vec::new(),
                        Err(failure) => {
                            me.error = Some(ui::refusal(&failure, "launcher.empty", cx));
                            Vec::new()
                        }
                    };
                    if text.is_empty() {
                        set.all[mode] = Some(rows.clone());
                    }
                    set.parts.push(rows);
                    me.set(&text, cx);
                    cx.notify();
                    // (words that name a mode are asked in that one alone)
                    let own = text.starts_with([':', ';', '?', '>']);
                    if mode + 1 < MODES.len() && !own {
                        me.ask_mode(mode + 1, text, cx);
                    } else {
                        me.ask_rest(text, cx);
                    }
                });
            },
            cx,
        );
    }

    /// What the words were too quick for: the modes whose whole list is not here yet.
    fn ask_rest(&mut self, text: String, cx: &mut Context<Self>) {
        let turn = self.asked;
        let Some(mode) = self.wall.as_ref().and_then(|set| set.all.iter().position(Option::is_none)) else {
            return;
        };
        let me = cx.weak_entity();
        store::query(
            "launcher",
            MODES[mode],
            move |reply, cx| {
                let _ = me.update(cx, |me, cx| {
                    let Some(set) = me.wall.as_mut().filter(|_| me.asked == turn) else { return };
                    set.all[mode] = Some(match reply {
                        Ok(Value::Array(rows)) => rows,
                        _ => Vec::new(),
                    });
                    me.set(&text, cx);
                    cx.notify();
                    me.ask_rest(text, cx);
                });
            },
            cx,
        );
    }

    /// Puts the answers on the wall: what matches in the daemon's order, then the rest of what there is.
    fn set(&mut self, text: &str, cx: &mut Context<Self>) {
        let strings = store::strings(cx);
        let Some(set) = &mut self.wall else { return };
        let mut seen = std::collections::HashSet::new();
        let mut items: Vec<Value> = Vec::new();
        // The web search is what is left when nothing here is meant.
        let (last, rows): (Vec<_>, Vec<_>) = set.parts.iter().flatten().partition(|i| i.text("kind") == "web");
        for item in rows.into_iter().chain(last).filter(|i| chosen(i)) {
            if seen.insert(item.text("id").to_owned()) {
                items.push(item.clone());
            }
        }
        if text.is_empty() {
            set.found = set.parts.first().map_or(0, |apps| apps.iter().filter(|i| chosen(i)).count());
        } else {
            set.found = items.len();
            let rest = set.all.iter().flatten().flatten();
            items.extend(rest.filter(|i| chosen(i) && seen.insert(i.text("id").to_owned())).cloned());
        }
        let entries =
            items.iter().map(|item| Entry { key: item.text("id").to_owned(), text: said(item, &strings) });
        set.wall.borrow_mut().fill(entries.collect(), set.found);
        crate::apps::learn(&Value::Array(items.clone()), cx);
        // The choice stays on its entry while the same words are answered, and starts at the front with new ones.
        let same = self.of.as_deref() == Some(text);
        let was = self.items.get(self.at).map(|i| i.text("id").to_owned()).filter(|_| same && self.at > 0);
        self.items = items;
        self.at = was.and_then(|id| self.items.iter().position(|i| i.text("id") == id)).unwrap_or(0);
        self.of = Some(text.to_owned());
        self.look(cx);
    }

    /// Asks for the whole of the clipboard entry that is chosen.
    fn look(&mut self, cx: &mut Context<Self>) {
        let Some(item) = self.items.get(self.at).filter(|i| i.text("kind") == "clip") else {
            self.peek = None;
            return;
        };
        let id = item.text("id").to_owned();
        if self.peek.as_ref().is_some_and(|(of, _)| *of == id) {
            return;
        }
        let image = item.has("image");
        let me = cx.weak_entity();
        store::act_then(
            if image { "launcher.clip.thumb" } else { "launcher.clip.text" },
            json!({ "id": id }),
            move |reply, cx| {
                let _ = me.update(cx, |me, cx| {
                    if me.items.get(me.at).is_some_and(|i| i.text("id") == id) {
                        let reply = reply.map_err(|f| ui::refusal(&f, "launcher.clip.no_preview", cx));
                        me.peek = Some((id, reply));
                        cx.notify();
                    }
                });
            },
            cx,
        );
    }

    fn go(&mut self, by: isize, cx: &mut Context<Self>) {
        let n = self.items.len() as isize;
        if n == 0 {
            return;
        }
        let mut to = self.at as isize;
        // Headings and hints are not chosen.
        for _ in 0..n {
            to = if by.abs() == 1 { (to + by).rem_euclid(n) } else { (to + by).clamp(0, n - 1) };
            if chosen(&self.items[to as usize]) || by.abs() > 1 {
                break;
            }
        }
        self.at = to as usize;
        self.clearing = false;
        if self.wall.is_some() {
            cx.notify();
            return;
        }
        self.scroll.scroll_to_item(if self.emoji() { self.at / EMOJI } else { self.at });
        self.look(cx);
        cx.notify();
    }

    fn emoji(&self) -> bool {
        self.wall.is_none() && !self.items.is_empty() && self.items.iter().all(|i| i.text("kind") == "emoji")
    }

    fn run(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(item) = self.items.get(at).cloned() else { return };
        let id = item.text("id").to_owned();
        match item.text("kind") {
            "note" | "key" | "keygroup" => return,
            "fill" => return self.fill(item.text("fill"), cx),
            "clipclear" => {
                if !std::mem::replace(&mut self.clearing, true) {
                    cx.notify();
                    return;
                }
                return self.act("launcher.clip.clear", json!({}), cx);
            }
            _ => {}
        }
        if let Some(pane) = id.strip_prefix("appearance:") {
            store::act("appearance.open", json!({ "pane": pane, "output": &*self.output }), cx);
            return;
        }
        if item.has("fill") {
            return self.fill(item.text("fill"), cx);
        }
        let args = json!({ "id": id });
        if id.starts_with("cmd:") || id.starts_with("settings:") {
            // (what these open would be closed with the launcher)
            store::act_then("ui.close", json!({}), move |_, cx| store::act("launcher.launch", args, cx), cx);
            return;
        }
        let me = cx.weak_entity();
        store::act_then(
            "launcher.launch",
            args,
            move |reply, cx| match reply {
                Ok(_) => store::act("ui.close", json!({}), cx),
                Err(failure) => {
                    let why = ui::refusal(&failure, "dock.error.launch", cx);
                    let _ = me.update(cx, |me, cx| {
                        me.error = Some(why);
                        cx.notify();
                    });
                }
            },
            cx,
        );
    }

    /// Something done to the history; the list is asked for again after it.
    fn act(&mut self, action: &'static str, args: Value, cx: &mut Context<Self>) {
        let me = cx.weak_entity();
        store::act_then(
            action,
            args,
            move |reply, cx| {
                let why = reply.err().map(|f| ui::refusal(&f, "launcher.clip.error.gone", cx));
                let _ = me.update(cx, |me, cx| {
                    let text = me.field.read(cx).text().to_owned();
                    me.ask(text, cx);
                    me.error = why;
                });
            },
            cx,
        );
    }

    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let m = e.keystroke.modifiers;
        if let Some(set) = self.wall.as_ref().filter(|_| !m.modified()) {
            let beside = |down: bool| set.wall.borrow().beside(self.at, down);
            // Along the wall; but in the words while the caret is inside them.
            let (start, end) = self.field.read(cx).ends();
            let to = match e.keystroke.key.as_str() {
                "down" => beside(true),
                "up" => beside(false),
                // (what has no place on the output cannot be walked to)
                "right" if end => Some(self.at + 1).filter(|i| set.wall.borrow().stand(*i).is_some()),
                "left" if end && (self.at > 0 || start) => self.at.checked_sub(1),
                _ => return self.plain_key(e, window, cx),
            };
            if let Some(to) = to {
                self.at = to;
                self.look(cx);
                cx.notify();
            }
            return cx.stop_propagation();
        }
        self.plain_key(e, window, cx);
    }

    fn plain_key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let m = e.keystroke.modifiers;
        let emoji = self.emoji();
        let clip =
            self.items.get(self.at).filter(|i| i.text("kind") == "clip").map(|i| json!({ "id": i.text("id") }));
        match (e.keystroke.key.as_str(), clip) {
            ("delete", Some(id)) if m.shift => self.act("launcher.clip.delete", id, cx),
            ("p", Some(id)) if m.control => self.act("launcher.clip.pin", id, cx),
            ("down", _) => self.go(if emoji { EMOJI as isize } else { 1 }, cx),
            ("up", _) => self.go(if emoji { -(EMOJI as isize) } else { -1 }, cx),
            ("n" | "j", _) if m.control => self.go(1, cx),
            ("k", _) if m.control => self.go(-1, cx),
            ("right", _) if emoji => self.go(1, cx),
            ("left", _) if emoji => self.go(-1, cx),
            ("tab", _) => self.go(if m.shift { -1 } else { 1 }, cx),
            ("pagedown", _) => self.go(8, cx),
            ("pageup", _) => self.go(-8, cx),
            ("escape", _) => {
                if std::mem::take(&mut self.clearing) {
                    cx.notify();
                } else {
                    store::act("ui.close", json!({}), cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

/// An entry in words: its name as the daemon gives it, or the string that name is the key of.
fn said(item: &Value, strings: &kurashi_client::Strings) -> SharedString {
    let name = item.text("name");
    if item.text("kind") == "web" {
        return strings.fill("launcher.web", &[("q", name)]).into();
    }
    if !strings.has(name) {
        return name.to_owned().into();
    }
    let arg = item.maybe("arg").map_or(item.text("arg").to_owned(), |n| n.to_string());
    let arg = &*arg;
    strings.fill(name, &[("n", arg), ("path", arg), ("name", arg), ("q", arg)]).into()
}

fn chosen(item: &Value) -> bool {
    !matches!(item.text("kind"), "note" | "keygroup")
}

/// What stands before a row.
fn lead(item: &Value, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let name = item.text("icon");
    if item.has("image")
        && let Some(el) = picture(item.text("image"), 40.0, l.r_sm)
    {
        return el;
    }
    if item.has("glyph") {
        return kit::text(item.text("glyph").to_owned(), 22.0, l.fg).flex_none().into_any_element();
    }
    match item.text("kind") {
        "app" | "action" => {
            let name = if item.has("icon_path") { item.text("icon_path") } else { name };
            app_icon(name, item.text("name"), 32.0, l)
        }
        kind => {
            let own = match kind {
                "calc" => "calculate",
                "web" => "travel_explore",
                "clip" => "content_paste",
                "clipclear" => "delete_sweep",
                "fill" => "keyboard_return",
                "cmd" => "terminal",
                "note" => "info",
                _ => "chevron_right",
            };
            if name.contains('/') {
                return app_icon(name, item.text("name"), 28.0, l);
            }
            let name = if name.is_empty() { own } else { name };
            icon(name, l.icon + 4.0, l.dim, false, l).into_any_element()
        }
    }
}

impl Launcher {
    fn row(
        &mut self,
        i: usize,
        item: &Value,
        clearing: bool,
        me: &gpui::WeakEntity<Self>,
        ui: &mut Ui,
    ) -> AnyElement {
        let l = ui.l;
        let kind = item.text("kind");
        let named = |ui: &mut Ui| -> SharedString {
            let name = item.text("name");
            if store::strings(ui.cx).has(name) {
                let arg = item.text("arg").to_owned();
                let n = item.maybe("arg").map_or(arg, |n| n.to_string());
                ui.trf(name, &[("n", &n), ("path", &n), ("name", &n), ("q", &n)])
            } else {
                name.to_owned().into()
            }
        };
        let name = named(ui);
        if kind == "keygroup" {
            return kit::row()
                .h(px(30.0))
                .items_end()
                .px(px(l.md))
                .child(kit::heading(name, l).text_color(l.accent))
                .into_any_element();
        }
        if kind == "key" {
            let keys = item.list("keys").iter().filter_map(Value::as_str).map(|key| {
                let words = ui.tr(key);
                div()
                    .px(px(6.0))
                    .rounded(px(l.r_sm.min(6.0)))
                    .border_1()
                    .border_color(l.line)
                    .bg(l.high)
                    .child(kit::text(words, l.label, l.fg))
            });
            let keys: Vec<_> = keys.collect();
            return kit::row()
                .h(px(38.0))
                .px(px(l.md))
                .gap(px(l.xs))
                .when(i == self.at, |el| el.bg(l.high.opacity(0.6)).rounded(px(l.r_md)))
                .child(kit::text(name, l.body, l.fg).flex_1())
                .children(keys)
                .into_any_element();
        }
        let on = i == self.at && chosen(item);
        let sub = match kind {
            "clip" if item.on("pinned") => ui.tr("launcher.clip.pinned"),
            _ => {
                let sub = if item.has("generic") { item.text("generic") } else { item.text("group") };
                ui.tr(sub)
            }
        };
        let confirm = (kind == "clipclear" && clearing).then(|| {
            let n = item.maybe("arg").map_or(item.text("arg").to_owned(), |n| n.to_string());
            ui.trf("launcher.clip.clear_confirm", &[("n", &n)])
        });
        let fg = if on { l.c("list.selected.fg", l.fg) } else { l.fg };
        let lead = lead(item, ui);
        let (press, hover) = (me.clone(), me.clone());
        let go = ui.tr(match kind {
            "app" | "cmd" | "web" => "launcher.open",
            "calc" | "emoji" | "clip" => "launcher.copy",
            "fill" => "launcher.continue",
            _ => "launcher.run",
        });
        kit::row()
            .id(("result", i))
            .role(A11y::ListBoxOption)
            .aria_label(name.clone())
            .aria_selected(on)
            .w_full()
            .min_h(px(if kind == "clip" { 46.0 } else { 52.0 }))
            .px(px(l.md))
            .py(px(l.xs))
            .gap(px(l.md))
            .rounded(px(l.r_md))
            .when(on, |el| el.bg(l.selected))
            .when(chosen(item), |el| el.cursor_pointer())
            .child(kit::row().w(px(36.0)).justify_center().flex_none().child(lead))
            .child(
                kit::col()
                    .flex_1()
                    .min_w_0()
                    .child(match confirm {
                        Some(line) => kit::text(line, l.body, l.error),
                        None => kit::text(name, l.body, fg).font_weight(l.medium()),
                    })
                    .when(!sub.is_empty(), |el| el.child(kit::text(sub, l.label, l.dim))),
            )
            .when(on && kind != "note", |el| el.child(kit::text(go, l.label, l.dim).flex_none()))
            .on_mouse_move(move |_, _, cx| {
                let _ = hover.update(cx, |me, cx| {
                    if me.at != i && me.items.get(i).is_some_and(chosen) {
                        me.at = i;
                        me.look(cx);
                        cx.notify();
                    }
                });
            })
            .on_click(move |_, _, cx| {
                let _ = press.update(cx, |me, cx| me.run(i, cx));
            })
            .into_any_element()
    }

    fn preview(&self, ui: &mut Ui) -> Option<AnyElement> {
        let l = ui.l;
        let item = self.items.get(self.at).filter(|i| i.text("kind") == "clip")?;
        let body = match self.peek.as_ref().filter(|(of, _)| of == item.text("id")) {
            None => kit::text(ui.tr("launcher.clip.loading"), l.label, l.dim).into_any_element(),
            Some((_, Err(why))) => kit::para(why.clone(), l.label, l.dim, 3).into_any_element(),
            Some((_, Ok(v))) if v.has("path") => {
                let path = crate::ui::icon_path(v.text("path"))?;
                gpui::img(path)
                    .w_full()
                    .max_h(px(320.0))
                    .rounded(px(l.r_sm))
                    .object_fit(gpui::ObjectFit::Contain)
                    .into_any_element()
            }
            Some((_, Ok(v))) => {
                let text = v.text("text").to_owned();
                let (n, lines) = (text.chars().count().to_string(), text.lines().count());
                let count = if lines > 1 {
                    ui.trf("launcher.clip.chars", &[("n", &n), ("l", &lines.to_string())])
                } else {
                    ui.trf("launcher.clip.chars_line", &[("n", &n)])
                };
                // (what is seen of it; a whole page of text is not laid out for that)
                let seen: String = text.chars().take(1600).collect();
                kit::col()
                    .gap(px(l.sm))
                    .child(kit::text(count, l.caption, l.dim))
                    .child(kit::para(seen, l.label, l.fg, 18).font_family(l.mono(ui.cx)))
                    .into_any_element()
            }
        };
        let title = ui.tr("launcher.clip.preview");
        Some(
            kit::block(l)
                .w(px(250.0))
                .flex_none()
                .gap(px(l.sm))
                .overflow_hidden()
                .child(kit::heading(title, l))
                .child(body)
                .into_any_element(),
        )
    }
}

impl Launcher {
    /// The showcase's launcher: the words written, and the wall under them.
    fn render_wall(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let look = self.base.begin(cx);
        let l = &*look;
        let up = open(cx) && windows::launcher_on(cx).as_ref() == Some(&self.output);
        let whole = window.viewport_size();
        let input = vec![if up { Bounds::new(point(px(0.0), px(0.0)), whole) } else { Bounds::default() }];
        if input != self.input {
            window.set_input_region(Some(&input));
            self.input = input;
        }
        let to = if up && (self.of.is_some() || self.error.is_some()) { 1.0 } else { 0.0 };
        let seen = self.base.m.enter("wall", 0.0, to, Role::Effects).clamp(0.0, 1.0);
        if !up && seen <= 0.01 && self.base.m.still("wall") {
            windows::gone(Kind::Launcher, self.output.clone(), cx);
        }
        let Some(set) = &self.wall else { return div().into_any_element() };
        let (wall, found) = (set.wall.clone(), set.found);
        wall.borrow_mut().choose(self.items.get(self.at).map(|_| self.at));
        self.base.end(window, cx);

        // The margins of a page: its width over thirty.
        let edge = (f32::from(whole.width) / 30.0).round();
        let head = (f32::from(whole.height) * 0.074).round();
        let item = self.items.get(self.at);
        let (what, go) = match item {
            Some(item) => {
                let kind = match item.text("kind") {
                    "calc" | "emoji" | "clip" => "launcher.copy",
                    "fill" => "launcher.continue",
                    _ => "launcher.open",
                };
                let sub = if item.has("generic") { item.text("generic") } else { item.text("group") }.to_owned();
                let sub = if sub.is_empty() { SharedString::default() } else { store::tr(&sub, cx) };
                // (what is said in words on the wall is shown once it is chosen)
                let sub = if item.has("glyph") { format!("{}  {sub}", item.text("glyph")).into() } else { sub };
                (sub, store::tr(kind, cx))
            }
            None => Default::default(),
        };
        let out = wall.borrow().left_out;
        let count = match (self.of.as_deref(), found) {
            (Some(q), 0) if !q.is_empty() => store::tr("launcher.empty", cx),
            _ if out > 0 => format!("{} + {out}", self.items.len() - out).into(),
            _ => self.items.len().to_string().into(),
        };
        let label = store::tr("launcher.search", cx);
        let curve = l.curves.open.clone();
        // A critically damped spring is there after about five of its time constants.
        let rate = match curve {
            kurashi_client::Curve::None => None,
            curve if curve.ms() > 0.0 => Some((5200.0 / curve.ms() as f32).clamp(9.0, 30.0)),
            _ => Some(14.0),
        };
        let travel = !matches!(l.t.form("launcher", true), "fade" | "none");
        let me = cx.entity_id();
        let (paint, own) = (wall.clone(), look.clone());
        let type_ = canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                if paint.borrow_mut().paint(bounds, rate, travel, &own, window, cx) {
                    window.on_next_frame(move |_, cx| cx.notify(me));
                }
            },
        )
        .size_full();
        // What a screen reader is told: the words at the front, and the chosen one.
        let spoken = self.items.iter().enumerate().filter(|(i, _)| *i < found.min(40) || *i == self.at);
        let strings = store::strings(cx);
        let spoken: Vec<AnyElement> = spoken
            .filter_map(|(i, item)| {
                let at = wall.borrow().stand(i)?;
                let el = div()
                    .id(("word", i))
                    .absolute()
                    .left(at.left())
                    .top(at.top())
                    .w(at.size.width)
                    .h(at.size.height);
                Some(
                    el.role(A11y::ListBoxOption)
                        .aria_label(said(item, &strings))
                        .aria_selected(i == self.at)
                        .into_any_element(),
                )
            })
            .collect();
        let origin = point(px(edge), px(edge * 0.5 + head + edge * 0.35));
        let (hover, press) = (wall.clone(), wall);
        div()
            .id("launcher")
            .size_full()
            .relative()
            .bg(l.surface)
            .opacity(seen)
            .font(l.font.clone())
            .text_color(l.fg)
            .capture_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(move |me, e: &gpui::MouseMoveEvent, _, cx| {
                if let Some(i) = hover.borrow().under(e.position - origin).filter(|i| *i != me.at) {
                    me.at = i;
                    me.look(cx);
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |me, e: &gpui::MouseDownEvent, _, cx| {
                    let under = press.borrow().under(e.position - origin);
                    match under {
                        Some(i) => me.run(i, cx),
                        None => store::act("ui.close", json!({}), cx),
                    }
                }),
            )
            .child(
                div()
                    .id("words")
                    .absolute()
                    .left(px(edge))
                    .right(px(edge))
                    .top(px(edge * 0.5))
                    .h(px(head))
                    .flex()
                    .items_center()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .text_size(px((head * 0.72).round()))
                    .line_height(px((head * 0.86).round()))
                    .font_weight(l.medium())
                    .child(self.field.clone()),
            )
            .child(
                div()
                    .id("results")
                    .role(A11y::ListBox)
                    .aria_label(label)
                    .absolute()
                    .left(origin.x)
                    .top(origin.y)
                    .right(px(edge))
                    .bottom(px(edge * 0.9))
                    .child(type_)
                    .children(spoken),
            )
            .child(
                kit::row()
                    .absolute()
                    .left(px(edge))
                    .right(px(edge))
                    .bottom(px(edge * 0.3))
                    .h(px(20.0))
                    .gap(px(l.md))
                    .child(match self.error.clone() {
                        Some(why) => kit::text(why, l.label, l.error).flex_1(),
                        None => kit::text(what, l.label, l.fg).flex_1(),
                    })
                    .child(kit::text(go, l.label, l.fg).flex_none().font_weight(l.bold()))
                    .child(kit::text(count, l.label, l.dim).flex_none()),
            )
            .into_any_element()
    }
}

impl Render for Launcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow(cx);
        if self.wall.is_some() {
            return self.render_wall(window, cx);
        }
        let look = self.base.begin(cx);
        let l = &*look;
        let up = open(cx) && windows::launcher_on(cx).as_ref() == Some(&self.output);
        let layout = store::layout(cx).of(&self.output);
        let layouts = store::layout(cx);
        let gap = layouts.gap;
        let whole = window.viewport_size();
        let input = vec![if up { bar::free(&layout, &layouts, whole) } else { Bounds::default() }];
        if input != self.input {
            window.set_input_region(Some(&input));
            self.input = input;
        }
        // It comes up with its first answer, not empty before it.
        let to = if up && (self.of.is_some() || self.error.is_some()) { 1.0 } else { 0.0 };
        let p = self.base.m.enter("launcher", 0.0, to, Role::Auto);
        let seen = self.base.m.enter("launcher-fade", 0.0, to, Role::Effects).clamp(0.0, 1.0);
        if !up && p <= 0.01 && self.base.m.still("launcher") {
            windows::gone(Kind::Launcher, self.output.clone(), cx);
        }
        let me = cx.weak_entity();
        let output = self.output.clone();
        let items = std::mem::take(&mut self.items);
        let mut motion = std::mem::take(&mut self.base.m);
        let mut ui = Ui { l, m: &mut motion, window, cx: &mut *cx, output: &output, tick: None };
        let emoji = !items.is_empty() && items.iter().all(|i| i.text("kind") == "emoji");
        let mut rows: Vec<AnyElement> = Vec::new();
        if emoji {
            for (n, chunk) in items.chunks(EMOJI).enumerate() {
                let mut row = kit::row().gap(px(2.0));
                for (k, item) in chunk.iter().enumerate() {
                    let i = n * EMOJI + k;
                    let (press, on) = (me.clone(), i == self.at);
                    row = row.child(
                        kit::press(
                            ("emoji", i),
                            if on { l.selected } else { l.high.opacity(0.0) },
                            l.high,
                            l.highest,
                            l,
                        )
                        .role(A11y::ListBoxOption)
                        .aria_label(SharedString::from(item.text("name").to_owned()))
                        .aria_selected(on)
                        .size(px(52.0))
                        .justify_center()
                        .rounded(px(l.r_md))
                        .child(kit::text(item.text("glyph").to_owned(), 26.0, l.fg))
                        .on_click(move |_, _, cx| {
                            let _ = press.update(cx, |me, cx| me.run(i, cx));
                        }),
                    );
                }
                rows.push(row.into_any_element());
            }
        } else {
            for (i, item) in items.iter().enumerate() {
                rows.push(self.row(i, item, self.clearing, &me, &mut ui));
            }
        }
        self.items = items;
        let some = !rows.is_empty();
        let preview = self.preview(&mut ui);
        let words = self.field.read(ui.cx).text().to_owned();
        let hint = match words.chars().next() {
            Some(':') => "launcher.hint.emoji",
            Some(';') => "launcher.hint.clip",
            Some('?') => "launcher.hint.keys",
            _ => "launcher.modes",
        };
        let hint = if emoji {
            let name = self.items.get(self.at).map(|i| i.text("name").to_owned()).unwrap_or_default();
            format!("{name}  ·  {}", ui.tr(hint)).into()
        } else {
            ui.tr(hint)
        };
        let none = ui.tr("launcher.empty");
        let label = ui.tr("launcher.search");
        let (_, see) = ui.ground("popup.bg", l.surface);
        let place = ui.setting("launcher.place");
        let at = [ui.setting("launcher.place_x"), ui.setting("launcher.place_y")]
            .map(|v| v.as_f64().unwrap_or(50.0) as f32);
        self.base.m = motion;

        let list = kit::col()
            .id("results")
            .role(A11y::ListBox)
            .aria_label(label)
            .flex_1()
            .min_w_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children(rows)
            .when(!some && self.of.is_some(), |el| el.child(kit::empty("search", none, l)));
        let tall = (f32::from(whole.height) * 0.56).min(620.0);
        let wide = WIDTH.min(f32::from(whole.width) - 2.0 * gap);
        let height = {
            // Rows say their own heights; a list that is full stops at the card's.
            let rows: f32 = if emoji {
                self.items.len().div_ceil(EMOJI) as f32 * 52.0
            } else {
                self.items
                    .iter()
                    .map(|i| match i.text("kind") {
                        "keygroup" => 30.0,
                        "key" => 38.0,
                        "clip" => 46.0,
                        _ => 52.0,
                    })
                    .sum()
            };
            let list = if self.items.is_empty() { 110.0 } else { rows };
            let least = if preview.is_some() { 330.0 } else { 0.0 };
            (list.max(least) + 60.0 + 34.0 + 2.0 * l.md).min(tall)
        };
        let height = if self.of.is_some() { self.base.m.to("launcher-h", height, Role::Auto) } else { height };
        let free = bar::free(&layout, &layouts, whole);
        let size = size(px(wide), px(height.max(0.0)));
        let place = match place.as_str().unwrap_or("") {
            "centre" => point((whole.width - size.width) / 2.0, (whole.height - px(tall)) / 2.0),
            "fixed" => point((whole.width - size.width) * at[0] / 100.0, (whole.height - px(tall)) * at[1] / 100.0),
            _ => match local::recent(cx).filter(|p| p.output == self.output && !p.edge.is_side()) {
                Some(press) => {
                    let x = (press.rect.center().x - size.width / 2.0)
                        .min(whole.width - size.width - px(gap))
                        .max(px(gap));
                    point(x, free.top() + px(gap))
                }
                None => point((whole.width - size.width) / 2.0, free.top() + free.size.height * 0.16),
            },
        };
        let grown = match l.t.form("launcher", up) {
            "none" | "fade" => 1.0,
            _ => 0.94 + 0.06 * p,
        };
        let rect = Bounds::new(place + point(size.width * (1.0 - grown) / 2.0, px(0.0)), size.map(|v| v * grown));
        let radius = l.t.num("popup.radius", l.r_lg);
        if see {
            let shapes = [(rect, radius)];
            self.base.blur(if seen > 0.4 { &shapes } else { &[] }, window);
        }
        self.base.end(window, cx);

        let ground = l.c("popup.bg", l.surface);
        let ground = if see { ground.opacity(l.alpha) } else { ground };
        let card = decor::surface(
            div().absolute().left(rect.left()).top(rect.top()).w(rect.size.width).h(rect.size.height),
            "frame",
            ground,
            see,
            radius,
            l,
        );
        div()
            .id("launcher")
            .size_full()
            .font(l.font.clone())
            .text_color(l.fg)
            .capture_key_down(cx.listener(Self::key))
            .on_mouse_down(MouseButton::Left, |_, _, cx| store::act("ui.close", json!({}), cx))
            .child(
                card.id("launcher-card")
                    .overflow_hidden()
                    .opacity(seen)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .p(px(l.md))
                    .children(decor::over("frame", radius, false, l))
                    .child(
                        kit::row()
                            .h(px(52.0))
                            .flex_none()
                            .px(px(l.md))
                            .gap(px(l.md))
                            .rounded(px(l.inner(radius, l.md)))
                            .bg(l.c("field.bg", l.high))
                            .child(icon("search", l.icon + 4.0, l.accent, false, l))
                            .child(div().flex_1().min_w_0().text_size(px(l.title)).child(self.field.clone())),
                    )
                    .children(
                        self.error
                            .clone()
                            .map(|why| kit::para(why, l.label, l.error, 2).flex_none().px(px(l.md)).pt(px(l.sm))),
                    )
                    .child(div().flex().flex_1().min_h_0().gap(px(l.sm)).mt(px(l.sm)).child(list).children(preview))
                    .child(kit::text(hint, l.caption, l.dim).flex_none().px(px(l.md)).pt(px(l.sm)).text_center()),
            )
            .into_any_element()
    }
}
