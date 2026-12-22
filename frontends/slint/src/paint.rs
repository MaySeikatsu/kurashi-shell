//! Shapes drawn by hand: charts, rings, frames, patterns. A canvas says what it draws; it is turned into pixels only when
//! that, or its size, is another than before.

use tiny_skia::{FillRule, LineCap, LineJoin, Mask, Paint, PathBuilder, Pixmap, Stroke, Transform};

use crate::{
    pictures::{self, Source},
    el::ObjectFit,
    units::{Bounds, Fill, Ink, Pixels, Point, point, px},
};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    Move(f32, f32),
    Line(f32, f32),
    Quad(f32, f32, f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

/// An outline, to be filled or drawn as a line.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Path {
    steps: Vec<Step>,
    width: Option<f32>,
}

impl Path {
    pub fn fill() -> Self {
        Self::default()
    }
    pub fn stroke(width: Pixels) -> Self {
        Path { steps: Vec::new(), width: Some(width.0) }
    }
    pub fn move_to(&mut self, p: Point<Pixels>) {
        self.steps.push(Step::Move(p.x.0, p.y.0));
    }
    pub fn line_to(&mut self, p: Point<Pixels>) {
        self.steps.push(Step::Line(p.x.0, p.y.0));
    }
    pub fn curve_to(&mut self, to: Point<Pixels>, by: Point<Pixels>) {
        self.steps.push(Step::Quad(by.x.0, by.y.0, to.x.0, to.y.0));
    }
    pub fn cubic_bezier_to(&mut self, to: Point<Pixels>, a: Point<Pixels>, b: Point<Pixels>) {
        self.steps.push(Step::Cubic(a.x.0, a.y.0, b.x.0, b.y.0, to.x.0, to.y.0));
    }
    pub fn close(&mut self) {
        self.steps.push(Step::Close);
    }

    /// A rectangle with round corners: top left, top right, bottom right, bottom left.
    pub fn rounded(&mut self, b: Bounds<Pixels>, r: [f32; 4]) {
        const K: f32 = 0.552_284_8;
        let (l, t, rt, bt) = (b.left().0, b.top().0, b.right().0, b.bottom().0);
        let most = (rt - l).min(bt - t) / 2.0;
        let [a, c, d, e] = r.map(|r| r.min(most).max(0.0));
        let s = &mut self.steps;
        s.push(Step::Move(l + a, t));
        s.push(Step::Line(rt - c, t));
        s.push(Step::Cubic(rt - c + c * K, t, rt, t + c - c * K, rt, t + c));
        s.push(Step::Line(rt, bt - d));
        s.push(Step::Cubic(rt, bt - d + d * K, rt - d + d * K, bt, rt - d, bt));
        s.push(Step::Line(l + e, bt));
        s.push(Step::Cubic(l + e - e * K, bt, l, bt - e + e * K, l, bt - e));
        s.push(Step::Line(l, t + a));
        s.push(Step::Cubic(l, t + a - a * K, l + a - a * K, t, l + a, t));
        s.push(Step::Close);
    }

    /// Part of a circle, from the top clockwise, as shares of the whole.
    pub fn arc(&mut self, c: Point<Pixels>, r: f32, from: f32, to: f32) {
        let steps = ((to - from).abs() * 72.0).ceil().max(1.0) as i32;
        for i in 0..=steps {
            let a = (from + (to - from) * i as f32 / steps as f32 - 0.25) * std::f32::consts::TAU;
            let p = point(c.x + px(r * a.cos()), c.y + px(r * a.sin()));
            if i == 0 { self.move_to(p) } else { self.line_to(p) }
        }
    }
}

/// A rectangle and what fills it.
pub struct Quad {
    bounds: Bounds<Pixels>,
    fill: Fill,
    radius: f32,
}

pub fn fill(bounds: Bounds<Pixels>, fill: impl Into<Fill>) -> Quad {
    Quad { bounds, fill: fill.into(), radius: 0.0 }
}

impl Quad {
    pub fn corner_radii(mut self, r: Pixels) -> Self {
        self.radius = r.0;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Op {
    Path(Path, Fill),
    Picture(Source, Bounds<Pixels>, ObjectFit, f32),
    /// What follows is seen only inside this shape (or only outside it); None ends that.
    Within(Option<Path>),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Painter {
    ops: Vec<Op>,
}

impl Painter {
    pub fn paint_path(&mut self, path: Path, fill: impl Into<Fill>) {
        self.ops.push(Op::Path(path, fill.into()));
    }

    pub fn paint_quad(&mut self, quad: Quad) {
        let mut path = Path::fill();
        path.rounded(quad.bounds, [quad.radius; 4]);
        self.paint_path(path, quad.fill);
    }

    pub fn picture(&mut self, source: Source, b: Bounds<Pixels>, fit: ObjectFit, radius: f32) {
        self.ops.push(Op::Picture(source, b, fit, radius));
    }

    /// What `draw` draws is seen only inside these bounds.
    pub fn within(&mut self, bounds: Option<Bounds<Pixels>>, draw: impl FnOnce(&mut Self)) {
        let Some(bounds) = bounds else { return draw(self) };
        let mut path = Path::fill();
        path.rounded(bounds, [0.0; 4]);
        self.ops.push(Op::Within(Some(path)));
        draw(self);
        self.ops.push(Op::Within(None));
    }

    /// The pixels, `scale` of them to a pixel of the window.
    pub fn draw(&self, w: u32, h: u32, scale: f32) -> Option<Pixmap> {
        let mut map = Pixmap::new(w.max(1), h.max(1))?;
        let at = Transform::from_scale(scale, scale);
        let mut mask: Option<Mask> = None;
        for op in &self.ops {
            match op {
                Op::Path(path, fill) => {
                    let Some((shape, width)) = outline(path) else { continue };
                    let paint = ink(fill, &shape);
                    match width {
                        Some(width) => {
                            let stroke = Stroke {
                                width,
                                line_cap: LineCap::Round,
                                line_join: LineJoin::Round,
                                ..Default::default()
                            };
                            map.stroke_path(&shape, &paint, &stroke, at, mask.as_ref());
                        }
                        None => map.fill_path(&shape, &paint, FillRule::Winding, at, mask.as_ref()),
                    }
                }
                Op::Picture(source, b, fit, radius) => {
                    let (pw, ph) = ((b.size.width.0 * scale).round(), (b.size.height.0 * scale).round());
                    let Some(pic) = pictures::pixels(source, pw as u32, ph as u32, *fit, *radius * scale) else {
                        continue;
                    };
                    let Some(size) = tiny_skia::IntSize::from_wh(pic.width(), pic.height()) else { continue };
                    let Some(pic) = Pixmap::from_vec(pic.as_bytes().to_vec(), size) else { continue };
                    let (x, y) = ((b.left().0 * scale).round() as i32, (b.top().0 * scale).round() as i32);
                    map.draw_pixmap(x, y, pic.as_ref(), &Default::default(), Transform::identity(), mask.as_ref());
                }
                Op::Within(None) => mask = None,
                Op::Within(Some(path)) => {
                    let mut m = Mask::new(map.width(), map.height())?;
                    if let Some((shape, _)) = outline(path) {
                        m.fill_path(&shape, FillRule::Winding, true, at);
                    }
                    mask = Some(m);
                }
            }
        }
        Some(map)
    }
}

fn outline(path: &Path) -> Option<(tiny_skia::Path, Option<f32>)> {
    let mut b = PathBuilder::new();
    for step in &path.steps {
        match *step {
            Step::Move(x, y) => b.move_to(x, y),
            Step::Line(x, y) => b.line_to(x, y),
            Step::Quad(a, c, x, y) => b.quad_to(a, c, x, y),
            Step::Cubic(a, c, d, e, x, y) => b.cubic_to(a, c, d, e, x, y),
            Step::Close => b.close(),
        }
    }
    Some((b.finish()?, path.width))
}

fn ink(fill: &Fill, shape: &tiny_skia::Path) -> Paint<'static> {
    let mut paint = Paint { anti_alias: true, ..Default::default() };
    match fill {
        Fill::Solid(c) => paint.set_color(c.skia()),
        Fill::Linear(angle, stops) => {
            let b = shape.bounds();
            let (cx, cy) = ((b.left() + b.right()) / 2.0, (b.top() + b.bottom()) / 2.0);
            let a = angle.to_radians();
            let half = (b.width() * a.sin().abs() + b.height() * a.cos().abs()) / 2.0;
            let (dx, dy) = (a.sin() * half, -a.cos() * half);
            let stops: Vec<_> =
                stops.iter().map(|(c, at): &(Ink, f32)| tiny_skia::GradientStop::new(*at, c.skia())).collect();
            let shader = tiny_skia::LinearGradient::new(
                tiny_skia::Point::from_xy(cx - dx, cy - dy),
                tiny_skia::Point::from_xy(cx + dx, cy + dy),
                stops,
                tiny_skia::SpreadMode::Pad,
                Transform::identity(),
            );
            if let Some(shader) = shader {
                paint.shader = shader;
            }
        }
    }
    paint
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::{black, size};

    #[test]
    fn a_shape_fills_its_pixels_and_only_inside_its_bounds() {
        let square = |at: f32, side: f32| Bounds::new(point(px(at), px(at)), size(px(side), px(side)));
        let mut p = Painter::default();
        p.within(Some(square(0.0, 5.0)), |p| p.paint_quad(fill(square(0.0, 10.0), black())));
        let map = p.draw(20, 20, 2.0).unwrap();
        assert_eq!(map.pixel(1, 1).unwrap().alpha(), 255);
        assert_eq!(map.pixel(15, 15).unwrap().alpha(), 0);
    }
}
