//! A line of text the user writes: selection, clipboard, input methods.

use std::{ops::Range, rc::Rc, sync::Arc};

use el::{
    App, Bounds, Context, Element, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Pixels, Render, Role,
    Shaped, SharedString, StatefulInteractiveElement, Style, Styled, TextInput, Window, div, fill, point, px,
    shape_line, size,
};

use crate::{look::shadow, store};

pub enum Edited {
    Changed,
    /// Enter
    Done,
}

pub struct Field {
    focus: FocusHandle,
    text: String,
    pub placeholder: SharedString,
    selected: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    line: Option<Arc<Shaped>>,
    bounds: Option<Bounds<Pixels>>,
    selecting: bool,
    /// Dots instead of the letters.
    pub secret: bool,
    /// Its own ground and border; without them it stands in one the caller drew.
    pub bare: bool,
    /// Takes no edits for now.
    pub held: bool,
    /// Told the text after each change, and with true at Enter.
    pub on: Option<OnText>,
}

pub type OnText = Rc<dyn Fn(&str, bool, &mut App)>;

impl EventEmitter<Edited> for Field {}

impl Focusable for Field {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

const DOT: char = '•';

impl Field {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Field {
            focus: cx.focus_handle().tab_stop(true),
            text: String::new(),
            placeholder: placeholder.into(),
            selected: 0..0,
            reversed: false,
            marked: None,
            line: None,
            bounds: None,
            selecting: false,
            secret: false,
            bare: false,
            held: false,
            on: None,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Sets the text from outside: the end is where the caret goes, and nobody is told.
    pub fn set(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.text != text {
            self.text = text.to_owned();
            self.selected = text.len()..text.len();
            self.marked = None;
            cx.notify();
        }
    }

    /// As Enter does.
    pub fn done(&mut self, cx: &mut Context<Self>) {
        self.tell(true, cx);
    }

    /// Tells the owner once this field is no longer borrowed: it may set the text in turn.
    fn tell(&self, done: bool, cx: &mut Context<Self>) {
        cx.emit(if done { Edited::Done } else { Edited::Changed });
        if let Some(on) = self.on.clone() {
            let text = self.text.clone();
            cx.defer(move |cx| on(&text, done, cx));
        }
    }

    fn cursor(&self) -> usize {
        if self.reversed { self.selected.start } else { self.selected.end }
    }

    fn go(&mut self, to: usize, select: bool, cx: &mut Context<Self>) {
        if select {
            let anchor = if self.reversed { self.selected.end } else { self.selected.start };
            self.reversed = to < anchor;
            self.selected = to.min(anchor)..to.max(anchor);
        } else {
            self.reversed = false;
            self.selected = to..to;
        }
        cx.notify();
    }

    fn before(&self, at: usize) -> usize {
        self.text[..at].char_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn after(&self, at: usize) -> usize {
        self.text[at..].chars().next().map_or(at, |c| at + c.len_utf8())
    }

    fn word_before(&self, at: usize) -> usize {
        let head = self.text[..at].trim_end();
        head.rfind(char::is_whitespace).map_or(0, |i| self.after(i))
    }

    fn word_after(&self, at: usize) -> usize {
        let rest = &self.text[at..];
        let lead = rest.len() - rest.trim_start().len();
        rest[lead..].find(char::is_whitespace).map_or(self.text.len(), |i| at + lead + i)
    }

    fn replace(&mut self, range: Range<usize>, text: &str, cx: &mut Context<Self>) {
        if self.held {
            return;
        }
        // One line: a pasted break is a space.
        let text = text.replace(['\n', '\r'], " ");
        self.text.replace_range(range.clone(), &text);
        let at = range.start + text.len();
        self.selected = at..at;
        self.reversed = false;
        self.marked = None;
        self.tell(false, cx);
        cx.notify();
    }

    fn key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let m = e.keystroke.modifiers;
        let word = m.control || m.alt;
        let (at, select) = (self.cursor(), m.shift);
        match e.keystroke.key.as_str() {
            "left" if !select && !self.selected.is_empty() => self.go(self.selected.start, false, cx),
            "right" if !select && !self.selected.is_empty() => self.go(self.selected.end, false, cx),
            "left" => self.go(if word { self.word_before(at) } else { self.before(at) }, select, cx),
            "right" => self.go(if word { self.word_after(at) } else { self.after(at) }, select, cx),
            "home" => self.go(0, select, cx),
            "end" => self.go(self.text.len(), select, cx),
            "backspace" | "delete" => {
                let back = e.keystroke.key == "backspace";
                let range = if !self.selected.is_empty() {
                    self.selected.clone()
                } else if back {
                    (if word { self.word_before(at) } else { self.before(at) })..at
                } else {
                    at..(if word { self.word_after(at) } else { self.after(at) })
                };
                if !range.is_empty() {
                    self.replace(range, "", cx);
                }
            }
            "a" if m.control => {
                self.selected = 0..self.text.len();
                self.reversed = false;
                cx.notify();
            }
            "c" | "x" if m.control => {
                if !self.selected.is_empty() && !self.secret {
                    cx.write_to_clipboard(self.text[self.selected.clone()].to_owned());
                    if e.keystroke.key == "x" {
                        self.replace(self.selected.clone(), "", cx);
                    }
                }
            }
            "v" if m.control => {
                if let Some(text) = cx.read_from_clipboard() {
                    self.replace(self.selected.clone(), &text, cx);
                }
            }
            "enter" if self.marked.is_none() => self.tell(true, cx),
            // (up, down, tab and escape are the owner's)
            _ => return,
        }
        cx.stop_propagation();
    }

    /// The text as drawn, and where a byte of the text is in it.
    fn drawn(&self) -> String {
        if self.secret { self.text.chars().map(|_| DOT).collect() } else { self.text.clone() }
    }

    fn drawn_index(&self, at: usize) -> usize {
        if self.secret { self.text[..at].chars().count() * DOT.len_utf8() } else { at }
    }

    fn text_index(&self, at: usize) -> usize {
        if self.secret {
            self.text.char_indices().nth(at / DOT.len_utf8()).map_or(self.text.len(), |(i, _)| i)
        } else {
            at
        }
    }

    fn index_at(&self, x: Pixels) -> usize {
        let (Some(line), Some(bounds)) = (&self.line, &self.bounds) else {
            return 0;
        };
        if self.text.is_empty() {
            return 0;
        }
        self.text_index(line.closest_index_for_x(x - bounds.left()))
    }

    fn pressed(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let at = self.index_at(e.position.x);
        match e.click_count {
            2 => {
                self.selected = self.word_before(self.after(at))..self.word_after(at);
                cx.notify();
            }
            3.. => {
                self.selected = 0..self.text.len();
                cx.notify();
            }
            _ => {
                self.selecting = true;
                self.go(at, e.modifiers.shift, cx);
            }
        }
        cx.stop_propagation();
    }

    fn moved(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.selecting && e.pressed_button == Some(MouseButton::Left) {
            let at = self.index_at(e.position.x);
            if at != self.cursor() {
                self.go(at, true, cx);
            }
        }
    }
}

impl TextInput for Field {
    fn insert(&mut self, text: &str, cx: &mut Context<Self>) {
        let range = self.marked.clone().unwrap_or(self.selected.clone());
        self.replace(range, text, cx);
    }

    fn compose(&mut self, text: &str, selected: Option<Range<usize>>, cx: &mut Context<Self>) {
        if self.held {
            return;
        }
        let range = self.marked.clone().unwrap_or(self.selected.clone());
        self.text.replace_range(range.clone(), text);
        let end = range.start + text.len();
        self.marked = (!text.is_empty()).then_some(range.start..end);
        self.reversed = false;
        self.selected = selected
            .filter(|s| text.is_char_boundary(s.start) && text.is_char_boundary(s.end))
            .map_or(end..end, |s| range.start + s.start..range.start + s.end);
        self.tell(false, cx);
        cx.notify();
    }

    fn caret(&self) -> Bounds<Pixels> {
        let (Some(line), Some(b)) = (&self.line, &self.bounds) else { return Bounds::default() };
        let x = b.left() + line.x_for_index(self.drawn_index(self.cursor()));
        Bounds::new(point(x, b.top()), size(px(1.0), b.size.height))
    }

    fn secret(&self) -> bool {
        self.secret
    }
}

impl Render for Field {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let l = store::look(cx);
        let on = self.focus.is_focused(window);
        let mut el = div()
            .id("field")
            .role(Role::TextInput)
            .aria_placeholder(self.placeholder.clone())
            .track_focus(&self.focus)
            .key_context("Field")
            .cursor_text()
            .flex()
            .items_center()
            .w_full()
            .overflow_hidden()
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::pressed))
            .on_mouse_move(cx.listener(Self::moved))
            .on_mouse_up(MouseButton::Left, cx.listener(|field, _, _, _| field.selecting = false))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|field, _, _, _| field.selecting = false));
        if !self.bare {
            el = el
                .h(px(l.t.num("control.height", 36.0)))
                .px(px(l.md))
                .text_size(px(l.body))
                .rounded(px(l.r_sm))
                .bg(l.high)
                .border_1()
                .border_color(if on { l.accent } else { l.line });
            if on {
                el = el.shadow(vec![shadow(0.0, 0.0, 0.0, 1.0, l.accent)]);
            }
        }
        el.child(Line(cx.entity()))
    }
}

struct Line(Entity<Field>);

impl Element for Line {
    fn request_layout(&mut self, window: &mut Window, _: &mut App) -> LayoutId {
        window.request_layout(&Style::default().w_full().h(window.line_height()), &[])
    }

    fn prepaint(&mut self, _: Bounds<Pixels>, _: &mut Window, _: &mut App) {}

    fn paint(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let l = store::look(cx);
        let field = self.0.read(cx);
        let focus = field.focus.clone();
        let style = window.text_style();
        let (shown, color, marked) = if field.text.is_empty() {
            (field.placeholder.to_string(), l.dim.opacity(0.8), None)
        } else {
            (field.drawn(), style.color, field.marked.clone().filter(|_| !field.secret))
        };
        let line = shape_line(&shown, &style, marked);
        // (a placeholder is no text: the caret stands before it)
        let x = |at: usize| {
            bounds.left() + if field.text.is_empty() { px(0.0) } else { line.x_for_index(field.drawn_index(at)) }
        };
        let (from, to, caret) = (x(field.selected.start), x(field.selected.end), x(field.cursor()));
        if from != to {
            let selection = Bounds::from_corners(point(from, bounds.top()), point(to, bounds.bottom()));
            window.paint_quad(fill(selection, l.accent.opacity(0.35)));
        }
        window.paint_text(line.clone(), bounds.origin, color);
        // The caret does not blink: a blink is a wake every half second (Ma).
        if focus.is_focused(window) && from == to {
            window.paint_quad(fill(
                Bounds::new(point(caret, bounds.top()), size(px(1.5), bounds.size.height)),
                l.accent,
            ));
        }
        self.0.update(cx, |field, _| {
            field.line = Some(line);
            field.bounds = Some(bounds);
        });
        window.handle_input(&focus, self.0.clone());
    }
}
