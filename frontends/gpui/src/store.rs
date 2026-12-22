//! The daemon's documents as gpui entities. A view reads a document while it renders: gpui redraws the window when that
//! entity changes, and [`Base`] keeps a subscription for exactly what the last frame read, so what is not drawn is not
//! subscribed (Ma).

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashMap},
    rc::Rc,
    sync::{Arc, OnceLock},
};

use futures::{StreamExt, channel::mpsc, channel::oneshot};
use gpui::{App, AppContext, Bounds, Entity, EntityId, Global, Pixels, SharedString, Task, Window};
use kurashi_client::{Client, Event, Layout, LinkState, Options, Strings, Value, Watch, client::Reply};

use crate::{blur::Region, look::Look, motion::Motion};

/// The documents every surface needs, held for as long as the shell runs.
const HELD: [&str; 10] = [
    "theme",
    "i18n",
    "runtime.layout",
    "runtime.ui",
    "mods",
    "config",
    "svc.workspaces",
    "svc.notifications",
    "runtime.osd",
    "runtime.lock",
];

pub struct Doc(Option<Arc<Value>>);

pub struct Shell {
    client: Client,
    docs: HashMap<Arc<str>, Entity<Doc>>,
    link: Entity<LinkState>,
    look: Option<Rc<Look>>,
    strings: Option<(usize, Rc<Strings>)>,
    layout: Option<(usize, Rc<Layout>)>,
    _held: Vec<Watch>,
}

impl Global for Shell {}

thread_local! {
    static USED: RefCell<Option<BTreeSet<Arc<str>>>> = const { RefCell::new(None) };
}

fn null() -> Arc<Value> {
    static NULL: OnceLock<Arc<Value>> = OnceLock::new();
    NULL.get_or_init(|| Arc::new(Value::Null)).clone()
}

pub fn start(cx: &mut App) {
    let (tx, rx) = mpsc::unbounded::<Event>();
    let client = Client::start(Options { socket: None, name: "frontend-gpui".into(), scope: None }, move |event| {
        let _ = tx.unbounded_send(event);
    });
    let held = HELD.iter().map(|doc| client.watch(doc)).collect();
    let link = cx.new(|_| LinkState::Down);
    cx.set_global(Shell {
        client,
        docs: HashMap::new(),
        link,
        look: None,
        strings: None,
        layout: None,
        _held: held,
    });
    // One wake for everything the reader has ready: a burst of patches is one frame.
    cx.spawn(async move |cx| {
        let mut events = rx.ready_chunks(256);
        while let Some(events) = events.next().await {
            cx.update(|cx| {
                for event in events {
                    arrived(event, cx);
                }
            });
        }
    })
    .detach();
}

fn arrived(event: Event, cx: &mut App) {
    match event {
        Event::Link(state) => {
            if state == LinkState::Refused {
                log::error!("the daemon refused this frontend (another protocol version)");
            }
            let link = cx.global::<Shell>().link.clone();
            link.update(cx, |link, cx| {
                if *link != state {
                    *link = state;
                    cx.notify();
                }
            });
        }
        Event::Doc(name) => {
            let value = cx.global::<Shell>().client.doc(&name);
            let entity = entity(&name, cx);
            entity.update(cx, |doc, cx| {
                doc.0 = value;
                cx.notify();
            });
        }
    }
}

pub fn entity(name: &str, cx: &mut App) -> Entity<Doc> {
    if let Some(entity) = cx.global::<Shell>().docs.get(name) {
        return entity.clone();
    }
    let value = cx.global::<Shell>().client.doc(name);
    let entity = cx.new(|_| Doc(value));
    cx.global_mut::<Shell>().docs.insert(name.into(), entity.clone());
    entity
}

/// The document, Null while there is none. Read inside a render it is watched for as long as frames keep reading it.
pub fn doc(name: &str, cx: &mut App) -> Arc<Value> {
    USED.with_borrow_mut(|used| {
        if let Some(used) = used
            && !used.contains(name)
        {
            used.insert(name.into());
        }
    });
    let entity = entity(name, cx);
    entity.read(cx).0.clone().unwrap_or_else(null)
}

/// The daemon is gone: what is drawn is the last it said.
pub fn stale(cx: &mut App) -> bool {
    let link = cx.global::<Shell>().link.clone();
    *link.read(cx) != LinkState::Up
}

pub fn look(cx: &mut App) -> Rc<Look> {
    let theme = doc("theme", cx);
    if let Some(look) = &cx.global::<Shell>().look
        && Arc::ptr_eq(&look.doc, &theme)
    {
        return look.clone();
    }
    let look = Rc::new(Look::new(theme));
    cx.global_mut::<Shell>().look = Some(look.clone());
    look
}

pub fn strings(cx: &mut App) -> Rc<Strings> {
    let doc = doc("i18n", cx);
    let at = Arc::as_ptr(&doc) as usize;
    if let Some((of, strings)) = &cx.global::<Shell>().strings
        && *of == at
    {
        return strings.clone();
    }
    let strings = Rc::new(Strings::new(Some(doc)));
    cx.global_mut::<Shell>().strings = Some((at, strings.clone()));
    strings
}

pub fn layout(cx: &mut App) -> Rc<Layout> {
    let doc = doc("runtime.layout", cx);
    let at = Arc::as_ptr(&doc) as usize;
    if let Some((of, layout)) = &cx.global::<Shell>().layout
        && *of == at
    {
        return layout.clone();
    }
    let layout = Rc::new(Layout::read((!doc.is_null()).then_some(&*doc)));
    cx.global_mut::<Shell>().layout = Some((at, layout.clone()));
    layout
}

pub fn tr(key: &str, cx: &mut App) -> SharedString {
    strings(cx).tr(key).to_owned().into()
}

pub fn trf(key: &str, values: &[(&str, &str)], cx: &mut App) -> SharedString {
    strings(cx).fill(key, values).into()
}

/// Keeps a document coming outside a render, for as long as the watch is held.
pub fn watch(name: &str, cx: &App) -> Watch {
    cx.global::<Shell>().client.watch(name)
}

pub fn act(action: &str, args: Value, cx: &App) {
    cx.global::<Shell>().client.act(action, args);
}

pub fn intent(key: &str, value: impl Into<Value>, cx: &App) {
    cx.global::<Shell>().client.intent(key, value);
}

fn answered(rx: oneshot::Receiver<Reply>, then: impl FnOnce(Reply, &mut App) + 'static, cx: &App) {
    cx.spawn(async move |cx| {
        // (a dropped request never answers: a query a newer one replaced)
        if let Ok(reply) = rx.await {
            cx.update(|cx| then(reply, cx));
        }
    })
    .detach();
}

pub fn act_then(action: &str, args: Value, then: impl FnOnce(Reply, &mut App) + 'static, cx: &App) {
    let (tx, rx) = oneshot::channel();
    cx.global::<Shell>().client.act_then(action, args, move |reply| {
        let _ = tx.send(reply);
    });
    answered(rx, then, cx);
}

pub fn query(kind: &str, q: &str, then: impl FnOnce(Reply, &mut App) + 'static, cx: &App) {
    let (tx, rx) = oneshot::channel();
    cx.global::<Shell>().client.query(kind, q, move |reply| {
        let _ = tx.send(reply);
    });
    answered(rx, then, cx);
}

/// Takes back the last change of the config, or puts it on again.
pub fn undo(back: bool, then: impl FnOnce(Reply, &mut App) + 'static, cx: &App) {
    let (tx, rx) = oneshot::channel();
    let client = &cx.global::<Shell>().client;
    let told = move |reply| {
        let _ = tx.send(reply);
    };
    if back {
        client.undo(told)
    } else {
        client.redo(told)
    }
    answered(rx, then, cx);
}

pub fn apply(ops: Value, then: impl FnOnce(Reply, &mut App) + 'static, cx: &App) {
    let (tx, rx) = oneshot::channel();
    cx.global::<Shell>().client.apply(ops, move |reply| {
        let _ = tx.send(reply);
    });
    answered(rx, then, cx);
}

/// What a window's root view owns: its subscriptions, its values in motion, its blurred region.
#[derive(Default)]
pub struct Base {
    watches: HashMap<Arc<str>, Watch>,
    pub m: Motion,
    region: Region,
    blurred: bool,
    timer: Option<(Rc<Cell<bool>>, std::time::Instant, Task<()>)>,
    ticked: bool,
}

impl Base {
    /// First thing in a root view's render.
    pub fn begin(&mut self, cx: &mut App) -> Rc<Look> {
        USED.set(Some(BTreeSet::new()));
        let look = look(cx);
        self.m.begin(&look);
        look
    }

    /// Last thing in a root view's render: the frame's subscriptions, and another frame only while something moves.
    pub fn end(&mut self, window: &mut Window, cx: &mut App) {
        let used = USED.take().unwrap_or_default();
        self.watches.retain(|doc, _| used.contains(doc));
        let client = &cx.global::<Shell>().client;
        for doc in used {
            self.watches.entry(doc).or_insert_with_key(|doc| client.watch(doc));
        }
        self.m.end(window);
        // A look without blur leaves none behind.
        if !std::mem::take(&mut self.blurred) {
            self.region.set(&[], window);
        }
        if !std::mem::take(&mut self.ticked) {
            self.timer = None;
        }
    }

    /// Draws the view again in `ms`: asked for by a frame that shows running time, so nothing ticks once it is gone.
    pub fn tick(&mut self, ms: u64, view: EntityId, cx: &App) {
        self.ticked = true;
        let wait = std::time::Duration::from_millis(ms);
        let due = std::time::Instant::now() + wait;
        // (one that waits longer than this would come too late)
        if self.timer.as_ref().is_some_and(|(done, at, _)| !done.get() && *at <= due) {
            return;
        }
        let done = Rc::new(Cell::new(false));
        let told = done.clone();
        let task = cx.spawn(async move |cx| {
            cx.background_executor().timer(wait).await;
            told.set(true);
            cx.update(|cx| cx.notify(view));
        });
        self.timer = Some((done, due, task));
    }

    /// Blur behind these shapes of the window; it is applied with the frame that is being drawn.
    pub fn blur(&mut self, shapes: &[(Bounds<Pixels>, f32)], window: &Window) {
        self.blurred = true;
        self.region.set(shapes, window);
    }
}
