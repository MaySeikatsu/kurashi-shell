//! The lock screen: a lock surface on every output while `runtime.lock` says locked. The daemon holds the state and asks PAM;
//! only its `locked: false` ends the lock. A lost daemon, or this process gone, leaves the session locked.

use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use el::{
    AnyElement, App, AppContext, Bounds, Context, Entity, Focusable, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, Point, Render, Role as A11y, SharedString, Size, StatefulInteractiveElement, Styled,
    Window, div,
    ink::{Drop, Wash},
    linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder,
    px,
};
use jiff::civil::Date;
use kurashi_client::{Look as _, Role, Value};

use crate::{
    decor,
    field::Field,
    icons::icon,
    ink, kit,
    look::Look,
    store::{self, Base},
    ui::Ui,
    windows,
};

pub fn locked(cx: &mut App) -> bool {
    store::doc("runtime.lock", cx).on("locked")
}

/// Whether the daemon said that the session is open while this process holds the lock.
pub fn open(cx: &mut App) -> bool {
    cx.locks() && store::doc("runtime.lock", cx).get("locked") == Some(&Value::Bool(false))
}

/// Locks the session, once: a face on every output there is, and on those that come.
pub fn hold(cx: &mut App) {
    if !cx.locks() {
        cx.lock(|display, window, cx| cx.new(|cx| Lock::new(display.name.clone().into(), window, cx)));
    }
}

/// A field for a secret: dots, and it is empty again before anything else can read what was in it.
pub fn secret(on: impl Fn(String, &mut App) + 'static, window: &mut Window, cx: &mut App) -> Entity<Field> {
    let field = cx.new(|cx| Field::new("", cx));
    let this = field.downgrade();
    field.update(cx, |field, cx| {
        field.bare = true;
        field.secret = true;
        field.on = Some(Rc::new(move |text, done, cx| {
            if done && !text.is_empty() {
                let text = text.to_owned();
                let _ = this.update(cx, |field, cx| field.set("", cx));
                on(text, cx);
            }
        }));
        window.focus(&field.focus_handle(cx), cx);
    });
    field
}

/// The well such a field stands in. `wrong` counts the refusals: each shakes it once.
pub fn well(field: Entity<Field>, lead: &str, error: bool, wrong: i64, busy: bool, ui: &mut Ui) -> el::Div {
    let l = ui.l;
    let shake = if wrong > 0 { ui.m.enter(("shake", wrong), 1.0, 0.0, Role::Effects) } else { 0.0 };
    let radius = l.r_lg.min(24.0);
    kit::row()
        .w_full()
        .relative()
        .left(px((shake * std::f32::consts::TAU * 2.0).sin() * 10.0 * shake))
        .h(px(48.0))
        .px(px(l.lg))
        .gap(px(l.sm))
        .rounded(px(radius))
        .bg(l.c("card.bg", l.high))
        .border_1()
        .border_color(if error { l.error } else { l.line })
        .when(busy, |el| el.opacity(crate::ink::faded(0.6)))
        .children(decor::over("button", radius, true, l))
        .child(icon(lead, l.icon + 2.0, l.dim, false, l))
        .child(div().flex_1().min_w_0().text_size(px(l.title)).text_color(l.fg).child(field))
}

/// "Tuesday, 22 December", as the locale writes it.
fn day(clock: &Value, locale: &str) -> String {
    let Ok(date) = clock.text("date").parse::<Date>() else {
        return clock.text("weekday").to_owned();
    };
    let day = if locale.starts_with("ja") {
        format!("{}月{}日", date.month(), date.day())
    } else {
        date.strftime("%-d %B").to_string()
    };
    match clock.text("weekday") {
        "" => day,
        weekday => format!("{weekday}, {day}"),
    }
}

/// What a face shows beside the clock and the field.
struct Says {
    prompt: SharedString,
    message: SharedString,
    error: bool,
    hint: SharedString,
    caps: bool,
    media: String,
}

pub struct Lock {
    output: SharedString,
    base: Base,
    field: Entity<Field>,
    /// The end of the wait after wrong answers, for the `retry_in_ms` it was made from.
    retry: Option<(f64, Instant)>,
    ink: ink::Ink,
    /// The wrong answers that fell on its sheet.
    fell: i64,
}

impl Lock {
    pub fn new(output: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Lock {
            output,
            base: Base::default(),
            field: secret(|text, cx| store::intent("lock.submit", text, cx), window, cx),
            retry: None,
            ink: Default::default(),
            fell: 0,
        }
    }

    fn wait(&mut self, d: &Value) -> Option<u64> {
        let ms = d.num("retry_in_ms");
        if ms <= 0.0 {
            self.retry = None;
        } else if self.retry.is_none_or(|(of, _)| of != ms) {
            self.retry = Some((ms, Instant::now() + Duration::from_millis(ms as u64)));
        }
        let left = self.retry?.1.saturating_duration_since(Instant::now());
        (!left.is_zero()).then(|| left.as_secs_f64().ceil() as u64)
    }
}

impl Lock {
    /// The whole output is one sheet. Three drops fall on it when it comes, and one in the alarm's colour for a wrong
    /// answer; keys leave no trace.
    fn sheet(&mut self, size: Size<Pixels>, wrong: i64, primary: bool, l: &Look) -> AnyElement {
        let whole = Bounds::new(Point::default(), size);
        let still = ink::still(l);
        let tall = f32::from(size.height);
        let drop =
            |x: f32, y: f32, reach: f32| ink::drop(point(size.width * x, size.height * y), whole, tall * reach);
        let sheet = self.ink.sheet((), size, 6.0, still, || {
            let after = |after: f32, drop: Drop| Drop { after, ..drop };
            vec![drop(0.24, 0.66, 0.62), after(0.35, drop(0.8, 0.3, 0.55)), after(0.7, drop(0.52, 1.0, 0.4))]
        });
        if wrong > self.fell && primary {
            ink::fall(&sheet, vec![Drop { accent: 0.0, alarm: 1.0, ..drop(0.5, 0.62, 0.3) }], still);
        }
        self.fell = wrong;
        ink::ground(sheet, Wash { line: 0.0, ..ink::wash(l.surface, 0.0, l) })
    }
}

fn says(d: &Value, wait: Option<u64>, ui: &mut Ui) -> Says {
    let pam = d.text("pam_message.text").to_owned();
    let busy = d.on("busy");
    let message = match (busy, wait, d.text("message_key")) {
        (true, ..) => ui.tr("lockui.checking"),
        (_, Some(s), _) => ui.trf("lockui.retry_in", &[("s", &s.to_string())]),
        (.., "") => pam.clone().into(),
        (.., key) => ui.tr(key),
    };
    let caps = d.on("caps_lock");
    let mut hints = Vec::new();
    if caps {
        hints.push(ui.tr("lockui.caps_lock"));
    }
    if d.on("fingerprint.available") {
        let scanning = d.text("fingerprint.state") == "scanning";
        hints.push(ui.tr(if scanning { "lockui.fingerprint.scanning" } else { "lockui.fingerprint.idle" }));
    }
    let media = ui.doc("svc.media");
    let media = [media.text("title"), media.text("artist")].map(str::to_owned);
    Says {
        prompt: match (d.text("prompt_key"), d.text("prompt")) {
            ("", "") => ui.tr("lockui.prompt.password"),
            ("", prompt) => prompt.to_owned().into(),
            (key, _) => ui.tr(key),
        },
        error: !busy && (wait.is_some() || d.has("message_key") || d.text("pam_message.kind") == "error"),
        message,
        hint: hints.join(" · ").into(),
        caps,
        media: media.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" — "),
    }
}

/// A clock whose hours stand over its minutes.
fn big(clock: &Value, l: &Look) -> el::Div {
    let part = |k: &str| if clock.has(k) { clock.text(k).to_owned() } else { "--".into() };
    let digits = |s: String| {
        div().text_size(px(220.0)).line_height(px(200.0)).font_weight(l.medium()).text_color(l.accent).child(s)
    };
    kit::col().items_center().child(digits(part("hh"))).child(digits(part("mm")))
}

impl Render for Lock {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.base.begin(cx);
        let l = &*look;
        let d = store::doc("runtime.lock", cx);
        let clock = store::doc("svc.clock", cx);
        let live = !store::stale(cx);
        // The field stands where the user is; where nobody knows, on every output.
        let on = windows::focused_name(cx);
        let primary = on.is_none_or(|on| on == self.output);
        let wait = self.wait(&d);
        let busy = d.on("busy");
        let field = self.field.clone();
        let view = cx.entity_id();
        let output = self.output.clone();
        let locale = store::doc("i18n", cx).text("locale").to_owned();
        let mut ui = Ui { l, m: &mut self.base.m, window, cx: &mut *cx, output: &output, tick: None };
        let says = says(&d, wait, &mut ui);
        let shown = ui.m.enter("lock", 0.0, 1.0, Role::Effects).clamp(0.0, 1.0);
        field.update(ui.cx, |field, _| {
            field.held = busy || wait.is_some() || !live;
            field.secret = !d.on("prompt_echo");
            field.placeholder = says.prompt.clone();
        });
        let wrong = d.int("failures");
        let well = primary.then(|| well(field.clone(), "lock", says.error, wrong, busy, &mut ui));
        let gone = (!live).then(|| ui.tr("lockui.disconnected"));
        if wait.is_some() {
            self.base.tick(1000, view, cx);
        }
        self.base.end(window, cx);
        let wet = ink::on().then(|| self.sheet(window.viewport_size(), wrong, primary, l));

        let date = day(&clock, &locale);
        let line =
            |s: SharedString, color| div().w_full().text_center().text_size(px(l.body)).text_color(color).child(s);
        let answer = kit::col()
            .w(px(380.0))
            .items_center()
            .gap(px(l.sm))
            .children(well)
            .when(!says.message.is_empty(), |el| {
                el.child(line(says.message.clone(), if says.error { l.error } else { l.dim }))
            })
            .when(!says.hint.is_empty() && primary, |el| {
                el.child(line(says.hint.clone(), if says.caps { l.warning } else { l.dim }))
            })
            .when(!says.media.is_empty(), |el| el.child(line(says.media.clone().into(), l.dim)));
        let face = if d.text("face") == "big-clock" {
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_between()
                .p(px(64.0))
                .child(kit::row().w_full().child(kit::text(date, l.display, l.fg).font_weight(l.medium())))
                .child(big(&clock, l))
                .child(answer)
        } else {
            let part = |k: &str| if clock.has(k) { clock.text(k).to_owned() } else { "--".into() };
            let time = div()
                .text_size(px(96.0))
                .line_height(px(104.0))
                .font_weight(l.bold())
                .text_color(l.fg)
                .child(format!("{}:{}", part("hh"), part("mm")));
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(l.lg))
                .child(time)
                .child(kit::text(date, l.title + 2.0, l.fg).font_weight(l.medium()).pb(px(l.lg)))
                .child(answer)
        };
        let focus = field.focus_handle(cx);
        let keep = focus.clone();
        // (nothing else here takes the keyboard, and a press anywhere gives it back)
        if !focus.is_focused(window) {
            window.focus(&focus, cx);
        }
        div()
            .id("lock")
            .role(A11y::Dialog)
            .aria_label(says.prompt)
            .size_full()
            .relative()
            .font(l.font.clone())
            .bg(l.surface)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| window.focus(&keep, cx))
            .on_modifiers_changed(cx.listener({
                let caps = std::cell::Cell::new(window.capslock().on);
                move |_, e: &el::ModifiersChangedEvent, _, cx| {
                    if caps.replace(e.capslock.on) != e.capslock.on {
                        store::intent("lock.caps", Value::Null, cx);
                    }
                }
            }))
            .on_key_down(move |e, _, cx| {
                if e.keystroke.key == "escape" {
                    field.update(cx, |field, cx| field.set("", cx));
                    store::intent("lock.cancel", Value::Null, cx);
                }
            })
            .child(wet.unwrap_or_else(|| {
                let light = linear_gradient(
                    160.0,
                    linear_color_stop(l.accent.opacity(0.14), 0.0),
                    linear_color_stop(l.accent.opacity(0.0), 0.6),
                );
                div().absolute().size_full().bg(light).into_any_element()
            }))
            .child(div().size_full().relative().opacity(shown).child(face))
            .children(gone.map(|text| {
                div()
                    .absolute()
                    .bottom(px(l.xl))
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(kit::text(text, l.body, l.dim))
            }))
    }
}
