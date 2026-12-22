//! What the mods bring. The rest of this frontend asks this table and never names a mod; each part is drawn here, over the
//! mod's own document and actions, as its QML is not something GPUI can load.

use std::{rc::Rc, sync::Arc, time::Duration};

use gpui::{
    AnyElement, App, Bounds, Context, Entity, Global, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Pixels, Render, Role as A11y, SharedString, Stateful, StatefulInteractiveElement, Styled, Subscription, Task,
    Window, canvas, prelude::FluentBuilder, px,
};
use kurashi_client::{Look as _, Value, Watch, json};

use crate::{
    field::Field,
    icons::icon,
    island::Face,
    kit, local,
    modules::{Form, Place},
    store::{self, Base},
    ui::{self, Ui},
    windows::{self, Kind, Output, Spec},
};

mod ai;
mod anki;
mod automations;
mod calendar;
mod handwriting;
mod health;
mod lyrics;
mod pointer;
mod screentime;
mod sessions;
mod sysmon;
mod tasks;
mod terminal;
mod timer;
mod voice;
mod wallpaper;
mod weather;
mod webdock;

pub type Do = Rc<dyn Fn(&mut App)>;
/// A step of the wheel, true for up.
pub type Wheel = Rc<dyn Fn(bool, &mut App)>;

/// A mod's widget on a bar: a glyph or a ring, and a few words.
pub struct Glance {
    pub icon: String,
    pub ink: gpui::Hsla,
    pub filled: bool,
    pub text: SharedString,
    pub a11y: SharedString,
    /// Drawn in the glyph's place: a ring that drains, meters.
    pub lead: Option<AnyElement>,
    /// Stale, or off.
    pub dim: bool,
    pub press: Do,
    pub middle: Option<Do>,
    /// A step of the wheel, true for up.
    pub wheel: Option<Wheel>,
}

impl Glance {
    fn new(icon: &str, text: impl Into<SharedString>, press: Do, ui: &Ui) -> Self {
        let text = text.into();
        Glance {
            icon: icon.into(),
            ink: ui.l.c("bar.fg", ui.l.fg),
            filled: false,
            a11y: text.clone(),
            text,
            lead: None,
            dim: false,
            press,
            middle: None,
            wheel: None,
        }
    }
}

/// A mod's tile in quick settings: its glyph does `press`, the rest of it opens `page`.
pub struct Tile {
    pub id: &'static str,
    pub icon: String,
    pub label: SharedString,
    pub line: SharedString,
    pub on: bool,
    pub press: Do,
    pub page: Do,
}

/// A window of a mod's own: there on each output for which `spec` says so, out of the mod's document.
struct Surface {
    name: &'static str,
    doc: &'static str,
    spec: fn(&Value, &Output, &mut App) -> Option<Spec>,
    draw: fn(&mut Ui) -> AnyElement,
    /// Presses go to what is under it.
    through: bool,
    /// Whether its document is to be watched.
    wants: fn(&mut App) -> bool,
    /// Hears each change of the document; false where the windows stay as they are.
    told: fn(&Value, &mut App) -> bool,
}

const PLAIN: Surface = Surface {
    name: "",
    doc: "",
    spec: |_, _, _| None,
    draw: |_| gpui::Empty.into_any_element(),
    through: false,
    wants: |_| true,
    told: |_, _| true,
};

struct Native {
    id: &'static str,
    /// A program of the mod's own stands over its card.
    host: bool,
    /// Its widget on a bar is a line of any length: the first to give way.
    elastic: bool,
    surfaces: &'static [Surface],
    /// How wide the panel's card is.
    width: f32,
    glance: fn(&mut Ui) -> Option<Glance>,
    panel: Option<fn(&mut Ui) -> AnyElement>,
    face: fn(&mut Face, &mut Ui),
    expanded: Option<fn(&mut Ui) -> AnyElement>,
    desk: fn(&str, &mut Ui) -> Option<AnyElement>,
    tile: fn(&mut Ui) -> Option<Tile>,
    peek: fn(&mut Ui) -> Vec<SharedString>,
    /// A place the shell opens (`clock.expanded.aside`, …), with what it is asked about (a day).
    slot: fn(&str, &str, &mut Ui) -> Option<AnyElement>,
}

const BASE: Native = Native {
    id: "",
    host: false,
    elastic: false,
    surfaces: &[],
    width: 420.0,
    glance: |_| None,
    panel: None,
    face: |_, _| {},
    expanded: None,
    desk: |_, _| None,
    tile: |_| None,
    peek: |_| Vec::new(),
    slot: |_, _, _| None,
};

static NATIVE: [Native; 18] = [
    ai::MOD,
    anki::MOD,
    automations::MOD,
    calendar::MOD,
    handwriting::MOD,
    health::MOD,
    lyrics::MOD,
    pointer::MOD,
    screentime::MOD,
    sessions::MOD,
    sysmon::MOD,
    tasks::MOD,
    terminal::MOD,
    timer::MOD,
    voice::MOD,
    wallpaper::MOD,
    weather::MOD,
    webdock::MOD,
];

fn native(id: &str) -> Option<&'static Native> {
    NATIVE.iter().find(|m| m.id == id)
}

fn enabled(id: &str, cx: &mut App) -> bool {
    store::doc("mods", cx).list("mods").iter().any(|m| m.text("id") == id && m.text("state") == "enabled")
}

/// Whether a program stands over the card of `<mod>:<panel>`, which then shares the keys with it.
pub fn hosts(part: &str) -> bool {
    native(split(part).0).is_some_and(|m| m.host)
}

/// The documents that say whether a mod's windows are there, held while the mod is on.
#[derive(Default)]
struct Held(Vec<(&'static str, Watch, Subscription)>);
impl Global for Held {}

pub fn start(cx: &mut App) {
    cx.set_global(Held::default());
    for doc in ["mods", "config", "theme"] {
        let entity = store::entity(doc, cx);
        cx.observe(&entity, |_, cx| hold(cx)).detach();
    }
    hold(cx);
}

fn hold(cx: &mut App) {
    let mut want: Vec<&'static str> = Vec::new();
    for m in NATIVE.iter().filter(|m| !m.surfaces.is_empty()) {
        if enabled(m.id, cx) {
            want.extend(m.surfaces.iter().filter(|s| (s.wants)(cx)).map(|s| s.doc));
        }
    }
    want.dedup();
    let had = cx.global::<Held>().0.len();
    cx.global_mut::<Held>().0.retain(|(doc, ..)| want.contains(doc));
    let mut changed = cx.global::<Held>().0.len() != had;
    for doc in want {
        if cx.global::<Held>().0.iter().any(|(held, ..)| *held == doc) {
            continue;
        }
        let entity = store::entity(doc, cx);
        let on = cx.observe(&entity, move |_, cx| {
            let now = store::doc(doc, cx);
            let of = NATIVE.iter().flat_map(|m| m.surfaces).filter(|s| s.doc == doc);
            if of.filter(|s| (s.told)(&now, cx)).count() > 0 {
                windows::reconcile(cx);
            }
        });
        let watch = store::watch(doc, cx);
        cx.global_mut::<Held>().0.push((doc, watch, on));
        changed = true;
    }
    if changed {
        windows::reconcile(cx);
    }
}

/// The mods' own windows on an output.
pub fn surfaces(output: &Output, cx: &mut App) -> Vec<(&'static str, Spec)> {
    let mut out = Vec::new();
    for m in NATIVE.iter().filter(|m| !m.surfaces.is_empty()) {
        if !enabled(m.id, cx) {
            continue;
        }
        for s in m.surfaces {
            if !(s.wants)(cx) {
                continue;
            }
            let doc = store::doc(s.doc, cx);
            if let Some(spec) = (s.spec)(&doc, output, cx) {
                out.push((s.name, spec));
            }
        }
    }
    out
}

/// One of those windows.
pub struct View {
    name: &'static str,
    output: SharedString,
    base: Base,
}

impl View {
    pub fn new(name: &'static str, output: SharedString, window: &mut Window) -> Self {
        if NATIVE.iter().flat_map(|m| m.surfaces).any(|s| s.name == name && s.through) {
            window.set_input_region(Some(&[]));
        }
        View { name, output, base: Base::default() }
    }
}

impl Render for View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.base.begin(cx);
        let l = &*look;
        let view = cx.entity_id();
        let output = self.output.clone();
        let mut ui = Ui { l, m: &mut self.base.m, window, cx: &mut *cx, output: &output, tick: None };
        let surface = NATIVE.iter().flat_map(|m| m.surfaces).find(|s| s.name == self.name);
        let body = surface.map(|s| (s.draw)(&mut ui));
        if let Some(ms) = ui.tick {
            self.base.tick(ms, view, cx);
        }
        self.base.end(window, cx);
        gpui::div().size_full().font(l.font.clone()).text_color(l.fg).children(body)
    }
}

/// Where a program's own window stands over one of ours, in its output's pixels.
#[derive(Debug, Clone, PartialEq)]
struct Spot {
    kind: Kind,
    output: SharedString,
    screen: (i32, i32),
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

enum Told {
    /// It rests here; the first time since the well opened.
    Rests(Spot, bool),
    Moves(Spot),
    Closed(Spot),
}

struct Well {
    at: Option<Spot>,
    told: Option<Spot>,
    fresh: bool,
    later: Option<Task<()>>,
}

/// The empty place that a program's window fills. The mod is told once it rests, and when it moves or goes.
fn well(id: &'static str, tell: fn(Told, &mut App), ui: &mut Ui) -> impl IntoElement {
    let well = ui.window.use_keyed_state(id, ui.cx, move |_, cx| {
        cx.on_release(move |w: &mut Well, cx| {
            if let Some(at) = w.at.take().filter(|_| !w.fresh) {
                tell(Told::Closed(at), cx);
            }
        })
        .detach();
        Well { at: None, told: None, fresh: true, later: None }
    });
    canvas(
        move |b: Bounds<Pixels>, window, cx| {
            let Some((kind, output, origin)) = windows::here(window, cx) else { return };
            let round = |v: Pixels| f32::from(v).round() as i32;
            let spot = Spot {
                kind,
                output: output.name,
                screen: (output.width as i32, output.height as i32),
                x: round(origin.x + b.left()),
                y: round(origin.y + b.top()),
                width: round(b.size.width),
                height: round(b.size.height),
            };
            if well.read(cx).at.as_ref() == Some(&spot) || spot.width < 1 || spot.height < 1 {
                return;
            }
            well.update(cx, |w, cx| {
                w.at = Some(spot);
                if let Some(old) = w.told.take() {
                    tell(Told::Moves(old), cx);
                }
                w.later = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_millis(70)).await;
                    let _ = this.update(cx, |w, cx| {
                        w.told = w.at.clone();
                        if let Some(at) = w.at.clone() {
                            tell(Told::Rests(at, std::mem::take(&mut w.fresh)), cx);
                        }
                    });
                }));
            });
        },
        |_, _, _, _| (),
    )
    .absolute()
    .inset_0()
}

/// The entry of the `mods` document.
pub fn entry(id: &str, ui: &mut Ui) -> Value {
    let doc = ui.doc("mods");
    doc.list("mods").iter().find(|m| m.text("id") == id).cloned().unwrap_or_default()
}

pub fn name(id: &str, ui: &mut Ui) -> SharedString {
    let key = format!("mod-{id}.name");
    if store::strings(ui.cx).has(&key) {
        return ui.tr(&key);
    }
    match entry(id, ui).text("name") {
        "" => id.to_owned().into(),
        name => ui.tr(name),
    }
}

fn split(part: &str) -> (&str, &str) {
    part.split_once(':').unwrap_or((part, ""))
}

/// How wide the card of `<mod>:<panel>` is.
pub fn width(part: &str) -> f32 {
    native(split(part).0).map_or(420.0, |m| m.width)
}

/// A mod's own card, `<mod>:<panel>`; or why there is none.
pub fn panel(part: &str, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let (id, _) = split(part);
    let entry = entry(id, ui);
    let on = entry.text("state") == "enabled";
    if on && let Some(draw) = native(id).and_then(|m| m.panel) {
        let body = draw(ui);
        return kit::col().w_full().gap(px(l.md)).child(body).children(failed(id, ui)).into_any_element();
    }
    let why = match () {
        _ if entry.is_null() => "unknown",
        _ if !on => "off",
        _ => "no_panel",
    };
    let name = name(id, ui);
    let line = ui.trf(&format!("sidebar.left.missing.{why}"), &[("name", &name)]);
    kit::empty("extension", line, l).into_any_element()
}

/// A mod's card on the desktop, `<mod>:<card>`.
pub fn desk(part: &str, ui: &mut Ui) -> Option<AnyElement> {
    let (id, card) = split(part);
    (entry(id, ui).text("state") == "enabled").then(|| (native(id)?.desk)(card, ui)).flatten()
}

/// What an island's face of a mod says, over the daemon's own line for it.
pub fn face(id: &str, face: &mut Face, ui: &mut Ui) {
    face.icon = match entry(id, ui).text("icon") {
        "" => "extension".into(),
        name => name.to_owned(),
    };
    if let Some(m) = native(id) {
        (m.face)(face, ui);
    }
}

pub fn expanded(id: &str, ui: &mut Ui) -> Option<(f32, AnyElement)> {
    let m = native(id)?;
    let draw = m.expanded?;
    let body = draw(ui);
    Some((m.width, body))
}

/// The mods that fill a place, in the daemon's order: it knows which are on and ready.
fn filled(slot: &str, ui: &mut Ui) -> Vec<&'static Native> {
    let slots = ui.doc("runtime.slots");
    slots.get(slot).and_then(Value::as_array).into_iter().flatten().filter_map(|m| native(m.text("mod"))).collect()
}

pub fn slot(slot: &str, about: &str, ui: &mut Ui) -> Vec<AnyElement> {
    filled(slot, ui).into_iter().filter_map(|m| (m.slot)(slot, about, ui)).collect()
}

pub fn tiles(ui: &mut Ui) -> Vec<Tile> {
    filled("quick.tiles", ui).into_iter().filter_map(|m| (m.tile)(ui)).collect()
}

/// Whether a widget on a bar is a line of any length.
pub fn elastic(part: &str) -> bool {
    native(split(part).0).is_some_and(|m| m.elastic)
}

/// The lines a module's peek shows, `<mod>:<widget>`.
pub fn peek(part: &str, ui: &mut Ui) -> Vec<SharedString> {
    native(split(part).0).map(|m| (m.peek)(ui)).unwrap_or_default()
}

/// A mod's widget on a bar, `<mod>:<widget>`.
pub fn module(part: &str, at: Place, ui: &mut Ui) -> Option<AnyElement> {
    let (id, _) = split(part);
    if entry(id, ui).text("state") != "enabled" {
        return None;
    }
    let g = (native(id)?.glance)(ui)?;
    let l = ui.l;
    let side = at.edge.is_side();
    let open = ui.doc("runtime.ui").text("panel").strip_prefix("mod:").is_some_and(|p| split(p).0 == id);
    let thick = at.thick - 6.0;
    let lead = match g.lead {
        Some(lead) => Some(lead),
        None if g.icon.is_empty() => None,
        None => Some(icon(&g.icon, l.icon, g.ink, g.filled, l).into_any_element()),
    };
    // (a side bar has no room for a sentence)
    let bare = at.form == Form::Tight && lead.is_some();
    let text = (!g.text.is_empty() && !bare && (!side || g.text.chars().count() <= 6)).then(|| {
        kit::text(g.text.clone(), if side { l.caption } else { l.body }, l.c("bar.fg", l.fg)).max_w(px(260.0))
    });
    let press = g.press;
    let clear = l.high.opacity(0.0);
    let el = kit::press(
        SharedString::from(format!("w-{part}")),
        if open { l.selected } else { clear },
        l.high,
        l.highest,
        l,
    )
    .role(A11y::Button)
    .aria_label(g.a11y)
    .justify_center()
    .rounded(px(l.r_sm))
    .gap(px(l.xs))
    .map(|el| if side { el.flex_col().w(px(thick)).py(px(l.xs)) } else { el.h(px(thick)).px(px(l.sm)) })
    .when(g.dim, |el| el.opacity(0.6))
    .children(lead)
    .children(text)
    .on_click(move |_, _, cx| press(cx))
    .when_some(g.middle, |el, middle| el.on_mouse_down(MouseButton::Middle, move |_, _, cx| middle(cx)))
    .when_some(g.wheel, |el, wheel| {
        el.on_scroll(move |e, _, cx| {
            let y = f32::from(e.delta.pixel_delta(px(16.0)).y);
            if y.abs() >= 1.0 {
                wheel(y > 0.0, cx);
            }
        })
    });
    Some(el.into_any_element())
}

// ---- What the parts share

/// The document of a mod's own service.
fn own(name: &str, ui: &mut Ui) -> Arc<Value> {
    ui.doc(&format!("mod.{name}"))
}

/// An action of a mod; what it refuses stands in the panel.
fn go(id: &'static str, action: &'static str, args: Value) -> Do {
    Rc::new(move |cx| ask(id, action, args.clone(), cx))
}

fn ask(id: &str, action: &str, args: Value, cx: &mut App) {
    local::request(&format!("mod:{id}"), action, args, "quick.options.refused", cx);
}

fn failed(id: &str, ui: &mut Ui) -> Option<AnyElement> {
    crate::cards::error(&format!("mod:{id}"), ui)
}

fn open(id: &'static str) -> Do {
    go(id, "mod.panel.open", json!({ "id": id, "panel": id }))
}

fn settings(key: &'static str) -> Do {
    Rc::new(move |cx| store::act("settings.open", json!({ "key": key }), cx))
}

fn button(
    id: impl Into<SharedString>,
    name: &str,
    label: &str,
    primary: bool,
    on: Do,
    ui: &mut Ui,
) -> Stateful<gpui::Div> {
    let label = ui.tr(label);
    kit::icon_label(id.into(), name, label, primary, ui.l).on_click(move |_, _, cx| on(cx))
}

fn key(id: impl Into<SharedString>, name: &str, label: &str, on: Do, ui: &mut Ui) -> Stateful<gpui::Div> {
    let label = ui.tr(label);
    kit::icon_button(id.into(), name, label, 28.0, false, ui.l).on_click(move |_, _, cx| on(cx))
}

/// A field whose text goes away once it is sent.
fn field(
    id: &'static str,
    placeholder: &str,
    on: impl Fn(String, &mut App) + 'static,
    ui: &mut Ui,
) -> Entity<Field> {
    let field = ui.window.use_keyed_state(SharedString::from(id), ui.cx, |_, cx| Field::new("", cx));
    let placeholder = ui.tr(placeholder);
    let this = field.downgrade();
    field.update(ui.cx, |field, _| {
        field.placeholder = placeholder;
        field.on = Some(Rc::new(move |text, done, cx| {
            if done && !text.trim().is_empty() {
                let text = text.trim().to_owned();
                let _ = this.update(cx, |field, cx| field.set("", cx));
                on(text, cx);
            }
        }));
    });
    field
}

/// What a panel remembers while it is open.
fn state<T: Default + 'static>(id: &'static str, ui: &mut Ui) -> Entity<T> {
    ui.window.use_keyed_state(SharedString::from(id), ui.cx, |_, _| T::default())
}

fn title(text: &str, ui: &mut Ui) -> gpui::Div {
    let l = ui.l;
    let text = ui.tr(text);
    kit::row().w_full().gap(px(l.xs)).child(kit::text(text, l.title, l.fg).font_weight(l.bold()).flex_1())
}

fn head(text: &str, ui: &mut Ui) -> gpui::Div {
    let text = ui.tr(text);
    kit::heading(text, ui.l)
}

/// A figure with its name, a word for it and its share of the most it can be.
fn fact(
    name: &str,
    label: SharedString,
    value: impl Into<SharedString>,
    word: impl Into<SharedString>,
    share: Option<(f32, gpui::Hsla)>,
    l: &crate::look::Look,
) -> gpui::Div {
    let word = word.into();
    kit::block(l)
        .flex_1()
        .min_w(px(120.0))
        .p(px(l.sm + 2.0))
        .gap(px(2.0))
        .child(
            kit::row()
                .gap(px(l.xs))
                .child(icon(name, l.icon - 2.0, l.dim, false, l))
                .child(kit::text(label, l.caption, l.dim)),
        )
        .child(kit::text(value, l.title, l.fg).font_weight(l.bold()))
        .when(!word.is_empty(), |el| el.child(kit::text(word, l.caption, l.dim)))
        .children(share.map(|(v, ink)| kit::meter(v, 96.0, 4.0, ink, l)))
}

/// Redraws at the next whole second.
fn tick(ui: &mut Ui) {
    ui.tick = Some(1002 - (ui::now_ms() as u64 % 1000));
}

fn day(iso: &str) -> Option<jiff::civil::Date> {
    iso.get(..10)?.parse().ok()
}

fn weekday(iso: &str, ui: &mut Ui) -> SharedString {
    match day(iso) {
        Some(day) => ui.tr(&format!("clock.weekday.{}", day.weekday().to_monday_one_offset())),
        None => "".into(),
    }
}

/// "1 h 15 min"
fn length(minutes: f64, h: &str, min: &str, ui: &mut Ui) -> String {
    let m = minutes.max(0.0).round() as i64;
    let (h, min) = (ui.tr(h), ui.tr(min));
    match (m / 60, m % 60) {
        (0, m) => format!("{m} {min}"),
        (hours, 0) => format!("{hours} {h}"),
        (hours, m) => format!("{hours} {h} {m} {min}"),
    }
}

/// "22 Dec", or "12月22日".
fn short_day(day: jiff::civil::Date, ui: &mut Ui) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    if store::strings(ui.cx).locale().starts_with("ja") {
        format!("{}月{}日", day.month(), day.day())
    } else {
        format!("{} {}", day.day(), MONTHS[day.month() as usize - 1])
    }
}

fn today() -> jiff::civil::Date {
    jiff::Zoned::now().date()
}

/// The local day of a time in seconds.
fn day_of(seconds: f64) -> jiff::civil::Date {
    let at = jiff::Timestamp::from_second(seconds as i64).unwrap_or(jiff::Timestamp::UNIX_EPOCH);
    at.to_zoned(jiff::tz::TimeZone::system()).date()
}

fn after(day: jiff::civil::Date, days: i64) -> jiff::civil::Date {
    day.saturating_add(jiff::Span::new().days(days))
}

/// A box to tick.
fn check(id: impl Into<SharedString>, on: bool, label: SharedString, ui: &Ui) -> Stateful<gpui::Div> {
    let l = ui.l;
    let (rest, hover) = if on { (l.accent, l.accent) } else { (l.surface, l.high) };
    kit::press(id.into(), rest, hover, hover, l)
        .role(A11y::CheckBox)
        .aria_label(label)
        .size(px(20.0))
        .flex_none()
        .justify_center()
        .rounded(px(l.r_sm.min(6.0)))
        .border_1()
        .border_color(if on { l.accent } else { l.dim })
        .when(on, |el| el.child(icon("check", 14.0, l.on_accent, false, l)))
}

/// Two or more choices beside each other, one of them lit.
fn tabs(
    id: &str,
    at: usize,
    names: &[(&str, &str)],
    on: impl Fn(usize, &mut App) + 'static,
    ui: &mut Ui,
) -> gpui::Div {
    let on = Rc::new(on);
    let mut row = kit::row().flex_wrap().gap(px(ui.l.xs));
    for (i, (key, label)) in names.iter().enumerate() {
        let on = on.clone();
        let label = ui.tr(label);
        let chip = kit::chip(SharedString::from(format!("{id}-{key}")), label, i == at, ui.l);
        row = row.child(chip.on_click(move |_, _, cx| on(i, cx)));
    }
    row
}

fn note(text: SharedString, ui: &Ui) -> AnyElement {
    kit::para(text, ui.l.label, ui.l.dim, 4).into_any_element()
}

/// A text of a document, or the fallback when it is not there.
fn or<'a>(d: &'a Value, path: &str, fallback: &'a str) -> &'a str {
    match d.text(path) {
        "" => fallback,
        text => text,
    }
}

/// A share in a ring, its figure inside, its name and a word below.
fn gauge(
    share: Option<f32>,
    figure: String,
    name: SharedString,
    word: SharedString,
    ink: gpui::Hsla,
    side: f32,
    l: &crate::look::Look,
) -> gpui::Div {
    let known = share.is_some();
    kit::col()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(2.0))
        .child(
            gpui::div()
                .size(px(side))
                .relative()
                .child(kit::ring(share.unwrap_or(0.0).clamp(0.0, 1.0), side, 5.0, ink, l))
                .child(
                    gpui::div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(kit::text(figure, l.label, if known { l.fg } else { l.dim }).font_weight(l.bold())),
                ),
        )
        .child(kit::text(name, l.label, l.fg))
        .when(!word.is_empty(), |el| el.child(kit::text(word, l.caption, l.dim)))
}

/// One of the four colours of data, by rank from 1.
fn data(rank: usize, l: &crate::look::Look) -> gpui::Hsla {
    const FALLBACK: [&str; 4] = ["color.data.1", "color.data.2", "color.data.3", "color.data.4"];
    let i = (rank.max(1) - 1) % 4;
    l.c(FALLBACK[i], [l.accent, l.secondary, l.tertiary, l.warning][i])
}

/// An app's id as a name: "org.gnome.Nautilus" is Nautilus.
fn app_name(id: &str) -> String {
    let mut parts: Vec<&str> = id.trim_end_matches(".desktop").split('.').collect();
    let mut last = parts.pop().unwrap_or_default();
    if matches!(last.to_lowercase().as_str(), "desktop" | "app" | "client" | "bin") {
        last = parts.pop().unwrap_or(last);
    }
    let name = last.replace(['-', '_'], " ");
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// A question that a key asked, with the answer that does it.
fn sure(
    id: &str,
    question: impl Into<SharedString>,
    yes: SharedString,
    no: SharedString,
    on: Do,
    cancel: Do,
    ui: &Ui,
) -> gpui::Div {
    let l = ui.l;
    kit::block(l).w_full().gap(px(l.sm)).child(kit::para(question, l.label, l.fg, 4)).child(
        kit::row()
            .gap(px(l.sm))
            .child(
                kit::button(SharedString::from(format!("{id}-yes")), yes, true, l).on_click(move |_, _, cx| on(cx)),
            )
            .child(
                kit::button(SharedString::from(format!("{id}-no")), no, false, l)
                    .on_click(move |_, _, cx| cancel(cx)),
            ),
    )
}

/// Sets what a panel remembers.
fn put<T: 'static>(of: &Entity<T>, f: impl Fn(&mut T) + 'static) -> Do {
    let of = of.downgrade();
    Rc::new(move |cx| {
        let _ = of.update(cx, |this, cx| {
            f(this);
            cx.notify();
        });
    })
}
