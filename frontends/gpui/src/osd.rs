//! The on-screen display: a level or a word for as long as the daemon says.

use std::time::Duration;

use gpui::{
    App, Context, Global, InteractiveElement, IntoElement, ParentElement, Render, Role as A11y, SharedString,
    StatefulInteractiveElement, Styled, Task, Window, div,
    layer_shell::{Anchor, KeyboardInteractivity, Layer},
    prelude::FluentBuilder,
    px,
};
use kurashi_client::{Edge, Look as _, Role, Value};

use crate::{
    icons::icon,
    kit, showcase,
    store::{self, Base},
    ui::Ui,
    windows::{self, Kind, Spec},
};

#[derive(Default)]
struct Osd {
    seen: Option<i64>,
    up: bool,
    hold: Option<Task<()>>,
}
impl Global for Osd {}

/// Shows what `runtime.osd` counts up. The value there at the start is an old one.
pub fn start(cx: &mut App) {
    cx.set_global(Osd::default());
    let doc = store::entity("runtime.osd", cx);
    cx.observe(&doc, |_, cx| {
        let doc = store::doc("runtime.osd", cx);
        if doc.is_null() {
            return;
        }
        let seq = doc.maybe("seq").map_or(-1, |s| s as i64);
        let old = cx.global_mut::<Osd>().seen.replace(seq);
        if old.is_none() || old == Some(seq) || seq < 0 {
            return;
        }
        let ms = doc.maybe("timeout_ms").unwrap_or(1500.0).max(600.0) as u64;
        let hold = cx.spawn(async move |cx| {
            cx.background_executor().timer(Duration::from_millis(ms)).await;
            cx.update(|cx| {
                cx.global_mut::<Osd>().up = false;
                windows::redraw(Kind::Osd, cx);
            });
        });
        let osd = cx.global_mut::<Osd>();
        osd.up = true;
        osd.hold = Some(hold);
        windows::reconcile(cx);
    })
    .detach();
}

pub fn up(cx: &App) -> bool {
    cx.global::<Osd>().up
}

fn edge(d: &Value) -> Option<Edge> {
    (d.text("place") == "edge").then(|| Edge::parse(d.text("edge")).unwrap_or(Edge::Right))
}

pub fn spec(cx: &mut App) -> Spec {
    let d = store::doc("runtime.osd", cx);
    let edge = edge(&d);
    let layout = d.text("kind") == "layout";
    let upright = edge.is_some_and(Edge::is_side);
    let (width, height) = match (upright, layout) {
        (true, true) => (84.0, 150.0),
        (true, false) => (84.0, 250.0),
        _ if showcase::on() => (460.0, 200.0),
        (false, true) => (280.0, 88.0),
        _ => (340.0, 72.0),
    };
    let (anchor, margin) = match (edge, d.text("place")) {
        (Some(Edge::Left), _) => (Anchor::LEFT, [0.0; 4]),
        (Some(Edge::Right), _) => (Anchor::RIGHT, [0.0; 4]),
        (Some(Edge::Top), _) => (Anchor::TOP, [0.0; 4]),
        (Some(Edge::Bottom), _) => (Anchor::BOTTOM, [0.0; 4]),
        (_, "top") => (Anchor::TOP, [16.0, 0.0, 0.0, 0.0]),
        (_, "center") => (Anchor::empty(), [0.0; 4]),
        _ => (Anchor::BOTTOM, [0.0, 0.0, 72.0, 0.0]),
    };
    Spec { layer: Layer::Overlay, anchor, width, height, margin, zone: 0.0, keys: KeyboardInteractivity::None }
}

pub struct View {
    output: SharedString,
    base: Base,
    through: bool,
}

impl View {
    pub fn new(output: SharedString, _: &mut Window, _: &mut Context<Self>) -> Self {
        View { output, base: Base::default(), through: false }
    }
}

impl Render for View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.base.begin(cx);
        let l = &*look;
        if !std::mem::replace(&mut self.through, true) {
            window.set_input_region(Some(&[]));
        }
        let d = store::doc("runtime.osd", cx);
        let up = up(cx);
        let p = self.base.m.enter("osd", 0.0, if up { 1.0 } else { 0.0 }, Role::Auto);
        if !up && p <= 0.01 && self.base.m.still("osd") {
            windows::gone(Kind::Osd, self.output.clone(), cx);
        }
        let output = self.output.clone();
        let mut ui = Ui { l, m: &mut self.base.m, window, cx: &mut *cx, output: &output, tick: None };
        let kind = d.text("kind");
        let muted = d.on("muted");
        let title = match kind {
            "volume" => ui.tr(if muted { "osd.muted" } else { "osd.volume" }),
            "mic" => ui.tr(if muted { "osd.mic_muted" } else { "osd.mic_on" }),
            "brightness" => ui.tr("osd.brightness"),
            _ => d.text("label").to_owned().into(),
        };
        let sub: SharedString = match kind {
            _ if d.has("sub") => d.text("sub").to_owned().into(),
            "volume" | "mic" => d.text("label").to_owned().into(),
            "layout" => ui.tr("osd.layout"),
            _ => "".into(),
        };
        let level = d.maybe("value").map(|v| v.clamp(0.0, 1.0) as f32);
        let shown = level.map(|v| ui.m.to("osd-level", v, Role::Fast));
        let fill = if muted { l.dim } else { l.accent };
        let edge = edge(&d);
        let (ground, see) = ui.ground("osd.bg", l.surface);
        let pct = level.map(|v| format!("{}", (v * 100.0).round()));
        let a11y = SharedString::from(match &pct {
            Some(pct) => format!("{title} {pct} %"),
            None => title.to_string(),
        });
        let glyph = match d.text("icon") {
            "" => "circle",
            name => name,
        };
        let radius = if edge.is_some() { l.r_lg } else { l.t.num("osd.radius", l.r_lg) };
        let card = div()
            .id("osd")
            .role(A11y::Status)
            .aria_label(a11y)
            .size_full()
            .flex()
            .items_center()
            .bg(ground)
            .border_1()
            .border_color(l.c("popup.border", l.line))
            .rounded(px(radius));
        let card = if edge.is_some_and(Edge::is_side) {
            let short: String = match d.text("short") {
                "" => title.chars().take(4).collect(),
                short => short.chars().take(4).collect(),
            };
            card.flex_col()
                .justify_center()
                .gap(px(10.0))
                .when_some(pct, |el, pct| el.child(kit::text(pct, l.label, l.fg).font_weight(l.bold())))
                .when_some(shown, |el, v| {
                    el.child(
                        div()
                            .relative()
                            .w(px(8.0))
                            .h(px(150.0))
                            .rounded(px(4.0))
                            .bg(l.c("slider.track", l.highest))
                            .child(
                                div()
                                    .absolute()
                                    .bottom_0()
                                    .left_0()
                                    .w_full()
                                    .h(px(150.0 * v.clamp(0.0, 1.0)))
                                    .rounded(px(4.0))
                                    .bg(fill),
                            ),
                    )
                })
                .child(icon(glyph, 22.0, l.fg, true, l))
                .when(kind == "layout" || (level.is_none() && kind != "mic"), |el| {
                    el.child(kit::text(short, l.label, l.fg).font_weight(l.bold()))
                })
        } else if showcase::on() {
            // The number is the display.
            let word = match &pct {
                Some(pct) => showcase::figures("osd", pct, 168.0, 800.0, l.fg, &mut ui),
                None => kit::text(title.clone(), 64.0, l.fg).font_weight(l.bold()),
            };
            let line = if pct.is_some() { title } else { sub };
            let part = shown.unwrap_or(0.0).clamp(0.0, 1.0);
            let under = if pct.is_some() { showcase::under(168.0, 800.0, l, ui.window) } else { 0.0 };
            card.flex_col()
                .items_start()
                .justify_between()
                .relative()
                .bg(l.surface)
                .border_1()
                .border_color(l.line)
                .px(px(l.lg))
                .py(px(l.md))
                .child(div().absolute().top_0().left_0().h(px(4.0)).w(gpui::relative(part)).bg(fill))
                .child(kit::text(line, l.title, l.fg).font_weight(l.medium()))
                .child(word.mb(px((4.0 - under).round())).ml(px(-8.0)))
        } else {
            card.px(px(18.0))
                .gap(px(14.0))
                .child(icon(glyph, if kind == "layout" { 30.0 } else { 24.0 }, l.fg, true, l))
                .child(
                    kit::col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(5.0))
                        .child(
                            kit::text(title, if kind == "layout" { l.title } else { l.body }, l.fg)
                                .font_weight(l.medium()),
                        )
                        .when_some(shown, |el, v| {
                            el.child(
                                div()
                                    .w_full()
                                    .h(px(6.0))
                                    .rounded(px(3.0))
                                    .bg(l.c("slider.track", l.highest))
                                    .child(
                                        div()
                                            .h_full()
                                            .w(gpui::relative(v.clamp(0.0, 1.0)))
                                            .rounded(px(3.0))
                                            .bg(fill),
                                    ),
                            )
                        })
                        .when(level.is_none() && !sub.is_empty(), |el| el.child(kit::text(sub, l.caption, l.dim))),
                )
                .when_some(pct, |el, pct| el.child(kit::text(pct, l.title, l.fg).font_weight(l.bold()).flex_none()))
        };
        if see {
            let all = gpui::Bounds::new(Default::default(), window.viewport_size());
            let shapes = [(all, radius)];
            self.base.blur(if p > 0.5 { &shapes } else { &[] }, window);
        }
        let away = 1.0 - p;
        let size = window.viewport_size();
        let (x, y) = match edge {
            Some(Edge::Left) => (-size.width * away, px(0.0)),
            Some(Edge::Right) => (size.width * away, px(0.0)),
            Some(Edge::Top) => (px(0.0), -size.height * away),
            Some(Edge::Bottom) => (px(0.0), size.height * away),
            None => (px(0.0), px(12.0 * away)),
        };
        self.base.end(window, cx);
        div()
            .size_full()
            .overflow_hidden()
            .font(l.font.clone())
            .child(div().relative().size_full().left(x).top(y).opacity(p.clamp(0.0, 1.0)).child(card))
    }
}
