//! The showcase's two places on the desktop, under every window: the head of the page, and the colophon at its foot, which
//! says what the last change cost once the pointer rests on it. Both are there only with the showcase on.

use crate::el::{Anchor, AnyElement, App, IntoElement, KeyboardInteractivity, Layer, SharedString, div, px};
use kurashi_client::{Look as _, Value};

use super::{BASE, Native, PLAIN, Surface};
use crate::{
    kit, showcase,
    ui::{Ui, setting_on},
    windows::{Output, Spec},
};

pub const MOD: Native = Native {
    id: "shinbun",
    surfaces: &[
        Surface {
            name: "kurashi-shinbun",
            doc: "svc.clock",
            through: true,
            wants: |_| showcase::on(),
            told: same,
            spec: head_spec,
            draw: head,
        },
        Surface {
            name: showcase::COLOPHON,
            doc: "svc.clock",
            wants: |_| showcase::on(),
            told: same,
            spec: foot_spec,
            draw: foot,
            ..PLAIN
        },
    ],
    ..BASE
};

/// The minute moves no window.
fn same(_: &Value, _: &mut App) -> bool {
    false
}

fn shown(output: &Output, cx: &mut App) -> bool {
    setting_on("desktop.enabled", &output.name, cx) == Value::Bool(true)
}

/// How much of the desktop's top the head takes on an output.
pub fn head_height(output: &str, cx: &mut App) -> f32 {
    let on = showcase::on()
        && super::enabled("shinbun", cx)
        && setting_on("mods.shinbun.head", output, cx) != Value::Bool(false)
        && setting_on("desktop.enabled", output, cx) == Value::Bool(true);
    if on { HEAD } else { 0.0 }
}

const HEAD: f32 = 196.0;
const FOOT: (f32, f32) = (940.0, 30.0);

fn head_spec(_: &Value, output: &Output, cx: &mut App) -> Option<Spec> {
    (head_height(&output.name, cx) > 0.0).then_some(Spec {
        layer: Layer::Bottom,
        anchor: Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
        width: 0.0,
        height: HEAD,
        margin: [0.0; 4],
        zone: 0.0,
        keys: KeyboardInteractivity::None,
    })
}

fn foot_spec(_: &Value, output: &Output, cx: &mut App) -> Option<Spec> {
    shown(output, cx).then_some(Spec {
        layer: Layer::Bottom,
        anchor: Anchor::BOTTOM,
        width: FOOT.0.min(output.width),
        height: FOOT.1,
        margin: [0.0; 4],
        zone: 0.0,
        keys: KeyboardInteractivity::None,
    })
}

/// The date in words, and the day of the year as the paper's number.
fn date(ui: &mut Ui) -> (SharedString, SharedString) {
    let doc = ui.doc("svc.clock");
    let Ok(date) = doc.text("date").parse::<jiff::civil::Date>() else { return Default::default() };
    // (the clock's own weekday is a word of the user's language already, and a short one)
    let of = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"][date.weekday().to_monday_zero_offset() as usize];
    let weekday = ui.tr(&format!("mod-shinbun.weekday.{of}"));
    let month = ui.tr(&format!("mod-shinbun.month.{}", date.month()));
    let (day, year) = (date.day().to_string(), date.year().to_string());
    let words = [("weekday", weekday.as_str()), ("day", &day), ("month", month.as_str()), ("year", &year)];
    let number = date.day_of_year().to_string();
    (ui.trf("mod-shinbun.date", &words), ui.trf("mod-shinbun.number", &[("n", &number)]))
}

fn head(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let (date, number) = date(ui);
    let dark = l.surface.g < l.fg.g;
    let edition = ui.tr(if dark { "mod-shinbun.edition.night" } else { "mod-shinbun.edition.day" });
    let rule = |h: f32| div().w_full().h(px(h)).bg(l.fg);
    let side = |s: SharedString| kit::text(s, l.body, l.fg).flex_1();
    kit::col()
        .size_full()
        // (its own paper: the wallpaper under it may be of any tone)
        .bg(l.surface)
        .px(px(32.0))
        .pt(px(14.0))
        .child(rule(1.0))
        .child(
            div().flex().w_full().justify_center().py(px(6.0)).child(
                div()
                    .whitespace_nowrap()
                    .font_family(showcase::display(l))
                    .font_weight(700)
                    .text_size(px(84.0))
                    .line_height(px(112.0))
                    .child(ui.tr("mod-shinbun.title")),
            ),
        )
        .child(rule(3.0))
        .child(div().h(px(2.0)))
        .child(rule(1.0))
        .child(
            kit::row()
                .w_full()
                .py(px(5.0))
                .child(side(format!("{number}  ·  {edition}").into()))
                .child(kit::text(date, l.body, l.fg).font_weight(l.bold()).flex_none())
                .child(side(ui.tr("mod-shinbun.motto")).italic().text_right()),
        )
        .child(rule(1.0))
        .into_any_element()
}

/// The words of a change, in the order a colophon has them.
pub fn cost(told: Option<&showcase::Cost>, ui: &mut Ui) -> Vec<SharedString> {
    let Some(c) = told else { return vec![ui.tr("mod-shinbun.nothing")] };
    let (n, all) = (grouped(c.pixels), grouped(c.of));
    let mut words = vec![
        ui.trf("mod-shinbun.last", &[("name", &c.name)]),
        ui.trf("mod-shinbun.pixels", &[("n", &n), ("all", &all)]),
        ui.trf("mod-shinbun.time", &[("ms", &format!("{:.1}", c.ms))]),
    ];
    if let Some(mb) = c.memory {
        words.push(ui.trf("mod-shinbun.memory", &[("mb", &format!("{mb:.1}"))]));
    }
    words.push(match &c.driver {
        None => ui.tr("mod-shinbun.driver.none"),
        Some(name) => ui.trf("mod-shinbun.driver.some", &[("name", name)]),
    });
    words
}

fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

fn foot(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let told = ui.window.use_keyed_state("colophon", ui.cx, |_, _| None::<Option<showcase::Cost>>);
    let now = told.read(ui.cx).clone();
    let words: SharedString = match &now {
        None => ui.tr("mod-shinbun.colophon"),
        Some(cost_) => {
            let words = cost(cost_.as_ref(), ui);
            words.iter().map(|w| w.as_str()).collect::<Vec<_>>().join("  ·  ").into()
        }
    };
    let line = kit::text(words.clone(), l.label, l.fg);
    div()
        .id("colophon")
        .role(crate::el::Role::Status)
        .aria_label(words)
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .on_hover(move |over, _, cx| {
            // Taken as the pointer comes, before this line itself is printed.
            let now = over.then(showcase::cost);
            told.update(cx, |told, cx| {
                *told = now;
                cx.notify();
            });
        })
        .child(
            kit::row()
                .h(px(24.0))
                .px(px(l.md))
                .gap(px(l.sm))
                .bg(l.surface)
                .border(px(1.0))
                .border_color(l.fg)
                .child(kit::text("¶", l.label, l.fg).flex_none())
                .child(if now.is_none() { line.italic() } else { line }),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    #[test]
    fn long_numbers_are_grouped() {
        assert_eq!(super::grouped(7), "7");
        assert_eq!(super::grouped(1234567), "1\u{202f}234\u{202f}567");
    }
}
