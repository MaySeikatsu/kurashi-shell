//! What the views stand on: values that tell the windows which drew them when they change, windows that build their tree
//! again only then, and the way from an event on the screen to the closure a view hung on it.

use std::{
    any::{Any, TypeId},
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet, VecDeque},
    marker::PhantomData,
    ops::{Deref, DerefMut},
    rc::{Rc, Weak},
    time::{Duration, Instant},
};

use slint::ComponentHandle;
use wayland_client::protocol::wl_surface::WlSurface;

use crate::{
    Kit, Surface,
    a11y::Voice,
    el::{ClickEvent, Div, ElementId, IntoElement, KeyDownEvent, MouseButton, MouseEvent, ScrollEvent},
    look::Look,
    platform::{self, Mods, Press, Role, Win},
    tree::{Flat, Handlers, Mirror},
    units::{Bounds, Pixels, Point, Size, point, px, size},
};

type Job = Box<dyn FnOnce(&mut App)>;
type Release = Box<dyn FnOnce(&mut dyn Any, &mut App)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntityId(u64);

/// Everything the views share. There is one, and a closure that may change something is handed it.
pub struct App {
    entities: HashMap<u64, Option<Box<dyn Any>>>,
    globals: HashMap<TypeId, Box<dyn Any>>,
    jobs: VecDeque<Job>,
    observers: HashMap<u64, Vec<(Weak<()>, Rc<dyn Fn(&mut App)>)>>,
    told: Vec<u64>,
    used: RefCell<Option<HashSet<u64>>>,
    gone: Rc<RefCell<Vec<u64>>>,
    next: Cell<u64>,
    stop: bool,
    pub mods: Mods,
    pub caps: bool,
    on_outputs: Option<Rc<dyn Fn(&mut App)>>,
    releases: HashMap<u64, Release>,
    on_closed: Option<Rc<dyn Fn(WindowId, &mut App)>>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static LATE: RefCell<VecDeque<Job>> = const { RefCell::new(VecDeque::new()) };
    static SHOWN: RefCell<Vec<Rc<Shown>>> = const { RefCell::new(Vec::new()) };
}

/// Runs `f` with the app, then everything that follows from it. From inside such a call it runs after it.
pub fn enter(f: impl FnOnce(&mut App) + 'static) {
    let mut f = Some(f);
    let ran = APP.with(|app| {
        let Ok(mut app) = app.try_borrow_mut() else { return false };
        if let (Some(app), Some(f)) = (app.as_mut(), f.take()) {
            f(app);
            app.flush();
        }
        true
    });
    if !ran {
        LATE.with_borrow_mut(|late| late.push_back(Box::new(f.take().expect("not run yet"))));
        return;
    }
    while let Some(late) = LATE.with_borrow_mut(VecDeque::pop_front) {
        APP.with(|app| {
            if let Some(app) = app.borrow_mut().as_mut() {
                late(app);
                app.flush();
            }
        });
    }
}

pub fn start(f: impl FnOnce(&mut App) + 'static) {
    let app = App {
        entities: HashMap::new(),
        globals: HashMap::new(),
        jobs: VecDeque::new(),
        observers: HashMap::new(),
        told: Vec::new(),
        used: RefCell::new(None),
        gone: Rc::default(),
        next: Cell::new(1),
        stop: false,
        mods: Mods::default(),
        caps: false,
        on_outputs: None,
        releases: HashMap::new(),
        on_closed: None,
    };
    APP.with(|a| a.replace(Some(app)));
    enter(f);
}

impl App {
    fn turn(&self) -> u64 {
        self.next.set(self.next.get() + 1);
        self.next.get()
    }

    #[allow(clippy::new_ret_no_self, clippy::wrong_self_convention)]
    pub fn new<T: 'static>(&mut self, build: impl FnOnce(&mut Context<T>) -> T) -> Entity<T> {
        let id = self.turn();
        let entity = Entity { alive: Rc::new(Alive { id, gone: self.gone.clone() }), of: PhantomData };
        self.entities.insert(id, None);
        let value = build(&mut Context { app: self, weak: entity.downgrade() });
        self.entities.insert(id, Some(Box::new(value)));
        entity
    }

    pub fn set_global<T: 'static>(&mut self, value: T) {
        self.globals.insert(TypeId::of::<T>(), Box::new(value));
    }

    pub fn try_global<T: 'static>(&self) -> Option<&T> {
        self.globals.get(&TypeId::of::<T>())?.downcast_ref()
    }

    pub fn global<T: 'static>(&self) -> &T {
        self.try_global().unwrap_or_else(|| panic!("no {} yet", std::any::type_name::<T>()))
    }

    pub fn global_mut<T: 'static>(&mut self) -> &mut T {
        self.globals
            .get_mut(&TypeId::of::<T>())
            .and_then(|g| g.downcast_mut())
            .unwrap_or_else(|| panic!("no {} yet", std::any::type_name::<T>()))
    }

    pub fn default_global<T: Default + 'static>(&mut self) -> &mut T {
        self.globals.entry(TypeId::of::<T>()).or_insert_with(|| Box::new(T::default())).downcast_mut().unwrap()
    }

    /// After what runs now.
    pub fn defer(&mut self, f: impl FnOnce(&mut App) + 'static) {
        self.jobs.push_back(Box::new(f));
    }

    /// The windows that drew this value draw again.
    pub fn notify(&mut self, id: EntityId) {
        if !self.told.contains(&id.0) {
            self.told.push(id.0);
        }
    }

    /// The event ends here: the elements around this one do not get it.
    pub fn stop_propagation(&mut self) {
        self.stop = true;
    }

    fn observe_id(&mut self, id: u64, f: Rc<dyn Fn(&mut App)>) -> Subscription {
        let alive = Rc::new(());
        self.observers.entry(id).or_default().push((Rc::downgrade(&alive), f));
        Subscription(Some(alive))
    }

    pub fn observe<T: 'static>(
        &mut self,
        entity: &Entity<T>,
        f: impl Fn(Entity<T>, &mut App) + 'static,
    ) -> Subscription {
        let weak = entity.downgrade();
        self.observe_id(
            entity.alive.id,
            Rc::new(move |cx| {
                if let Some(entity) = weak.upgrade() {
                    f(entity, cx)
                }
            }),
        )
    }

    pub fn observe_displays(&mut self, f: impl Fn(&mut App) + 'static) {
        self.on_outputs = Some(Rc::new(f));
    }

    /// What happens to a window the compositor closed.
    pub fn on_closed(&mut self, f: impl Fn(WindowId, &mut App) + 'static) {
        self.on_closed = Some(Rc::new(f));
    }

    /// Runs `f` in `wait`, unless the task is dropped first.
    pub fn after(&self, wait: Duration, f: impl FnOnce(&mut App) + 'static) -> Task {
        let timer = slint::Timer::default();
        let f = Cell::new(Some(f));
        timer.start(slint::TimerMode::SingleShot, wait, move || {
            if let Some(f) = f.take() {
                enter(f);
            }
        });
        Task(timer)
    }

    /// The same, whatever happens to the one who asked.
    pub fn later(&self, wait: Duration, f: impl FnOnce(&mut App) + 'static) {
        slint::Timer::single_shot(wait, move || enter(f));
    }

    /// Runs `work` on a thread of its own, and `then` here with what it came to.
    pub fn work<R: Send + 'static>(
        &self,
        work: impl FnOnce() -> R + Send + 'static,
        then: impl FnOnce(R, &mut App) + 'static,
    ) {
        let back = self.reply(then);
        std::thread::spawn(move || back(work()));
    }

    /// A closure that may go to another thread and brings its value back here.
    pub fn reply<R: Send + 'static>(
        &self,
        then: impl FnOnce(R, &mut App) + 'static,
    ) -> impl FnOnce(R) + Send + 'static {
        thread_local!(static WAITING: RefCell<HashMap<u64, Box<dyn Any>>> = RefCell::default());
        type Then<R> = Box<dyn FnOnce(R, &mut App)>;
        let ticket = self.turn();
        WAITING.with_borrow_mut(|w| w.insert(ticket, Box::new(Box::new(then) as Then<R>)));
        let call = platform::caller();
        move |value: R| {
            call(Box::new(move || {
                let then = WAITING.with_borrow_mut(|w| w.remove(&ticket));
                if let Some(then) = then.and_then(|t| t.downcast::<Then<R>>().ok()) {
                    enter(move |cx| then(value, cx));
                }
            }));
        }
    }

    fn flush(&mut self) {
        loop {
            if let Some(job) = self.jobs.pop_front() {
                job(self);
                continue;
            }
            let told = std::mem::take(&mut self.told);
            let gone = std::mem::take(&mut *self.gone.borrow_mut());
            if told.is_empty() && gone.is_empty() {
                break;
            }
            for id in told {
                for shown in all() {
                    if shown.used.borrow().contains(&id) {
                        shown.dirty.set(true);
                    }
                }
                if let Some(list) = self.observers.get_mut(&id) {
                    list.retain(|(alive, _)| alive.strong_count() > 0);
                    for (_, f) in list.clone() {
                        f(self);
                    }
                }
            }
            for id in gone {
                self.observers.remove(&id);
                let mut value = self.entities.remove(&id).flatten();
                if let (Some(value), Some(f)) = (&mut value, self.releases.remove(&id)) {
                    f(&mut **value, self);
                }
            }
        }
    }

    pub fn open_window<V: Render>(
        &mut self,
        role: Role,
        namespace: &str,
        output: Option<u32>,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) -> Option<Window> {
        let (win, ui) =
            platform::open(role, namespace, output, || Surface::new().and_then(|ui| ui.show().map(|()| ui)))?;
        let ui = match ui {
            Ok(ui) => ui,
            Err(error) => {
                log::error!("{namespace}: {error}");
                return None;
            }
        };
        let mut window = Window {
            id: WindowId(self.turn()),
            win,
            state: Rc::new(State { ui: ui.as_weak(), ..Default::default() }),
        };
        let view = self.new(|cx| build(&mut window, cx));
        let id = view.alive.id;
        let shown = Rc::new(Shown {
            voice: Voice::new(window.id),
            window: window.clone(),
            ui,
            view: Box::new(move |window, cx| {
                view.update(cx, |view, cx| {
                    let el = view.render(window, cx);
                    el.into_any_element()
                })
            }),
            mirror: RefCell::default(),
            handlers: RefCell::default(),
            used: RefCell::new(HashSet::from([id])),
            stood: RefCell::default(),
            dirty: Cell::new(true),
            next: Cell::new(false),
            built: Cell::new(Instant::now()),
        });
        shown.wire();
        SHOWN.with_borrow_mut(|all| all.push(shown));
        Some(window)
    }
}

pub struct Task(#[allow(dead_code)] slint::Timer);

pub struct Subscription(Option<Rc<()>>);

impl Subscription {
    /// Holds for as long as the app runs.
    pub fn detach(mut self) {
        std::mem::forget(self.0.take());
    }
}

struct Alive {
    id: u64,
    gone: Rc<RefCell<Vec<u64>>>,
}

impl Drop for Alive {
    fn drop(&mut self) {
        self.gone.borrow_mut().push(self.id);
    }
}

/// A value the app keeps for as long as somebody holds one of these.
pub struct Entity<T> {
    alive: Rc<Alive>,
    of: PhantomData<fn() -> T>,
}

impl<T> Clone for Entity<T> {
    fn clone(&self) -> Self {
        Entity { alive: self.alive.clone(), of: PhantomData }
    }
}

pub struct WeakEntity<T> {
    alive: Weak<Alive>,
    of: PhantomData<fn() -> T>,
}

impl<T> Clone for WeakEntity<T> {
    fn clone(&self) -> Self {
        WeakEntity { alive: self.alive.clone(), of: PhantomData }
    }
}

impl<T: 'static> Entity<T> {
    pub fn entity_id(&self) -> EntityId {
        EntityId(self.alive.id)
    }

    pub fn downgrade(&self) -> WeakEntity<T> {
        WeakEntity { alive: Rc::downgrade(&self.alive), of: PhantomData }
    }

    /// Read while a window is built, it is what that window is drawn from.
    pub fn read<'a>(&self, cx: &'a App) -> &'a T {
        if let Some(used) = &mut *cx.used.borrow_mut() {
            used.insert(self.alive.id);
        }
        let value = cx.entities.get(&self.alive.id).and_then(Option::as_ref);
        value.and_then(|v| v.downcast_ref()).expect("read while it is being changed")
    }

    pub fn update<R>(&self, cx: &mut App, f: impl FnOnce(&mut T, &mut Context<T>) -> R) -> R {
        if let Some(used) = &mut *cx.used.borrow_mut() {
            used.insert(self.alive.id);
        }
        let mut value =
            cx.entities.get_mut(&self.alive.id).and_then(Option::take).expect("changed while it changes");
        let out = f(value.downcast_mut().unwrap(), &mut Context { app: cx, weak: self.downgrade() });
        cx.entities.insert(self.alive.id, Some(value));
        out
    }
}

impl<T: 'static> Entity<T> {
    pub fn read_with<R>(&self, cx: &App, f: impl FnOnce(&T, &App) -> R) -> R {
        f(self.read(cx), cx)
    }
}

impl<T: 'static> WeakEntity<T> {
    pub fn upgrade(&self) -> Option<Entity<T>> {
        Some(Entity { alive: self.alive.upgrade()?, of: PhantomData })
    }

    pub fn update<R>(&self, cx: &mut App, f: impl FnOnce(&mut T, &mut Context<T>) -> R) -> Option<R> {
        Some(self.upgrade()?.update(cx, f))
    }
}

/// The app, seen from one of its values.
pub struct Context<'a, T> {
    app: &'a mut App,
    weak: WeakEntity<T>,
}

impl<T> Deref for Context<'_, T> {
    type Target = App;
    fn deref(&self) -> &App {
        self.app
    }
}

impl<T> DerefMut for Context<'_, T> {
    fn deref_mut(&mut self) -> &mut App {
        self.app
    }
}

impl<T: 'static> Context<'_, T> {
    pub fn entity(&self) -> Entity<T> {
        self.weak.upgrade().expect("it is being used")
    }

    pub fn weak_entity(&self) -> WeakEntity<T> {
        self.weak.clone()
    }

    pub fn entity_id(&self) -> EntityId {
        self.entity().entity_id()
    }

    pub fn notify(&mut self) {
        let id = self.entity_id();
        self.app.notify(id);
    }

    /// What is done with the value once nobody holds it.
    pub fn on_release(&mut self, f: impl FnOnce(&mut T, &mut App) + 'static) {
        let Some(alive) = self.weak.alive.upgrade() else { return };
        let f = move |value: &mut dyn Any, cx: &mut App| {
            if let Some(value) = value.downcast_mut() {
                f(value, cx)
            }
        };
        self.app.releases.insert(alive.id, Box::new(f));
    }

    pub fn listener<E>(
        &self,
        f: impl Fn(&mut T, &E, &mut Window, &mut Context<T>) + 'static,
    ) -> impl Fn(&E, &mut Window, &mut App) + 'static {
        let weak = self.weak.clone();
        move |event, window, cx| {
            weak.update(cx, |this, cx| f(this, event, window, cx));
        }
    }

    pub fn observe<O: 'static>(
        &mut self,
        entity: &Entity<O>,
        f: impl Fn(&mut T, Entity<O>, &mut Context<T>) + 'static,
    ) -> Subscription {
        let weak = self.weak.clone();
        self.app.observe(entity, move |entity, cx| {
            weak.update(cx, |this, cx| f(this, entity, cx));
        })
    }

    pub fn after(&self, wait: Duration, f: impl FnOnce(&mut T, &mut Context<T>) + 'static) -> Task {
        let weak = self.weak.clone();
        self.app.after(wait, move |cx| {
            weak.update(cx, f);
        })
    }
}

pub trait Render: 'static + Sized {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowId(u64);

#[derive(Default)]
struct State {
    ui: slint::Weak<Surface>,
    again: Cell<bool>,
    focus_rev: Cell<i32>,
    focused: Cell<i32>,
    wished: Cell<i32>,
    clicks: Cell<Option<(Instant, i32, usize)>>,
    /// What the views keep by name from one build to the next, and whether this build asked for it.
    kept: RefCell<HashMap<(u64, TypeId), (Box<dyn Any>, bool)>>,
}

/// A window, to whoever draws in it or was pressed in it.
#[derive(Clone)]
pub struct Window {
    id: WindowId,
    win: Rc<Win>,
    state: Rc<State>,
}

/// What can have the keyboard: an editable field, or an element that names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusHandle(pub i32);

pub trait Focusable {
    fn focus_handle(&self, cx: &App) -> FocusHandle;
}

impl<T: Focusable + 'static> Focusable for Entity<T> {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.read(cx).focus_handle(cx)
    }
}

impl App {
    pub fn focus_handle(&mut self) -> FocusHandle {
        FocusHandle(-(self.turn() as i32) - 1)
    }

    pub fn quit(&self) {
        platform::quit();
    }
}

impl FocusHandle {
    pub fn is_focused(&self, window: &Window) -> bool {
        window.state.focused.get() == self.0
    }
}

impl Window {
    pub fn id(&self) -> WindowId {
        self.id
    }

    pub fn viewport_size(&self) -> Size<Pixels> {
        let (w, h) = self.win.size();
        size(px(w), px(h))
    }

    pub fn scale(&self) -> f32 {
        self.win.scale()
    }

    /// Builds the view again with the next frame.
    pub fn request_animation_frame(&self) {
        self.state.again.set(true);
    }

    /// Builds the view again as soon as it can be drawn.
    pub fn refresh(&self) {
        if let Some(shown) = find(self.id) {
            shown.dirty.set(true);
        }
    }

    pub fn is_window_hovered(&self) -> bool {
        self.win.hovered()
    }

    pub fn set_input_region(&self, rects: Option<&[Bounds<Pixels>]>) {
        self.win.set_input_region(rects);
    }

    pub fn set_blur(&self, rects: Vec<(i32, i32, i32, i32)>) {
        self.win.set_blur(rects);
    }

    pub fn set_title(&self, title: &str) {
        self.win.set_title(title);
    }

    pub fn grab_shortcuts(&self, on: bool) {
        self.win.grab_shortcuts(on);
    }

    pub fn place(&self, spec: &platform::Spec) {
        platform::place(&self.win, spec);
    }

    pub fn focus(&self, to: &FocusHandle, _: &mut App) {
        self.state.wished.set(to.0);
        self.state.focused.set(to.0);
        self.state.focus_rev.set(self.state.focus_rev.get() + 1);
        if let Some(ui) = self.state.ui.upgrade() {
            ui.global::<Kit>().set_focus(to.0);
            ui.global::<Kit>().set_focus_rev(self.state.focus_rev.get());
        }
    }

    pub fn focus_next(&self) {
        self.win.walk(false);
    }

    pub fn focus_prev(&self) {
        self.win.walk(true);
    }

    /// A value of the view's own under a name; it goes with the first build that does not ask for it.
    pub fn use_keyed_state<T: 'static>(
        &mut self,
        key: impl Into<ElementId>,
        cx: &mut App,
        build: impl FnOnce(&mut Window, &mut Context<T>) -> T,
    ) -> Entity<T> {
        let key = (key.into().0, TypeId::of::<T>());
        if let Some((entity, used)) = self.state.kept.borrow_mut().get_mut(&key) {
            *used = true;
            if let Some(entity) = entity.downcast_ref::<Entity<T>>() {
                return entity.clone();
            }
        }
        let entity = cx.new(|cx| build(self, cx));
        self.state.kept.borrow_mut().insert(key, (Box::new(entity.clone()), true));
        entity
    }

    pub fn remove_window(&self) {
        close(self.id);
    }

    /// The theme's part in what Slint draws by itself.
    pub fn dress(&self, l: &Look) {
        let Some(ui) = self.state.ui.upgrade() else { return };
        let kit = ui.global::<Kit>();
        kit.set_ring(l.ring.slint());
        kit.set_selected(l.selected.slint());
        kit.set_quick(l.quick() as i64);
        ui.set_family(l.family.clone());
        l.speak();
    }

    fn clicked(&self, id: i32) -> usize {
        let now = Instant::now();
        let count = match self.state.clicks.get() {
            Some((at, of, n)) if of == id && now - at < Duration::from_millis(400) => n + 1,
            _ => 1,
        };
        self.state.clicks.set(Some((now, id, count)));
        count
    }
}

struct Shown {
    voice: Voice,
    window: Window,
    ui: Surface,
    #[allow(clippy::type_complexity)]
    view: Box<dyn Fn(&mut Window, &mut App) -> Div>,
    mirror: RefCell<Mirror>,
    handlers: RefCell<Rc<Handlers>>,
    /// What the last build read.
    used: RefCell<HashSet<u64>>,
    /// Where the elements stand that want to know.
    stood: RefCell<HashMap<i32, Bounds<Pixels>>>,
    dirty: Cell<bool>,
    /// Something in it moves: it is built again for the next frame.
    next: Cell<bool>,
    built: Cell<Instant>,
}

fn all() -> Vec<Rc<Shown>> {
    SHOWN.with_borrow(Clone::clone)
}

fn find(id: WindowId) -> Option<Rc<Shown>> {
    SHOWN.with_borrow(|all| all.iter().find(|s| s.window.id == id).cloned())
}

fn on(surface: &WlSurface) -> Option<Rc<Shown>> {
    SHOWN.with_borrow(|all| all.iter().find(|s| s.window.win.surface() == surface).cloned())
}

pub fn close(id: WindowId) {
    let shown = SHOWN.with_borrow_mut(|all| {
        let at = all.iter().position(|s| s.window.id == id)?;
        Some(all.remove(at))
    });
    if let Some(shown) = shown {
        let _ = shown.ui.hide();
        shown.window.win.forget();
        // (it may be one of its own closures that closes it)
        slint::Timer::single_shot(Duration::ZERO, move || drop(shown));
    }
}

/// Builds the windows whose values changed and that can be drawn now.
pub fn turn() {
    enter(|_| {});
    // What a view measures of itself is known once it is laid out; it is built again before it is shown.
    for _ in 0..12 {
        let mut any = false;
        for shown in all() {
            let win = &shown.window.win;
            if !win.configured() || win.waiting() {
                continue;
            }
            if shown.next.get() && (win.fresh() || shown.built.get().elapsed() >= PACE) {
                shown.next.set(false);
                shown.dirty.set(true);
            }
            if shown.dirty.replace(false) {
                shown.build();
                win.settle();
                any = true;
            }
        }
        if !any {
            break;
        }
        slint::platform::update_timers_and_animations();
    }
}

/// Where a build changed nothing there is no frame to wait for, so a moving value is looked at again after this.
const PACE: Duration = Duration::from_millis(8);

/// When the loop must run again by itself; None while nothing moves.
pub fn wait() -> Option<Duration> {
    all()
        .iter()
        .filter(|s| s.window.win.configured() && !s.window.win.waiting())
        .filter_map(|s| {
            if s.dirty.get() {
                return Some(Duration::ZERO);
            }
            s.next.get().then(|| PACE.saturating_sub(s.built.get().elapsed()))
        })
        .min()
}

/// A picture that was being read is there.
pub fn refresh_all() {
    all().iter().for_each(|s| s.dirty.set(true));
}

pub fn resized(surface: &WlSurface) {
    if let Some(shown) = on(surface) {
        shown.dirty.set(true);
    }
}

pub fn hovered(surface: &WlSurface) {
    if let Some(shown) = on(surface) {
        shown.dirty.set(true);
    }
}

pub fn active(surface: &WlSurface, is: bool) {
    let Some(shown) = on(surface) else { return };
    shown.voice.focused(is);
    if is {
        let state = &shown.window.state;
        // (a field asked for before the window had the keyboard)
        state.focus_rev.set(state.focus_rev.get() + 1);
        shown.ui.global::<Kit>().set_focus_rev(state.focus_rev.get());
    }
}

/// What an assistive program asks of an element.
pub enum Wish {
    Press,
    Focus,
    Text(slint::SharedString),
    Level(f32),
}

pub fn wish(window: WindowId, id: i32, wish: Wish) {
    let Some(shown) = find(window) else { return };
    let middle = shown.window.viewport_size();
    let at = point(middle.width / 2.0, middle.height / 2.0);
    match wish {
        Wish::Press => shown.bubble(id, move |on, window, cx| {
            on.click.iter().for_each(|f| f(&ClickEvent { at, count: 1 }, window, cx));
        }),
        Wish::Focus => enter(move |cx| shown.window.focus(&FocusHandle(id), cx)),
        Wish::Text(text) => {
            shown.bubble(id, move |on, window, cx| on.edited.iter().for_each(|f| f(&text, window, cx)));
        }
        Wish::Level(v) => {
            shown.bubble(id, move |on, window, cx| on.level.iter().for_each(|f| f(v, true, window, cx)));
        }
    }
}

pub fn modifiers(surface: &WlSurface, mods: Mods, caps: bool) {
    let shown = on(surface);
    enter(move |cx| {
        let changed = (cx.mods, cx.caps) != (mods, caps);
        (cx.mods, cx.caps) = (mods, caps);
        if changed && let Some(shown) = shown {
            shown.dirty.set(true);
        }
    });
}

pub fn outputs_changed() {
    enter(|cx| {
        if let Some(f) = cx.on_outputs.clone() {
            f(cx);
        }
    });
}

pub fn closed(surface: &WlSurface) {
    if let Some(shown) = on(surface) {
        let id = shown.window.id;
        enter(move |cx| {
            if let Some(f) = cx.on_closed.clone() {
                f(id, cx);
            }
            close(id);
        });
    }
}

/// A key for the views: first to those that take it before the focused element, then to those it was left to.
pub fn key(surface: &WlSurface, press: &Press, capture: bool) -> bool {
    let Some(shown) = on(surface) else { return false };
    let handlers = shown.handlers.borrow().clone();
    let focused = shown.window.state.focused.get();
    let mut list: Vec<_> = handlers
        .keys
        .iter()
        .filter(|k| k.capture == capture && (!k.own || k.id == focused))
        .map(|k| k.f.clone())
        .collect();
    if !capture {
        list.reverse();
    }
    if list.is_empty() {
        return false;
    }
    let event = KeyDownEvent { keystroke: press.clone() };
    let taken = Rc::new(Cell::new(false));
    let told = taken.clone();
    let mut window = shown.window.clone();
    enter(move |cx| {
        cx.stop = false;
        for f in list {
            f(&event, &mut window, cx);
            if cx.stop {
                told.set(true);
                break;
            }
        }
        cx.stop = false;
    });
    taken.get()
}

impl Shown {
    fn build(self: &Rc<Self>) {
        let this = self.clone();
        enter(move |cx| {
            this.built.set(Instant::now());
            cx.used.replace(Some(HashSet::new()));
            let mut window = this.window.clone();
            window.state.again.set(false);
            window.state.kept.borrow_mut().values_mut().for_each(|k| k.1 = false);
            let el = (this.view)(&mut window, cx);
            let focus = window.state.focused.get();
            let tell = |flat: &Flat| {
                this.window.win.set_blank(!flat.shows());
                this.voice.show(flat, focus);
            };
            let handlers = this.mirror.borrow_mut().show(el, &this.ui, tell, &mut window, cx);
            let handlers = Rc::new(handlers);
            this.handlers.replace(handlers.clone());
            // Slint tells a place once; the closures of this build have not heard it yet.
            this.stood.borrow_mut().retain(|id, _| handlers.on.contains_key(id));
            let stood = this.stood.borrow().clone();
            for (id, bounds) in stood {
                handlers.on[&id].stands.iter().for_each(|f| f(bounds, &mut window, cx));
            }
            window.state.kept.borrow_mut().retain(|_, k| k.1);
            this.used.replace(cx.used.take().unwrap_or_default());
            this.next.set(window.state.again.replace(false));
        });
    }

    /// Runs the closures of an element and of those around it, from the inside out, until one stops it.
    fn bubble(&self, id: i32, run: impl Fn(&crate::tree::On, &mut Window, &mut App) + 'static) {
        let handlers = self.handlers.borrow().clone();
        let mut window = self.window.clone();
        enter(move |cx| {
            cx.stop = false;
            let mut at = Some(id);
            while let Some(on) = at.and_then(|id| handlers.on.get(&id)) {
                run(on, &mut window, cx);
                if cx.stop {
                    break;
                }
                at = on.parent;
            }
            cx.stop = false;
        });
    }

    fn wire(self: &Rc<Self>) {
        let kit = self.ui.global::<Kit>();
        let me = Rc::downgrade(self);
        macro_rules! on {
            ($set:ident, |$this:ident $(, $arg:ident)*| $body:expr) => {{
                let me = me.clone();
                kit.$set(move |$($arg),*| {
                    if let Some($this) = me.upgrade() {
                        $body
                    }
                });
            }};
        }
        on!(on_press, |this, id, x, y, key| {
            let count = if key { 1 } else { this.window.clicked(id) };
            let event = ClickEvent { at: point(px(x), px(y)), count };
            this.bubble(id, move |on, window, cx| on.click.iter().for_each(|f| f(&event, window, cx)));
        });
        on!(on_pointer, |this, id, kind, button, x, y| {
            let button = match button {
                0 => MouseButton::Left,
                1 => MouseButton::Right,
                2 => MouseButton::Middle,
                _ => MouseButton::Other,
            };
            let event = MouseEvent { position: point(px(x), px(y)) };
            this.bubble(id, move |on, window, cx| {
                let list = match kind {
                    0 => &on.down,
                    1 => &on.up,
                    _ => &on.moves,
                };
                for (of, f) in list {
                    if of.is_none_or(|of| of == button) || kind == 2 {
                        f(&event, window, cx);
                    }
                }
            });
        });
        on!(on_hover, |this, id, over| {
            this.bubble(id, move |on, window, cx| {
                on.hover.iter().for_each(|f| f(&over, window, cx));
                // (the innermost one that asks: a key inside a module does not)
                cx.stop = !on.hover.is_empty();
            });
        });
        on!(on_wheel, |this, id, dx, dy| {
            let event = ScrollEvent { delta: point(px(dx), px(dy)) };
            this.bubble(id, move |on, window, cx| on.wheel.iter().for_each(|f| f(&event, window, cx)));
        });
        on!(on_stands, |this, id, x, y, w, h| {
            let bounds = Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
            this.stood.borrow_mut().insert(id, bounds);
            let handlers = this.handlers.borrow().clone();
            let mut window = this.window.clone();
            enter(move |cx| {
                if let Some(on) = handlers.on.get(&id) {
                    if let Some(scroll) = &on.scroll {
                        scroll.stands(bounds);
                    }
                    on.stands.iter().for_each(|f| f(bounds, &mut window, cx));
                }
            });
        });
        on!(on_scrolled, |this, id, x, y, xw, xh| {
            let (at, room): (Point<Pixels>, Point<Pixels>) = (point(px(x), px(y)), point(px(xw), px(xh)));
            let handlers = this.handlers.borrow().clone();
            if let Some(scroll) = handlers.on.get(&id).and_then(|on| on.scroll.clone())
                && scroll.moved(at, room)
            {
                this.window.clone().refresh();
            }
        });
        on!(on_edited, |this, id, text| {
            this.bubble(id, move |on, window, cx| on.edited.iter().for_each(|f| f(&text, window, cx)));
        });
        on!(on_entered, |this, id| {
            this.bubble(id, |on, window, cx| on.entered.iter().for_each(|f| f(window, cx)));
        });
        on!(on_focused, |this, id, is| {
            let state = &this.window.state;
            if is {
                state.focused.set(id);
            } else if state.focused.get() == id {
                state.focused.set(state.wished.get().min(-1));
            }
            this.dirty.set(true);
        });
        on!(on_level, |this, id, value, done| {
            this.bubble(id, move |on, window, cx| on.level.iter().for_each(|f| f(value, done, window, cx)));
        });
        let me = me.clone();
        kit.on_paint(move |id, w, h, _| {
            let Some(this) = me.upgrade() else { return Default::default() };
            this.mirror.borrow().paint(id, w, h, this.window.scale())
        });
    }
}

impl std::fmt::Debug for Window {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.id)
    }
}
