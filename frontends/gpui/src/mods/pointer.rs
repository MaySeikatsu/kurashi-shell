//! The pointer's decoration: a trail, sparkles or a ring over everything, on the output the pointer is on. Its window is
//! there only while the pointer moves and what it left fades; the core's `svc.pointer` is watched only with one chosen.

use std::{f32::consts::TAU, time::Duration};

use gpui::{
    App, Global, IntoElement, PathBuilder, SharedString, Styled, Task, canvas,
    layer_shell::{Anchor, KeyboardInteractivity, Layer},
    point, px,
};
use kurashi_client::{Look as _, Value};

use super::{BASE, Native, Surface};
use crate::{
    ambient::stroke,
    store,
    ui::{now_ms, setting_on},
    windows::{self, Spec},
};

const NAME: &str = "kurashi-pointer";

pub const MOD: Native = Native {
    id: "pointer",
    surfaces: &[Surface {
        name: NAME,
        doc: "svc.pointer",
        through: true,
        wants: |cx| kind(cx).is_some(),
        told: moved,
        spec: |_, out, cx| {
            let here = cx.try_global::<Trail>()?.on.as_ref() == Some(&out.name);
            here.then(|| Spec {
                layer: Layer::Overlay,
                anchor: Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
                width: 0.0,
                height: 0.0,
                margin: [0.0; 4],
                zone: -1.0,
                keys: KeyboardInteractivity::None,
            })
        },
        draw,
    }],
    ..BASE
};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Trail,
    Sparkles,
    Ring,
}

impl Kind {
    /// How long a mark is seen, ms.
    fn life(self) -> f64 {
        match self {
            Kind::Trail => 280.0,
            Kind::Sparkles => 650.0,
            Kind::Ring => 420.0,
        }
    }
}

/// What is chosen, `style` for the look's own; nothing without motion and in the lightweight mode.
fn kind(cx: &mut App) -> Option<Kind> {
    let chosen = setting_on("mods.pointer.decoration", "", cx);
    let light = setting_on("lightweight.on", "", cx) == Value::Bool(true);
    let look = store::look(cx);
    if light || look.t.text("motion.kind", "spring") == "none" {
        return None;
    }
    let chosen = match chosen.as_str().unwrap_or("trail") {
        "style" => look.t.text("decor.cursor_decoration", "").to_string(),
        chosen => chosen.to_owned(),
    };
    match chosen.as_str() {
        "trail" => Some(Kind::Trail),
        "sparkles" => Some(Kind::Sparkles),
        "ring" => Some(Kind::Ring),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct Mark {
    x: f32,
    y: f32,
    at: f64,
    /// A spark's way per ms, and its size.
    by: (f32, f32),
    size: f32,
}

#[derive(Default)]
struct Trail {
    on: Option<SharedString>,
    last: Option<(f32, f32)>,
    marks: Vec<Mark>,
    turn: u32,
    rest: Option<Task<()>>,
}
impl Global for Trail {}

impl Trail {
    /// 0 to 1, different each time.
    fn dice(&mut self) -> f32 {
        self.turn = self.turn.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.turn >> 8) as f32 / (1 << 24) as f32
    }
}

/// The pointer is somewhere else. True where the windows must be looked at again.
fn moved(doc: &Value, cx: &mut App) -> bool {
    let Some(kind) = kind(cx).filter(|_| doc.on("available")) else {
        return std::mem::take(cx.default_global::<Trail>()).on.is_some();
    };
    let now = now_ms();
    let (x, y) = (doc.num("x") as f32, doc.num("y") as f32);
    let trail = cx.default_global::<Trail>();
    let output = SharedString::from(doc.text("output").to_owned());
    if output.is_empty() {
        trail.last = None;
        return false;
    }
    // Where it is first seen it has not moved yet.
    let Some(last) = trail.last.replace((x, y)) else { return false };
    let new = trail.on.as_ref() != Some(&output);
    if new {
        trail.marks.clear();
        trail.on = Some(output);
    }
    trail.marks.retain(|m| now - m.at < kind.life());
    let mark = Mark { x, y, at: now, by: (0.0, 0.0), size: 0.0 };
    if kind == Kind::Sparkles {
        let far = (x - last.0).hypot(y - last.1);
        for _ in 0..(1 + (far / 24.0) as usize).min(3) {
            let mut d = || trail.dice();
            let spark = Mark {
                x: x + (d() - 0.5) * 10.0,
                y: y + (d() - 0.5) * 10.0,
                by: ((d() - 0.5) * 0.06, 0.02 + d() * 0.05),
                size: 2.0 + d() * 3.0,
                ..mark
            };
            trail.marks.push(spark);
        }
    } else {
        trail.marks.push(mark);
    }
    let over = trail.marks.len().saturating_sub(64);
    trail.marks.drain(..over);
    let life = Duration::from_millis(kind.life() as u64 + 120);
    let rest = cx.spawn(async move |cx| {
        cx.background_executor().timer(life).await;
        cx.update(|cx| {
            let trail = cx.default_global::<Trail>();
            (trail.on, trail.marks) = (None, Vec::new());
            windows::reconcile(cx);
        });
    });
    cx.default_global::<Trail>().rest = Some(rest);
    if !new {
        windows::redraw(windows::Kind::Mod(NAME), cx);
    }
    new
}

fn draw(ui: &mut super::Ui) -> gpui::AnyElement {
    let l = ui.l;
    let Some(kind) = kind(ui.cx) else { return gpui::Empty.into_any_element() };
    let marks = ui.cx.default_global::<Trail>().marks.clone();
    let now = now_ms();
    // 1 as it is left, 0 when it is gone
    let left = move |m: &Mark| (1.0 - (now - m.at) / kind.life()).clamp(0.0, 1.0) as f32;
    if marks.iter().any(|m| left(m) > 0.0) {
        ui.window.request_animation_frame();
    }
    let (accent, second) = (l.accent, l.secondary);
    canvas(
        |_, _, _| (),
        move |_, _, window, _| match kind {
            Kind::Trail => {
                for (a, b) in marks.iter().zip(marks.iter().skip(1)) {
                    let k = left(b);
                    if k > 0.0 && (a.x, a.y) != (b.x, b.y) {
                        let way = [point(px(a.x), px(a.y)), point(px(b.x), px(b.y))];
                        stroke(&way, 2.0 + 6.0 * k, accent.opacity(0.85 * k), window);
                    }
                }
            }
            Kind::Sparkles => {
                for (i, m) in marks.iter().enumerate() {
                    let k = left(m);
                    if k <= 0.0 {
                        continue;
                    }
                    let age = (now - m.at) as f32;
                    let c = point(px(m.x + m.by.0 * age), px(m.y + m.by.1 * age));
                    let r = px(2.0 * m.size * (0.4 + 0.6 * k));
                    let none = px(0.0);
                    // A star with four points.
                    let mut path = PathBuilder::fill();
                    path.move_to(c + point(none, -r));
                    for to in [point(r, none), point(none, r), point(-r, none), point(none, -r)] {
                        path.curve_to(c + to, c);
                    }
                    if let Ok(path) = path.build() {
                        window.paint_path(path, if i % 2 == 1 { accent } else { second }.opacity(k));
                    }
                }
            }
            Kind::Ring => {
                let Some(m) = marks.last() else { return };
                let k = left(m);
                let r = 14.0 + 10.0 * (1.0 - k);
                let way: Vec<_> = (0..=48)
                    .map(|i| {
                        let a = TAU * i as f32 / 48.0;
                        point(px(m.x + r * a.cos()), px(m.y + r * a.sin()))
                    })
                    .collect();
                stroke(&way, 2.0, accent.opacity(0.9 * k), window);
            }
        },
    )
    .size_full()
    .into_any_element()
}
