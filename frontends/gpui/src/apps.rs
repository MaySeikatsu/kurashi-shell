//! The names and icons of installed apps, as the launcher knows them: asked for once, kept by desktop id.

use std::{collections::HashMap, rc::Rc, time::Instant};

use gpui::{App, AppContext, Entity, Global};
use kurashi_client::{Look as _, Value};

use crate::store;

#[derive(Clone, Default)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub icon: String,
}

#[derive(Default)]
struct Apps {
    all: HashMap<String, Rc<Entry>>,
    asked: Option<Instant>,
}

struct Handle(Entity<Apps>);
impl Global for Handle {}

pub fn start(cx: &mut App) {
    let apps = cx.new(|_| Apps::default());
    cx.set_global(Handle(apps));
}

pub fn norm(id: &str) -> String {
    id.to_lowercase().trim_end_matches(".desktop").to_owned()
}

/// Takes the apps out of a launcher's answer.
pub fn learn(items: &Value, cx: &mut App) {
    let handle = cx.global::<Handle>().0.clone();
    let items = items.as_array().map_or(&[][..], Vec::as_slice);
    handle.update(cx, |apps, cx| {
        let had = apps.all.len();
        for item in items.iter().filter(|i| i.text("kind") == "app") {
            let icon = if item.has("icon_path") { item.text("icon_path") } else { item.text("icon") };
            let app =
                Entry { id: item.text("id").to_owned(), name: item.text("name").to_owned(), icon: icon.to_owned() };
            apps.all.insert(norm(&app.id), Rc::new(app));
        }
        if apps.all.len() != had {
            cx.notify();
        }
    })
}

/// The app behind a window's id or a pinned name. None while the list is not there, or for one that is not installed.
pub fn find(id: &str, cx: &mut App) -> Option<Rc<Entry>> {
    let handle = cx.global::<Handle>().0.clone();
    // (an answer is dropped when the launcher asks something newer meanwhile, so an old question is asked again)
    let ask = handle.read(cx);
    if ask.all.is_empty() && ask.asked.is_none_or(|at| at.elapsed().as_secs() > 3) {
        handle.update(cx, |apps, _| apps.asked = Some(Instant::now()));
        let then = |reply: kurashi_client::client::Reply, cx: &mut App| {
            if let Ok(items) = reply {
                learn(&items, cx);
            }
        };
        store::query("launcher", "", then, cx);
    }
    let key = norm(id);
    let apps = handle.read(cx);
    let last = |s: &str| s.rsplit('.').next().unwrap_or("").to_owned();
    apps.all.get(&key).cloned().or_else(|| {
        let tail = last(&key);
        apps.all.iter().find(|(k, _)| last(k) == tail).map(|(_, app)| app.clone())
    })
}
