//! The frame round the output (`runtime.layout.frame`) and the output's own round corners: strips that nothing can press.

use gpui::{
    Bounds, Context, Hsla, IntoElement, ParentElement, PathBuilder, Pixels, Point, Render, SharedString, Size,
    Styled, Window, black, canvas, div, fill,
    layer_shell::{KeyboardInteractivity, Layer},
    point, px, size,
};
use kurashi_client::{Edge, OutputLayout};

use crate::{
    ambient, bar,
    store::{self, Base},
    ui::Ui,
    windows::{self, Spec},
};

/// A bar that stands flush in the frame is the band of its edge, and draws it.
pub fn docked(out: &OutputLayout, edge: Edge) -> bool {
    out.bar(edge).is_some_and(|b| b.draw != "floating" && b.visibility != "hidden")
}

/// How far the hole in the frame stands off an edge.
fn side(out: &OutputLayout, edge: Edge) -> f32 {
    out.frame.band.of(edge) + if docked(out, edge) { out.bar(edge).map_or(0.0, |b| b.inset + b.size) } else { 0.0 }
}

/// What the frame leaves free, and the round of its corners.
pub fn hole(out: &OutputLayout, whole: Size<Pixels>) -> (Bounds<Pixels>, f32) {
    let side = |edge| px(side(out, edge));
    let foot = point(whole.width - side(Edge::Right), whole.height - side(Edge::Bottom));
    (Bounds::from_corners(point(side(Edge::Left), side(Edge::Top)), foot), out.frame.radius)
}

pub fn spec(edge: Edge, out: &OutputLayout) -> Option<Spec> {
    if !out.frame.on {
        return None;
    }
    let holder = out.edge(edge).filter(|e| e.holder == "frame" && e.reserve > 0.0);
    let mut margin = [0.0; 4];
    let (width, height) = if edge.is_side() {
        let band = out.frame.band.of(edge);
        if band <= 0.0 {
            return None;
        }
        // One that keeps a zone stands between the others' zones, one that does not on the bare output.
        let taken =
            |e: Edge| out.edge(e).filter(|e| holder.is_some() && e.holder != "none").map_or(0.0, |e| e.reserve);
        margin[0] = side(out, Edge::Top) - taken(Edge::Top);
        margin[2] = side(out, Edge::Bottom) - taken(Edge::Bottom);
        (band, 0.0)
    } else {
        (0.0, side(out, edge) + out.frame.radius)
    };
    Some(Spec {
        layer: Layer::Top,
        anchor: bar::anchor(edge),
        width,
        height,
        margin,
        zone: holder.map_or(-1.0, |e| e.reserve),
        keys: KeyboardInteractivity::None,
    })
}

pub struct Frame {
    edge: Edge,
    output: SharedString,
    base: Base,
}

impl Frame {
    pub fn new(edge: Edge, output: SharedString, window: &mut Window, _: &mut Context<Self>) -> Self {
        window.set_input_region(Some(&[]));
        Frame { edge, output, base: Base::default() }
    }
}

/// The piece between a corner and the arc that rounds it. `to`: the way from the corner into the output, ±1 each.
fn fillet(corner: Point<Pixels>, to: (f32, f32), r: f32, ink: Hsla, window: &mut Window) {
    let mut path = PathBuilder::fill();
    let (a, b) = (corner + point(px(r * to.0), px(0.0)), corner + point(px(0.0), px(r * to.1)));
    path.move_to(corner);
    path.line_to(a);
    // A quarter circle round the point r away on both axes, as a cubic.
    let k = r * (1.0 - 0.552_284_8);
    path.cubic_bezier_to(b, corner + point(px(k * to.0), px(0.0)), corner + point(px(0.0), px(k * to.1)));
    path.line_to(corner);
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, ink);
    }
}

/// The same piece as rows, for the blur behind it.
fn fillet_rows(corner: Point<Pixels>, to: (f32, f32), r: f32, out: &mut Vec<(Bounds<Pixels>, f32)>) {
    for i in 0..r as i32 {
        let y = i as f32 + 0.5;
        let w = (r - (r * r - (r - y) * (r - y)).max(0.0).sqrt()).floor();
        if w < 1.0 {
            continue;
        }
        let x = if to.0 > 0.0 { corner.x } else { corner.x - px(w) };
        let y = if to.1 > 0.0 { corner.y + px(i as f32) } else { corner.y - px(i as f32 + 1.0) };
        out.push((Bounds::new(point(x, y), size(px(w), px(1.0))), 0.0));
    }
}

impl Render for Frame {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.base.begin(cx);
        let l = &*look;
        let out = store::layout(cx).of(&self.output);
        let edge = self.edge;
        let whole = window.viewport_size();
        let output = self.output.clone();
        let view = cx.entity_id();
        let mut ui = Ui { l, m: &mut self.base.m, window, cx: &mut *cx, output: &output, tick: None };
        let (ground, see) = ui.ground("bar.bg", l.surface);
        let claim = ambient::claim(&mut ui).filter(|c| !c.fill);
        let tick = ui.tick;
        let line = if l.t.on("frame.outline") { l.t.num("chrome.outline", 0.0).max(1.0) } else { 0.0 };
        let ink = l.c("frame.outline_color", l.c("chrome.outline_color", l.outline));
        let (r, band) = (out.frame.radius, out.frame.band.of(edge));
        let (left, right) = (side(&out, Edge::Left), side(&out, Edge::Right));
        let deep = side(&out, edge);
        let foot = edge == Edge::Bottom;
        // The band itself, where no bar is it, and the corners of the hole.
        let strip = if edge.is_side() {
            Bounds::new(Point::default(), whole)
        } else {
            let y = if foot { whole.height - px(band) } else { px(0.0) };
            Bounds::new(point(px(0.0), y), size(whole.width, px(band)))
        };
        let y = if foot { whole.height - px(deep) } else { px(deep) };
        let down = if foot { -1.0 } else { 1.0 };
        let corners = [(point(px(left), y), (1.0, down)), (point(whole.width - px(right), y), (-1.0, down))];
        if see {
            let mut shapes = vec![(strip, 0.0)];
            if !edge.is_side() {
                for (at, to) in corners {
                    fillet_rows(at, to, r, &mut shapes);
                }
            }
            self.base.blur(&shapes, window);
        }
        if let Some(ms) = tick {
            self.base.tick(ms, view, cx);
        }
        self.base.end(window, cx);
        let ring = claim.zip(windows::output(&self.output, cx)).map(|(claim, screen)| {
            let screen = size(px(screen.width), px(screen.height));
            let (hole, radius) = hole(&out, screen);
            let origin = match edge {
                Edge::Top => Point::default(),
                Edge::Bottom => point(px(0.0), screen.height - whole.height),
                Edge::Left => point(px(0.0), hole.top()),
                Edge::Right => point(screen.width - whole.width, hole.top()),
            };
            // A bar in the band draws its own stretch, and so do the strips at the sides.
            let within = (!edge.is_side()).then(|| {
                let bar = px(if docked(&out, edge) { deep } else { 0.0 });
                let (a, b) = if foot { (px(0.0), whole.height - bar) } else { (bar, whole.height) };
                Bounds::from_corners(point(px(left), a), point(whole.width - px(right), b))
            });
            claim.ring(hole, radius, origin, screen, within)
        });
        div()
            .size_full()
            .relative()
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        if band > 0.0 {
                            window.paint_quad(fill(strip, ground));
                        }
                        if edge.is_side() {
                            if line > 0.0 {
                                let x = if edge == Edge::Left { whole.width - px(line) } else { px(0.0) };
                                let long = Bounds::new(point(x, px(r)), size(px(line), whole.height - px(2.0 * r)));
                                window.paint_quad(fill(long, ink));
                            }
                            return;
                        }
                        for (at, to) in corners {
                            fillet(at, to, r, ground, window);
                        }
                        if line > 0.0 {
                            let mut path = PathBuilder::stroke(px(line));
                            let [(a, _), (b, _)] = corners;
                            let (r, k) = (px(r), px(r * (1.0 - 0.552_284_8)));
                            let d = |v: Pixels| v * down;
                            path.move_to(a + point(px(0.0), d(r)));
                            path.cubic_bezier_to(
                                a + point(r, px(0.0)),
                                a + point(px(0.0), d(k)),
                                a + point(k, px(0.0)),
                            );
                            path.line_to(b - point(r, px(0.0)));
                            path.cubic_bezier_to(
                                b + point(px(0.0), d(r)),
                                b - point(k, px(0.0)),
                                b + point(px(0.0), d(k)),
                            );
                            if let Ok(path) = path.build() {
                                window.paint_path(path, ink);
                            }
                        }
                    },
                )
                .size_full(),
            )
            .children(ring)
    }
}

/// Black corners over everything: the output itself is round.
pub struct Corners {
    foot: bool,
    output: SharedString,
    base: Base,
}

impl Corners {
    pub fn new(foot: bool, output: SharedString, window: &mut Window, _: &mut Context<Self>) -> Self {
        window.set_input_region(Some(&[]));
        Corners { foot, output, base: Base::default() }
    }

    pub fn spec(foot: bool, radius: f32) -> Option<Spec> {
        (radius >= 1.0).then(|| Spec {
            layer: Layer::Overlay,
            anchor: bar::anchor(if foot { Edge::Bottom } else { Edge::Top }),
            width: 0.0,
            height: radius,
            margin: [0.0; 4],
            zone: -1.0,
            keys: KeyboardInteractivity::None,
        })
    }
}

impl Render for Corners {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.base.begin(cx);
        let r = store::layout(cx).of(&self.output).frame.screen_radius;
        let whole = window.viewport_size();
        self.base.end(window, cx);
        let (y, down) = if self.foot { (whole.height, -1.0) } else { (px(0.0), 1.0) };
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                fillet(point(px(0.0), y), (1.0, down), r, black(), window);
                fillet(point(whole.width, y), (-1.0, down), r, black(), window);
            },
        )
        .size_full()
    }
}
