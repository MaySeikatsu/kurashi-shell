//! `kurashi-gpui --kit`: every control in its states on one surface, for screenshots and for the suite.

use std::rc::Rc;

use gpui::{
    AppContext, Context, Entity, Focusable, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div,
    layer_shell::{Anchor, KeyboardInteractivity, Layer},
    px,
};

use crate::{blur, field::Field, icons::icon, kit, store::Base, windows::Spec};

const W: f32 = 720.0;
const H: f32 = 560.0;

pub fn spec() -> Spec {
    Spec {
        layer: Layer::Top,
        anchor: Anchor::empty(),
        width: W,
        height: H,
        margin: [0.0; 4],
        zone: 0.0,
        keys: KeyboardInteractivity::OnDemand,
    }
}

pub struct Gallery {
    base: Base,
    on: bool,
    level: f32,
    picked: usize,
    field: Entity<Field>,
}

impl Gallery {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| Field::new("Type here / 入力", cx));
        let focus = field.focus_handle(cx);
        window.focus(&focus, cx);
        Gallery {
            base: Base::default(),
            on: true,
            level: 0.4,
            picked: 0,
            field,
        }
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let l = self.base.begin(cx);
        let p = self.base.m.on("switch", self.on);
        let level = cx.weak_entity();
        let slider = kit::slider(
            "level",
            self.level,
            false,
            "Level",
            Rc::new(move |v, _, cx| {
                let _ = level.update(cx, |g, cx| {
                    g.level = v;
                    cx.notify();
                });
            }),
            &l,
            window,
            cx,
        );
        let icons = [
            "wifi",
            "bluetooth",
            "volume_up",
            "tune",
            "notifications",
            "schedule",
            "home",
            "no_such_icon",
        ];
        let list = (0..12).map(|i| {
            kit::line(
                ("item", i),
                Some("schedule"),
                format!("Item {i} · 夜に駆ける"),
                "A detail under it",
                self.picked == i,
                &l,
            )
            .on_click(cx.listener(move |g, _, _, cx| {
                g.picked = i;
                cx.notify();
            }))
        });
        let ground = if l.blur && blur::available(window) {
            l.surface.opacity(l.alpha)
        } else {
            l.surface
        };
        let whole = gpui::Bounds::new(gpui::point(px(0.0), px(0.0)), gpui::size(px(W), px(H)));
        if l.blur {
            self.base.blur(&[(whole, l.r_lg)], window);
        }
        let root = kit::row()
            .size_full()
            .items_start()
            .font(l.font.clone())
            .text_size(px(l.body))
            .text_color(l.fg)
            .bg(ground)
            .rounded(px(l.r_lg))
            .p(px(l.lg))
            .gap(px(l.lg))
            .on_key_down(crate::keys::tab)
            .child(
                kit::col()
                    .flex_1()
                    .gap(px(l.md))
                    .child(kit::text("Kurashi 暮らし", l.display, l.fg).font_weight(l.bold()))
                    .child(
                        kit::row()
                            .gap(px(l.sm))
                            .child(kit::button("plain", "Plain", false, &l))
                            .child(kit::button("primary", "Primary", true, &l))
                            .child(kit::icon_button("square", "tune", "Tune", 32.0, false, &l))
                            .child(kit::icon_button("lit", "tune", "Tune", 32.0, true, &l)),
                    )
                    .child(
                        kit::row()
                            .gap(px(l.md))
                            .child(
                                kit::toggle("switch", self.on, p, false, "Switch", &l).on_click(
                                    cx.listener(|g, _, _, cx| {
                                        g.on = !g.on;
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(kit::toggle("inert", true, 1.0, true, "Forced", &l))
                            .child(kit::text("forced by the profile", l.caption, l.dim)),
                    )
                    .child(
                        kit::row()
                            .gap(px(l.md))
                            .child(icon("volume_up", l.icon, l.fg, false, &l))
                            .child(slider),
                    )
                    .child(self.field.clone())
                    .child(
                        kit::row().gap(px(l.sm)).children(
                            icons
                                .iter()
                                .enumerate()
                                .map(|(i, name)| icon(name, 22.0, l.fg, i % 2 == 1, &l)),
                        ),
                    )
                    .child(
                        kit::row()
                            .gap(px(l.md))
                            .child(kit::ring(0.66, 48.0, 5.0, l.accent, &l))
                            .child(kit::meter(0.3, 120.0, 6.0, l.secondary, &l))
                            .child(kit::chip("chip", "Chip", false, &l))
                            .child(kit::chip("chip-lit", "Lit", true, &l)),
                    ),
            )
            .child(
                kit::block(&l)
                    .w(px(280.0))
                    .h_full()
                    .child(kit::heading("A list", &l))
                    .child(
                        div()
                            .id("list")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(kit::col().gap(px(2.0)).children(list)),
                    ),
            );
        self.base.end(window, cx);
        root
    }
}
