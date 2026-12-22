//! A line of text the user writes: selection, clipboard, input methods. gpui brings the protocol (`EntityInputHandler`),
//! not the control.

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, Element, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, EventEmitter, FocusHandle, Focusable, GlobalElementId, InteractiveElement,
    IntoElement, KeyDownEvent, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent,
    ParentElement, Pixels, Render, Role, ShapedLine, SharedString, StatefulInteractiveElement,
    Style, Styled, TextRun, UTF16Selection, UnderlineStyle, Window, div, fill, point, px, relative,
    size,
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
    line: Option<ShapedLine>,
    bounds: Option<Bounds<Pixels>>,
    selecting: bool,
    /// Dots instead of the letters.
    pub secret: bool,
    /// Its own ground and border; without them it stands in one the caller drew.
    pub bare: bool,
}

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

    fn cursor(&self) -> usize {
        if self.reversed {
            self.selected.start
        } else {
            self.selected.end
        }
    }

    fn go(&mut self, to: usize, select: bool, cx: &mut Context<Self>) {
        if select {
            let anchor = if self.reversed {
                self.selected.end
            } else {
                self.selected.start
            };
            self.reversed = to < anchor;
            self.selected = to.min(anchor)..to.max(anchor);
        } else {
            self.reversed = false;
            self.selected = to..to;
        }
        cx.notify();
    }

    fn before(&self, at: usize) -> usize {
        self.text[..at]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }

    fn after(&self, at: usize) -> usize {
        self.text[at..]
            .chars()
            .next()
            .map_or(at, |c| at + c.len_utf8())
    }

    fn word_before(&self, at: usize) -> usize {
        let head = self.text[..at].trim_end();
        head.rfind(char::is_whitespace).map_or(0, |i| self.after(i))
    }

    fn word_after(&self, at: usize) -> usize {
        let rest = &self.text[at..];
        let lead = rest.len() - rest.trim_start().len();
        rest[lead..]
            .find(char::is_whitespace)
            .map_or(self.text.len(), |i| at + lead + i)
    }

    fn replace(&mut self, range: Range<usize>, text: &str, cx: &mut Context<Self>) {
        // One line: a pasted break is a space.
        let text = text.replace(['\n', '\r'], " ");
        self.text.replace_range(range.clone(), &text);
        let at = range.start + text.len();
        self.selected = at..at;
        self.reversed = false;
        self.marked = None;
        cx.emit(Edited::Changed);
        cx.notify();
    }

    fn key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let m = e.keystroke.modifiers;
        let word = m.control || m.alt;
        let (at, select) = (self.cursor(), m.shift);
        match e.keystroke.key.as_str() {
            "left" if !select && !self.selected.is_empty() => {
                self.go(self.selected.start, false, cx)
            }
            "right" if !select && !self.selected.is_empty() => {
                self.go(self.selected.end, false, cx)
            }
            "left" => self.go(
                if word {
                    self.word_before(at)
                } else {
                    self.before(at)
                },
                select,
                cx,
            ),
            "right" => self.go(
                if word {
                    self.word_after(at)
                } else {
                    self.after(at)
                },
                select,
                cx,
            ),
            "home" => self.go(0, select, cx),
            "end" => self.go(self.text.len(), select, cx),
            "backspace" | "delete" => {
                let back = e.keystroke.key == "backspace";
                let range = if !self.selected.is_empty() {
                    self.selected.clone()
                } else if back {
                    (if word {
                        self.word_before(at)
                    } else {
                        self.before(at)
                    })..at
                } else {
                    at..(if word {
                        self.word_after(at)
                    } else {
                        self.after(at)
                    })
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
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        self.text[self.selected.clone()].to_owned(),
                    ));
                    if e.keystroke.key == "x" {
                        self.replace(self.selected.clone(), "", cx);
                    }
                }
            }
            "v" if m.control => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.replace(self.selected.clone(), &text, cx);
                }
            }
            "enter" if self.marked.is_none() => cx.emit(Edited::Done),
            // (up, down, tab and escape are the owner's)
            _ => return,
        }
        cx.stop_propagation();
    }

    /// The text as drawn, and where a byte of the text is in it.
    fn drawn(&self) -> String {
        if self.secret {
            self.text.chars().map(|_| DOT).collect()
        } else {
            self.text.clone()
        }
    }

    fn drawn_index(&self, at: usize) -> usize {
        if self.secret {
            self.text[..at].chars().count() * DOT.len_utf8()
        } else {
            at
        }
    }

    fn text_index(&self, at: usize) -> usize {
        if self.secret {
            self.text
                .char_indices()
                .nth(at / DOT.len_utf8())
                .map_or(self.text.len(), |(i, _)| i)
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

    fn utf8(&self, at: usize) -> usize {
        let mut units = 0;
        for (i, c) in self.text.char_indices() {
            if units >= at {
                return i;
            }
            units += c.len_utf16();
        }
        self.text.len()
    }

    fn utf16(&self, at: usize) -> usize {
        self.text[..at].chars().map(char::len_utf16).sum()
    }

    fn to_utf8(&self, range: &Range<usize>) -> Range<usize> {
        self.utf8(range.start)..self.utf8(range.end)
    }

    fn to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.utf16(range.start)..self.utf16(range.end)
    }
}

impl EntityInputHandler for Field {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.to_utf8(&range);
        adjusted.replace(self.to_utf16(&range));
        Some(self.text[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.to_utf16(&self.selected),
            reversed: self.reversed,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|range| self.to_utf16(range))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked = None;
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range
            .map(|range| self.to_utf8(&range))
            .or(self.marked.clone())
            .unwrap_or(self.selected.clone());
        self.replace(range, text, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range
            .map(|range| self.to_utf8(&range))
            .or(self.marked.clone())
            .unwrap_or(self.selected.clone());
        self.text.replace_range(range.clone(), text);
        let end = range.start + text.len();
        self.marked = (!text.is_empty()).then_some(range.start..end);
        self.selected = selected.map_or(end..end, |s| {
            let at = |units: usize| {
                let mut n = 0;
                let within = text.char_indices().find(|(_, c)| {
                    let here = n >= units;
                    n += c.len_utf16();
                    here
                });
                range.start + within.map_or(text.len(), |(i, _)| i)
            };
            at(s.start)..at(s.end)
        });
        cx.emit(Edited::Changed);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let line = self.line.as_ref()?;
        let range = self.to_utf8(&range);
        let x = |at: usize| bounds.left() + line.x_for_index(self.drawn_index(at));
        Some(Bounds::from_corners(
            point(x(range.start), bounds.top()),
            point(x(range.end), bounds.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        at: gpui::Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.utf16(self.index_at(at.x)))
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
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|field, _, _, _| field.selecting = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|field, _, _, _| field.selecting = false),
            );
        if !self.bare {
            el = el
                .h(px(l.t.num("control.height", 36.0)))
                .px(px(l.md))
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

struct Drawn {
    line: ShapedLine,
    caret: Option<gpui::PaintQuad>,
    selection: Option<gpui::PaintQuad>,
}

impl Element for Line {
    type RequestLayoutState = ();
    type PrepaintState = Option<Drawn>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Drawn> {
        let l = store::look(cx);
        let field = self.0.read(cx);
        let style = window.text_style();
        let (shown, color): (SharedString, _) = if field.text.is_empty() {
            (field.placeholder.clone(), l.dim.opacity(0.8))
        } else {
            (field.drawn().into(), style.color)
        };
        let run = |len: usize, underline: bool| TextRun {
            len,
            font: style.font(),
            color,
            background_color: None,
            underline: underline.then_some(UnderlineStyle {
                color: Some(color),
                thickness: px(1.0),
                wavy: false,
            }),
            strikethrough: None,
        };
        let runs: Vec<TextRun> = match &field.marked {
            Some(marked) if !field.secret => vec![
                run(marked.start, false),
                run(marked.len(), true),
                run(shown.len() - marked.end, false),
            ],
            _ => vec![run(shown.len(), false)],
        }
        .into_iter()
        .filter(|run| run.len > 0)
        .collect();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(shown, font_size, &runs, None);
        let x = |at: usize| bounds.left() + line.x_for_index(field.drawn_index(at));
        let selection = (!field.selected.is_empty()).then(|| {
            fill(
                Bounds::from_corners(
                    point(x(field.selected.start), bounds.top()),
                    point(x(field.selected.end), bounds.bottom()),
                ),
                l.accent.opacity(0.35),
            )
        });
        let caret = field.selected.is_empty().then(|| {
            fill(
                Bounds::new(
                    point(x(field.cursor()), bounds.top()),
                    size(px(1.5), bounds.size.height),
                ),
                l.accent,
            )
        });
        Some(Drawn {
            line,
            caret,
            selection,
        })
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        drawn: &mut Option<Drawn>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(drawn) = drawn.take() else { return };
        let focus = self.0.read(cx).focus.clone();
        window.handle_input(&focus, ElementInputHandler::new(bounds, self.0.clone()), cx);
        if let Some(selection) = drawn.selection {
            window.paint_quad(selection);
        }
        let height = window.line_height();
        if let Err(error) = drawn.line.paint(
            bounds.origin,
            height,
            gpui::TextAlign::Left,
            None,
            window,
            cx,
        ) {
            log::warn!("a field's text: {error:#}");
        }
        // The caret does not blink: a blink is a wake every half second (Ma).
        if focus.is_focused(window)
            && let Some(caret) = drawn.caret
        {
            window.paint_quad(caret);
        }
        self.0.update(cx, |field, _| {
            field.line = Some(drawn.line);
            field.bounds = Some(bounds);
        });
    }
}
