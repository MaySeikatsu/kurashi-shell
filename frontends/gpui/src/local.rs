//! What only this frontend knows: which page of quick settings is shown, what was pressed where, which request is still
//! waiting. Everything else is a document.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use gpui::{App, AppContext, Bounds, Entity, Global, Pixels, SharedString};
use kurashi_client::{Edge, Value, client::Reply, json};

use crate::{store, ui};

/// The last press on a bar's module: a card opens out of it.
#[derive(Debug, Clone)]
pub struct Press {
    pub output: SharedString,
    pub edge: Edge,
    /// In the output's coordinates.
    pub rect: Bounds<Pixels>,
    pub at: Instant,
}

enum Request {
    Pending,
    Failed(SharedString),
}

#[derive(Default)]
pub struct Local {
    /// The page of quick settings, empty for its tiles, and the module that opened it there.
    pub page: SharedString,
    pub by: SharedString,
    /// The tiles while they are edited.
    pub edit: Option<Vec<String>>,
    /// The months the clock's card is turned by.
    pub month: i32,
    /// The day chosen in it, as a date; empty for today.
    pub day: SharedString,
    /// The tab each sidebar is on.
    pub tabs: HashMap<String, usize>,
    /// The list that is unfolded, in a menu or a page of Settings.
    pub unfolded: SharedString,
    /// A tray item's menu: whose, and the tree or why there is none.
    pub menu: Option<(SharedString, Result<Value, SharedString>)>,
    /// The dock tile whose menu is open: its output and its key.
    pub dock: Option<(SharedString, SharedString)>,
    /// What waits for its second press.
    pub armed: SharedString,
    /// Settings: the output whose own values are shown and written, empty for all.
    pub scope: SharedString,
    /// The shortcut that is being recorded, why the last key was none, and a combination that is another's: `(key, combo,
    /// the other's key)`.
    pub recording: SharedString,
    pub notice: SharedString,
    pub taken: Option<(SharedString, SharedString, SharedString)>,
    /// The entry of a list of records that is being written: the setting, its place in the list, its fields.
    pub draft: Option<(SharedString, usize, Value)>,
    pub press: Option<Press>,
    /// The module the pointer rests on, and the one whose preview is up.
    pub over: Option<SharedString>,
    pub peek: Option<crate::peek::Peek>,
    /// The modules each bar had no room for, by zone, and the zone whose card is open.
    pub gone: HashMap<(SharedString, Edge), [Vec<String>; 3]>,
    pub crowd: Option<crate::fit::Over>,
    requests: HashMap<String, Request>,
    /// Edits that came while one of the same key was on its way: only the last is sent, after it (a slider that is dragged).
    waiting: HashMap<String, Value>,
}

struct Handle(Entity<Local>);
impl Global for Handle {}

pub fn start(cx: &mut App) {
    let local = cx.new(|_| Local::default());
    cx.set_global(Handle(local));
}

/// Read in a render, it redraws the window when it changes.
pub fn of(cx: &App) -> &Local {
    cx.global::<Handle>().0.read(cx)
}

pub fn change(cx: &mut App, f: impl FnOnce(&mut Local)) {
    let local = cx.global::<Handle>().0.clone();
    local.update(cx, |local, cx| {
        f(local);
        cx.notify();
    });
}

/// Nothing is drawn from a press itself, so it wakes nothing.
pub fn note(press: Press, cx: &mut App) {
    let local = cx.global::<Handle>().0.clone();
    local.update(cx, |local, _| local.press = Some(press));
}

/// Nor from where the pointer is.
pub fn over(id: Option<SharedString>, cx: &mut App) {
    let local = cx.global::<Handle>().0.clone();
    local.update(cx, |local, _| local.over = id);
}

/// The modules a bar had no room for. A bar draws them itself, so only the card with them is told.
pub fn gone(bar: (SharedString, Edge), modules: [Vec<String>; 3], cx: &mut App) {
    let open = of(cx).crowd.as_ref().is_some_and(|c| (&c.output, c.edge) == (&bar.0, bar.1));
    let local = cx.global::<Handle>().0.clone();
    local.update(cx, |local, cx| {
        local.gone.insert(bar, modules);
        if open {
            cx.notify();
        }
    });
}

pub fn recent(cx: &App) -> Option<&Press> {
    of(cx).press.as_ref().filter(|p| p.at.elapsed() < Duration::from_millis(1500))
}

/// The edge the open card was pressed on.
pub fn press_edge(output: &str, cx: &App) -> Option<Edge> {
    of(cx).press.as_ref().filter(|p| p.output == output).map(|p| p.edge)
}

/// The card closed: its page, its edit and what failed in it are over.
pub fn closed(cx: &mut App) {
    change(cx, |l| {
        l.page = Default::default();
        l.unfolded = Default::default();
        l.menu = None;
        l.dock = None;
        l.by = Default::default();
        l.edit = None;
        l.month = 0;
        l.day = Default::default();
        l.armed = Default::default();
        l.requests.retain(|_, r| matches!(r, Request::Pending));
    });
}

pub fn pending(key: &str, cx: &App) -> bool {
    matches!(of(cx).requests.get(key), Some(Request::Pending))
}

pub fn failed(key: &str, cx: &App) -> Option<SharedString> {
    match of(cx).requests.get(key) {
        Some(Request::Failed(why)) => Some(why.clone()),
        _ => None,
    }
}

pub fn fail(key: &str, why: SharedString, cx: &mut App) {
    change(cx, |l| {
        l.requests.insert(key.to_owned(), Request::Failed(why));
    });
}

fn settle(key: String, reply: Reply, fallback: &'static str, cx: &mut App) {
    match reply {
        Ok(_) => change(cx, |l| {
            l.requests.remove(&key);
            // What was written is saved: its form closes.
            if l.draft.as_ref().is_some_and(|(k, ..)| **k == key) {
                l.draft = None;
            }
        }),
        Err(failure) => {
            let why = ui::refusal(&failure, fallback, cx);
            fail(&key, why, cx);
        }
    }
}

/// An action whose answer the pressed control shows: pending until the daemon answers, then nothing, or why not.
pub fn request(key: &str, action: &str, args: Value, fallback: &'static str, cx: &mut App) {
    if pending(key, cx) {
        return;
    }
    let key = key.to_owned();
    change(cx, |l| {
        l.requests.insert(key.clone(), Request::Pending);
    });
    store::act_then(action, args, move |reply, cx| settle(key, reply, fallback, cx), cx);
}

/// A setting, written as an edit of the user's config.
pub fn set(config_key: &str, value: Value, key: &str, fallback: &'static str, cx: &mut App) {
    apply(json!([{ "set": config_key, "value": value }]), key, fallback, cx);
}

pub fn apply(ops: Value, key: &str, fallback: &'static str, cx: &mut App) {
    let key = key.to_owned();
    if pending(&key, cx) {
        change(cx, |l| {
            l.waiting.insert(key, ops);
        });
        return;
    }
    change(cx, |l| {
        l.requests.insert(key.clone(), Request::Pending);
    });
    store::apply(
        ops,
        move |reply, cx| {
            let reply = reply.map_err(|mut failure| {
                if let Some(code) = failure.errors.first().and_then(|e| e.get("code")).and_then(Value::as_str) {
                    failure.msg = code.to_owned();
                }
                failure
            });
            let mut next = None;
            change(cx, |l| next = l.waiting.remove(&key));
            settle(key.clone(), reply, fallback, cx);
            if let Some(ops) = next {
                apply(ops, &key, fallback, cx);
            }
        },
        cx,
    );
}

/// A destructive press: the first arms it for 3 s, the second within them is it.
pub fn armed(key: &'static str, cx: &mut App) -> bool {
    if of(cx).armed == key {
        change(cx, |l| l.armed = Default::default());
        return true;
    }
    change(cx, |l| l.armed = key.into());
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_secs(3)).await;
        cx.update(|cx| {
            if of(cx).armed == key {
                change(cx, |l| l.armed = Default::default());
            }
        });
    })
    .detach();
    false
}

/// Opens quick settings on a page, or closes them where that page is already the one shown for the same module.
pub fn page(page: &'static str, by: SharedString, cx: &mut App) {
    let open = store::doc("runtime.ui", cx).get("panel").and_then(Value::as_str) == Some("quick");
    let same = open && of(cx).page == page && of(cx).by == by;
    if !same {
        change(cx, |l| {
            l.page = page.into();
            l.by = by;
        });
    }
    if same {
        store::act("ui.close", json!({}), cx);
    } else if !open {
        store::act("quick.toggle", json!({}), cx);
    }
}
