//! A font out of the user's own letters (docs/ux/handwriting.md of the main shell): each letter comes up in turn, is drawn
//! in a box and kept by the daemon, which makes the font.

use std::{cell::Cell, collections::HashMap, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, Entity, FocusHandle, Hsla, InteractiveElement, IntoElement, MouseButton,
    ParentElement, PathBuilder, Pixels, SharedString, StatefulInteractiveElement, Styled, canvas, div, fill, point,
    prelude::FluentBuilder, px, size,
};
use kurashi_client::{Look as _, Value, json};

use super::{BASE, Do, Glance, Native, button, field, go, note, open, own, put, state};
use crate::{
    kit, local, store,
    ui::{Ui, placed, refusal},
};

pub const MOD: Native = Native { id: "handwriting", width: 940.0, glance, panel: Some(panel), ..BASE };

/// In the font's units: right of the box's left edge, up from the line.
type Stroke = Vec<(f32, f32)>;

const BOX: f32 = 430.0;

fn k(part: &str) -> String {
    format!("mod-handwriting.{part}")
}

fn glance(ui: &mut Ui) -> Option<Glance> {
    let mut g = Glance::new("draw", "", open("handwriting"), ui);
    g.a11y = super::name("handwriting", ui);
    Some(g)
}

#[derive(Default)]
struct Desk {
    font: String,
    version: i64,
    index: usize,
    glyphs: HashMap<String, Vec<Stroke>>,
    strokes: Vec<Stroke>,
    drawing: bool,
    said: SharedString,
    made: Vec<String>,
    focus: Option<FocusHandle>,
}

impl Desk {
    fn go(&mut self, chars: &[char], i: usize) {
        self.index = i;
        self.strokes =
            chars.get(i).and_then(|c| self.glyphs.get(&slot(self.version, *c))).cloned().unwrap_or_default();
    }

    /// The next letter that is not drawn yet, else the one after this.
    fn next(&mut self, chars: &[char], from: usize) {
        let n = chars.len().max(1);
        let free =
            (0..n).map(|k| (from + k) % n).find(|i| !self.glyphs.contains_key(&slot(self.version, chars[*i])));
        self.go(chars, free.unwrap_or(from % n));
    }
}

fn slot(version: i64, c: char) -> String {
    format!("{version}:{c}")
}

fn read(v: &Value) -> Vec<Stroke> {
    let of = |p: &Value, i: usize| p.get(i).and_then(Value::as_f64).unwrap_or(0.0) as f32;
    v.as_array()
        .into_iter()
        .flatten()
        .map(|s| s.as_array().into_iter().flatten().map(|p| (of(p, 0), of(p, 1))).collect())
        .collect()
}

fn written(strokes: &[Stroke]) -> Value {
    json!(
        strokes
            .iter()
            .map(|s| s.iter().map(|p| json!([p.0 as i64, p.1 as i64])).collect())
            .collect::<Vec<Vec<Value>>>()
    )
}

/// Paints strokes with a round pen. `unit`: pixels to a font unit.
fn ink(strokes: Vec<Stroke>, pen: f32, unit: f32, ascent: f32, centred: bool, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let mut shift = px(0.0);
            if centred {
                let xs = || strokes.iter().flatten().map(|p| p.0);
                let (low, high) = (xs().fold(f32::MAX, f32::min), xs().fold(f32::MIN, f32::max));
                shift = b.size.width / 2.0 - px((low + high) / 2.0 * unit);
            }
            let at = |p: &(f32, f32)| b.origin + point(shift + px(p.0 * unit), px((ascent - p.1) * unit));
            let r = px((pen * unit / 2.0).max(0.5));
            for s in &strokes {
                let ends = [s.first(), s.last()];
                for p in ends.into_iter().flatten() {
                    window.paint_quad(
                        fill(Bounds::centered_at(at(p), size(r * 2.0, r * 2.0)), color).corner_radii(r),
                    );
                }
                if s.len() < 2 {
                    continue;
                }
                let mut path = PathBuilder::stroke(r * 2.0);
                path.move_to(at(&s[0]));
                for i in 1..s.len() - 1 {
                    let (q, n) = (at(&s[i]), at(&s[i + 1]));
                    path.curve_to(point((q.x + n.x) / 2.0, (q.y + n.y) / 2.0), q);
                }
                path.line_to(at(&s[s.len() - 1]));
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

fn fail(at: &gpui::WeakEntity<Desk>, f: &kurashi_client::client::Failure, cx: &mut App) {
    let text = refusal(f, "handwriting.error.no_font", cx);
    let _ = at.update(cx, |d, cx| {
        d.said = text;
        cx.notify();
    });
}

/// An action whose answer changes the desk.
fn told(
    at: &Entity<Desk>,
    action: &'static str,
    args: Value,
    then: impl Fn(&mut Desk, &Value, &mut App) + 'static,
) -> Do {
    let (at, then) = (at.downgrade(), Rc::new(then));
    Rc::new(move |cx| {
        let (at, then) = (at.clone(), then.clone());
        store::act_then(
            action,
            args.clone(),
            move |reply, cx| match reply {
                Err(f) => fail(&at, &f, cx),
                Ok(v) => {
                    let data = v.get("data").cloned().unwrap_or(v);
                    let _ = at.update(cx, |d, cx| {
                        d.said = "".into();
                        then(d, &data, cx);
                        cx.notify();
                    });
                }
            },
            cx,
        );
    })
}

fn enter(at: &Entity<Desk>, id: String, chars: Rc<Vec<char>>) -> Do {
    told(at, "handwriting.font.get", json!({ "id": id }), move |d, v, _| {
        d.glyphs = v
            .get("glyphs")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .map(|(k, v)| (k.clone(), read(v)))
            .collect();
        d.font = id.clone();
        d.version = 1;
        d.made.clear();
        d.next(&chars, 0);
    })
}

fn panel(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("handwriting", ui);
    let at = state::<Desk>("handwriting", ui);
    let chars: Rc<Vec<char>> = Rc::new(d.text("charset").chars().collect());
    let (font, said) = {
        let p = at.read(ui.cx);
        (p.font.clone(), p.said.clone())
    };
    let mut el = kit::col().w_full().gap(px(l.md));
    let known = d.list("fonts").iter().find(|f| f.text("id") == font && !font.is_empty()).cloned();
    el = match known {
        Some(font) => el.child(draw(&d, &font, &at, chars, ui)),
        None => {
            let name = super::name("handwriting", ui);
            el.child(kit::text(name, l.title, l.fg).font_weight(l.bold())).child(fonts(&d, &at, chars, ui))
        }
    };
    el.when(!said.is_empty(), |el| el.child(kit::para(said, l.label, l.fg, 3))).into_any_element()
}

fn fonts(d: &Value, at: &Entity<Desk>, chars: Rc<Vec<char>>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let text = ui.tr(&k("intro"));
    let (this, letters) = (at.clone(), chars.clone());
    let input = field(
        "handwriting-name",
        &k("name_hint"),
        move |name, cx| {
            let (to, letters) = (this.clone(), letters.clone());
            told(&this, "handwriting.font.create", json!({ "name": name }), move |_, v, cx| {
                let next = enter(&to, v.text("id").to_owned(), letters.clone());
                cx.defer(move |cx| next(cx));
            })(cx)
        },
        ui,
    );
    let send = input.clone();
    let make: Do = Rc::new(move |cx| {
        let (on, text) = send.read_with(cx, |f, _| (f.on.clone(), f.text().to_owned()));
        if let Some(on) = on {
            on(&text, true, cx);
        }
    });
    let mut el = kit::col().w_full().gap(px(l.sm)).child(note(text, ui)).child(
        kit::row().gap(px(l.sm)).child(div().w(px(320.0)).child(input)).child(button(
            "handwriting-create",
            "add",
            &k("create"),
            true,
            make,
            ui,
        )),
    );
    for f in d.list("fonts") {
        let id = f.text("id").to_owned();
        let done = f.list("done").iter().filter_map(Value::as_i64).max().unwrap_or(0);
        let line = ui.trf(
            &k("progress"),
            &[
                ("done", &done.to_string()),
                ("all", &chars.len().to_string()),
                ("versions", &f.int("versions").to_string()),
            ],
        );
        let part = |of: &str| SharedString::from(format!("{of}-{id}"));
        el = el.child(
            kit::row()
                .w_full()
                .gap(px(l.sm))
                .child(
                    kit::col()
                        .flex_1()
                        .min_w_0()
                        .child(kit::text(f.text("name").to_owned(), l.body, l.fg).font_weight(l.medium()))
                        .child(kit::text(line, l.caption, l.dim)),
                )
                .child(button(part("open"), "", &k("open"), false, enter(at, id.clone(), chars.clone()), ui))
                .child(button(
                    part("drop"),
                    "",
                    &k("delete"),
                    false,
                    go("handwriting", "handwriting.font.delete", json!({ "id": id })),
                    ui,
                )),
        );
    }
    el.into_any_element()
}

/// Keeps what is drawn and brings the next letter up.
fn save(at: &Entity<Desk>, chars: Rc<Vec<char>>, onward: bool) -> Do {
    let at = at.clone();
    Rc::new(move |cx| {
        let (id, version, index, strokes) =
            at.read_with(cx, |d, _| (d.font.clone(), d.version, d.index, d.strokes.clone()));
        let Some(c) = chars.get(index).copied() else { return };
        let letters = chars.clone();
        if strokes.is_empty() {
            return put(&at, move |d: &mut Desk| d.next(&letters, index + 1))(cx);
        }
        let args = json!({ "id": id, "version": version, "char": c.to_string(), "strokes": written(&strokes) });
        told(&at, "handwriting.glyph.save", args, move |d, _, _| {
            d.glyphs.insert(slot(version, c), strokes.clone());
            if onward {
                d.next(&letters, index + 1);
            }
        })(cx);
    })
}

fn draw(d: &Value, font: &Value, at: &Entity<Desk>, chars: Rc<Vec<char>>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let id = font.text("id").to_owned();
    if at.read(ui.cx).focus.is_none() {
        let focus = ui.cx.focus_handle();
        ui.window.focus(&focus, ui.cx);
        at.update(ui.cx, |d, _| d.focus = Some(focus));
    }
    let (version, index, strokes, made, focus) = {
        let p = at.read(ui.cx);
        (p.version, p.index, p.strokes.clone(), p.made.clone(), p.focus.clone())
    };
    let pen = font.maybe("pen").unwrap_or(56.0) as f32;
    let letter = chars.get(index).copied().unwrap_or(' ');
    let (ascent, descent) =
        (d.maybe("lines.ascent").unwrap_or(1000.0) as f32, d.maybe("lines.descent").unwrap_or(-300.0) as f32);
    let unit = BOX / (ascent - descent);
    let onward = d.at("options.next_letter").and_then(Value::as_bool) != Some(false);
    let keep = save(at, chars.clone(), onward);

    let mut row = kit::row()
        .w_full()
        .flex_wrap()
        .gap(px(l.xs))
        .child(kit::text(font.text("name").to_owned(), l.title, l.fg).font_weight(l.bold()));
    let word = ui.tr(&k("version"));
    row = row.child(div().w(px(l.md))).child(kit::text(word, l.label, l.dim));
    let versions = font.int("versions");
    for v in 1..=versions {
        let letters = chars.clone();
        let on = put(at, move |d: &mut Desk| {
            d.version = v;
            d.next(&letters, 0);
        });
        row = row.child(
            kit::chip(("version", v as usize), v.to_string(), v == version, l).on_click(move |_, _, cx| on(cx)),
        );
    }
    if versions < 8 {
        let letters = chars.clone();
        let more =
            told(at, "handwriting.font.versions", json!({ "id": id, "count": versions + 1 }), move |d, _, _| {
                d.version = versions + 1;
                d.next(&letters, 0);
            });
        row = row.child(kit::chip("version-more", "+", false, l).on_click(move |_, _, cx| more(cx)));
    }
    let word = ui.tr(&k("pen"));
    row = row.child(div().w(px(l.md))).child(kit::text(word, l.label, l.dim));
    for size in [32, 56, 84] {
        let label = ui.tr(&k(&format!("pen.{size}")));
        let on = go("handwriting", "handwriting.font.pen", json!({ "id": id, "pen": size }));
        row = row.child(
            kit::chip(("pen", size as usize), label, pen.round() as i32 == size, l)
                .on_click(move |_, _, cx| on(cx)),
        );
    }

    // The box the letter is drawn in, with the letter's own shadow and the lines it stands on.
    let bounds: Rc<Cell<Bounds<Pixels>>> = ui
        .window
        .use_keyed_state("handwriting-box", ui.cx, |_, _| Rc::<Cell<Bounds<Pixels>>>::default())
        .read(ui.cx)
        .clone();
    let spot = {
        let bounds = bounds.clone();
        move |p: gpui::Point<Pixels>| {
            let q = p - bounds.get().origin;
            ((f32::from(q.x) / unit).round(), (ascent - f32::from(q.y) / unit).round())
        }
    };
    let (down, moved, up, away) = (at.clone(), at.clone(), at.clone(), at.clone());
    let first = spot.clone();
    let mut paper = div()
        .id("handwriting-paper")
        .relative()
        .size(px(BOX))
        .flex_none()
        .rounded(px(l.r_sm))
        .bg(l.high)
        .border_1()
        .border_color(l.line)
        .overflow_hidden()
        .cursor_crosshair()
        .child(placed(bounds));
    if d.at("options.shadow").and_then(Value::as_bool) != Some(false) {
        // (most faces reach about 0.72 of their size with a capital)
        let tall = d.maybe("lines.cap").unwrap_or(720.0) as f32 * unit / 0.72;
        paper = paper.child(
            div()
                .absolute()
                .left_0()
                .w_full()
                .top(px(ascent * unit - tall * 1.25 * 0.79))
                .flex()
                .justify_center()
                .text_size(px(tall))
                .line_height(px(tall * 1.25))
                .text_color(l.fg.opacity(0.16))
                .child(letter.to_string()),
        );
    }
    if d.at("options.guides").and_then(Value::as_bool) != Some(false) {
        for (name, y) in [
            ("cap", d.maybe("lines.cap").unwrap_or(720.0) as f32),
            ("x", d.maybe("lines.x").unwrap_or(480.0) as f32),
            ("base", 0.0),
            ("tail", descent + 60.0),
        ] {
            let base = name == "base";
            let label = ui.tr(&k(&format!("line.{name}")));
            let top = (ascent - y) * unit;
            paper = paper
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .w_full()
                        .top(px(top))
                        .h(px(if base { 2.0 } else { 1.0 }))
                        .bg(l.accent.opacity(if base { 0.55 } else { 0.28 })),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(6.0))
                        .top(px(top - l.caption * 1.4))
                        .child(kit::text(label, l.caption, l.accent)),
                );
        }
    }
    let due = ui.trf(&k("letter_due"), &[("letter", &letter.to_string())]);
    let paper = paper
        .role(gpui::Role::Canvas)
        .aria_label(due.clone())
        .child(ink(strokes, pen, unit, ascent, false, l.fg))
        .on_mouse_down(MouseButton::Left, move |e, _, cx| {
            let p = first(e.position);
            put(&down, move |d: &mut Desk| {
                d.strokes.push(vec![p]);
                d.drawing = true;
            })(cx);
            cx.stop_propagation();
        })
        .on_mouse_move(move |e, _, cx| {
            if !moved.read(cx).drawing {
                return;
            }
            let p = spot(e.position);
            moved.update(cx, |d, cx| {
                let Some(last) = d.strokes.last_mut() else { return };
                // (under a few font units is under a pixel)
                if last.last().is_none_or(|q| (q.0 - p.0).abs() + (q.1 - p.1).abs() >= 4.0) {
                    last.push(p);
                    cx.notify();
                }
            });
        })
        .on_mouse_up(MouseButton::Left, move |_, _, cx| put(&up, |d: &mut Desk| d.drawing = false)(cx))
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| put(&away, |d: &mut Desk| d.drawing = false)(cx));
    let keys = kit::row()
        .gap(px(l.sm))
        .child(button("handwriting-cancel", "", &k("cancel"), false, put(at, |d: &mut Desk| d.font.clear()), ui))
        .child(button("handwriting-retry", "", &k("retry"), false, put(at, |d: &mut Desk| d.strokes.clear()), ui))
        .child(button("handwriting-save", "", &k("save_next"), true, keep.clone(), ui));
    let left = kit::col().flex_none().gap(px(l.sm)).child(kit::text(due, l.label, l.dim)).child(paper).child(keys);

    // Every letter of the set, small.
    let drawn = |c: &char, ui: &Ui| at.read(ui.cx).glyphs.get(&slot(version, *c)).cloned();
    let done = chars.iter().filter(|c| drawn(c, ui).is_some()).count();
    let line = ui.trf(&k("overview"), &[("done", &done.to_string()), ("all", &chars.len().to_string())]);
    let cell = 44.0;
    let mut grid = kit::row().w_full().flex_wrap().gap(px(3.0));
    for (i, c) in chars.iter().enumerate() {
        let letters = chars.clone();
        let on = put(at, move |d: &mut Desk| d.go(&letters, i));
        let have = drawn(c, ui);
        grid = grid.child(
            kit::press(("letter", i), l.low, l.high, l.high, l)
                .role(gpui::Role::ListItem)
                .aria_label(SharedString::from(c.to_string()))
                .aria_selected(i == index)
                .relative()
                .justify_center()
                .w(px(cell * 0.86))
                .h(px(cell))
                .rounded(px(4.0))
                .border_1()
                .border_color(if i == index { l.accent } else { l.line.opacity(0.5) })
                .map(|el| match have {
                    Some(s) => el.child(ink(s, pen, cell / (ascent - descent), ascent, true, l.fg)),
                    None => el.child(kit::text(c.to_string(), l.body, l.fg.opacity(0.35))),
                })
                .on_click(move |_, _, cx| on(cx)),
        );
    }
    let mut foot = kit::row().gap(px(l.sm));
    if done > 0 {
        let make = told(at, "handwriting.font.make", json!({ "id": id }), |d, v, cx| {
            d.made = v.list("families").iter().filter_map(Value::as_str).map(str::to_owned).collect();
            let names = d.made.join(", ");
            d.said = store::trf("mod-handwriting.made", &[("names", &names)], cx);
        });
        foot = foot.child(button("handwriting-make", "", &k("make"), done == chars.len(), make, ui));
    }
    if !made.is_empty() {
        // One face is the font; more of them are a mix that varies the letters.
        let ops = if made.len() > 1 {
            json!([
                { "set": "theme.typography.mix.preset", "value": "custom" },
                { "set": "theme.typography.mix.count", "value": made.len().min(8) },
                { "set": "theme.typography.mix.fonts", "value": made },
            ])
        } else {
            json!([{ "set": "theme.typography.family", "value": [made[0], "sans-serif"] }])
        };
        let on: Do =
            Rc::new(move |cx| local::apply(ops.clone(), "mod:handwriting", "mod-handwriting.use_refused", cx));
        foot = foot.child(button("handwriting-use", "check", &k("use"), true, on, ui));
    }
    let right = kit::col()
        .flex_1()
        .min_w_0()
        .gap(px(l.sm))
        .child(kit::para(line, l.label, l.dim, 3))
        .child(grid)
        .child(foot);
    let (undo, clear) = (at.clone(), at.clone());
    kit::col()
        .id("handwriting-desk")
        .w_full()
        .gap(px(l.md))
        .when_some(focus, |el, focus| el.track_focus(&focus))
        .on_key_down(move |e, _, cx| {
            let ctrl = e.keystroke.modifiers.control;
            match e.keystroke.key.as_str() {
                "return" | "enter" => keep(cx),
                "z" if ctrl => put(&undo, |d: &mut Desk| {
                    d.strokes.pop();
                })(cx),
                "r" if !ctrl => put(&clear, |d: &mut Desk| d.strokes.clear())(cx),
                _ => {}
            }
        })
        .child(row)
        .child(kit::row().w_full().items_start().gap(px(l.lg)).child(left).child(right))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Desk, read, slot, written};

    #[test]
    fn letters_come_up_in_turn_and_strokes_keep_their_shape() {
        let chars = ['a', 'b', 'c'];
        let mut d = Desk { version: 1, ..Default::default() };
        d.glyphs.insert(slot(1, 'b'), vec![vec![(1.0, 2.0)]]);
        d.next(&chars, 1);
        assert_eq!((d.index, d.strokes.len()), (2, 0));
        d.go(&chars, 1);
        assert_eq!(written(&d.strokes).to_string(), "[[[1,2]]]");
        assert_eq!(read(&written(&d.strokes)), d.strokes);
    }
}
