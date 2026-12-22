//! The showcase Suminagashi (showcase/README.md): bars, cards, toasts and the lock are sheets of wet paper, and ink moves on
//! them until they have dried (`el::ink`). `KURASHI_SHOWCASE` turns it on; without it nothing here is called. The colours are
//! the theme's: any look gets ink of its own.

use std::{hash::Hash, sync::OnceLock};

use el::{
    AnyElement, Bounds, Hsla, IntoElement, Pixels, Point, Size, Styled, canvas,
    ink::{Drop, Sheet, Wash},
    point, px,
};

use crate::{look::Look, motion};

pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("KURASHI_SHOWCASE").is_some_and(|dir| !dir.is_empty()))
}

/// Whether the motion profile only fades: a sheet is dry when it comes.
pub fn still(l: &Look) -> bool {
    l.fades("panel", true)
}

/// How far what cannot be used now is faded: on paper it stays readable (3:1 for the quiet text too).
pub fn faded(by: f32) -> f32 {
    if on() { by.max(0.7) } else { by }
}

/// The sheet of one surface: a new one for each thing the surface shows.
#[derive(Default)]
pub struct Ink {
    sheet: Option<(u64, Sheet)>,
}

impl Ink {
    /// The sheet for `of`; when it is new, `drops` fall on it, or fell long ago.
    pub fn sheet(
        &mut self,
        of: impl Hash,
        size: Size<Pixels>,
        cell: f32,
        dry: bool,
        drops: impl FnOnce() -> Vec<Drop>,
    ) -> Sheet {
        let key = motion::key(of);
        if let Some((was, sheet)) = &self.sheet
            && *was == key
        {
            return sheet.clone();
        }
        let sheet = Sheet::new(size, cell, (key % 1000) as f32 / 1000.0);
        fall(&sheet, drops(), dry);
        self.sheet = Some((key, sheet.clone()));
        sheet
    }

    pub fn clear(&mut self) {
        self.sheet = None;
    }
}

pub fn fall(sheet: &Sheet, drops: Vec<Drop>, dry: bool) {
    drops.into_iter().for_each(|drop| sheet.drop(drop));
    if dry {
        sheet.settle();
    }
}

/// A drop at `from` on a sheet that lies at `at`; what falls beside the sheet falls on its nearest edge.
pub fn drop(from: Point<Pixels>, at: Bounds<Pixels>, reach: f32) -> Drop {
    let part = |v: Pixels, start: Pixels, len: Pixels| ((v - start) / len.max(px(1.0))).clamp(0.0, 1.0);
    let place = point(part(from.x, at.left(), at.size.width), part(from.y, at.top(), at.size.height));
    Drop { at: place, reach, rings: (reach / 28.0).clamp(3.0, 18.0), accent: 1.0, alarm: 0.0, after: 0.0 }
}

/// What falls on a card that opens: a drop where it was pressed, and a smaller one across from it.
pub fn card(from: Point<Pixels>, at: Bounds<Pixels>) -> Vec<Drop> {
    let long = f32::from(at.size.width).hypot(f32::from(at.size.height));
    let first = drop(from, at, long * 0.5);
    let across = point(1.0 - first.at.x * 0.7 - 0.12, 0.86 - first.at.y * 0.7);
    let second = Drop { at: across, after: 0.28, ..drop(from, at, long * 0.24) };
    vec![first, second]
}

/// How a sheet looks whose ground is `paper`.
pub fn wash(paper: Hsla, radius: f32, l: &Look) -> Wash {
    let paper = Hsla { a: 1.0, ..paper };
    Wash {
        paper,
        ink: l.fg,
        accent: l.accent,
        alarm: l.error,
        calm: 0.1,
        strong: 0.62,
        radius,
        line: 0.5,
        front: None,
    }
}

/// The sheet as the lowest child of the box it fills.
pub fn ground(sheet: Sheet, wash: Wash) -> AnyElement {
    canvas(|_, _, _| (), move |b, _, window, _| window.paint_ink(&sheet, b, wash))
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
}

/// The ink's front on a card that opens (`p` from 0 to 1): from where the drop fell to the farthest corner.
pub fn front(from: Point<Pixels>, card: Bounds<Pixels>, p: f32, l: &Look) -> Option<(Point<Pixels>, f32, f32)> {
    if p >= 0.999 || still(l) {
        return None;
    }
    let at = from - card.origin;
    let (w, h) = (card.size.width, card.size.height);
    let far = [(px(0.0), px(0.0)), (w, px(0.0)), (px(0.0), h), (w, h)]
        .map(|(x, y)| f32::from(at.x - x).hypot(f32::from(at.y - y)))
        .into_iter()
        .fold(0.0, f32::max);
    Some((at, (far + 60.0) * p.max(0.0), 90.0 * (1.0 - p).clamp(0.0, 1.0).sqrt()))
}
