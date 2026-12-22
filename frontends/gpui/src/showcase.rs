//! The showcase (W121.1, "Katsuji", movable type) and its switch: `KURASHI_SHOWCASE` names its folder. Its look is a look
//! and a palette like any other. What no look can say yet hangs on the switch: the type wall in the launcher's place
//! (`wall.rs`), the poster with the time on the desktop, figures that roll, and a word wherever a glyph would say less.

use std::sync::LazyLock;

use gpui::{
    Context, Div, FontFeatures, FontWeight, Hsla, IntoElement, ParentElement, Render, SharedString, Styled, Svg,
    Window, div,
    layer_shell::{Anchor, KeyboardInteractivity, Layer},
    px,
};
use kurashi_client::{Look as _, Role};

use crate::{
    kit,
    look::Look,
    store::{self, Base},
    ui::Ui,
    windows::{Output, Spec},
};

pub fn on() -> bool {
    static ON: LazyLock<bool> =
        LazyLock::new(|| std::env::var_os("KURASHI_SHOWCASE").is_some_and(|dir| !dir.is_empty()));
    *ON
}

/// A glyph beside a word that says the same: the showcase leaves it out.
pub fn glyph(icon: Svg) -> Option<Svg> {
    (!on()).then_some(icon)
}

/// The rule a card starts with.
pub fn rule(l: &Look) -> Option<Div> {
    on().then(|| div().absolute().top_0().left_0().w_full().h(px(4.0)).bg(l.fg))
}

/// On or off without a glyph: a full point, or an open one.
pub fn point(full: bool, ink: Hsla) -> Div {
    let el = div().size(px(12.0)).rounded(px(6.0)).border(px(2.0)).border_color(ink);
    if full { el.bg(ink) } else { el }
}

/// What lies under the baseline in a line of `figures` of this size.
pub fn under(size: f32, weight: f32, l: &Look, window: &Window) -> f32 {
    let system = window.text_system();
    let font = system.resolve_font(&gpui::Font { weight: FontWeight(weight), ..l.font.clone() });
    let up = f32::from(system.ascent(font, px(size)));
    let down = f32::from(system.descent(font, px(size))).abs();
    ((size * 1.04).round() - up - down) / 2.0 + down
}

#[derive(Default)]
struct Rolls {
    text: Vec<char>,
    /// What each place showed before, and how often it has turned.
    before: Vec<(char, u32)>,
}

/// Figures set in one line. One that changes rolls up into its place as in a type case; the others stand still.
pub fn figures(id: &'static str, text: &str, size: f32, weight: f32, ink: Hsla, ui: &mut Ui) -> Div {
    let now: Vec<char> = text.chars().collect();
    let rolls = ui.window.use_keyed_state(id, ui.cx, |_, _| Rolls::default());
    let turns: Vec<(char, u32)> = rolls.update(ui.cx, |rolls, _| {
        if rolls.text.len() != now.len() {
            rolls.before = now.iter().map(|c| (*c, 0)).collect();
        } else {
            for (i, c) in now.iter().enumerate() {
                if rolls.text[i] != *c {
                    rolls.before[i] = (rolls.text[i], rolls.before[i].1 + 1);
                }
            }
        }
        rolls.text.clone_from(&now);
        rolls.before.clone()
    });
    // (tight, as type of this size is set)
    let line = (size * 1.04).round();
    let mut row = kit::row()
        .flex_none()
        .text_size(px(size))
        .line_height(px(line))
        .font_weight(FontWeight(weight))
        .font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1), ("case".into(), 1)])))
        .text_color(ink);
    // (with reduced motion they are only set anew)
    let still = matches!(ui.l.t.form("island", true), "fade" | "none");
    for (i, c) in now.into_iter().enumerate() {
        let (old, turn) = if still { (c, 0) } else { turns[i] };
        let start = if turn == 0 { 1.0 } else { 0.0 };
        let p = ui.m.enter(("figure", id, i, turn), start, 1.0, Role::Auto);
        let cell = div().relative().flex_none().overflow_hidden().h(px(line));
        row = row.child(if p == 1.0 || turn == 0 {
            cell.child(SharedString::from(c.to_string()))
        } else {
            cell.child(div().relative().top(px((1.0 - p) * line)).child(SharedString::from(c.to_string())))
                .child(div().absolute().left_0().top(px(-p * line)).child(SharedString::from(old.to_string())))
        });
    }
    row
}

/// The time across the whole foot of the desktop, on a paper of its own: it is read over any wallpaper.
pub struct Poster {
    output: SharedString,
    base: Base,
    through: bool,
}

/// The poster's figures on an output of this width.
fn size(width: f32) -> f32 {
    (width * 0.335).round()
}

impl Poster {
    pub fn new(output: SharedString) -> Self {
        Poster { output, base: Base::default(), through: false }
    }

    pub fn spec(output: &Output) -> Spec {
        let height = (size(output.width) * 0.80 + output.width / 30.0 + 50.0).min(output.height * 0.8);
        Spec {
            layer: Layer::Bottom,
            anchor: Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
            width: 0.0,
            height,
            margin: [0.0; 4],
            zone: -1.0,
            keys: KeyboardInteractivity::None,
        }
    }
}

impl Render for Poster {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.base.begin(cx);
        let l = &*look;
        // The desktop's presses are not the poster's.
        if !std::mem::replace(&mut self.through, true) {
            window.set_input_region(Some(&[]));
        }
        let d = store::doc("svc.clock", cx);
        let whole = window.viewport_size();
        let wide = f32::from(whole.width);
        let em = size(wide);
        let edge = (wide / 30.0).round();
        let output = self.output.clone();
        let locale = store::strings(cx).locale().to_owned();
        let date = crate::lock::day(&d, &locale);
        let mut ui = Ui { l, m: &mut self.base.m, window, cx: &mut *cx, output: &output, tick: None };
        let part = |k| if d.has(k) { d.text(k).to_owned() } else { "--".into() };
        let time = figures("poster", &format!("{}:{}", part("hh"), part("mm")), em, 800.0, l.fg, &mut ui);
        let under = under(em, 800.0, l, ui.window);
        self.base.end(window, cx);
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(l.surface)
            .font(l.font.clone())
            // (its own paper over the rule too: the wallpaper may be of the ink's colour)
            .child(div().absolute().top(px(16.0)).left(px(edge)).right(px(edge)).h(px(4.0)).bg(l.fg))
            .child(
                kit::text(date, (edge * 0.38).round(), l.fg)
                    .absolute()
                    .left(px(edge))
                    .top(px(30.0))
                    .font_weight(l.medium()),
            )
            // (on its baseline: what a line has under it lies outside)
            .child(time.absolute().left(px(edge - em * 0.055)).bottom(px((edge * 0.55 - under).round())))
    }
}
