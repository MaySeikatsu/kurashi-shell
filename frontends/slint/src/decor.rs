//! What a look draws on a surface beside its colour: the outline, the bevel, a gloss, bands of its own colours, lines over
//! it. Every one is a token with a number or a colour; the look's name is never read (rule 4).

use crate::el::{
    AnyElement, Bounds, Div, Fill, Ink, IntoElement, Pixels, canvas, div, fill, linear_color_stop, linear_gradient,
    point, px, size, white,
};

use crate::look::{Look, ink};

/// The ground of a surface: its colour, or the look's own fill for that part.
pub fn ground(slot: &str, plain: Ink, see: bool, l: &Look) -> Fill {
    let bands = l.t.colors(&format!("decor.{slot}.fill"));
    match (bands.first(), bands.last()) {
        (Some(first), Some(last)) if bands.len() > 1 => {
            let alpha = if see { l.alpha } else { 1.0 };
            linear_gradient(
                180.0,
                linear_color_stop(ink(*first).opacity(alpha), 0.0),
                linear_color_stop(ink(*last).opacity(alpha), 1.0),
            )
        }
        (Some(only), _) => ink(*only).opacity(if see { l.alpha } else { 1.0 }).into(),
        _ => plain.into(),
    }
}

/// The line round a surface: the look's outline, else a hairline.
pub fn line(l: &Look) -> (f32, Ink) {
    let width = l.t.num("chrome.outline", 0.0);
    if width > 0.0 {
        let alpha = l.t.num("chrome.outline_alpha", 1.0);
        return (width, l.c("chrome.outline_color", l.line).opacity(if alpha > 0.0 { alpha } else { 1.0 }));
    }
    (1.0, l.c("popup.border", l.line).opacity(0.8))
}

/// Ground, line and shadow of a card-like surface.
pub fn surface(el: Div, slot: &str, plain: Ink, see: bool, radius: f32, l: &Look) -> Div {
    let (width, ink) = line(l);
    el.bg(ground(slot, plain, see, l))
        .rounded(px(radius))
        .border(px(width))
        .border_color(ink)
        // (a shadow is filled under the whole shape, so it would darken what a see-through one lets through)
        .when(!see, |el| el.shadow(l.shadow()))
}

fn bevel(bounds: Bounds<Pixels>, inset: f32, w: f32, light: Ink, dark: Ink, window: &mut crate::el::Painter) {
    let b = Bounds::from_corners(
        bounds.origin + point(px(inset), px(inset)),
        bounds.bottom_right() - point(px(inset), px(inset)),
    );
    let (bw, bh, w) = (b.size.width, b.size.height, px(w));
    let mut quad = |at, size, color: Ink| window.paint_quad(fill(Bounds::new(at, size), color));
    quad(b.origin, size(bw, w), light);
    quad(b.origin, size(w, bh), light);
    quad(point(b.left(), b.bottom() - w), size(bw, w), dark);
    quad(point(b.right() - w, b.top()), size(w, bh), dark);
}

/// What lies over a surface and under its content. Nothing for a look that asks for nothing.
pub fn over(slot: &str, radius: f32, pressed: bool, l: &Look) -> Vec<AnyElement> {
    let mut out = Vec::new();
    let layer = || div().absolute().top_0().left_0().size_full().rounded(px(radius)).overflow_hidden();
    if slot == "frame" && l.t.text("decor.frame", "") == "column" {
        // The head of a column: a thick rule, and a hairline under it.
        for (at, h) in [(0.0, 3.0), (5.0, 1.0)] {
            let rule = div().absolute().top(px(at)).left_0().w_full().h(px(h)).bg(l.c("decor.border.color", l.fg));
            out.push(rule.into_any_element());
        }
    }
    if slot == "button" && l.t.text("decor.frame", "") == "column" {
        // What can be pressed stands in a box of its own, as a small advertisement does.
        out.push(layer().border(px(1.0)).border_color(l.c("decor.border.color", l.fg)).into_any_element());
    }
    let gloss = l.t.num(&format!("decor.{slot}.gloss"), 0.0);
    if gloss > 0.0 {
        out.push(
            layer()
                .child(div().absolute().top_0().left_0().w_full().h(crate::el::relative(0.5)).bg(linear_gradient(
                    180.0,
                    linear_color_stop(white().opacity(0.55 * gloss), 0.0),
                    linear_color_stop(white().opacity(0.12 * gloss), 1.0),
                )))
                .into_any_element(),
        );
    }
    let (kind, strength) = (l.t.text("decor.pattern.kind", "none"), l.t.num("decor.pattern.strength", 0.0));
    if kind != "none" && !kind.is_empty() && strength > 0.0 && slot != "button" {
        let period = l.t.num("decor.pattern.period", 4.0).max(2.0);
        let ink = l.c("decor.pattern.color", crate::el::black()).opacity(strength);
        out.push(
            layer()
                .child(
                    canvas(move |b, window| {
                        let rows = (f32::from(b.size.height) / period) as i32;
                        for i in 0..=rows {
                            let at = point(b.left(), b.top() + px(i as f32 * period));
                            window.paint_quad(fill(Bounds::new(at, size(b.size.width, px(1.0))), ink));
                        }
                    })
                    .size_full(),
                )
                .into_any_element(),
        );
    }
    let w = l.t.num("bevel.width", 0.0);
    if w > 0.0 {
        let c = |token: &str, plain: u32| l.c(token, crate::el::rgb(plain));
        let (light, light2) = (c("bevel.light", 0xffffff), c("bevel.light2", 0xdfdfdf));
        let (dark, dark2) = (c("bevel.dark", 0x0a0a0a), c("bevel.dark2", 0x808080));
        out.push(
            layer()
                .child(
                    canvas(move |b, window| {
                        if pressed {
                            bevel(b, 0.0, w, dark, light, window);
                            bevel(b, w, w, dark2, light2, window);
                        } else {
                            bevel(b, 0.0, w, light, dark, window);
                            bevel(b, w, w, light2, dark2, window);
                        }
                    })
                    .size_full(),
                )
                .into_any_element(),
        );
    }
    // A second line inside the first: the ruled frame of the looks that have one.
    let inner = l.t.num("decor.border.line_width", 0.0);
    if inner > 0.0 && !l.t.text("decor.border.line", "").is_empty() && slot != "button" {
        let ink = l.c("decor.border.color", l.line);
        out.push(
            div()
                .absolute()
                .top(px(4.0))
                .left(px(4.0))
                .right(px(4.0))
                .bottom(px(4.0))
                .rounded(px((radius - 4.0).max(0.0)))
                .border(px(inner))
                .border_color(ink)
                .into_any_element(),
        );
    }
    out
}
