//! Keys every window answers.

use crate::el::{App, KeyDownEvent, Window};

/// Tab and Shift+Tab walk the stops, and so do Down and Up where no control took them.
pub fn tab(e: &KeyDownEvent, window: &mut Window, cx: &mut App) {
    let key = e.keystroke.key.as_str();
    if matches!(key, "tab" | "down" | "up") {
        if e.keystroke.mods.shift || key == "up" {
            window.focus_prev();
        } else {
            window.focus_next();
        }
        cx.stop_propagation();
    }
}
