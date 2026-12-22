//! What the pointer and the keys do, as the views are told.

use crate::geometry::{Pixels, Point, point, px};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MouseButton {
    #[default]
    Left,
    Right,
    Middle,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Modifiers {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub platform: bool,
}

impl Modifiers {
    /// Any but Shift.
    pub fn modified(&self) -> bool {
        self.control || self.alt || self.platform
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DispatchPhase {
    /// From the window down to what is on top.
    Capture,
    /// From what is on top up to the window.
    Bubble,
}

#[derive(Clone, Debug, Default)]
pub struct MouseDownEvent {
    pub button: MouseButton,
    pub position: Point<Pixels>,
    pub modifiers: Modifiers,
    pub click_count: usize,
}

#[derive(Clone, Debug, Default)]
pub struct MouseUpEvent {
    pub button: MouseButton,
    pub position: Point<Pixels>,
    pub modifiers: Modifiers,
}

#[derive(Clone, Debug, Default)]
pub struct MouseMoveEvent {
    pub position: Point<Pixels>,
    pub pressed_button: Option<MouseButton>,
    pub modifiers: Modifiers,
}

#[derive(Clone, Copy, Debug)]
pub enum ScrollDelta {
    Pixels(Point<Pixels>),
    Lines(Point<f32>),
}

impl ScrollDelta {
    pub fn pixel_delta(&self, line: Pixels) -> Point<Pixels> {
        match self {
            ScrollDelta::Pixels(d) => *d,
            ScrollDelta::Lines(d) => point(px(d.x * line.0), px(d.y * line.0)),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ScrollEvent {
    pub position: Point<Pixels>,
    pub delta: ScrollDelta,
    pub modifiers: Modifiers,
}

#[derive(Clone, Debug)]
pub enum MouseInput {
    Down(MouseDownEvent),
    Up(MouseUpEvent),
    Move(MouseMoveEvent),
    Scroll(ScrollEvent),
}

/// One kind of the pointer's events.
pub trait MouseEvent: 'static {
    fn of(input: &MouseInput) -> Option<&Self>;
}

macro_rules! kinds {
    ($($kind:ident $event:ident),*) => {$(
        impl MouseEvent for $event {
            fn of(input: &MouseInput) -> Option<&Self> {
                if let MouseInput::$kind(e) = input { Some(e) } else { None }
            }
        }
    )*};
}
kinds!(Down MouseDownEvent, Up MouseUpEvent, Move MouseMoveEvent, Scroll ScrollEvent);

/// A press and its release on one element, or Enter or Space with the keyboard on it.
#[derive(Clone, Debug, Default)]
pub struct ClickEvent {
    pub(crate) down: MouseDownEvent,
    pub(crate) by_key: bool,
}

impl ClickEvent {
    pub fn click_count(&self) -> usize {
        self.down.click_count.max(1)
    }
    pub fn position(&self) -> Point<Pixels> {
        self.down.position
    }
    pub fn modifiers(&self) -> Modifiers {
        self.down.modifiers
    }
    pub fn is_keyboard(&self) -> bool {
        self.by_key
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keystroke {
    pub modifiers: Modifiers,
    /// The key without its modifiers: `a`, `enter`, `left`, `f5`.
    pub key: String,
    /// What it types.
    pub key_char: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct KeyDownEvent {
    pub keystroke: Keystroke,
    pub is_held: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capslock {
    pub on: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ModifiersChangedEvent {
    pub modifiers: Modifiers,
    pub capslock: Capslock,
}

pub(crate) fn modifiers(m: iced_core::keyboard::Modifiers) -> Modifiers {
    Modifiers { control: m.control(), alt: m.alt(), shift: m.shift(), platform: m.logo() }
}

pub(crate) fn button(b: iced_core::mouse::Button) -> MouseButton {
    use iced_core::mouse::Button;
    match b {
        Button::Left => MouseButton::Left,
        Button::Right => MouseButton::Right,
        Button::Middle => MouseButton::Middle,
        _ => MouseButton::Other,
    }
}

/// The name of a key. None for one that has none here.
pub(crate) fn key_name(key: &iced_core::keyboard::Key) -> Option<String> {
    use iced_core::keyboard::{Key, key::Named};
    let named = match key {
        Key::Character(c) => return Some(c.to_lowercase()),
        Key::Named(named) => named,
        Key::Unidentified => return None,
    };
    let name = match named {
        Named::ArrowLeft => "left",
        Named::ArrowRight => "right",
        Named::ArrowUp => "up",
        Named::ArrowDown => "down",
        // (Enter, Tab, Space, Escape, Backspace, Delete, Home, End, PageUp, PageDown, Insert, F1 and on)
        other => return Some(format!("{other:?}").to_lowercase()),
    };
    Some(name.into())
}

/// Whether caps lock is on, from what a key typed; nothing if it was no single letter with two cases.
pub(crate) fn caps(typed: &str, shift: bool) -> Option<bool> {
    let mut chars = typed.chars();
    let c = chars.next().filter(|c| chars.next().is_none() && c.is_uppercase() != c.is_lowercase())?;
    Some(c.is_uppercase() != shift)
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced_core::keyboard::{Key, key::Named};

    #[test]
    fn keys_have_the_names_the_views_ask_for() {
        for (named, name) in [
            (Named::Enter, "enter"),
            (Named::Escape, "escape"),
            (Named::PageUp, "pageup"),
            (Named::ArrowLeft, "left"),
            (Named::Space, "space"),
            (Named::F5, "f5"),
        ] {
            assert_eq!(key_name(&Key::Named(named)).as_deref(), Some(name));
        }
        assert_eq!(key_name(&Key::Character("A".into())).as_deref(), Some("a"));
    }

    #[test]
    fn a_letter_tells_the_caps_lock() {
        assert_eq!(caps("A", false), Some(true));
        assert_eq!(caps("a", true), Some(true));
        assert_eq!(caps("ä", false), Some(false));
        assert_eq!(caps("A", true), Some(false));
        assert_eq!(caps("1", true), None);
        assert_eq!(caps("夜", false), None);
    }
}
