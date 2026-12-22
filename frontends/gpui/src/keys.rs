//! Keys every window answers.

use gpui::{App, KeyDownEvent, Window};

/// Tab and Shift+Tab walk the stops, and so do Down and Up where no control took them.
pub fn tab(e: &KeyDownEvent, window: &mut Window, cx: &mut App) {
    let key = e.keystroke.key.as_str();
    if matches!(key, "tab" | "down" | "up") {
        if e.keystroke.modifiers.shift || key == "up" {
            window.focus_prev(cx);
        } else {
            window.focus_next(cx);
        }
        cx.stop_propagation();
    }
}
