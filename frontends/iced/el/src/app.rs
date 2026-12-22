//! Entities, their watchers and the shell's own tasks. Everything lives on the main thread; [`crate::host`] calls in here and
//! flushes what came of it ([`App::flush`]).

use std::{
    any::{Any, TypeId},
    cell::RefCell,
    marker::PhantomData,
    ops::{Deref, DerefMut},
    rc::{Rc, Weak},
};

use iced_core::window::Id;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::{
    element::{AnyElement, IntoElement, Render},
    host::{Command, LayerOptions, WindowOptions},
    picture::Pictures,
    style::SharedString,
    task::{BackgroundExecutor, Executor, Task},
    window::{FocusHandle, Window},
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct EntityId(pub(crate) u64);

struct Token {
    id: EntityId,
    dropped: Rc<RefCell<Vec<EntityId>>>,
}

impl Drop for Token {
    fn drop(&mut self) {
        self.dropped.borrow_mut().push(self.id);
    }
}

/// A value the app keeps for as long as a handle to it lives.
pub struct Entity<T> {
    token: Rc<Token>,
    of: PhantomData<fn() -> T>,
}

pub struct WeakEntity<T> {
    token: Weak<Token>,
    id: EntityId,
    of: PhantomData<fn() -> T>,
}

impl<T> Clone for Entity<T> {
    fn clone(&self) -> Self {
        Entity { token: self.token.clone(), of: PhantomData }
    }
}
impl<T> Clone for WeakEntity<T> {
    fn clone(&self) -> Self {
        WeakEntity { token: self.token.clone(), id: self.id, of: PhantomData }
    }
}
impl<T> PartialEq for Entity<T> {
    fn eq(&self, other: &Self) -> bool {
        self.token.id == other.token.id
    }
}
impl<T> std::fmt::Debug for Entity<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Entity({})", self.token.id.0)
    }
}

/// Whatever leads to the app: the app, a view's context, a task's.
pub trait AppContext {
    fn with_app<R>(&mut self, f: impl FnOnce(&mut App) -> R) -> R;

    /// An entity of the app (the name every view asks for it by).
    #[allow(clippy::new_ret_no_self, clippy::wrong_self_convention)]
    fn new<T: 'static>(&mut self, build: impl FnOnce(&mut Context<T>) -> T) -> Entity<T> {
        self.with_app(|app| app.insert(build))
    }
}

impl<T: 'static> Entity<T> {
    pub fn entity_id(&self) -> EntityId {
        self.token.id
    }
    pub fn downgrade(&self) -> WeakEntity<T> {
        WeakEntity { token: Rc::downgrade(&self.token), id: self.token.id, of: PhantomData }
    }
    pub fn read<'a>(&self, cx: &'a App) -> &'a T {
        cx.read(self.token.id)
    }
    pub fn read_with<C: AppContext, R>(&self, cx: &mut C, f: impl FnOnce(&T, &App) -> R) -> R {
        cx.with_app(|app| f(app.read(self.token.id), app))
    }
    pub fn update<C: AppContext, R>(&self, cx: &mut C, f: impl FnOnce(&mut T, &mut Context<T>) -> R) -> R {
        cx.with_app(|app| app.update_entity(self, f))
    }
}

impl<T: 'static> WeakEntity<T> {
    pub fn entity_id(&self) -> EntityId {
        self.id
    }
    pub fn upgrade(&self) -> Option<Entity<T>> {
        Some(Entity { token: self.token.upgrade()?, of: PhantomData })
    }
    pub fn update<C: AppContext, R>(
        &self,
        cx: &mut C,
        f: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> Result<R, Gone> {
        self.upgrade().map(|e| e.update(cx, f)).ok_or(Gone)
    }
}

/// The entity or the window is not there any more.
#[derive(Debug, Clone, Copy)]
pub struct Gone;

impl std::fmt::Display for Gone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("gone")
    }
}
impl std::error::Error for Gone {}

pub trait Global: 'static {}
pub trait EventEmitter<E> {}
pub trait Focusable {
    fn focus_handle(&self, cx: &App) -> FocusHandle;
}

impl<V: Focusable + 'static> Entity<V> {
    pub fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.read(cx).focus_handle(cx)
    }
}

type Watcher = Rc<RefCell<dyn FnMut(&mut App) -> bool>>;
type Listener = Rc<RefCell<dyn FnMut(&dyn Any, &mut App) -> bool>>;
type Release = Box<dyn FnOnce(&mut dyn Any, &mut App)>;
type Later = Box<dyn FnOnce(&mut App)>;

/// Ends its watch when it is dropped, unless detached.
#[must_use]
pub struct Subscription(Option<Rc<RefCell<bool>>>);

impl Subscription {
    pub fn detach(mut self) {
        self.0 = None;
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        if let Some(on) = self.0.take() {
            *on.borrow_mut() = false;
        }
    }
}

/// An output of the compositor.
#[derive(Debug, Clone, PartialEq)]
pub struct Display {
    pub id: u32,
    pub name: String,
    pub size: crate::Size,
    pub scale: f32,
}

pub struct App {
    next: u64,
    entities: FxHashMap<EntityId, Option<Box<dyn Any>>>,
    dropped: Rc<RefCell<Vec<EntityId>>>,
    globals: FxHashMap<TypeId, Box<dyn Any>>,
    watchers: FxHashMap<EntityId, Vec<Watcher>>,
    listeners: FxHashMap<EntityId, Vec<Listener>>,
    releases: FxHashMap<EntityId, Vec<Release>>,
    display_watchers: Vec<Watcher>,
    notified: Vec<(EntityId, Option<Id>)>,
    emitted: Vec<(EntityId, Box<dyn Any>)>,
    later: Vec<Later>,
    displays_changed: bool,
    /// What the window that is being drawn has read.
    pub(crate) reads: RefCell<Option<FxHashSet<EntityId>>>,
    /// The window that is being drawn: what changes while it draws is in that frame.
    pub(crate) drawing: Option<Id>,
    pub(crate) windows: FxHashMap<Id, Rc<RefCell<Window>>>,
    pub(crate) dirty: FxHashSet<Id>,
    pub(crate) commands: Vec<Command>,
    pub(crate) displays: Vec<Display>,
    pub(crate) executor: Executor,
    pub(crate) propagate: bool,
    pub(crate) clip_in: Option<String>,
    pub(crate) clip_out: Option<String>,
    pub(crate) assets: Rc<dyn AssetSource>,
    pub(crate) blur: bool,
    pub(crate) lock_root: Option<LockRoot>,
    /// The output each window is on, by its name, as the compositor said.
    pub(crate) outs: FxHashMap<Id, String>,
    pub(crate) pictures: Pictures,
    pub(crate) svgs: FxHashMap<SharedString, Option<iced_core::svg::Handle>>,
    this: Weak<RefCell<App>>,
}

pub(crate) type LockRoot = Rc<dyn Fn(&Display, &mut Window, &mut App) -> crate::window::Root>;

/// Where the pictures of an `svg().path(…)` come from.
pub trait AssetSource: 'static {
    fn load(&self, path: &str) -> Option<Vec<u8>>;
}

impl AssetSource for () {
    fn load(&self, _: &str) -> Option<Vec<u8>> {
        None
    }
}

impl App {
    pub(crate) fn new(executor: Executor, assets: Rc<dyn AssetSource>) -> Rc<RefCell<App>> {
        Rc::new_cyclic(|this| {
            RefCell::new(App {
                next: 0,
                entities: Default::default(),
                dropped: Default::default(),
                globals: Default::default(),
                watchers: Default::default(),
                listeners: Default::default(),
                releases: Default::default(),
                display_watchers: Vec::new(),
                notified: Vec::new(),
                emitted: Vec::new(),
                later: Vec::new(),
                displays_changed: false,
                reads: RefCell::new(None),
                drawing: None,
                windows: Default::default(),
                dirty: Default::default(),
                commands: Vec::new(),
                displays: Vec::new(),
                executor,
                propagate: true,
                clip_in: None,
                clip_out: None,
                assets,
                blur: false,
                lock_root: None,
                outs: Default::default(),
                pictures: Pictures::default(),
                svgs: Default::default(),
                this: this.clone(),
            })
        })
    }

    fn insert<T: 'static>(&mut self, build: impl FnOnce(&mut Context<T>) -> T) -> Entity<T> {
        self.next += 1;
        let id = EntityId(self.next);
        let entity = Entity { token: Rc::new(Token { id, dropped: self.dropped.clone() }), of: PhantomData };
        self.entities.insert(id, None);
        let value = build(&mut Context { app: self, weak: entity.downgrade() });
        self.entities.insert(id, Some(Box::new(value)));
        entity
    }

    fn read<T: 'static>(&self, id: EntityId) -> &T {
        self.saw(id);
        self.entities
            .get(&id)
            .and_then(|e| e.as_ref())
            .expect("an entity is read while it is being updated")
            .downcast_ref()
            .expect("an entity keeps its type")
    }

    pub(crate) fn saw(&self, id: EntityId) {
        if let Some(reads) = &mut *self.reads.borrow_mut() {
            reads.insert(id);
        }
    }

    fn update_entity<T: 'static, R>(
        &mut self,
        entity: &Entity<T>,
        f: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> R {
        let id = entity.token.id;
        let mut value =
            self.entities.get_mut(&id).and_then(Option::take).expect("an entity is updated inside its own update");
        let of = value.downcast_mut::<T>().expect("an entity keeps its type");
        let out = f(of, &mut Context { app: self, weak: entity.downgrade() });
        self.entities.insert(id, Some(value));
        out
    }

    pub fn notify(&mut self, id: EntityId) {
        let what = (id, self.drawing);
        if !self.notified.contains(&what) {
            self.notified.push(what);
        }
    }

    pub fn defer(&mut self, f: impl FnOnce(&mut App) + 'static) {
        self.later.push(Box::new(f));
    }

    fn watcher(list: &mut Vec<Watcher>, mut f: impl FnMut(&mut App) -> bool + 'static) -> Subscription {
        let on = Rc::new(RefCell::new(true));
        let still = on.clone();
        list.push(Rc::new(RefCell::new(move |app: &mut App| *still.borrow() && f(app))));
        Subscription(Some(on))
    }

    pub fn observe<T: 'static>(
        &mut self,
        entity: &Entity<T>,
        mut f: impl FnMut(Entity<T>, &mut App) + 'static,
    ) -> Subscription {
        let weak = entity.downgrade();
        Self::watcher(self.watchers.entry(entity.token.id).or_default(), move |app| {
            weak.upgrade().map(|e| f(e, app)).is_some()
        })
    }

    pub fn observe_displays(&mut self, mut f: impl FnMut(&mut App) + 'static) -> Subscription {
        Self::watcher(&mut self.display_watchers, move |app| {
            f(app);
            true
        })
    }

    pub fn subscribe<T: EventEmitter<E> + 'static, E: 'static>(
        &mut self,
        entity: &Entity<T>,
        mut f: impl FnMut(Entity<T>, &E, &mut App) + 'static,
    ) -> Subscription {
        let on = Rc::new(RefCell::new(true));
        let (still, weak) = (on.clone(), entity.downgrade());
        self.listeners.entry(entity.token.id).or_default().push(Rc::new(RefCell::new(
            move |event: &dyn Any, app: &mut App| {
                let Some(entity) = weak.upgrade().filter(|_| *still.borrow()) else { return false };
                if let Some(event) = event.downcast_ref::<E>() {
                    f(entity, event, app);
                }
                true
            },
        )));
        Subscription(Some(on))
    }

    /// Everything the last calls asked for, until nothing is left: watchers, events, deferred work, entities let go.
    pub(crate) fn flush(&mut self) {
        loop {
            if !self.notified.is_empty() {
                for (id, drawn) in std::mem::take(&mut self.notified) {
                    for (window, w) in &self.windows {
                        if Some(*window) != drawn && w.try_borrow().is_ok_and(|w| w.reads.contains(&id)) {
                            self.dirty.insert(*window);
                        }
                    }
                    if let Some(all) = self.watchers.remove(&id) {
                        let kept = self.call(all);
                        self.watchers.entry(id).or_default().splice(0..0, kept);
                    }
                }
            } else if std::mem::take(&mut self.displays_changed) {
                let all = std::mem::take(&mut self.display_watchers);
                let kept = self.call(all);
                self.display_watchers.splice(0..0, kept);
            } else if !self.emitted.is_empty() {
                for (id, event) in std::mem::take(&mut self.emitted) {
                    if let Some(all) = self.listeners.remove(&id) {
                        let mut kept = Vec::new();
                        for f in all {
                            if (f.borrow_mut())(&*event, self) {
                                kept.push(f);
                            }
                        }
                        self.listeners.entry(id).or_default().splice(0..0, kept);
                    }
                }
            } else if !self.later.is_empty() {
                for f in std::mem::take(&mut self.later) {
                    f(self);
                }
            } else {
                let dropped = std::mem::take(&mut *self.dropped.borrow_mut());
                if dropped.is_empty() {
                    break;
                }
                for id in dropped {
                    self.watchers.remove(&id);
                    self.listeners.remove(&id);
                    let mut value = self.entities.remove(&id).flatten();
                    for f in self.releases.remove(&id).into_iter().flatten() {
                        if let Some(value) = &mut value {
                            f(&mut **value, self);
                        }
                    }
                }
            }
        }
    }

    fn call(&mut self, all: Vec<Watcher>) -> Vec<Watcher> {
        let mut kept = Vec::new();
        for f in all {
            if (f.borrow_mut())(self) {
                kept.push(f);
            }
        }
        kept
    }

    pub(crate) fn set_displays(&mut self, displays: Vec<Display>) {
        if displays != self.displays {
            self.displays = displays;
            self.displays_changed = true;
        }
    }

    pub fn displays(&self) -> Vec<Display> {
        self.displays.clone()
    }

    /// The finest output's pixels to a logical one.
    pub(crate) fn scale(&self) -> f32 {
        self.displays.iter().map(|d| d.scale).fold(1.0, f32::max)
    }

    pub fn set_global<G: Global>(&mut self, global: G) {
        self.globals.insert(TypeId::of::<G>(), Box::new(global));
    }
    pub fn try_global<G: Global>(&self) -> Option<&G> {
        self.globals.get(&TypeId::of::<G>()).and_then(|g| g.downcast_ref())
    }
    pub fn global<G: Global>(&self) -> &G {
        self.try_global().unwrap_or_else(|| panic!("no global {}", std::any::type_name::<G>()))
    }
    pub fn global_mut<G: Global>(&mut self) -> &mut G {
        self.globals
            .get_mut(&TypeId::of::<G>())
            .and_then(|g| g.downcast_mut())
            .unwrap_or_else(|| panic!("no global {}", std::any::type_name::<G>()))
    }
    pub fn default_global<G: Global + Default>(&mut self) -> &mut G {
        self.globals.entry(TypeId::of::<G>()).or_insert_with(|| Box::new(G::default())).downcast_mut().unwrap()
    }

    pub fn to_async(&self) -> AsyncApp {
        AsyncApp { app: self.this.clone(), executor: self.executor.clone() }
    }

    pub fn spawn<R: 'static>(&self, f: impl AsyncFnOnce(&mut AsyncApp) -> R + 'static) -> Task<R> {
        let mut cx = self.to_async();
        self.executor.spawn(async move { f(&mut cx).await })
    }

    pub fn background_executor(&self) -> &BackgroundExecutor {
        self.executor.background()
    }

    pub fn background_spawn<R: Send + 'static>(&self, f: impl Future<Output = R> + Send + 'static) -> Task<R> {
        self.executor.background().spawn(f)
    }

    pub fn stop_propagation(&mut self) {
        self.propagate = false;
    }

    pub fn focus_handle(&self) -> FocusHandle {
        FocusHandle::new()
    }

    pub fn read_from_clipboard(&self) -> Option<String> {
        self.clip_in.clone()
    }
    pub fn write_to_clipboard(&mut self, text: String) {
        self.clip_out = Some(text);
    }

    /// Whether the compositor blurs what a window asks for.
    pub fn can_blur(&self) -> bool {
        self.blur
    }

    pub fn open_window<V: Render>(
        &mut self,
        options: WindowOptions,
        build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
    ) -> WindowHandle<V> {
        let id = Id::unique();
        let mut window = Window::new(id, options.guess());
        let view = build(&mut window, self);
        window.set_root(root(view.clone()));
        let any: Rc<dyn Any> = Rc::new(view.clone());
        window.view = Some(any);
        self.windows.insert(id, Rc::new(RefCell::new(window)));
        self.commands.push(Command::Open(id, options));
        WindowHandle { any: AnyWindowHandle { id }, of: PhantomData }
    }

    /// Puts an open layer window somewhere else, or gives it another size.
    pub fn set_layer(&mut self, window: AnyWindowHandle, from: &LayerOptions, to: &LayerOptions) {
        self.commands.push(Command::Change(window.id, from.clone(), to.clone()));
    }

    /// Asks the compositor to lock the session, with one of these views on every output.
    pub fn lock<V: Render>(&mut self, build: impl Fn(&Display, &mut Window, &mut App) -> Entity<V> + 'static) {
        self.lock_root = Some(Rc::new(move |display, window, cx| root(build(display, window, cx))));
        self.commands.push(Command::Lock);
    }

    /// Whether this process holds the lock, or has asked for it.
    pub fn locks(&self) -> bool {
        self.lock_root.is_some()
    }

    /// Ends the lock; its windows go with it.
    pub fn unlock(&mut self) {
        if self.lock_root.take().is_some() {
            self.commands.push(Command::Unlock);
        }
    }

    pub fn quit(&mut self) {
        self.commands.push(Command::Quit);
    }
}

fn root<V: Render>(view: Entity<V>) -> crate::window::Root {
    Rc::new(move |window, cx| draw_view(&view, window, cx))
}

pub(crate) fn draw_view<V: Render>(view: &Entity<V>, window: &mut Window, cx: &mut App) -> AnyElement {
    cx.saw(view.entity_id());
    view.update(cx, |view, cx| view.render(window, cx).into_any_element())
}

impl AppContext for App {
    fn with_app<R>(&mut self, f: impl FnOnce(&mut App) -> R) -> R {
        f(self)
    }
}

/// The app, seen from one entity.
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
impl<T> AppContext for Context<'_, T> {
    fn with_app<R>(&mut self, f: impl FnOnce(&mut App) -> R) -> R {
        f(self.app)
    }
}

impl<T: 'static> Context<'_, T> {
    pub fn entity_id(&self) -> EntityId {
        self.weak.id
    }
    pub fn weak_entity(&self) -> WeakEntity<T> {
        self.weak.clone()
    }
    pub fn entity(&self) -> Entity<T> {
        self.weak.upgrade().expect("an entity is there while it is updated")
    }
    pub fn notify(&mut self) {
        let id = self.weak.id;
        self.app.notify(id);
    }
    pub fn emit<E: 'static>(&mut self, event: E)
    where
        T: EventEmitter<E>,
    {
        self.app.emitted.push((self.weak.id, Box::new(event)));
    }
    pub fn listener<E: ?Sized>(
        &self,
        f: impl Fn(&mut T, &E, &mut Window, &mut Context<T>) + 'static,
    ) -> impl Fn(&E, &mut Window, &mut App) + 'static {
        let weak = self.weak.clone();
        move |event, window, cx| {
            let _ = weak.update(cx, |this, cx| f(this, event, window, cx));
        }
    }
    pub fn observe<U: 'static>(
        &mut self,
        entity: &Entity<U>,
        mut f: impl FnMut(&mut T, Entity<U>, &mut Context<T>) + 'static,
    ) -> Subscription {
        let weak = self.weak.clone();
        self.app.observe(entity, move |entity, app| {
            let _ = weak.update(app, |this, cx| f(this, entity, cx));
        })
    }
    pub fn subscribe<U: EventEmitter<E> + 'static, E: 'static>(
        &mut self,
        entity: &Entity<U>,
        mut f: impl FnMut(&mut T, Entity<U>, &E, &mut Context<T>) + 'static,
    ) -> Subscription {
        let weak = self.weak.clone();
        self.app.subscribe(entity, move |entity, event, app| {
            let _ = weak.update(app, |this, cx| f(this, entity, event, cx));
        })
    }
    /// Runs when the entity is let go, before it is dropped.
    pub fn on_release(&mut self, f: impl FnOnce(&mut T, &mut App) + 'static) -> Subscription {
        let id = self.weak.id;
        self.app.releases.entry(id).or_default().push(Box::new(move |value, app| {
            if let Some(value) = value.downcast_mut() {
                f(value, app);
            }
        }));
        Subscription(None)
    }
    pub fn spawn<R: 'static>(&self, f: impl AsyncFnOnce(WeakEntity<T>, &mut AsyncApp) -> R + 'static) -> Task<R> {
        let mut cx = self.app.to_async();
        let weak = self.weak.clone();
        self.app.executor.spawn(async move { f(weak, &mut cx).await })
    }
}

/// The app, seen from a task: reached between two awaits.
#[derive(Clone)]
pub struct AsyncApp {
    app: Weak<RefCell<App>>,
    executor: Executor,
}

impl AsyncApp {
    pub fn update<R>(&mut self, f: impl FnOnce(&mut App) -> R) -> R {
        self.with_app(f)
    }
    pub fn background_executor(&self) -> &BackgroundExecutor {
        self.executor.background()
    }
}

impl AppContext for AsyncApp {
    fn with_app<R>(&mut self, f: impl FnOnce(&mut App) -> R) -> R {
        // Tasks are only polled by the host, with the app free, and go before it does.
        let app = self.app.upgrade().expect("a task outlived the app");
        let mut app = app.borrow_mut();
        f(&mut app)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AnyWindowHandle {
    pub(crate) id: Id,
}

#[derive(Debug)]
pub struct WindowHandle<V> {
    any: AnyWindowHandle,
    of: PhantomData<fn() -> V>,
}

impl<V> Clone for WindowHandle<V> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<V> Copy for WindowHandle<V> {}

impl AnyWindowHandle {
    /// Fails for a window that is gone, and for one that is drawing or handling an event right now: defer it then.
    pub fn update<C: AppContext, R>(
        &self,
        cx: &mut C,
        f: impl FnOnce(&mut Window, &mut App) -> R,
    ) -> Result<R, Gone> {
        cx.with_app(|app| {
            let window = app.windows.get(&self.id).cloned().ok_or(Gone)?;
            let mut window = window.try_borrow_mut().map_err(|_| Gone)?;
            let out = f(&mut window, app);
            window.settle(app);
            Ok(out)
        })
    }
}

impl<V: 'static> WindowHandle<V> {
    pub fn update<C: AppContext, R>(
        &self,
        cx: &mut C,
        f: impl FnOnce(&mut V, &mut Window, &mut Context<V>) -> R,
    ) -> Result<R, Gone> {
        self.any.update(cx, |window, app| {
            let view = window.view.clone().and_then(|v| v.downcast::<Entity<V>>().ok()).ok_or(Gone)?;
            Ok(view.update(app, |view, cx| f(view, window, cx)))
        })?
    }
}

impl<V> From<WindowHandle<V>> for AnyWindowHandle {
    fn from(handle: WindowHandle<V>) -> Self {
        handle.any
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> Rc<RefCell<App>> {
        App::new(Executor::new(|| {}), Rc::new(()))
    }

    #[test]
    fn a_watcher_is_told_once_for_a_burst_and_ends_with_its_subscription() {
        let app = app();
        let cx = &mut *app.borrow_mut();
        let count = Rc::new(RefCell::new(0));
        let entity = cx.new(|_| 1);
        let told = count.clone();
        let sub = cx.observe(&entity, move |e, cx| *told.borrow_mut() += *e.read(cx));
        entity.update(cx, |v, cx| {
            *v = 5;
            cx.notify();
            cx.notify();
        });
        cx.flush();
        assert_eq!(*count.borrow(), 5);
        drop(sub);
        entity.update(cx, |_, cx| cx.notify());
        cx.flush();
        assert_eq!(*count.borrow(), 5);
    }

    #[test]
    fn a_released_entity_says_goodbye() {
        let app = app();
        let cx = &mut *app.borrow_mut();
        let last = Rc::new(RefCell::new(0));
        let told = last.clone();
        let entity = cx.new(|cx| {
            cx.on_release(move |v: &mut i32, _| *told.borrow_mut() = *v).detach();
            7
        });
        let weak = entity.downgrade();
        drop(entity);
        cx.flush();
        assert_eq!(*last.borrow(), 7);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn a_task_reaches_the_app_between_awaits() {
        let app = app();
        let entity = app.borrow_mut().new(|_| 0);
        let to = entity.clone();
        app.borrow()
            .spawn(async move |cx| {
                to.update(cx, |v, _| *v = 1);
                cx.background_executor().timer(std::time::Duration::from_millis(1)).await;
                to.update(cx, |v, _| *v = 2);
            })
            .detach();
        let executor = app.borrow().executor.clone();
        executor.run_ready();
        assert_eq!(*entity.read(&app.borrow()), 1);
        std::thread::sleep(std::time::Duration::from_millis(60));
        executor.run_ready();
        assert_eq!(*entity.read(&app.borrow()), 2);
    }
}
