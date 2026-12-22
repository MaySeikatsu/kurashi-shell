//! What the compositor blurs behind a window (`ext-background-effect-v1`): the shell's windows are larger than what they draw
//! (a card on the stage, a bar beside its fillets), so the region follows the shapes. It goes with the commit that shows the
//! frame it was set in.

use crate::{
    el::{Bounds, Pixels, Window},
    platform,
};

type Rect = (i32, i32, i32, i32);

/// Whether what a surface lets through is blurred here. Without it a see-through surface would only be hard to read.
pub fn available() -> bool {
    platform::can_blur()
}

/// A window's blurred region.
#[derive(Default)]
pub struct Region(Vec<Rect>);

/// A rounded rectangle as rows: the corners a pixel at a time, the middle in one.
fn rows(bounds: &Bounds<Pixels>, radius: f32, out: &mut Vec<Rect>) {
    let (x, y) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    if w < 1.0 || h < 1.0 {
        return;
    }
    let r = radius.min(w / 2.0).min(h / 2.0).max(0.0).floor();
    for row in 0..r as i32 {
        let up = r - row as f32 - 0.5;
        let cut = (r - (r * r - up * up).max(0.0).sqrt()).ceil();
        let (left, width) = ((x + cut).ceil() as i32, (w - 2.0 * cut).floor() as i32);
        if width > 0 {
            out.push((left, y.ceil() as i32 + row, width, 1));
            out.push((left, (y + h).floor() as i32 - 1 - row, width, 1));
        }
    }
    let middle = (h - 2.0 * r).floor() as i32;
    if middle > 0 {
        out.push((x.ceil() as i32, (y + r).ceil() as i32, w.floor() as i32, middle));
    }
}

impl Region {
    pub fn set(&mut self, shapes: &[(Bounds<Pixels>, f32)], window: &Window) {
        let mut rects = Vec::new();
        for (bounds, radius) in shapes {
            rows(bounds, *radius, &mut rects);
        }
        if rects != self.0 {
            window.set_blur(rects.clone());
            self.0 = rects;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::el::{point, px, size};

    #[test]
    fn a_rounded_shape_is_covered_inside_its_corners() {
        let mut out = Vec::new();
        rows(&Bounds::new(point(px(10.0), px(20.0)), size(px(100.0), px(40.0))), 8.0, &mut out);
        let area: i32 = out.iter().map(|r| r.2 * r.3).sum();
        assert!(area < 4000 && area > 3900, "{area}");
        assert!(out.iter().all(|r| r.0 >= 10 && r.0 + r.2 <= 110 && r.1 >= 20 && r.1 + r.3 <= 60));
        out.clear();
        rows(&Bounds::new(point(px(0.0), px(0.0)), size(px(0.4), px(9.0))), 8.0, &mut out);
        assert!(out.is_empty());
    }
}
