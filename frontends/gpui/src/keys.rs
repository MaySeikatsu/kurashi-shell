//! Keys every window answers.

use gpui::{App, KeyDownEvent, Window};

/// Tab and Shift+Tab walk the stops.
pub fn tab(e: &KeyDownEvent, window: &mut Window, cx: &mut App) {
    if e.keystroke.key == "tab" {
        if e.keystroke.modifiers.shift {
            window.focus_prev(cx);
        } else {
            window.focus_next(cx);
        }
        cx.stop_propagation();
    }
}
