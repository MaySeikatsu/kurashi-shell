//! Where all of it meets iced: one widget per window that draws the window's frame and hands it the events, and the program
//! that opens, changes and closes layer windows, plain ones and the lock's.

use std::{cell::RefCell, future::Future, rc::Rc, sync::Mutex};

use futures::{
    StreamExt,
    channel::mpsc,
    executor::{ThreadPool, ThreadPoolBuilder},
};
use iced_core::{
    Clipboard, Element, Event, InputMethod, Layout, Length as Fill, Rectangle, Renderer as _, Shell, Widget,
    clipboard, input_method, keyboard, layout, mouse,
    renderer::{self, Quad},
    touch,
    widget::{Operation, Tree},
    window::Id,
};
use iced_exwlshell::{
    BlurRegions, InputRegionActions,
    actions::{ExWlShellCustomAction as Do, ExWlShellCustomActionWithId as DoTo, IcedXdgWindowSettings},
    build_pattern::daemon,
    redraw::Scope,
    reexport::{BlurOption, BlurRegion, Extent, LayerSize, Margin, NewLayerShellSettings, OutputOption, PixelSize},
    settings::{ExWlSettings, LayerShellSettings, StartMode},
    shell::{self, ShellEvent, ShellInfo, ShellType},
};
use iced_graphics::{
    geometry::{self, Fill as Ink, Renderer as _, Stroke, frame::Backend as _},
    text::{Raw, Renderer as _},
};
use iced_renderer::Renderer;
use iced_runtime::Task;

pub use iced_exwlshell::reexport::{Anchor, KeyboardInteractivity, Layer};

use crate::{
    app::{App, AssetSource, Display},
    geometry::*,
    ink::Shot,
    input::{self, KeyDownEvent, Keystroke, ScrollDelta},
    style::CursorStyle,
    task::Executor,
    window::{Op, Painted, Window},
};

/// A window on a layer of an output.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerOptions {
    pub output: String,
    pub namespace: String,
    pub layer: Layer,
    pub anchor: Anchor,
    /// Zero: as long as the output, between the edges it is anchored to.
    pub size: Size,
    /// top, right, bottom, left
    pub margin: [f32; 4],
    pub zone: f32,
    pub keys: KeyboardInteractivity,
}

#[derive(Clone, Debug, PartialEq)]
pub enum WindowOptions {
    Layer(LayerOptions),
    /// One of the compositor's own windows.
    Plain {
        app_id: String,
        title: String,
        size: Size,
    },
}

impl WindowOptions {
    pub(crate) fn guess(&self) -> Size {
        match self {
            WindowOptions::Layer(l) => l.size,
            WindowOptions::Plain { size, .. } => *size,
        }
    }
}

pub(crate) enum Command {
    Open(Id, WindowOptions),
    Change(Id, LayerOptions, LayerOptions),
    Close(Id),
    Lock,
    Unlock,
    Quit,
}

fn extent(v: Pixels) -> Extent {
    if v.0 >= 1.0 { Extent::px(v.0.round() as u32) } else { Extent::Fill }
}
fn layer_size(s: Size) -> LayerSize {
    LayerSize { width: extent(s.width), height: extent(s.height) }
}
fn margin(m: [f32; 4]) -> Margin {
    let [top, right, bottom, left] = m.map(|v| v.round() as i32);
    Margin { top, right, bottom, left }
}

impl Command {
    fn actions(self, out: &mut Vec<Message>) {
        let mut push = |id: Option<Id>, action| out.push(Message::Do(DoTo::new(id, action)));
        match self {
            Command::Open(id, WindowOptions::Layer(l)) => {
                let settings = NewLayerShellSettings {
                    size: layer_size(l.size),
                    layer: l.layer,
                    anchor: l.anchor,
                    exclusive_zone: Some(l.zone.round() as i32),
                    margin: Some(margin(l.margin)),
                    keyboard_interactivity: l.keys,
                    output_option: OutputOption::OutputName(l.output),
                    events_transparent: false,
                    namespace: Some(l.namespace),
                    blur_option: BlurOption::None,
                };
                push(None, Do::NewLayerShell { settings, id });
            }
            Command::Open(id, WindowOptions::Plain { app_id, size, .. }) => {
                let settings = IcedXdgWindowSettings {
                    size: Some(PixelSize::px(size.width.0 as u32, size.height.0 as u32)),
                    client_side_decorations: false,
                    app_id: Some(app_id),
                    ..Default::default()
                };
                push(None, Do::NewBaseWindow { settings, id });
            }
            Command::Change(id, from, to) => {
                let id = Some(id);
                if from.layer != to.layer {
                    push(id, Do::LayerChange(to.layer));
                }
                if from.anchor != to.anchor || from.size != to.size {
                    push(id, Do::LayoutChange { anchor: to.anchor, size: layer_size(to.size) });
                }
                if from.margin != to.margin {
                    push(id, Do::MarginChange(margin(to.margin)));
                }
                if from.zone != to.zone {
                    push(id, Do::ExclusiveZoneChange(to.zone.round() as i32));
                }
                if from.keys != to.keys {
                    push(id, Do::KeyboardInteractivityChange(to.keys));
                }
            }
            Command::Close(id) => push(Some(id), Do::RemoveWindow),
            Command::Lock => push(None, Do::Lock),
            Command::Unlock => push(None, Do::UnLock),
            Command::Quit => out.push(Message::Quit),
        }
    }
}

#[derive(Debug, Clone)]
enum Message {
    /// A task is ready.
    Wake,
    /// The compositor has a window for us.
    Shell(ShellInfo),
    Do(DoTo),
    Quit,
}

impl TryFrom<Message> for DoTo {
    type Error = Message;
    fn try_from(message: Message) -> Result<Self, Message> {
        match message {
            Message::Do(action) => Ok(action),
            other => Err(other),
        }
    }
}

type Shared = Rc<RefCell<App>>;

struct Program {
    app: Shared,
    executor: Executor,
    quit_with_last: bool,
}

/// What the app asked for since the last time: windows, frames, the clipboard.
fn asked(app: &mut App, own: Option<Id>) -> (Vec<Message>, bool) {
    app.flush();
    let mut out = Vec::new();
    for command in std::mem::take(&mut app.commands) {
        if let Command::Close(id) = &command {
            app.windows.remove(id);
        }
        command.actions(&mut out);
    }
    let mut mine = false;
    for id in std::mem::take(&mut app.dirty) {
        if let Some(window) = app.windows.get(&id) {
            window.borrow_mut().stale = true;
        }
        if Some(id) == own {
            mine = true;
        } else if app.windows.contains_key(&id) {
            out.push(Message::Do(DoTo::new(Some(id), Do::RedrawWindow)));
        }
    }
    (out, mine)
}

impl Program {
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Quit => return iced_runtime::exit(),
            Message::Shell(info) => {
                // (what is told of the window comes first: its output)
                self.executor.run_ready();
                if info.shell == ShellType::SessionLock {
                    self.locked(info.window);
                }
            }
            Message::Wake | Message::Do(_) => self.executor.run_ready(),
        }
        let mut app = self.app.borrow_mut();
        let (out, _) = asked(&mut app, None);
        let clip = app.clip_out.take().map(iced_runtime::clipboard::write);
        // (one stream: what is asked for later comes later)
        let out = if out.is_empty() { Task::none() } else { Task::stream(futures::stream::iter(out)) };
        match clip {
            Some(clip) => Task::batch([out, clip]),
            None => out,
        }
    }

    fn locked(&self, id: Id) {
        let mut app = self.app.borrow_mut();
        let name = app.outs.get(&id).cloned();
        let on = app.displays.iter().find(|d| Some(&d.name) == name.as_ref()).or(app.displays.first()).cloned();
        let Some(display) = on else { return };
        if let Some(window) = crate::window::lock_window(id, &display, &mut app) {
            app.windows.insert(id, Rc::new(RefCell::new(window)));
        }
    }

    fn view(&self, id: Id) -> Element<'_, Message, iced_core::Theme, Renderer> {
        let window = self.app.borrow().windows.get(&id).cloned();
        Element::new(Host { app: self.app.clone(), window })
    }
}

/// What the compositor says of outputs and windows.
fn heard(event: ShellEvent, app: &mut App, quit_with_last: bool) {
    let display = |info: &shell::ExWlOutputInfo| {
        let (w, h) = info.info.logical_size.unwrap_or_default();
        let wide = info.info.modes.iter().find(|m| m.current).map_or(w, |m| m.dimensions.0.max(m.dimensions.1));
        Display {
            id: info.info.id,
            name: info.info.name.clone().unwrap_or_default(),
            size: size(px(w as f32), px(h as f32)),
            scale: (wide as f32 / w.max(h).max(1) as f32).max(1.0),
        }
    };
    match event {
        ShellEvent::OutputAdded(info) | ShellEvent::OutputUpdated(info) => {
            let new = display(&info);
            let mut all = app.displays();
            match all.iter_mut().find(|d| d.id == new.id) {
                Some(known) => *known = new,
                None => all.push(new),
            }
            // (one that has no size yet is told again)
            all.retain(|d| d.size.width.0 > 0.0 && !d.name.is_empty());
            app.set_displays(all);
        }
        ShellEvent::OutputRemoved(info) => {
            let mut all = app.displays();
            all.retain(|d| d.id != info.info.id);
            app.set_displays(all);
        }
        ShellEvent::WindowOutputChanged { window, output: Some(output) } => {
            app.outs.insert(window, output.info.name.clone().unwrap_or_default());
        }
        ShellEvent::Closed(id) => {
            app.outs.remove(&id);
            app.windows.remove(&id);
            if quit_with_last && app.windows.is_empty() {
                app.quit();
            }
        }
        ShellEvent::LockDenied | ShellEvent::LockedFinished => {
            if app.lock_root.take().is_some() {
                log::error!("the compositor refused the lock, or ended it");
            }
        }
        ShellEvent::Locked => log::info!("locked"),
        _ => {}
    }
}

/// iced's own tasks and streams: one thread is enough for them.
struct OneThread(ThreadPool);

impl iced_futures::Executor for OneThread {
    fn new() -> Result<Self, std::io::Error> {
        ThreadPoolBuilder::new().pool_size(1).name_prefix("iced").create().map(OneThread)
    }
    fn spawn(&self, future: impl Future<Output = ()> + Send + 'static) {
        self.0.spawn_ok(future);
    }
    fn block_on<T>(&self, future: impl Future<Output = T>) -> T {
        futures::executor::block_on(future)
    }
}

static WAKES: Mutex<Option<mpsc::UnboundedReceiver<()>>> = Mutex::new(None);

fn wakes(_: &u8) -> impl futures::Stream<Item = Message> + use<> {
    let rx = WAKES.lock().unwrap_or_else(|e| e.into_inner()).take();
    futures::stream::iter(rx).flatten().map(|()| Message::Wake)
}

pub struct Application {
    assets: Rc<dyn AssetSource>,
    quit_with_last: bool,
}

/// The application. It runs without a window as well as with some.
pub fn application() -> Application {
    Application { assets: Rc::new(()), quit_with_last: false }
}

impl Application {
    pub fn with_assets(self, assets: impl AssetSource) -> Self {
        Application { assets: Rc::new(assets), ..self }
    }
    pub fn quit_with_last_window(self, on: bool) -> Self {
        Application { quit_with_last: on, ..self }
    }

    pub fn run(self, start: impl FnOnce(&mut App) + 'static) -> Result<(), String> {
        crate::text::init();
        let (tx, rx) = mpsc::unbounded();
        *WAKES.lock().unwrap_or_else(|e| e.into_inner()) = Some(rx);
        let (told, tells) = shell::channel();
        let start = RefCell::new(Some(start));
        let Application { assets, quit_with_last } = self;
        let boot = move || {
            let tx = tx.clone();
            let executor = Executor::new(move || {
                let _ = tx.unbounded_send(());
            });
            let app = App::new(executor.clone(), assets.clone());
            {
                let mut app = app.borrow_mut();
                app.blur = blurs();
                // The compositor's news are read by a task of the app, so they are there before the first frame of a window.
                for recipe in iced_futures::subscription::into_recipes(tells.listen()) {
                    let mut events = recipe.stream(futures::stream::empty().boxed());
                    app.spawn(async move |cx| {
                        while let Some(event) = events.next().await {
                            cx.update(|app| heard(event, app, quit_with_last));
                        }
                    })
                    .detach();
                }
                if let Some(start) = start.borrow_mut().take() {
                    start(&mut app);
                }
            }
            let mut program = Program { app, executor, quit_with_last };
            let first = program.update(Message::Wake);
            (program, first)
        };
        let settings = ExWlSettings {
            layer_settings: LayerShellSettings { start_mode: StartMode::Background, ..Default::default() },
            shell_broadcast: told,
            ..Default::default()
        };
        daemon(boot, "kurashi", Program::update, Program::view)
            .style(|_, _| iced_core::theme::Style {
                background_color: iced_core::Color::TRANSPARENT,
                text_color: iced_core::Color::WHITE,
            })
            .subscription(|_: &Program| iced_futures::Subscription::run_with(0_u8, wakes))
            .title(|program: &Program, _| program.quit_with_last.then(|| "Kurashi".to_owned()))
            .on_new_shell(|info| Some(Message::Shell(info)))
            .redraw_scope(|_| Scope::None)
            .executor::<OneThread>()
            .antialiasing(true)
            .wl_settings(settings)
            .run()
            .map_err(|error| format!("{error:?}"))
    }
}

/// Whether the compositor blurs behind a surface: asked once, on a connection of its own.
fn blurs() -> bool {
    use wayland_client::{
        Connection, Dispatch, QueueHandle,
        globals::{GlobalListContents, registry_queue_init},
        protocol::wl_registry,
    };
    struct Nothing;
    impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Nothing {
        fn event(
            _: &mut Self,
            _: &wl_registry::WlRegistry,
            _: wl_registry::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }
    let Ok(conn) = Connection::connect_to_env() else { return false };
    let Ok((globals, _queue)) = registry_queue_init::<Nothing>(&conn) else { return false };
    let on =
        globals.contents().with_list(|all| all.iter().any(|g| g.interface == "ext_background_effect_manager_v1"));
    if !on {
        log::info!("the compositor has no ext-background-effect-v1: surfaces are drawn without blur");
    }
    on
}

/// The whole of a window, as iced sees it.
struct Host {
    app: Shared,
    window: Option<Rc<RefCell<Window>>>,
}

impl Host {
    /// One turn with the window and the app, and what came of it.
    fn turn(
        &self,
        shell: &mut Shell<'_, Message>,
        clipboard: &mut dyn Clipboard,
        f: impl FnOnce(&mut Window, &mut App),
    ) {
        let Some(window) = &self.window else { return };
        let mut app = self.app.borrow_mut();
        let id = {
            let mut window = window.borrow_mut();
            f(&mut window, &mut app);
            window.settle(&mut app);
            window.id
        };
        let (out, mine) = asked(&mut app, Some(id));
        out.into_iter().for_each(|message| shell.publish(message));
        if mine {
            shell.request_redraw();
        }
        if let Some(text) = app.clip_out.take() {
            clipboard.write(clipboard::Kind::Standard, text);
        }
    }

    fn frame(&self, whole: Rectangle, shell: &mut Shell<'_, Message>, clipboard: &mut dyn Clipboard) {
        self.turn(shell, clipboard, |window, app| {
            let now = size(px(whole.width), px(whole.height));
            if std::mem::take(&mut window.only_ink) && !window.stale && window.size == now {
                return;
            }
            window.size = now;
            window.draw(app);
            window.hover_changes(app);
        });
        let Some(window) = &self.window else { return };
        let mut window = window.borrow_mut();
        // (ink moves without the views: what they drew stands)
        window.only_ink = !window.raf && window.wet();
        if window.raf || window.only_ink {
            shell.request_redraw();
        }
        if let Some((place, secret)) = window.writes(&self.app.borrow()) {
            let purpose = if secret { input_method::Purpose::Secure } else { input_method::Purpose::Normal };
            shell.request_input_method::<String>(&InputMethod::Enabled {
                cursor: place.iced(),
                purpose,
                preedit: None,
            });
        }
    }

    fn mouse(&self, event: &mouse::Event, at: mouse::Cursor, window: &mut Window, app: &mut App) -> bool {
        match event {
            mouse::Event::CursorMoved { position } => {
                window.mouse_to(Some(point(px(position.x), px(position.y))), app);
            }
            mouse::Event::CursorLeft => window.mouse_to(None, app),
            mouse::Event::ButtonPressed(b) => window.mouse_down(input::button(*b), app),
            mouse::Event::ButtonReleased(b) => window.mouse_up(input::button(*b), app),
            mouse::Event::WheelScrolled { delta } => {
                let delta = match *delta {
                    mouse::ScrollDelta::Lines { x, y } => ScrollDelta::Lines(point(x, y)),
                    mouse::ScrollDelta::Pixels { x, y } => ScrollDelta::Pixels(point(px(x), px(y))),
                };
                window.scrolled(delta, app);
            }
            // (it says no place: a press without a move before it would hit nothing)
            mouse::Event::CursorEntered => {
                let at = at.position().map(|p| point(px(p.x), px(p.y)));
                window.mouse_to(at, app);
            }
        }
        true
    }

    fn key(&self, event: &keyboard::Event, window: &mut Window, app: &mut App) -> bool {
        match event {
            keyboard::Event::KeyPressed { key, modifiers, text, repeat, .. } => {
                let modifiers = input::modifiers(*modifiers);
                if *key == keyboard::Key::Named(keyboard::key::Named::CapsLock) {
                    let on = !window.capslock().on;
                    window.modifiers_to(modifiers, on, app);
                    return true;
                }
                // (nobody says whether it was on before: a letter's case does)
                let caps = text.as_deref().and_then(|t| input::caps(t, modifiers.shift));
                if let Some(on) = caps.filter(|on| *on != window.capslock().on) {
                    window.modifiers_to(modifiers, on, app);
                }
                let Some(key) = input::key_name(key) else { return false };
                let key_char = text.as_ref().map(|t| t.to_string()).filter(|t| !t.chars().any(char::is_control));
                let keystroke = Keystroke { modifiers, key, key_char };
                window.key_down(KeyDownEvent { keystroke, is_held: *repeat }, app);
            }
            keyboard::Event::ModifiersChanged(m) => {
                let on = window.capslock().on;
                window.modifiers_to(input::modifiers(*m), on, app);
            }
            keyboard::Event::KeyReleased { .. } => return false,
        }
        true
    }
}

fn pastes(event: &Event) -> bool {
    use keyboard::{Key, key::Named};
    matches!(event, Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
    if match key {
        Key::Character(c) => modifiers.control() && c.eq_ignore_ascii_case("v"),
        Key::Named(Named::Insert | Named::Paste) => true,
        _ => false,
    })
}

impl Widget<Message, iced_core::Theme, Renderer> for Host {
    fn size(&self) -> iced_core::Size<Fill> {
        iced_core::Size { width: Fill::Fill, height: Fill::Fill }
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        if let Event::Window(iced_core::window::Event::RedrawRequested(_)) = event {
            return self.frame(layout.bounds(), shell, clipboard);
        }
        if pastes(event) {
            self.app.borrow_mut().clip_in = clipboard.read(clipboard::Kind::Standard);
        }
        let mut took = false;
        self.turn(shell, clipboard, |window, app| {
            took = match event {
                Event::Mouse(event) => self.mouse(event, cursor, window, app),
                Event::Touch(event) => {
                    let to = |p: &iced_core::Point| Some(point(px(p.x), px(p.y)));
                    match event {
                        touch::Event::FingerPressed { position, .. } => {
                            window.mouse_to(to(position), app);
                            window.mouse_down(input::MouseButton::Left, app);
                        }
                        touch::Event::FingerMoved { position, .. } => window.mouse_to(to(position), app),
                        touch::Event::FingerLifted { .. } => {
                            window.mouse_up(input::MouseButton::Left, app);
                            window.mouse_to(None, app);
                        }
                        touch::Event::FingerLost { .. } => window.mouse_to(None, app),
                    }
                    true
                }
                Event::Keyboard(event) => self.key(event, window, app),
                Event::InputMethod(event) => {
                    match event {
                        input_method::Event::Preedit(text, selected) => {
                            window.composed(text, selected.clone(), app)
                        }
                        input_method::Event::Commit(text) => window.typed(text, app),
                        input_method::Event::Opened | input_method::Event::Closed => {}
                    }
                    true
                }
                Event::Window(event) => {
                    match event {
                        iced_core::window::Event::Focused => window.has_keyboard(true),
                        iced_core::window::Event::Unfocused => window.has_keyboard(false),
                        _ => {}
                    }
                    false
                }
            };
        });
        if took {
            shell.capture_event();
        }
    }

    fn operate(&mut self, _: &mut Tree, layout: Layout<'_>, _: &Renderer, operation: &mut dyn Operation) {
        let Some(window) = &self.window else { return };
        let window = window.borrow();
        let bounds = layout.bounds();
        // (an empty rectangle for none: no regions at all would leave the ones from before)
        let mut blur: Vec<BlurRegion> = window
            .blur
            .iter()
            .map(|[x, y, width, height]| BlurRegion { x: *x, y: *y, width: *width, height: *height })
            .collect();
        if blur.is_empty() {
            blur.push(BlurRegion::default());
        }
        if self.app.borrow().blur {
            operation.custom(None, bounds, &mut BlurRegions(blur));
        }
        if let Some(input) = &window.input {
            use iced_exwlshell::IntoRegionAction;
            let mut region: Vec<_> = input.iter().filter_map(|b| b.iced().to_add().ok()).collect();
            if region.is_empty() {
                region.extend(Rectangle::default().to_add().ok());
            }
            operation.custom(None, bounds, &mut InputRegionActions(region));
        }
    }

    fn mouse_interaction(
        &self,
        _: &Tree,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        let cursor = self.window.as_ref().and_then(|w| w.borrow().pointer());
        match cursor {
            None => mouse::Interaction::None,
            Some(CursorStyle::Arrow) => mouse::Interaction::Idle,
            Some(CursorStyle::PointingHand) => mouse::Interaction::Pointer,
            Some(CursorStyle::IBeam) => mouse::Interaction::Text,
            Some(CursorStyle::Crosshair) => mouse::Interaction::Crosshair,
            Some(CursorStyle::Grab) => mouse::Interaction::Grab,
            Some(CursorStyle::Grabbing) => mouse::Interaction::Grabbing,
            Some(CursorStyle::ResizeColumn) => mouse::Interaction::ResizingHorizontally,
            Some(CursorStyle::ResizeRow) => mouse::Interaction::ResizingVertically,
        }
    }

    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        _: &iced_core::Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        if let Some(window) = &self.window {
            paint(&window.borrow().ops, layout.bounds(), renderer);
        }
    }
}

/// In which order iced draws the kinds of one layer.
fn kind(op: &Op) -> usize {
    match op {
        Op::Quad { .. } => 0,
        Op::Path { .. } => 1,
        Op::Ink { .. } => 2,
        Op::Svg { .. } | Op::Image { .. } => 3,
        Op::Text { .. } => 4,
    }
}

/// A frame's operations in as few layers as keep their order: iced draws all quads of a layer, then all paths, ink, pictures
/// and text, so what lies on something of a later kind needs a layer of its own.
fn layers(ops: &[Painted], whole: Bounds) -> Vec<(Bounds, std::ops::Range<usize>)> {
    let mut out: Vec<(Bounds, std::ops::Range<usize>)> = Vec::new();
    let mut seen: [Vec<Bounds>; 5] = Default::default();
    for (i, painted) in ops.iter().enumerate() {
        let k = kind(&painted.op);
        let fits = out.last().is_some_and(|(clip, _)| match painted.clip {
            Some(cut) => cut == *clip,
            None => clip.intersect(&painted.bounds) == painted.bounds,
        });
        let hidden = || seen[k + 1..].iter().flatten().any(|b| b.intersects(&painted.bounds));
        if !fits || hidden() {
            out.push((painted.clip.unwrap_or(whole), i..i));
            seen.iter_mut().for_each(Vec::clear);
        }
        seen[k].push(painted.bounds);
        if let Some((_, range)) = out.last_mut() {
            range.end = i + 1;
        }
    }
    out
}

fn paint(ops: &[Painted], whole: Rectangle, renderer: &mut Renderer) {
    let all = Bounds::new(Point::default(), size(px(whole.width), px(whole.height)));
    for (clip, range) in layers(ops, all) {
        // (to whole pixels, outwards: the software renderer would drop the ones that are cut)
        let (a, b) = (clip.origin, clip.bottom_right());
        let clip = Bounds::from_corners(
            point(px(a.x.0.floor()), px(a.y.0.floor())),
            point(px(b.x.0.ceil()), px(b.y.0.ceil())),
        )
        .iced();
        renderer.start_layer(clip);
        for painted in &ops[range] {
            draw(&painted.op, painted.bounds, clip, whole, renderer);
        }
        renderer.end_layer();
    }
}

fn radius(c: &Corners) -> iced_core::border::Radius {
    iced_core::border::Radius {
        top_left: c.top_left.0,
        top_right: c.top_right.0,
        bottom_right: c.bottom_right.0,
        bottom_left: c.bottom_left.0,
    }
}

fn draw(op: &Op, seen: Bounds, clip: Rectangle, whole: Rectangle, renderer: &mut Renderer) {
    match op {
        Op::Quad { bounds, fill, radii, border, shadow } => {
            let (width, color) = border.map_or((0.0, iced_core::Color::TRANSPARENT), |(w, c)| (w, c.iced()));
            let quad = Quad {
                bounds: bounds.iced(),
                border: iced_core::Border { color, width, radius: radius(radii) },
                shadow: shadow.map_or(Default::default(), |s| iced_core::Shadow {
                    color: s.color.iced(),
                    offset: iced_core::Vector::new(s.offset.x.0, s.offset.y.0),
                    blur_radius: s.blur_radius.0,
                }),
                snap: true,
            };
            renderer.fill_quad(quad, fill.iced());
        }
        Op::Text { shaped, at, color } => renderer.fill_raw(Raw {
            buffer: std::sync::Arc::downgrade(&shaped.buffer),
            position: iced_core::Point::new(at.x.0, at.y.0),
            color: color.iced(),
            clip_bounds: clip,
        }),
        Op::Svg { handle, bounds, color, opacity } => {
            use iced_core::svg::Renderer as _;
            let color = color.map(|c| c.iced());
            let svg = iced_core::Svg {
                handle: handle.clone(),
                color,
                rotation: iced_core::Radians(0.0),
                opacity: *opacity,
            };
            renderer.draw_svg(svg, bounds.iced(), clip);
        }
        Op::Image { handle, bounds, radii, opacity } => {
            use iced_core::image::Renderer as _;
            let image = iced_core::Image::new(handle.clone()).opacity(*opacity);
            let image = iced_core::Image { border_radius: radius(radii), snap: true, ..image };
            renderer.draw_image(image, bounds.iced(), clip);
        }
        Op::Path { path, fill } => {
            let mut frame = renderer.new_frame(whole);
            let style = match fill {
                Background::Solid(c) => geometry::Style::Solid(c.iced()),
                Background::Linear { angle, stops } => {
                    let (from, to) = iced_core::Radians(angle.to_radians()).to_distance(&seen.iced());
                    let line = stops.iter().fold(geometry::gradient::Linear::new(from, to), |line, s| {
                        line.add_stop(s.percentage.clamp(0.0, 1.0), s.color.iced())
                    });
                    geometry::Style::Gradient(line.into())
                }
            };
            match path.stroke {
                Some(width) => frame.stroke(&path.path, Stroke { style, width, ..Default::default() }),
                None => frame.fill(&path.path, Ink { style, ..Default::default() }),
            }
            renderer.draw_geometry(frame.into_geometry());
        }
        Op::Ink { sheet, card, wash, opacity, words } => {
            let size = [card.size.width.0, card.size.height.0];
            match renderer {
                iced_renderer::fallback::Renderer::Primary(gpu) => {
                    use iced_renderer::wgpu::primitive::Renderer as _;
                    let from = seen.origin - card.origin;
                    let part = [from.x.0, from.y.0, seen.size.width.0, seen.size.height.0];
                    let (sheet, words) = (sheet.clone(), words.clone());
                    gpu.draw_primitive(
                        seen.iced(),
                        Shot { sheet, wash: *wash, part, size, opacity: *opacity, words },
                    );
                }
                iced_renderer::fallback::Renderer::Secondary(plain) => {
                    use iced_core::image::Renderer as _;
                    // (it has no front: it fades in while one would run)
                    let come = wash.front.map_or(1.0, |f| (f.1 / size[0].max(size[1])).clamp(0.0, 1.0));
                    let image = iced_core::Image::new(sheet.still(wash, size, words)).opacity(*opacity * come);
                    let image = iced_core::Image { snap: true, ..image };
                    plain.draw_image(image, card.iced(), clip);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(x: f32) -> Painted {
        let bounds = Bounds::new(point(px(x), px(0.0)), size(px(10.0), px(10.0)));
        let fill = black().into();
        Painted {
            op: Op::Quad { bounds, fill, radii: Corners::default(), border: None, shadow: None },
            bounds,
            clip: None,
        }
    }
    fn picture(x: f32) -> Painted {
        let bounds = Bounds::new(point(px(x), px(0.0)), size(px(10.0), px(10.0)));
        let handle = iced_core::svg::Handle::from_memory(b"" as &[u8]);
        Painted { op: Op::Svg { handle, bounds, color: None, opacity: 1.0 }, bounds, clip: None }
    }

    #[test]
    fn only_what_lies_on_a_later_kind_opens_a_layer() {
        let whole = Bounds::new(Point::default(), size(px(100.0), px(100.0)));
        // Two buttons side by side, each with its icon: one layer.
        assert_eq!(layers(&[quad(0.0), picture(0.0), quad(20.0), picture(20.0)], whole).len(), 1);
        // A quad on an icon: a second.
        assert_eq!(layers(&[quad(0.0), picture(0.0), quad(5.0)], whole).len(), 2);
        let mut cut = quad(0.0);
        cut.clip = Some(Bounds::new(Point::default(), size(px(5.0), px(5.0))));
        assert_eq!(layers(&[quad(20.0), cut, quad(40.0)], whole).len(), 3);
    }

    #[test]
    fn a_changed_window_is_told_only_what_changed() {
        let from = LayerOptions {
            output: "A".into(),
            namespace: "n".into(),
            layer: Layer::Top,
            anchor: Anchor::Top,
            size: size(px(10.0), px(10.0)),
            margin: [0.0; 4],
            zone: 0.0,
            keys: KeyboardInteractivity::None,
        };
        let mut out = Vec::new();
        let to = LayerOptions { size: size(px(10.0), px(30.0)), zone: 30.0, ..from.clone() };
        Command::Change(Id::unique(), from.clone(), to).actions(&mut out);
        assert_eq!(out.len(), 2);
        out.clear();
        Command::Change(Id::unique(), from.clone(), from).actions(&mut out);
        assert!(out.is_empty());
    }
}
