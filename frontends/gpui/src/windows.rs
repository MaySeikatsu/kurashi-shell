//! Which windows exist: one of a kind per output, from `runtime.layout`, `runtime.ui` and the outputs gpui names. Each
//! change compares what should be there with what is; a surface with a closing motion goes itself, at its end (`gone`).

use std::{
    collections::HashMap,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use gpui::{
    AnyWindowHandle, App, AppContext, Bounds, Context, DisplayId, Global, Pixels, Point, Render, SharedString,
    Window, WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions,
    layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions},
    point, px, size,
};
use gpui_platform_linux::session_lock;
use kurashi_client::{Edge, Look as _};
use uuid::Uuid;

use crate::store;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Over the wallpaper, under everything: the desktop's own right click.
    Catch,
    /// The showcase's: the time on the desktop.
    Poster,
    /// Under every window.
    Desk(Edge),
    Frame(Edge),
    Bar(Edge),
    Dock,
    /// Under an open sidebar: a press beside it closes it.
    Away,
    Sidebar(Edge),
    Launcher,
    Stage,
    Toasts,
    Osd,
    /// At the foot, or at the top.
    Corners(bool),
    /// The question of a polkit request.
    Polkit,
    /// What a module says of itself while the pointer rests on it.
    Peek,
    /// The modules a bar has no room for.
    Crowd,
    /// A mod's own, by its namespace.
    Mod(&'static str),
    /// The session lock: not a layer, over everything.
    Lock,
    Kit,
}

impl Kind {
    /// Those that fold away before they go: no longer wanted, they are told, and leave through `gone`.
    fn leaves(&self) -> bool {
        matches!(self, Kind::Stage | Kind::Launcher | Kind::Sidebar(_) | Kind::Toasts | Kind::Osd)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    pub id: DisplayId,
    pub name: SharedString,
    pub width: f32,
    pub height: f32,
}

/// Where a layer window stands. A changed spec is a new window: gpui sets most of these only at the start.
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    pub layer: Layer,
    pub anchor: Anchor,
    pub width: f32,
    pub height: f32,
    /// top, right, bottom, left
    pub margin: [f32; 4],
    pub zone: f32,
    pub keys: KeyboardInteractivity,
}

type Slot = (Kind, SharedString);

struct Open {
    spec: Spec,
    /// None while gpui is still opening it.
    window: Option<AnyWindowHandle>,
    /// The same, known from its first frame on.
    own: Option<AnyWindowHandle>,
    turn: u64,
}

#[derive(Default)]
pub struct Windows {
    open: HashMap<Slot, Open>,
    outputs: Vec<Output>,
    turn: u64,
    /// The output the open card is on, and which card that was decided for.
    stage: Option<(crate::stage::Open, SharedString)>,
    /// The output the toasts and the OSD came up on; they stay there while they are up.
    held: HashMap<Kind, SharedString>,
    pub kit: bool,
}

impl Global for Windows {}

pub fn start(kit: bool, cx: &mut App) {
    cx.set_global(Windows { kit, ..Default::default() });
    crate::osd::start(cx);
    crate::apps::start(cx);
    crate::polkit::start(cx);
    // (the config says which surfaces are on: the desk's cards, the sidebars' sections, the dock's size)
    for doc in ["runtime.layout", "runtime.ui", "svc.notifications", "config", "runtime.lock"] {
        let entity = store::entity(doc, cx);
        cx.observe(&entity, |_, cx| reconcile(cx)).detach();
    }
    crate::mods::start(cx);
    cx.observe_displays(|_, cx| reconcile(cx)).detach();
    reconcile(cx);
    tidy(cx);
}

/// gpui names an output only by a uuid made of its name, so the names the daemon knows are tried against it.
fn outputs(cx: &mut App) -> Vec<Output> {
    let layout = store::doc("runtime.layout", cx);
    let names: Vec<String> = layout
        .at("outputs")
        .and_then(|o| o.as_object())
        .map(|o| o.keys().filter(|k| *k != "*").cloned().collect())
        .unwrap_or_default();
    cx.displays()
        .into_iter()
        .map(|display| {
            let uuid = display.uuid().ok();
            let name = names
                .iter()
                .find(|name| uuid == Some(Uuid::new_v5(&Uuid::NAMESPACE_DNS, name.as_bytes())))
                .cloned()
                .unwrap_or_else(|| "*".into());
            let bounds = display.bounds();
            Output {
                id: display.id(),
                name: name.into(),
                width: bounds.size.width.into(),
                height: bounds.size.height.into(),
            }
        })
        .collect()
}

pub fn output(name: &str, cx: &App) -> Option<Output> {
    cx.global::<Windows>().outputs.iter().find(|o| o.name == name).cloned()
}

fn wanted(output: &Output, cx: &mut App) -> Vec<(Kind, Spec)> {
    let mut out = Vec::new();
    if cx.global::<Windows>().kit {
        out.push((Kind::Kit, crate::gallery::spec()));
        return out;
    }
    if crate::lock::locked(cx) {
        out.push((Kind::Lock, crate::lock::spec()));
    }
    let doc = store::doc("runtime.layout", cx);
    if doc.is_null() {
        return out;
    }
    let layout = store::layout(cx).of(&output.name);
    out.push((Kind::Catch, crate::desk::Catch::spec()));
    if crate::showcase::on() {
        out.push((Kind::Poster, crate::showcase::Poster::spec(output)));
    }
    for edge in Edge::ALL {
        if let Some(spec) = crate::frame::spec(edge, &layout) {
            out.push((Kind::Frame(edge), spec));
        }
        if let Some(spec) = crate::bar::spec(edge, &layout, &store::layout(cx)) {
            out.push((Kind::Bar(edge), spec));
        }
    }
    for side in [Edge::Left, Edge::Right] {
        if let Some(spec) = crate::desk::spec(side, &output.name, cx) {
            out.push((Kind::Desk(side), spec));
        }
    }
    if let Some(spec) = crate::dock::spec(&layout, &output.name, cx) {
        out.push((Kind::Dock, spec));
    }
    let ui = store::doc("runtime.ui", cx);
    if let Some(side) = Edge::parse(ui.text("sidebar")) {
        // Which output it is on decides only where it is drawn: a press on any of them closes it.
        if !crate::sidebar::stays(side, &layout, &output.name, cx) {
            out.push((Kind::Away, crate::sidebar::Away::spec()));
        }
    }
    for side in Edge::ALL {
        if let Some(spec) = crate::sidebar::spec(side, &layout, output, cx) {
            out.push((Kind::Sidebar(side), spec));
        }
    }
    if launcher_on(cx).as_ref() == Some(&output.name) {
        out.push((Kind::Launcher, crate::launcher::spec()));
    }
    for foot in [false, true] {
        if let Some(spec) = crate::frame::Corners::spec(foot, layout.frame.screen_radius) {
            out.push((Kind::Corners(foot), spec));
        }
    }
    if stage_on(cx).as_ref() == Some(&output.name) {
        out.push((Kind::Stage, crate::stage::spec(cx)));
    }
    if let Some(spec) = crate::peek::spec(output, cx) {
        out.push((Kind::Peek, spec));
    }
    if let Some(spec) = crate::fit::spec(output, cx) {
        out.push((Kind::Crowd, spec));
    }
    for (name, spec) in crate::mods::surfaces(output, cx) {
        out.push((Kind::Mod(name), spec));
    }
    if crate::polkit::on(cx).as_ref() == Some(&output.name) {
        out.push((Kind::Polkit, crate::launcher::spec()));
    }
    for kind in [Kind::Toasts, Kind::Osd] {
        if cx.global::<Windows>().held.get(&kind) == Some(&output.name) {
            let spec = match kind {
                Kind::Toasts => crate::notes::spec(&layout, &store::look(cx)),
                _ => crate::osd::spec(cx),
            };
            out.push((kind, spec));
        }
    }
    out
}

/// The window that is drawn: its kind, its output, and where on that output it begins.
pub fn here(window: &Window, cx: &mut App) -> Option<(Kind, Output, Point<Pixels>)> {
    let handle = window.window_handle();
    let windows = cx.global::<Windows>();
    let ((kind, name), open) = windows.open.iter().find(|(_, open)| open.own == Some(handle))?;
    let (kind, spec) = (kind.clone(), open.spec.clone());
    let output = windows.outputs.iter().find(|o| o.name == *name)?.clone();
    let whole = size(px(output.width), px(output.height));
    let room = if spec.zone < 0.0 {
        Bounds::new(Point::default(), whole)
    } else {
        let all = store::layout(cx);
        crate::bar::free(&all.of(&output.name), &all, whole)
    };
    let own = window.viewport_size();
    let [top, right, bottom, left] = spec.margin.map(px);
    let along =
        |a: bool, b: bool, from: Pixels, to: Pixels, before: Pixels, after: Pixels, len: Pixels| match (a, b) {
            (true, _) => from + before,
            (false, true) => to - after - len,
            _ => (from + to - len) / 2.0,
        };
    let on = |a| spec.anchor.contains(a);
    let x = along(on(Anchor::LEFT), on(Anchor::RIGHT), room.left(), room.right(), left, right, own.width);
    let y = along(on(Anchor::TOP), on(Anchor::BOTTOM), room.top(), room.bottom(), top, bottom, own.height);
    Some((kind, output, point(x, y)))
}

pub fn launcher_on(cx: &App) -> Option<SharedString> {
    cx.global::<Windows>().held.get(&Kind::Launcher).cloned()
}

pub fn stage_on(cx: &App) -> Option<SharedString> {
    cx.global::<Windows>().stage.as_ref().map(|(_, output)| output.clone())
}

/// The output the user is on, where the compositor tells.
pub fn focused_name(cx: &mut App) -> Option<SharedString> {
    let doc = store::doc("svc.workspaces", cx);
    let outputs = doc.at("outputs")?.as_object()?;
    let on = outputs
        .iter()
        .find(|(name, pills)| *name != "*" && pills.as_array().is_some_and(|p| p.iter().any(|p| p.on("focused"))));
    on.map(|(name, _)| name.clone().into())
}

/// The output the user is on.
pub fn focused(cx: &mut App) -> Option<SharedString> {
    let on = focused_name(cx);
    let outputs = &cx.global::<Windows>().outputs;
    outputs.iter().find(|o| Some(&o.name) == on.as_ref()).or(outputs.first()).map(|o| o.name.clone())
}

/// Decides, once for each time something comes up, where it does.
fn settle(cx: &mut App) {
    let open = crate::stage::open(cx);
    let same = match (&open, &cx.global::<Windows>().stage) {
        (Some(open), Some((was, _))) => open == was,
        (None, None) => true,
        _ => false,
    };
    if !same {
        let pressed = crate::local::recent(cx).map(|p| p.output.clone());
        let on = pressed.or_else(|| focused(cx));
        let closed = open.is_none();
        cx.global_mut::<Windows>().stage = open.zip(on);
        if closed {
            crate::local::closed(cx);
        }
    }
    let toasts = !crate::notes::wanted(cx).is_empty();
    let osd = crate::osd::up(cx);
    let launcher = crate::launcher::open(cx);
    let on = focused(cx);
    if launcher && launcher_on(cx).is_none() {
        // Where its key in a bar was pressed, else where the user is.
        let pressed = crate::local::recent(cx).map(|p| p.output.clone());
        if let Some(on) = pressed.or(on.clone()) {
            cx.global_mut::<Windows>().held.insert(Kind::Launcher, on);
        }
    } else if !launcher {
        cx.global_mut::<Windows>().held.remove(&Kind::Launcher);
    }
    let held = &mut cx.global_mut::<Windows>().held;
    for (kind, up) in [(Kind::Toasts, toasts), (Kind::Osd, osd)] {
        match on.clone().filter(|_| up) {
            Some(on) => {
                held.entry(kind).or_insert(on);
            }
            None => {
                held.remove(&kind);
            }
        }
    }
}

pub fn reconcile(cx: &mut App) {
    let outputs = outputs(cx);
    cx.global_mut::<Windows>().outputs = outputs.clone();
    settle(cx);
    let mut keep = Vec::new();
    for output in &outputs {
        for (kind, spec) in wanted(output, cx) {
            let slot = (kind, output.name.clone());
            keep.push(slot.clone());
            if cx.global::<Windows>().open.get(&slot).is_none_or(|open| open.spec != spec) {
                show(slot, spec, output, cx);
            }
        }
    }
    if crate::lock::open(cx) {
        // First the lock ends, then its surfaces go: the other way round shows the compositor's own locked screen.
        session_lock::unlock();
    }
    let old: Vec<Slot> = cx.global::<Windows>().open.keys().filter(|slot| !keep.contains(slot)).cloned().collect();
    for slot in old {
        let there = outputs.iter().any(|o| o.name == slot.1);
        if !(there && slot.0.leaves() && redraw_slot(&slot, cx)) {
            close(&slot, cx);
        }
    }
}

/// Tells a window that what it draws from has changed. False where it is not open yet.
fn redraw_slot(slot: &Slot, cx: &mut App) -> bool {
    let window = cx.global::<Windows>().open.get(slot).and_then(|open| open.window);
    if let Some(window) = window {
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, _| window.refresh());
        });
    }
    window.is_some()
}

/// Something outside the documents changed for a kind of window.
pub fn redraw(kind: Kind, cx: &mut App) {
    let slots: Vec<Slot> = cx.global::<Windows>().open.keys().filter(|s| s.0 == kind).cloned().collect();
    for slot in slots {
        redraw_slot(&slot, cx);
    }
}

/// A window that has folded away. Kept where it is wanted again by now.
pub fn gone(kind: Kind, output: SharedString, cx: &mut App) {
    cx.defer(move |cx| {
        settle(cx);
        let Some(out) = self::output(&output, cx) else { return };
        if !wanted(&out, cx).iter().any(|(k, _)| *k == kind) {
            close(&(kind, output), cx);
        }
    });
}

/// Gives what the start or a closed surface left free back to the system, once nothing has opened or closed for a while.
pub fn tidy(cx: &mut App) {
    static TURN: AtomicU64 = AtomicU64::new(0);
    let turn = TURN.fetch_add(1, Ordering::Relaxed) + 1;
    let after = cx.background_executor().clone();
    cx.background_spawn(async move {
        after.timer(Duration::from_secs(4)).await;
        if TURN.load(Ordering::Relaxed) == turn {
            unsafe extern "C" {
                fn malloc_trim(pad: usize) -> i32;
            }
            // SAFETY: glibc's own; it only returns free pages and may run beside other threads.
            unsafe { malloc_trim(0) };
        }
    })
    .detach();
}

fn close(slot: &Slot, cx: &mut App) {
    tidy(cx);
    let open = cx.global_mut::<Windows>().open.remove(slot);
    if let Some(window) = open.and_then(|open| open.window) {
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        });
    }
}

fn show(slot: Slot, spec: Spec, output: &Output, cx: &mut App) {
    let old = {
        let windows = cx.global_mut::<Windows>();
        windows.turn += 1;
        let turn = windows.turn;
        windows.open.insert(slot.clone(), Open { spec: spec.clone(), window: None, own: None, turn })
    };
    let out = output.clone();
    let name = output.name.clone();
    match slot.0.clone() {
        Kind::Bar(edge) => {
            open(slot, spec, out, move |window, cx| crate::bar::Bar::new(edge, name, window, cx), cx)
        }
        Kind::Catch => open(slot, spec, out, move |_, _| crate::desk::Catch::new(name), cx),
        Kind::Poster => open(slot, spec, out, move |_, _| crate::showcase::Poster::new(name), cx),
        Kind::Desk(side) => {
            open(slot, spec, out, move |window, cx| crate::desk::Desk::new(side, name, window, cx), cx)
        }
        Kind::Frame(edge) => {
            open(slot, spec, out, move |window, cx| crate::frame::Frame::new(edge, name, window, cx), cx)
        }
        Kind::Corners(foot) => {
            open(slot, spec, out, move |window, cx| crate::frame::Corners::new(foot, name, window, cx), cx)
        }
        Kind::Dock => open(slot, spec, out, move |window, cx| crate::dock::Dock::new(name, window, cx), cx),
        Kind::Away => open(slot, spec, out, move |window, cx| crate::sidebar::Away::new(name, window, cx), cx),
        Kind::Sidebar(side) => {
            open(slot, spec, out, move |window, cx| crate::sidebar::Sidebar::new(side, name, window, cx), cx)
        }
        Kind::Launcher => {
            open(slot, spec, out, move |window, cx| crate::launcher::Launcher::new(name, window, cx), cx)
        }
        Kind::Stage => open(slot, spec, out, move |window, cx| crate::stage::Stage::new(name, window, cx), cx),
        Kind::Toasts => open(slot, spec, out, move |window, cx| crate::notes::Toasts::new(name, window, cx), cx),
        Kind::Osd => open(slot, spec, out, move |window, cx| crate::osd::View::new(name, window, cx), cx),
        Kind::Peek => open(slot, spec, out, move |_, _| crate::peek::View::new(name), cx),
        Kind::Crowd => open(slot, spec, out, move |window, cx| crate::fit::View::new(name, window, cx), cx),
        Kind::Mod(id) => open(slot, spec, out, move |window, _| crate::mods::View::new(id, name, window), cx),
        Kind::Polkit => open(slot, spec, out, move |window, cx| crate::polkit::View::new(name, window, cx), cx),
        Kind::Lock => open(slot, spec, out, move |window, cx| crate::lock::Lock::new(name, window, cx), cx),
        Kind::Kit => open(slot, spec, out, crate::gallery::Gallery::new, cx),
    }
    // (the old one goes after the new one is asked for, so an edge is never empty for longer than it takes to map)
    if let Some(window) = old.and_then(|open| open.window) {
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        });
    }
}

fn namespace(kind: &Kind) -> &'static str {
    match kind {
        Kind::Bar(_) => "kurashi-bar",
        Kind::Catch => "kurashi-desk-catch",
        Kind::Poster => "kurashi-poster",
        Kind::Desk(_) => "kurashi-desktop",
        Kind::Frame(_) => "kurashi-frame",
        Kind::Corners(_) => "kurashi-corners",
        Kind::Dock => "kurashi-dock",
        Kind::Away => "kurashi-clickaway",
        Kind::Sidebar(_) => "kurashi-sidebar",
        Kind::Launcher => "kurashi-launcher",
        Kind::Stage => "kurashi-stage",
        Kind::Toasts => "kurashi-toasts",
        Kind::Osd => "kurashi-osd",
        Kind::Peek => "kurashi-peek",
        Kind::Crowd => "kurashi-bar-overflow",
        Kind::Mod(name) => name,
        Kind::Polkit => "kurashi-polkit",
        Kind::Lock => session_lock::NAMESPACE,
        Kind::Kit => "kurashi-kit",
    }
}

fn open<V: Render>(
    slot: Slot,
    spec: Spec,
    output: Output,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
    cx: &mut App,
) {
    let turn = cx.global::<Windows>().turn;
    let [top, right, bottom, left] = spec.margin.map(px);
    let options = WindowOptions {
        titlebar: None,
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.0), px(0.0)),
            size(px(spec.width), px(spec.height)),
        ))),
        focus: spec.keys != KeyboardInteractivity::None,
        // A layer surface is never the active window, and gpui draws an inactive one at 30 frames a second.
        inactive_frame_interval: None,
        low_power_frame_interval: None,
        thermal_frame_interval: None,
        display_id: Some(output.id),
        window_background: WindowBackgroundAppearance::Transparent,
        app_id: Some("kurashi-shell".into()),
        kind: WindowKind::LayerShell(LayerShellOptions {
            namespace: namespace(&slot.0).into(),
            layer: spec.layer,
            anchor: spec.anchor,
            exclusive_zone: Some(px(spec.zone)),
            exclusive_edge: None,
            margin: Some((top, right, bottom, left)),
            keyboard_interactivity: spec.keys,
        }),
        ..Default::default()
    };
    let of = slot.clone();
    let opened = cx.open_window(options, move |window, cx| {
        if let Some(open) = cx.global_mut::<Windows>().open.get_mut(&of).filter(|open| open.turn == turn) {
            open.own = Some(window.window_handle());
        }
        cx.new(|cx| build(window, cx))
    });
    cx.spawn(async move |cx| {
        let handle = match opened.await {
            Ok(handle) => handle,
            Err(error) => {
                log::error!("{:?} on {}: {error:#}", slot.0, slot.1);
                cx.update(|cx| cx.global_mut::<Windows>().open.remove(&slot));
                return;
            }
        };
        cx.update(|cx| {
            // Another window took the slot, or none is wanted any more, while this one opened.
            match cx.global_mut::<Windows>().open.get_mut(&slot) {
                Some(open) if open.turn == turn => open.window = Some(handle.into()),
                _ => {
                    let _ = handle.update(cx, |_, window, _| window.remove_window());
                }
            }
        });
    })
    .detach();
}
