//! The controls. Each takes the look and what the document says, and hands back an element the caller hangs its action on.

use std::rc::Rc;

use crate::el::{
    App, Div, ElementId, Ink, IntoElement, LeafKind, Role as A11y, SharedString, Stateful, Window, canvas, div, px,
};

use crate::{decor, icons::icon, look::Look};

pub fn row() -> Div {
    div().flex().flex_row().items_center()
}

pub fn col() -> Div {
    div().flex().flex_col()
}

/// Text of a size and a colour; one line, cut with an ellipsis where it has no room.
pub fn text(s: impl Into<SharedString>, size: f32, color: Ink) -> Div {
    div()
        .text_size(px(size))
        .line_height(px((size * 1.4).round()))
        .text_color(color)
        .min_w_0()
        .truncate()
        .when_some(crate::showcase::face(size), |el, face| el.font_family(face))
        .child(s.into())
}

/// Text over as many lines as it needs, at most `lines`.
pub fn para(s: impl Into<SharedString>, size: f32, color: Ink, lines: usize) -> Div {
    div()
        .text_size(px(size))
        .line_height(px((size * 1.4).round()))
        .text_color(color)
        .min_w_0()
        .line_clamp(lines)
        .child(s.into())
}

/// The ring a control shows while the keyboard is on it.
pub fn focusable(el: Stateful<Div>) -> Stateful<Div> {
    el.tab_index(0)
}

/// The ground every pressable thing shares: its rest, hovered and pressed fills.
pub fn press(id: impl Into<ElementId>, rest: Ink, hover: Ink, down: Ink, l: &Look) -> Stateful<Div> {
    // (four greys have no shade between the paper and the next one)
    let hover = if crate::showcase::on() && hover == l.surface { l.highest } else { hover };
    focusable(row().id(id).bg(rest).cursor_pointer().hover(move |s| s.bg(hover)).active(move |s| s.bg(down)))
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
        .child(icon(name, l.icon, fg, false, l))
        .child(text(label, l.label, fg).font_weight(l.medium()))
}

/// Bars over their names, the one at `lit` in full colour.
pub fn bars(values: &[f32], names: &[SharedString], height: f32, color: Ink, lit: usize, l: &Look) -> Div {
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
pub fn spark(values: Vec<Option<f32>>, range: (f32, f32), height: f32, color: Ink) -> impl IntoElement {
    canvas(move |b, window| {
        let step = f32::from(b.size.width) / (values.len().max(2) - 1) as f32;
        let of = |v: f32| ((v - range.0) / (range.1 - range.0).max(f32::EPSILON)).clamp(0.0, 1.0);
        let at = |i: usize, v: f32| {
            let y = b.bottom() - px(1.0) - (b.size.height - px(2.0)) * of(v);
            crate::el::point(b.left() + px(step * i as f32), y)
        };
        let mut runs: Vec<Vec<crate::el::Point<crate::el::Pixels>>> = vec![Vec::new()];
        for (i, v) in values.iter().enumerate() {
            match v {
                Some(v) => runs.last_mut().unwrap().push(at(i, *v)),
                None => runs.push(Vec::new()),
            }
        }
        for run in runs.into_iter().filter(|run| run.len() > 1) {
            let mut fill = crate::el::Path::fill();
            fill.move_to(crate::el::point(run[0].x, b.bottom()));
            let mut line = crate::el::Path::stroke(px(1.5));
            line.move_to(run[0]);
            for (i, p) in run.iter().enumerate() {
                fill.line_to(*p);
                if i > 0 {
                    line.line_to(*p);
                }
            }
            fill.line_to(crate::el::point(run[run.len() - 1].x, b.bottom()));
            window.paint_path(fill, color.opacity(0.16));
            window.paint_path(line, color);
        }
    })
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
    let (round, inner) = (l.r_full.min(h / 2.0), l.r_full.min(side / 2.0));
    let el = div()
        .id(id)
        .role(A11y::Switch)
        .aria_label(a11y)
        .aria_toggled(on)
        .relative()
        .flex_none()
        .w(px(w))
        .h(px(h))
        .rounded(px(round))
        .bg(track)
        .children(decor::over("button", round, true, l))
        .child(
            div()
                .absolute()
                .top(px(3.0))
                .left(px(3.0 + (w - side - 6.0) * p))
                .size(px(side))
                .rounded(px(inner))
                .bg(thumb)
                .children(decor::over("button", inner, false, l)),
        );
    if inert { el.opacity(0.45) } else { focusable(el.cursor_pointer()) }
}

pub type OnValue = Rc<dyn Fn(f32, &mut Window, &mut App)>;

/// A level: the daemon's value, or the pointer's while it is dragged. Every change is sent; the wheel and the arrow keys
/// move it by a step.
pub fn slider(
    id: impl Into<ElementId>,
    value: f32,
    inert: bool,
    a11y: impl Into<SharedString>,
    on: OnValue,
    l: &Look,
) -> Stateful<Div> {
    let mut el = div().id(id).aria_label(a11y).flex_1().min_w(px(60.0)).h(px(24.0));
    el.leaf = Some(LeafKind::Level {
        value: value.clamp(0.0, 1.0),
        height: l.t.num("slider.height", 6.0),
        track: l.c("slider.track", l.highest),
        fill: if inert { l.dim } else { l.c("slider.fill", l.accent) },
        knob: if inert { l.dim } else { l.c("slider.thumb", l.accent) },
        off: inert,
    });
    if inert {
        return el.opacity(0.6);
    }
    let sent = on.clone();
    el.answers.level.push(Rc::new(move |v, _, window, cx| sent(v, window, cx)));
    el.on_scroll(move |e, window, cx| {
        let y = f32::from(e.delta.y);
        if y != 0.0 {
            on((value + if y > 0.0 { 0.05 } else { -0.05 }).clamp(0.0, 1.0), window, cx);
            cx.stop_propagation();
        }
    })
}

/// A level that is only shown.
pub fn meter(value: f32, width: f32, height: f32, color: Ink, l: &Look) -> Div {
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
pub fn ring(value: f32, side: f32, stroke: f32, color: Ink, l: &Look) -> impl IntoElement + use<> {
    let track = l.c("slider.track", l.highest);
    canvas(move |bounds, window| {
        let r = side / 2.0 - stroke / 2.0;
        let mut arc = |part: f32, color: Ink| {
            let at = |t: f32| {
                let a = (t - 0.25) * std::f32::consts::TAU;
                crate::el::point(bounds.center().x + px(r * a.cos()), bounds.center().y + px(r * a.sin()))
            };
            let mut path = crate::el::Path::stroke(px(stroke));
            path.move_to(at(0.0));
            let steps = (part * 48.0).ceil().max(1.0);
            for i in 1..=steps as i32 {
                path.line_to(at(part * i as f32 / steps));
            }
            window.paint_path(path, color);
        };
        arc(1.0, track);
        if value > 0.0 {
            arc(value.clamp(0.0, 1.0), color);
        }
    })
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
        .children(lead.map(|name| icon(name, l.icon + 2.0, if lit { l.accent } else { l.dim }, lit, l)))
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
    text(s, l.caption, l.dim).font_weight(l.medium())
}

/// What stands where nothing is: an icon and a sentence.
pub fn empty(name: &str, s: impl Into<SharedString>, l: &Look) -> Div {
    col()
        .items_center()
        .justify_center()
        .gap(px(l.sm))
        .py(px(l.lg))
        .child(icon(name, 28.0, l.dim, false, l))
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
