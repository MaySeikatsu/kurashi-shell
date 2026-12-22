//! The controls. Each takes the look and what the document says, and hands back an element the caller hangs its action on.

use std::{
    rc::Rc,
    sync::{Arc, LazyLock},
};

use gpui::{
    App, Bounds, DispatchPhase, Div, ElementId, FontFeatures, Hsla, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Role as A11y, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, canvas, div, prelude::FluentBuilder, px,
};

use crate::{
    decor,
    icons::icon,
    look::{Look, shadow},
    showcase,
};

pub fn row() -> Div {
    div().flex().flex_row().items_center()
}

pub fn col() -> Div {
    div().flex().flex_col()
}

/// Text of a size and a colour; one line, cut with an ellipsis where it has no room.
pub fn text(s: impl Into<SharedString>, size: f32, color: Hsla) -> Div {
    let s = s.into();
    // Figures that change keep their width; in words the same feature spreads the hyphens.
    let figures = s.contains(|c: char| c.is_ascii_digit()) && !s.contains(char::is_alphabetic);
    div()
        .when(figures, |el| el.font_features(tabular()))
        .text_size(px(size))
        .line_height(px((size * 1.4).round()))
        .text_color(color)
        .min_w_0()
        .truncate()
        .child(s)
}

fn tabular() -> FontFeatures {
    static TNUM: LazyLock<FontFeatures> = LazyLock::new(|| FontFeatures(Arc::new(vec![("tnum".into(), 1)])));
    TNUM.clone()
}

/// Text over as many lines as it needs, at most `lines`.
pub fn para(s: impl Into<SharedString>, size: f32, color: Hsla, lines: usize) -> Div {
    div()
        .text_size(px(size))
        .line_height(px((size * 1.4).round()))
        .text_color(color)
        .min_w_0()
        .line_clamp(lines)
        .child(s.into())
}

/// The ring a control shows while the keyboard is on it.
pub fn focusable(el: Stateful<Div>, l: &Look) -> Stateful<Div> {
    let ring = shadow(0.0, 0.0, 0.0, 2.0, l.ring);
    el.tab_index(0).focus_visible(move |s| s.shadow(vec![ring]))
}

/// The ground every pressable thing shares: its rest, hovered and pressed fills.
pub fn press(id: impl Into<ElementId>, rest: Hsla, hover: Hsla, down: Hsla, l: &Look) -> Stateful<Div> {
    focusable(row().id(id).bg(rest).cursor_pointer().hover(move |s| s.bg(hover)).active(move |s| s.bg(down)), l)
}

pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, primary: bool, l: &Look) -> Stateful<Div> {
    let label = label.into();
    let (rest, hover, down, fg) = if primary {
        (
            l.c("button.primary.bg", l.accent),
            l.c("button.primary.bg.hover", l.accent),
            l.c("button.primary.bg.pressed", l.accent),
            l.c("button.primary.fg", l.on_accent),
        )
    } else {
        (
            l.c("button.bg", l.high),
            l.c("button.bg.hover", l.highest),
            l.c("button.bg.pressed", l.highest),
            l.c("button.fg", l.fg),
        )
    };
    press(id, rest, hover, down, l)
        .role(A11y::Button)
        .aria_label(label.clone())
        .justify_center()
        .gap(px(l.xs))
        .h(px(l.t.num("control.height", 36.0) - 4.0))
        .px(px(l.md))
        .rounded(px(l.r_sm))
        .relative()
        .children(decor::over("button", l.r_sm, false, l))
        .child(text(label, l.label, fg).font_weight(l.medium()))
}

/// A button with a glyph before its label; without a name it is a plain one.
pub fn icon_label(
    id: impl Into<ElementId>,
    name: &str,
    label: impl Into<SharedString>,
    primary: bool,
    l: &Look,
) -> Stateful<Div> {
    if name.is_empty() {
        return button(id, label, primary, l);
    }
    let label = label.into();
    let (rest, hover, fg) = if primary {
        (
            l.c("button.primary.bg", l.accent),
            l.c("button.primary.bg.hover", l.accent),
            l.c("button.primary.fg", l.on_accent),
        )
    } else {
        (l.c("button.bg", l.high), l.c("button.bg.hover", l.highest), l.c("button.fg", l.fg))
    };
    press(id, rest, hover, hover, l)
        .role(A11y::Button)
        .aria_label(label.clone())
        .justify_center()
        .gap(px(l.xs))
        .h(px(l.t.num("control.height", 36.0) - 4.0))
        .px(px(l.md))
        .rounded(px(l.r_sm))
        .relative()
        .children(decor::over("button", l.r_sm, false, l))
        .children(showcase::glyph(icon(name, l.icon, fg, false, l)))
        .child(text(label, l.label, fg).font_weight(l.medium()))
}

/// Bars over their names, the one at `lit` in full colour.
pub fn bars(values: &[f32], names: &[SharedString], height: f32, color: Hsla, lit: usize, l: &Look) -> Div {
    let most = values.iter().fold(1.0_f32, |a, b| a.max(*b));
    let mut el = row().w_full().items_end().gap(px(if values.len() > 14 { 2.0 } else { l.xs }));
    for (i, v) in values.iter().enumerate() {
        let on = i == lit;
        let share = (v / most * height).max(if *v > 0.0 { 3.0 } else { 1.0 });
        let r = l.r_sm.min(4.0);
        el = el.child(
            col()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(2.0))
                .child(div().w_full().h(px(share)).rounded(px(r)).bg(color.opacity(if on { 1.0 } else { 0.45 })))
                .children(names.get(i).map(|n| text(n.clone(), l.caption, if on { l.fg } else { l.dim }))),
        );
    }
    el
}

/// A line through its values, with the ground under it filled. A gap in the values is a gap in the line.
pub fn spark(values: Vec<Option<f32>>, range: (f32, f32), height: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let step = f32::from(b.size.width) / (values.len().max(2) - 1) as f32;
            let of = |v: f32| ((v - range.0) / (range.1 - range.0).max(f32::EPSILON)).clamp(0.0, 1.0);
            let at = |i: usize, v: f32| {
                let y = b.bottom() - px(1.0) - (b.size.height - px(2.0)) * of(v);
                gpui::point(b.left() + px(step * i as f32), y)
            };
            let mut runs: Vec<Vec<gpui::Point<gpui::Pixels>>> = vec![Vec::new()];
            for (i, v) in values.iter().enumerate() {
                match v {
                    Some(v) => runs.last_mut().unwrap().push(at(i, *v)),
                    None => runs.push(Vec::new()),
                }
            }
            for run in runs.into_iter().filter(|run| run.len() > 1) {
                let mut fill = gpui::PathBuilder::fill();
                fill.move_to(gpui::point(run[0].x, b.bottom()));
                let mut line = gpui::PathBuilder::stroke(px(1.5));
                line.move_to(run[0]);
                for (i, p) in run.iter().enumerate() {
                    fill.line_to(*p);
                    if i > 0 {
                        line.line_to(*p);
                    }
                }
                fill.line_to(gpui::point(run[run.len() - 1].x, b.bottom()));
                if let Ok(path) = fill.build() {
                    window.paint_path(path, color.opacity(0.16));
                }
                if let Ok(path) = line.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .w_full()
    .h(px(height))
}

/// A square with one icon; `lit` is its pressed-in state.
pub fn icon_button(
    id: impl Into<ElementId>,
    name: &str,
    a11y: impl Into<SharedString>,
    side: f32,
    lit: bool,
    l: &Look,
) -> Stateful<Div> {
    let clear = l.high.opacity(0.0);
    let (rest, hover, fg) =
        if lit { (l.accent, l.accent.opacity(0.85), l.on_accent) } else { (clear, l.high, l.fg) };
    press(id, rest, hover, if lit { l.accent } else { l.highest }, l)
        .role(A11y::Button)
        .aria_label(a11y)
        .size(px(side))
        .flex_none()
        .justify_center()
        .rounded(px(l.r_sm))
        .child(icon(name, l.icon, fg, lit, l))
}

/// A switch. `p`: how far its thumb is (the caller's motion), `why` greys it: it is not the user's to move.
pub fn toggle(
    id: impl Into<ElementId>,
    on: bool,
    p: f32,
    inert: bool,
    a11y: impl Into<SharedString>,
    l: &Look,
) -> Stateful<Div> {
    let (w, h) = (40.0, 22.0);
    let off = l.c("toggle.track.off", l.highest);
    let track = off.blend(l.c("toggle.track.on", l.accent).opacity(p.clamp(0.0, 1.0)));
    let thumb = if on { l.c("toggle.thumb", l.on_accent) } else { l.dim };
    let side = h - 6.0;
    let el = div()
        .id(id)
        .role(A11y::Switch)
        .aria_label(a11y)
        .aria_toggled(on.into())
        .relative()
        .flex_none()
        .w(px(w))
        .h(px(h))
        .rounded(px((h / 2.0).min(l.r_full)))
        .bg(track)
        .children(decor::over("button", h / 2.0, true, l))
        .child(
            div()
                .absolute()
                .top(px(3.0))
                .left(px(3.0 + (w - side - 6.0) * p))
                .size(px(side))
                .rounded(px((side / 2.0).min(l.r_full)))
                .bg(thumb)
                .children(decor::over("button", side / 2.0, false, l)),
        );
    if inert { el.opacity(0.45) } else { focusable(el.cursor_pointer(), l) }
}

pub type OnValue = Rc<dyn Fn(f32, &mut Window, &mut App)>;

#[derive(Default)]
struct Drag {
    /// The value under the pointer while it drags.
    at: Option<f32>,
    bounds: Bounds<Pixels>,
}

/// A level: the daemon's value, or the pointer's while it is dragged. Every change is sent; the wheel and the arrow keys
/// move it by a step.
#[allow(clippy::too_many_arguments)]
pub fn slider(
    id: impl Into<ElementId>,
    value: f32,
    inert: bool,
    a11y: impl Into<SharedString>,
    on: OnValue,
    l: &Look,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let id = id.into();
    let drag = window.use_keyed_state(id.clone(), cx, |_, _| Drag::default());
    let shown = drag.read(cx).at.unwrap_or(value).clamp(0.0, 1.0);
    let track_h = l.t.num("slider.height", 6.0);
    let knob = 14.0;
    let track = l.c("slider.track", l.highest);
    let fill = if inert { l.dim } else { l.c("slider.fill", l.accent) };
    let thumb = if inert { l.dim } else { l.c("slider.thumb", l.accent) };
    let el = div()
        .id(id)
        .role(A11y::Slider)
        .aria_label(a11y)
        .aria_numeric_value(shown as f64)
        .aria_min_numeric_value(0.0)
        .aria_max_numeric_value(1.0)
        .relative()
        .flex_1()
        .min_w(px(60.0))
        .h(px(24.0))
        .rounded(px(l.r_sm))
        .child(
            canvas(move |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal), {
                let (drag, on) = (drag.clone(), on.clone());
                let r = l.r_full;
                move |bounds, hitbox: gpui::Hitbox, window, cx| {
                    let (x, w) = (bounds.origin.x, bounds.size.width);
                    let mid = bounds.origin.y + bounds.size.height / 2.0;
                    let at = x + px(knob / 2.0) + (w - px(knob)) * shown;
                    let bar = |from: Pixels, to: Pixels| {
                        Bounds::from_corners(
                            gpui::point(from, mid - px(track_h / 2.0)),
                            gpui::point(to, mid + px(track_h / 2.0)),
                        )
                    };
                    let round = px((track_h / 2.0).min(r));
                    window.paint_quad(gpui::fill(bar(x, x + w), track).corner_radii(round));
                    window.paint_quad(gpui::fill(bar(x, at), fill).corner_radii(round));
                    window.paint_quad(
                        gpui::fill(
                            Bounds::centered_at(gpui::point(at, mid), gpui::size(px(knob), px(knob))),
                            thumb,
                        )
                        .corner_radii(px((knob / 2.0).min(r))),
                    );
                    if inert {
                        return;
                    }
                    drag.update(cx, |drag, _| drag.bounds = bounds);
                    let under = move |p: Pixels| ((p - x - px(knob / 2.0)) / (w - px(knob))).clamp(0.0, 1.0);
                    window.on_mouse_event({
                        let (drag, on) = (drag.clone(), on.clone());
                        move |e: &MouseDownEvent, phase, window, cx| {
                            if phase == DispatchPhase::Bubble
                                && e.button == MouseButton::Left
                                && hitbox.is_hovered(window)
                            {
                                let v = under(e.position.x);
                                drag.update(cx, |drag, cx| {
                                    drag.at = Some(v);
                                    cx.notify();
                                });
                                on(v, window, cx);
                                cx.stop_propagation();
                            }
                        }
                    });
                    window.on_mouse_event({
                        let (drag, on) = (drag.clone(), on.clone());
                        move |e: &MouseMoveEvent, _, window, cx| {
                            let Some(was) = drag.read(cx).at else { return };
                            let v = under(e.position.x);
                            if (v - was).abs() >= 0.005 {
                                drag.update(cx, |drag, cx| {
                                    drag.at = Some(v);
                                    cx.notify();
                                });
                                on(v, window, cx);
                            }
                        }
                    });
                    window.on_mouse_event({
                        let drag = drag.clone();
                        move |_: &MouseUpEvent, _, _, cx| {
                            if drag.read(cx).at.is_some() {
                                drag.update(cx, |drag, cx| {
                                    drag.at = None;
                                    cx.notify();
                                });
                            }
                        }
                    });
                }
            })
            .size_full(),
        );
    if inert {
        return el.opacity(0.6);
    }
    let step = {
        let on = on.clone();
        move |d: f32, window: &mut Window, cx: &mut App| on((value + d).clamp(0.0, 1.0), window, cx)
    };
    let wheel = step.clone();
    focusable(el, l)
        .on_key_down(move |e, window, cx| {
            let d = match e.keystroke.key.as_str() {
                "left" | "down" => -0.05,
                "right" | "up" => 0.05,
                "pagedown" => -0.1,
                "pageup" => 0.1,
                "home" => -1.0,
                "end" => 1.0,
                _ => return,
            };
            step(d, window, cx);
            cx.stop_propagation();
        })
        .on_scroll(move |e, window, cx| {
            let y = f32::from(e.delta.pixel_delta(px(16.0)).y);
            if y != 0.0 {
                wheel(if y > 0.0 { 0.05 } else { -0.05 }, window, cx);
                cx.stop_propagation();
            }
        })
}

/// A level that is only shown.
pub fn meter(value: f32, width: f32, height: f32, color: Hsla, l: &Look) -> Div {
    let r = px((height / 2.0).min(l.r_full));
    div().w(px(width)).h(px(height)).flex_none().rounded(r).bg(l.c("slider.track", l.highest)).child(
        div()
            .h_full()
            .w(px((width * value.clamp(0.0, 1.0)).max(if value > 0.0 { height } else { 0.0 })))
            .rounded(r)
            .bg(color),
    )
}

/// A ring that fills clockwise from the top.
pub fn ring(value: f32, side: f32, stroke: f32, color: Hsla, l: &Look) -> impl IntoElement + use<> {
    let track = l.c("slider.track", l.highest);
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let r = side / 2.0 - stroke / 2.0;
            let mut arc = |part: f32, color: Hsla| {
                let at = |t: f32| {
                    let a = (t - 0.25) * std::f32::consts::TAU;
                    gpui::point(bounds.center().x + px(r * a.cos()), bounds.center().y + px(r * a.sin()))
                };
                let mut path = gpui::PathBuilder::stroke(px(stroke));
                path.move_to(at(0.0));
                let steps = (part * 48.0).ceil().max(1.0);
                for i in 1..=steps as i32 {
                    path.line_to(at(part * i as f32 / steps));
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            };
            arc(1.0, track);
            if value > 0.0 {
                arc(value.clamp(0.0, 1.0), color);
            }
        },
    )
    .size(px(side))
    .flex_none()
}

/// A line of a list: an icon, a title over a detail, and what stands at its end.
pub fn line(
    id: impl Into<ElementId>,
    lead: Option<&str>,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    lit: bool,
    l: &Look,
) -> Stateful<Div> {
    let (title, detail) = (title.into(), detail.into());
    let clear = l.high.opacity(0.0);
    press(id, if lit { l.selected } else { clear }, l.high, l.highest, l)
        .role(A11y::ListItem)
        .aria_label(title.clone())
        .w_full()
        .gap(px(l.sm))
        .px(px(l.sm))
        .py(px(l.xs + 2.0))
        .rounded(px(l.r_sm))
        .children(lead.filter(|name| !showcase::on() || matches!(*name, "check" | "radio_button_checked")).map(
            |name| {
                let ink = if lit { l.accent } else { l.dim };
                icon(name, l.icon + 2.0, ink, lit, l)
            },
        ))
        .child(
            col()
                .flex_1()
                .min_w_0()
                .child(text(title, l.body, l.fg))
                .children((!detail.is_empty()).then(|| text(detail, l.caption, l.dim))),
        )
}

/// The inside of a card: a raised block on a surface.
pub fn block(l: &Look) -> Div {
    col()
        .bg(l.c("card.bg", l.low))
        .border_1()
        .border_color(l.c("card.border", l.line).opacity(0.6))
        .rounded(px(l.r_md))
        .p(px(l.md))
        .gap(px(l.sm))
}

pub fn heading(s: impl Into<SharedString>, l: &Look) -> Div {
    if showcase::on() {
        return text(s, l.label, l.fg).font_weight(l.bold());
    }
    text(s, l.caption, l.dim).font_weight(l.medium())
}

/// What stands where nothing is: an icon and a sentence.
pub fn empty(name: &str, s: impl Into<SharedString>, l: &Look) -> Div {
    col()
        .items_center()
        .justify_center()
        .gap(px(l.sm))
        .py(px(l.lg))
        .children(showcase::glyph(icon(name, 28.0, l.dim, false, l)))
        .child(text(s, l.body, l.dim))
}

pub fn chip(id: impl Into<ElementId>, label: impl Into<SharedString>, lit: bool, l: &Look) -> Stateful<Div> {
    let label = label.into();
    press(id, if lit { l.accent } else { l.high }, if lit { l.accent } else { l.highest }, l.highest, l)
        .role(A11y::Button)
        .aria_label(label.clone())
        .aria_selected(lit)
        .px(px(l.sm + 2.0))
        .h(px(26.0))
        .rounded(px(13.0_f32.min(l.r_full)))
        .relative()
        .children(decor::over("button", 13.0, lit, l))
        .child(text(label, l.label, if lit { l.on_accent } else { l.fg }))
}

pub fn separator(l: &Look) -> Div {
    div().h(px(1.0)).w_full().bg(l.line.opacity(0.7))
}
