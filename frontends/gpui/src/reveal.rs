//! When a surface on an edge is out: always, on an empty desktop, under the pointer, or when a key asks for it.

use std::time::Duration;

use gpui::{Context, Task, Window};
use kurashi_client::{Look as _, Value};

use crate::store;

#[derive(Default)]
pub struct Reveal {
    over: bool,
    out: bool,
    wait: Option<Task<()>>,
}

impl Reveal {
    /// `target`: the surface as `runtime.ui.shown` names it. Call it once in every render.
    pub fn shown<V: 'static>(
        &mut self,
        visibility: &str,
        target: &str,
        output: &str,
        window: &Window,
        cx: &mut Context<V>,
        of: fn(&mut V) -> &mut Reveal,
    ) -> bool {
        if matches!(visibility, "always" | "") {
            return true;
        }
        let over = window.is_window_hovered();
        if over != self.over {
            self.over = over;
            let ms = if over { store::layout(cx).reveal_delay_ms.max(0.0) as u64 } else { 420 };
            self.wait = Some(cx.spawn(async move |view, cx| {
                cx.background_executor().timer(Duration::from_millis(ms)).await;
                let _ = view.update(cx, |view, cx| {
                    let reveal = of(view);
                    if reveal.out != reveal.over {
                        reveal.out = reveal.over;
                        cx.notify();
                    }
                });
            }));
        }
        let asked = visibility == "hidden" && asked(target, output, cx);
        let empty = visibility == "empty_desktop" && empty_desk(output, cx);
        asked || empty || (self.out && visibility != "hidden")
    }
}

/// Shown by its key (`layout.toggle`).
pub fn asked(target: &str, output: &str, cx: &mut gpui::App) -> bool {
    let ui = store::doc("runtime.ui", cx);
    let named = |v: &Value| {
        v.as_str().and_then(|v| v.split_once('@')).is_some_and(|(t, o)| t == target && (o == output || o == "*"))
    };
    ui.list("shown").iter().any(named)
}

/// No window on the output's workspace. Not known is not empty.
pub fn empty_desk(output: &str, cx: &mut gpui::App) -> bool {
    let doc = store::doc("svc.workspaces", cx);
    let tasks = doc.get("tasks").and_then(|t| t.get(output).or_else(|| t.get("*")));
    tasks.and_then(Value::as_array).is_some_and(Vec::is_empty)
}
