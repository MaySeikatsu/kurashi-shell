//! A line of text the user writes. Slint's own TextInput edits it (selection, clipboard, input methods); this holds what it
//! says and who is told.

use std::rc::Rc;

use crate::{
    el::{App, Context, FocusHandle, Focusable, IntoElement, LeafKind, Render, SharedString, Window, div, px},
    store,
};

pub struct Field {
    focus: FocusHandle,
    text: SharedString,
    pub placeholder: SharedString,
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

impl Focusable for Field {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Field {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Field {
            focus: cx.focus_handle(),
            text: SharedString::new(),
            placeholder: placeholder.into(),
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
            self.text = text.into();
            cx.notify();
        }
    }

    /// As Enter does.
    pub fn done(&mut self, cx: &mut Context<Self>) {
        self.tell(true, cx);
    }

    /// Tells the owner once this field is no longer borrowed: it may set the text in turn.
    fn tell(&self, done: bool, cx: &mut Context<Self>) {
        if let Some(on) = self.on.clone() {
            let text = self.text.clone();
            cx.defer(move |cx| on(&text, done, cx));
        }
    }
}

impl Render for Field {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = store::look(cx);
        let l = &*look;
        let focused = self.focus.is_focused(window);
        let mut line = div().w_full().h(px(22.0)).text_size(px(l.body)).text_color(l.c("field.fg", l.fg));
        line.leaf = Some(LeafKind::Field {
            text: self.text.clone(),
            hint: self.placeholder.clone(),
            handle: self.focus.clone(),
            lines: 1,
            secret: self.secret,
            off: self.held,
        });
        line.answers.edited.push(Rc::new({
            let edit = cx.listener(|this: &mut Self, text: &SharedString, _, cx| {
                this.text = text.clone();
                this.tell(false, cx);
                cx.notify();
            });
            move |text, window, cx| edit(text, window, cx)
        }));
        line.answers.entered.push(Rc::new({
            let enter = cx.listener(|this: &mut Self, _: &(), _, cx| this.tell(true, cx));
            move |window, cx| enter(&(), window, cx)
        }));
        if self.bare {
            return line;
        }
        let ring = if focused { l.c("field.border.focus", l.accent) } else { l.c("field.border", l.outline) };
        div()
            .w_full()
            .flex()
            .items_center()
            .h(px(l.t.num("control.height", 36.0)))
            .px(px(l.sm + 2.0))
            .rounded(px(l.r_sm))
            .bg(l.c("field.bg", l.container))
            .border(px(1.0))
            .border_color(ring)
            .child(line)
    }
}
