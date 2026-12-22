//! Ambient time (`svc.ambient`, docs/ux/time-and-weather.md of the main shell): the one claim the daemon chose — a running
//! focus, a timer's end, the next event — drawn as a line round the frame's hole or along a bar, or filling the bar.

use std::f32::consts::{FRAC_PI_2, TAU};

use gpui::{
    Bounds, ContentMask, Hsla, IntoElement, PathBuilder, Pixels, Point, SharedString, Size, Styled, Window, canvas,
    div, fill, point, prelude::FluentBuilder, px, size,
};
use kurashi_client::{Edge, Look as _};

use crate::ui::{Ui, now_ms};

#[derive(Clone, Copy)]
pub struct Claim {
    /// The bar's ground fills, in the place of a line.
    pub fill: bool,
    /// How much of the way is drawn.
    share: f32,
    /// Something to know, with no time in it: the whole way, faint.
    mark: bool,
    ink: Hsla,
    alpha: f32,
    width: f32,
}

/// The claim, where the user has it shown (`clock.ambient`). The view that draws it ticks as it grows, a second at least.
pub fn claim(ui: &mut Ui) -> Option<Claim> {
    let show = ui.setting("clock.ambient");
    if show.as_str() == Some("off") {
        return None;
    }
    let doc = ui.doc("svc.ambient");
    let cur = doc.get("current").filter(|c| !c.is_null())?;
    let l = ui.l;
    let now = now_ms();
    let (share, mark) = match (cur.maybe("start_ms"), cur.maybe("end_ms"), cur.maybe("value")) {
        (Some(start), Some(end), _) => {
            let span = (end - start).max(1.0);
            if now < end {
                let ms = (span / 6000.0).clamp(1000.0, 60000.0) as u64;
                ui.tick = Some(ui.tick.map_or(ms, |other| other.min(ms)));
            }
            ((now - start) / span, false)
        }
        (_, _, Some(value)) => (value, false),
        _ => (1.0, true),
    };
    let ink = match cur.text("role") {
        "secondary" => l.secondary,
        "tertiary" => l.tertiary,
        "warning" => l.warning,
        "error" => l.error,
        _ => l.accent,
    };
    let mut width = ui.setting("clock.ambient_width").as_f64().unwrap_or(3.0).clamp(1.0, 6.0) as f32;
    let mut alpha = 1.0;
    if cur.on("pulse") {
        width = (width * 1.5).round();
        if l.t.text("motion.kind", "spring") != "none" {
            alpha = 0.625 + 0.375 * ((now % 900.0) as f32 / 900.0 * TAU).cos();
            ui.window.request_animation_frame();
        }
    }
    Some(Claim {
        fill: show.as_str() == Some("fill"),
        share: share.clamp(0.0, 1.0) as f32,
        mark,
        ink,
        alpha,
        width,
    })
}

/// What the claim says and which mod asked, then the next in line: the line is its picture only.
pub fn words(ui: &mut Ui) -> Vec<SharedString> {
    let doc = ui.doc("svc.ambient");
    let Some(cur) = doc.get("current").filter(|c| !c.is_null()) else { return Vec::new() };
    let hidden = ui.setting("clock.ambient").as_str() == Some("off");
    let by = crate::mods::name(cur.text("mod"), ui);
    let key = if hidden { "edge-modules.clock.ambient.hidden" } else { "edge-modules.clock.ambient" };
    let mut lines = vec![ui.trf(key, &[("label", cur.text("label")), ("by", &by)])];
    if let Some(next) = doc.list("others").first() {
        lines.push(ui.trf("edge-modules.clock.ambient.then", &[("label", next.text("label"))]));
    }
    lines
}

/// A quarter of a circle from `from` (radians, clockwise) as points.
fn arc(centre: Point<Pixels>, r: f32, from: f32, out: &mut Vec<Point<Pixels>>) {
    const STEPS: usize = 12;
    for i in 0..=STEPS {
        let a = from + FRAC_PI_2 * i as f32 / STEPS as f32;
        out.push(centre + point(px(r * a.cos()), px(r * a.sin())));
    }
}

pub fn stroke(way: &[Point<Pixels>], width: f32, ink: Hsla, window: &mut Window) {
    let mut path = PathBuilder::stroke(px(width));
    path.move_to(way[0]);
    for to in &way[1..] {
        path.line_to(*to);
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, ink);
    }
}

/// The first `len` of a way.
fn part(way: &[Point<Pixels>], mut len: f32) -> Vec<Point<Pixels>> {
    let mut out = vec![way[0]];
    for (a, b) in way.iter().zip(&way[1..]) {
        let step = (*b - *a).magnitude() as f32;
        if step >= len {
            out.push(*a + (*b - *a) * (len / step.max(0.0001)));
            break;
        }
        out.push(*b);
        len -= step;
    }
    out
}

fn length(way: &[Point<Pixels>]) -> f32 {
    way.iter().zip(&way[1..]).map(|(a, b)| (*b - *a).magnitude() as f32).sum()
}

impl Claim {
    /// Along a way in the window's coordinates; `within` holds back what another window draws.
    fn along(self, way: Vec<Point<Pixels>>, within: Option<Bounds<Pixels>>) -> impl IntoElement {
        canvas(
            |_, _, _| (),
            move |own, _, window, _| {
                let way: Vec<_> = way.iter().map(|p| *p + own.origin).collect();
                let within = within.map(|b| ContentMask { bounds: Bounds::new(b.origin + own.origin, b.size) });
                window.with_content_mask(within, |window| {
                    let ink = |share: f32| self.ink.opacity(share * self.alpha);
                    stroke(&way, self.width, ink(if self.mark { 0.55 } else { 0.18 }), window);
                    let all = length(&way);
                    let drawn = (all * self.share).round();
                    if self.mark || drawn < 1.0 {
                        return;
                    }
                    let done = part(&way, drawn);
                    stroke(&done, self.width, ink(1.0), window);
                    if drawn < all - 1.0 {
                        let r = px(self.width * 1.25);
                        let tip = Bounds::centered_at(done[done.len() - 1], size(r * 2.0, r * 2.0));
                        window.paint_quad(fill(tip, ink(1.0)).corner_radii(r));
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }

    /// Round the frame's hole, clockwise from its top's middle, on the band just outside it. `origin`: where the window
    /// starts on its output. Each window draws the whole ring, and what lies on it is seen.
    pub fn ring(
        self,
        hole: Bounds<Pixels>,
        radius: f32,
        origin: Point<Pixels>,
        whole: Size<Pixels>,
        within: Option<Bounds<Pixels>>,
    ) -> impl IntoElement {
        let h = px(self.width / 2.0);
        // (an edge without a band: along the output's own)
        let (left, top) = ((hole.left() - h).max(h), (hole.top() - h).max(h));
        let (right, foot) = ((hole.right() + h).min(whole.width - h), (hole.bottom() + h).min(whole.height - h));
        let r = (px(radius) + h).min((right - left) / 2.0).min((foot - top) / 2.0).max(px(0.0));
        let start = point((left + right) / 2.0, top);
        let mut way = vec![start];
        for (x, y, from) in [
            (right - r, top + r, -FRAC_PI_2),
            (right - r, foot - r, 0.0),
            (left + r, foot - r, FRAC_PI_2),
            (left + r, top + r, 2.0 * FRAC_PI_2),
        ] {
            arc(point(x, y), r.into(), from, &mut way);
        }
        way.push(start);
        self.along(way.into_iter().map(|p| p - origin).collect(), within)
    }

    /// Along the inner edge of a bar, over all of the parent.
    pub fn line(self, edge: Edge, whole: Size<Pixels>, inset: Pixels) -> impl IntoElement {
        let h = px(self.width / 2.0);
        let (a, b) = match edge {
            Edge::Top => (point(inset, whole.height - h), point(whole.width - inset, whole.height - h)),
            Edge::Bottom => (point(inset, h), point(whole.width - inset, h)),
            Edge::Left => (point(whole.width - h, inset), point(whole.width - h, whole.height - inset)),
            Edge::Right => (point(h, inset), point(h, whole.height - inset)),
        };
        self.along(vec![a, b], None)
    }

    /// The bar's ground, filled from its start.
    pub fn ground(self, side: bool, whole: Size<Pixels>, radius: f32) -> impl IntoElement {
        let share = if self.mark { 1.0 } else { self.share };
        div()
            .absolute()
            .top_0()
            .left_0()
            .rounded(px(radius))
            .bg(self.ink.opacity(if self.mark { 0.10 } else { 0.22 } * self.alpha))
            .map(|el| {
                if side {
                    el.w_full().h((whole.height * share).round())
                } else {
                    el.h_full().w((whole.width * share).round())
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, px};

    use super::{length, part};

    #[test]
    fn a_part_of_a_way_ends_where_its_length_does() {
        let way = [point(px(0.0), px(0.0)), point(px(10.0), px(0.0)), point(px(10.0), px(10.0))];
        assert_eq!(length(&way), 20.0);
        let half = part(&way, 15.0);
        assert_eq!(half.last(), Some(&point(px(10.0), px(5.0))));
        assert_eq!(length(&half), 15.0);
        assert_eq!(part(&way, 20.0).len(), 3);
    }
}
