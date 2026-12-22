//! What resting the pointer on a module shows: its name and a few lines, in a small card that takes no input
//! (`bar.hover`, whose card and menu modes this frontend answers with the same preview).

use std::time::Duration;

use gpui::{
    AnyElement, App, Bounds, Context, InteractiveElement, IntoElement, ParentElement, Pixels, Render, Role as A11y,
    SharedString, StatefulInteractiveElement, Styled, Window, div,
    layer_shell::{Anchor, KeyboardInteractivity, Layer},
    prelude::FluentBuilder,
    px,
};
use kurashi_client::{Edge, Look as _, Role};

use crate::{
    controls::control,
    decor, kit, local, mods,
    store::{self, Base},
    ui::Ui,
    windows::{self, Output, Spec},
};

const WIDTH: f32 = 340.0;
const HEIGHT: f32 = 230.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Peek {
    pub id: SharedString,
    pub output: SharedString,
    pub edge: Edge,
    pub rect: Bounds<Pixels>,
}

/// The pointer came onto a module, or left it.
pub fn rest(peek: Peek, over: bool, cx: &mut App) {
    let id = peek.id.clone();
    if !over {
        if local::of(cx).over.as_ref() == Some(&id) {
            local::over(None, cx);
            hide(cx);
        }
        return;
    }
    local::over(Some(id.clone()), cx);
    // Once one is up, the next module's comes without the wait.
    let wait = if local::of(cx).peek.is_some() { 60 } else { 450 };
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_millis(wait)).await;
        cx.update(|cx| {
            let ui = store::doc("runtime.ui", cx);
            if local::of(cx).over.as_ref() == Some(&id) && ui.text("panel").is_empty() && !ui.on("popup") {
                local::change(cx, |l| l.peek = Some(peek));
                windows::reconcile(cx);
            }
        });
    })
    .detach();
}

pub fn hide(cx: &mut App) {
    if local::of(cx).peek.is_some() {
        local::change(cx, |l| l.peek = None);
        windows::reconcile(cx);
    }
}

pub fn spec(output: &Output, cx: &mut App) -> Option<Spec> {
    let peek = local::of(cx).peek.clone().filter(|p| p.output == output.name)?;
    let gap = store::layout(cx).gap;
    let c = peek.rect.center();
    let hold = |v: f32, len: f32, all: f32| v.min(all - len - gap).max(gap).round();
    let x = hold(f32::from(c.x) - WIDTH / 2.0, WIDTH, output.width);
    let y = hold(f32::from(c.y) - HEIGHT / 2.0, HEIGHT, output.height);
    let (x, y) = match peek.edge {
        Edge::Top => (x, f32::from(peek.rect.bottom()) + gap),
        Edge::Bottom => (x, f32::from(peek.rect.top()) - gap - HEIGHT),
        Edge::Left => (f32::from(peek.rect.right()) + gap, y),
        Edge::Right => (f32::from(peek.rect.left()) - gap - WIDTH, y),
    };
    Some(Spec {
        layer: Layer::Overlay,
        anchor: Anchor::TOP | Anchor::LEFT,
        width: WIDTH,
        height: HEIGHT,
        margin: [y.round(), 0.0, 0.0, x.round()],
        zone: -1.0,
        keys: KeyboardInteractivity::None,
    })
}

pub struct View {
    output: SharedString,
    base: Base,
    through: bool,
}

impl View {
    pub fn new(output: SharedString) -> Self {
        View { output, base: Base::default(), through: false }
    }
}

fn lines(id: &str, ui: &mut Ui) -> Vec<SharedString> {
    if let Some(part) = id.strip_prefix("mod:") {
        let mut lines = mods::peek(part, ui);
        if lines.is_empty() {
            lines.push(mods::name(part.split(':').next().unwrap_or(part), ui));
        }
        return lines;
    }
    if id == "clock" {
        let d = ui.doc("svc.clock");
        let mut lines = vec![d.text("weekday").to_owned().into(), d.text("date").to_owned().into()];
        lines.extend(crate::ambient::words(ui));
        return lines;
    }
    if let Some(c) = control(id, ui) {
        let line = c.line(ui.cx);
        let value = if line == c.value { "".into() } else { c.value };
        return vec![c.label, value, line];
    }
    vec![ui.tr(&format!("layout.module.{id}"))]
}

impl Render for View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.base.begin(cx);
        let l = &*look;
        if !std::mem::replace(&mut self.through, true) {
            window.set_input_region(Some(&[]));
        }
        let peek = local::of(cx).peek.clone();
        let p = self.base.m.enter("peek", 0.0, 1.0, Role::Effects).clamp(0.0, 1.0);
        let view = cx.entity_id();
        let output = self.output.clone();
        let mut ui = Ui { l, m: &mut self.base.m, window, cx: &mut *cx, output: &output, tick: None };
        let ground = l.c("popup.bg", l.surface);
        let card: Option<AnyElement> = peek.as_ref().map(|peek| {
            let mut lines = lines(&peek.id, &mut ui).into_iter().filter(|line| !line.is_empty());
            let head = lines.next().unwrap_or_default();
            let radius = l.t.num("popup.radius", l.r_md).min(l.r_lg);
            decor::surface(div().max_w(px(WIDTH)), "frame", ground, false, radius, l)
                .id("peek")
                .role(A11y::Tooltip)
                .aria_label(head.clone())
                .flex()
                .flex_col()
                .gap(px(2.0))
                .px(px(l.md))
                .py(px(l.sm))
                .opacity(p)
                .child(kit::para(head, l.body, l.fg, 2).font_weight(l.medium()))
                .children(lines.take(7).map(|line| kit::para(line, l.label, l.dim, 2)))
                .into_any_element()
        });
        let tick = ui.tick;
        if let Some(ms) = tick {
            self.base.tick(ms, view, cx);
        }
        self.base.end(window, cx);
        let edge = peek.map_or(Edge::Top, |p| p.edge);
        div()
            .size_full()
            .flex()
            .font(l.font.clone())
            .text_color(l.fg)
            .map(|el| match edge {
                Edge::Top => el.items_start().justify_center(),
                Edge::Bottom => el.items_end().justify_center(),
                Edge::Left => el.items_center().justify_start(),
                Edge::Right => el.items_center().justify_end(),
            })
            .children(card)
    }
}
