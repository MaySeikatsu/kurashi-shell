//! The library of wallpapers and Wallhaven (docs/ux/wallpaper.md of the main shell). The daemon scans, makes the
//! thumbnails, sets the picture and reads a theme out of it; this asks for pages.

use gpui::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, ObjectFit, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, StyledImage, div, image_cache, img, prelude::FluentBuilder, px, retain_all,
};
use kurashi_client::{Look as _, Rgba, Value, json};

use super::{BASE, Do, Native, Tile, ask, button, go, key, open, or, own, put, state, tabs};
use crate::{
    kit,
    look::hsla,
    schema, store,
    ui::{Ui, icon_path, refusal, setting_on},
};

pub const MOD: Native = Native { id: "wallpaper", width: 760.0, panel: Some(panel), tile, ..BASE };

const PAGE: usize = 40;

fn k(part: &str) -> String {
    format!("mod-wallpaper.{part}")
}

fn tile(ui: &mut Ui) -> Option<Tile> {
    let d = own("wallpaper", ui);
    let up = d.on("available") && d.on("backend.available");
    let path = d
        .at("outputs")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(_, o)| o.text("path"))
        .find(|p| !p.is_empty());
    let name = path.map(|p| {
        let file = p.rsplit('/').next().unwrap_or(p);
        file.rsplit_once('.').map_or(file, |f| f.0).to_owned()
    });
    let line = match name {
        _ if !up && !d.is_null() => ui.tr(or(&d, "backend.reason", "mod-wallpaper.backend.down")),
        Some(name) => name.into(),
        None => ui.tr("mod-wallpaper.tile.next"),
    };
    Some(Tile {
        id: "wallpaper",
        icon: "wallpaper".into(),
        label: ui.tr("mod-wallpaper.tile.title"),
        line,
        on: false,
        press: go("wallpaper", "wallpaper.next", json!({})),
        page: open("wallpaper"),
    })
}

/// What the library is asked for.
#[derive(Debug, Clone, PartialEq, Default)]
struct Ask {
    query: String,
    sort: &'static str,
    seed: u64,
    looks: bool,
    folder: String,
    count: i64,
}

#[derive(Default)]
struct Picker {
    ask: Ask,
    asked: Option<Ask>,
    rows: Vec<Value>,
    total: usize,
    children: Vec<Value>,
    /// Counts the requests: an answer to an older one is not this one's.
    turn: u64,
    out: bool,
    at: String,
    /// Which output, empty for all.
    target: String,
    plain: bool,
    light: Option<bool>,
    theme: Option<(String, Value)>,
    said: SharedString,
    web: bool,
    sites: Web,
}

#[derive(Default)]
struct Web {
    query: String,
    sort: &'static str,
    off: [bool; 3],
    sketchy: bool,
    page: i64,
    last: i64,
    seed: String,
    rows: Vec<Value>,
    asked: bool,
    out: bool,
    at: String,
    error: String,
    getting: String,
}

fn load(at: &Entity<Picker>, more: bool, cx: &mut App) {
    let (ask, offset, turn) = at.update(cx, |p, _| {
        p.turn += 1;
        p.out = true;
        if !more {
            p.asked = Some(p.ask.clone());
        }
        (p.ask.clone(), if more { p.rows.len() } else { 0 }, p.turn)
    });
    let this = at.downgrade();
    let sort = if ask.sort.is_empty() { "name" } else { ask.sort };
    store::act_then(
        "wallpaper.thumbs",
        json!({
            "offset": offset, "limit": PAGE, "query": ask.query, "sort": sort, "seed": ask.seed.max(1),
            "favourites": ask.looks, "folder": ask.folder,
        }),
        move |reply, cx| {
            let said = match &reply {
                Err(f) => refusal(f, "mod-wallpaper.error.folder_unknown", cx),
                Ok(_) => "".into(),
            };
            let _ = this.update(cx, |p, cx| {
                if p.turn != turn {
                    return;
                }
                p.out = false;
                p.said = said;
                if let Ok(v) = reply {
                    let data = v.get("data").unwrap_or(&v);
                    p.rows.truncate(offset);
                    p.rows.extend(data.list("rows").iter().cloned());
                    p.total = data.num("total") as usize;
                    if offset == 0 {
                        p.children = data.list("children").to_vec();
                    }
                }
                cx.notify();
            });
        },
        cx,
    );
}

fn thumb(path: &str, height: f32, l: &crate::look::Look) -> AnyElement {
    let tile = div().w_full().h(px(height)).rounded(px(l.r_sm)).bg(l.high).overflow_hidden();
    match icon_path(path).filter(|_| !path.is_empty()) {
        Some(path) => {
            tile.child(img(path).size_full().rounded(px(l.r_sm)).object_fit(ObjectFit::Cover)).into_any_element()
        }
        None => tile.flex().items_center().justify_center().child(kit::text("…", l.body, l.dim)).into_any_element(),
    }
}

fn dots(colors: &[Value], l: &crate::look::Look) -> gpui::Div {
    kit::row().gap(px(2.0)).children(
        colors
            .iter()
            .filter_map(|c| Rgba::parse(c.as_str()?))
            .map(|c| div().size(px(10.0)).rounded(px(5.0)).bg(hsla(c)).border_1().border_color(l.surface)),
    )
}

/// A small word over a corner of a picture.
fn badge(text: impl Into<SharedString>, l: &crate::look::Look) -> gpui::Div {
    div()
        .px(px(5.0))
        .py(px(1.0))
        .rounded(px(l.r_sm))
        .bg(l.surface.opacity(0.85))
        .child(kit::text(text, l.caption, l.fg))
}

fn setting(key: &str, ui: &mut Ui) -> String {
    setting_on(key, ui.output, ui.cx).as_str().unwrap_or_default().to_owned()
}

fn dark(p: &Picker, ui: &mut Ui) -> bool {
    match p.light {
        Some(light) => !light,
        None => match setting("theme.colors.scheme", ui).as_str() {
            "light" => false,
            "dark" => true,
            _ => ui.doc("theme").text("appearance.scheme_effective") != "light",
        },
    }
}

/// Sets a picture, and has the theme follow it.
fn set(at: &Entity<Picker>, path: &str, theme: bool, scheme: &'static str, palette: &str, ui: &mut Ui) -> Do {
    let target = at.read(ui.cx).target.clone();
    let mut args = json!({ "path": path, "theme": theme });
    if !target.is_empty() {
        args["output"] = json!(target);
    }
    let mut ops = Vec::new();
    if theme {
        let mode = setting("theme.colors.scheme", ui);
        if matches!(mode.as_str(), "dark" | "light") && mode != scheme {
            ops.push(json!({ "set": "theme.colors.scheme", "value": scheme }));
        }
        if setting("theme.colors.palette", ui) != palette {
            ops.push(json!({ "set": "theme.colors.palette", "value": palette }));
        }
    }
    let this = at.downgrade();
    std::rc::Rc::new(move |cx| {
        let (this, ops) = (this.clone(), ops.clone());
        store::act_then(
            "wallpaper.set",
            args.clone(),
            move |reply, cx| {
                let said = match &reply {
                    Err(f) => refusal(f, "mod-wallpaper.error.apply", cx),
                    Ok(_) => "".into(),
                };
                if reply.is_ok() && !ops.is_empty() {
                    crate::local::apply(json!(ops), "mod:wallpaper", "quick.options.refused", cx);
                }
                let _ = this.update(cx, |p, cx| {
                    p.said = said;
                    cx.notify();
                });
            },
            cx,
        );
    })
}

fn panel(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("wallpaper", ui);
    let at = state::<Picker>("wallpapers", ui);
    let loaded = d.on("loaded");
    let web_on = setting_on("mods.wallpaper.wallhaven", ui.output, ui.cx).as_bool() != Some(false);
    let count = d.int("library.count");
    at.update(ui.cx, |p, _| p.ask.count = count);
    let web = at.read(ui.cx).web && web_on;
    if loaded && d.on("available") && !web && at.read_with(ui.cx, |p, _| p.asked.as_ref() != Some(&p.ask)) {
        load(&at, false, ui.cx);
    }
    let rotates = d.on("rotation.on");
    let rotation = match () {
        _ if rotates => ui.trf(&k("rotating"), &[("min", &d.int("rotation.interval_min").to_string())]),
        _ if d.on("rotation.paused") => ui.tr(&k("rotation.paused")),
        _ => ui.tr(&k("rotation.off")),
    };
    let status = match () {
        _ if !loaded => ui.tr(&k("loading")).to_string(),
        _ if !d.on("available") => ui.tr(or(&d, "backend.reason", "mod-wallpaper.backend.missing")).to_string(),
        _ => {
            let backend = if d.on("backend.available") {
                format!("{} {}", d.text("backend.id"), d.text("backend.version"))
            } else {
                ui.tr(or(&d, "backend.reason", "mod-wallpaper.backend.down")).to_string()
            };
            let n = ui.trf("appearance-menu.wallpaper.count", &[("n", &count.to_string())]);
            format!("{} · {rotation} · {n}", backend.trim())
        }
    };
    let mut top = super::title(&k("title"), ui)
        .child(key(
            "wall-prev",
            "skip_previous",
            "action.wallpaper.prev",
            go("wallpaper", "wallpaper.prev", json!({})),
            ui,
        ))
        .child(key(
            "wall-random",
            "shuffle",
            "action.wallpaper.random",
            go("wallpaper", "wallpaper.random", json!({})),
            ui,
        ))
        .child(key(
            "wall-next",
            "skip_next",
            "action.wallpaper.next",
            go("wallpaper", "wallpaper.next", json!({})),
            ui,
        ));
    if rotates || d.on("rotation.paused") {
        let on = go("wallpaper", "wallpaper.rotation.pause", json!({ "on": rotates }));
        top = top.child(key(
            "wall-hold",
            if rotates { "pause" } else { "play_arrow" },
            "action.wallpaper.rotation.pause",
            on,
            ui,
        ));
    }
    if d.on("available") && !d.on("backend.available") {
        let on = go("wallpaper", "wallpaper.backend.restart", json!({}));
        top = top.child(button("wall-restart", "", &k("backend.restart"), false, on, ui));
    }
    top =
        top.child(key("wall-settings", "settings", &k("settings"), super::settings("mods.wallpaper.folders"), ui));
    let mut el = kit::col().w_full().gap(px(l.md)).child(top).child(kit::text(status, l.caption, l.dim));
    if web_on {
        let pick = at.clone();
        let names = [("library", "mod-wallpaper.tab.library"), ("wallhaven", "mod-wallpaper.tab.wallhaven")];
        el = el.child(tabs(
            "wall",
            web as usize,
            &names,
            move |i, cx| put(&pick, move |p: &mut Picker| p.web = i == 1)(cx),
            ui,
        ));
    }
    let outputs: Vec<String> =
        d.at("outputs").and_then(Value::as_object).into_iter().flatten().map(|(k, _)| k.clone()).collect();
    if outputs.len() > 1 {
        let target = at.read(ui.cx).target.clone();
        let all = ui.tr(&k("target.all"));
        let mut row = kit::row().flex_wrap().gap(px(l.xs));
        for (name, label) in
            std::iter::once((String::new(), all)).chain(outputs.iter().map(|o| (o.clone(), o.clone().into())))
        {
            let lit = name == target;
            let on = put(&at, {
                let name = name.clone();
                move |p: &mut Picker| p.target = name.clone()
            });
            row = row.child(
                kit::chip(SharedString::from(format!("target-{name}")), label, lit, l)
                    .on_click(move |_, _, cx| on(cx)),
            );
        }
        el = el.child(row);
    }
    el = el.child(if web { wallhaven(&at, ui) } else { library(&d, &at, ui) });
    let said = at.read(ui.cx).said.clone();
    let problem = if said.is_empty() && d.has("error.key") { ui.tr(d.text("error.key")) } else { said };
    // The pictures go with the card.
    image_cache(retain_all("wallpapers"))
        .child(el.when(!problem.is_empty(), |el| el.child(kit::para(problem, l.label, l.error, 3))))
        .into_any_element()
}

fn search(
    id: &'static str,
    hint: &str,
    value: &str,
    on: impl Fn(&str, bool, &mut App) + 'static,
    ui: &mut Ui,
) -> gpui::Div {
    let hint = ui.tr(hint);
    let field = schema::input(id, hint, value, std::rc::Rc::new(on), ui);
    div().w_full().child(field)
}

fn library(d: &Value, at: &Entity<Picker>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let (ask_, total, rows, out, chosen, children) = {
        let p = at.read(ui.cx);
        (p.ask.clone(), p.total, p.rows.clone(), p.out, p.at.clone(), p.children.clone())
    };
    let folders = d.list("library.folders");
    let looks = d.list("favourites");
    let this = at.clone();
    let field = search(
        "wall-search",
        &k("search"),
        &ask_.query,
        move |text, _, cx| {
            let text = text.trim().to_owned();
            put(&this, move |p: &mut Picker| p.ask.query = text.clone())(cx);
        },
        ui,
    );
    let mut chips = kit::row().w_full().flex_wrap().gap(px(l.xs));
    let sort = if ask_.sort.is_empty() { "name" } else { ask_.sort };
    for (name, label) in [("name", "sort.name"), ("newest", "sort.newest"), ("random", "random")] {
        let label = ui.tr(&k(label));
        let on = put(at, move |p: &mut Picker| {
            p.ask.sort = name;
            if name == "random" {
                p.ask.seed = crate::ui::now_ms() as u64 % 1_000_000 + 1;
            }
        });
        chips = chips.child(
            kit::chip(SharedString::from(format!("sort-{name}")), label, sort == name, l)
                .on_click(move |_, _, cx| on(cx)),
        );
    }
    let label = ui.tr(&k("favourites"));
    let on = put(at, |p: &mut Picker| p.ask.looks = !p.ask.looks);
    chips = chips.child(kit::chip("wall-looks", label, ask_.looks, l).on_click(move |_, _, cx| on(cx)));
    let base = |p: &str| p.trim_end_matches('/').rsplit('/').next().unwrap_or(p).to_owned();
    // The way down to the folder that is shown, and the ones inside it.
    let mut ways: Vec<(String, String, bool)> = Vec::new();
    if folders.len() > 1 || !ask_.folder.is_empty() {
        ways.push((String::new(), ui.tr(&k("folder.all")).to_string(), ask_.folder.is_empty()));
        for f in folders.iter().filter(|f| f.on("available")) {
            ways.push((f.text("path").to_owned(), base(f.text("path")), f.text("path") == ask_.folder));
        }
        if !ways.iter().any(|w| w.2) {
            ways.push((ask_.folder.clone(), base(&ask_.folder), true));
        }
    }
    for c in &children {
        ways.push((c.text("path").to_owned(), format!("▸ {}  {}", c.text("name"), c.int("count")), false));
    }
    let mut row = kit::row().w_full().flex_wrap().gap(px(l.xs));
    for (path, label, lit) in ways.iter().take(24).cloned() {
        let on = put(at, {
            let path = path.clone();
            move |p: &mut Picker| p.ask.folder = path.clone()
        });
        row = row.child(
            kit::chip(SharedString::from(format!("folder-{path}")), label, lit, l).on_click(move |_, _, cx| on(cx)),
        );
    }
    let mut el =
        kit::col().w_full().gap(px(l.sm)).child(field).child(chips).when(!ways.is_empty(), |el| el.child(row));
    if rows.is_empty() {
        let gone = !folders.is_empty() && folders.iter().all(|f| !f.on("available"));
        let path = folders.first().map_or("", |f| f.text("path")).to_owned();
        let (title, hint) = match () {
            _ if !d.on("loaded") => (ui.tr(&k("loading")), "".into()),
            _ if !d.on("available") => (ui.tr(&k("empty.backend.title")), ui.tr(&k("empty.backend.hint"))),
            _ if folders.is_empty() => {
                (ui.tr("appearance-menu.wallpaper.none"), ui.tr("appearance-menu.wallpaper.none.hint"))
            }
            _ if gone => (
                ui.tr(&k("empty.folder.missing.title")),
                ui.trf(&k("empty.folder.missing.hint"), &[("path", &path)]),
            ),
            _ if d.int("library.count") == 0 => (ui.tr(&k("empty.library.title")), ui.tr(&k("empty.library.hint"))),
            _ if out => (ui.tr(&k("thumbs.loading")), ui.tr(&k("thumbs.loading.hint"))),
            _ if ask_.looks && looks.is_empty() => (ui.tr(&k("empty.looks.title")), ui.tr(&k("empty.looks.hint"))),
            _ => (ui.tr(&k("empty.filter.title")), ui.tr(&k("empty.filter.hint"))),
        };
        return el
            .child(kit::empty("wallpaper", title, l).child(kit::para(hint, l.label, l.dim, 3)))
            .into_any_element();
    }
    if !rows.iter().any(|r| r.text("path") == chosen) {
        let first = rows[0].text("path").to_owned();
        at.update(ui.cx, |p, _| p.at = first);
    }
    let chosen = at.read(ui.cx).at.clone();
    let mut grid = kit::row().w_full().flex_wrap().items_start().gap(px(l.sm));
    for (i, r) in rows.iter().enumerate() {
        let path = r.text("path").to_owned();
        let on = path == chosen;
        let look = looks.iter().any(|f| f.text("image") == path);
        let shown: Vec<&str> = r.list("on").iter().filter_map(Value::as_str).collect();
        let name = if r.has("error") { ui.tr(r.text("error")) } else { r.text("name").to_owned().into() };
        let mut a11y = name.to_string();
        if look {
            a11y += &format!(", {}", ui.tr(&k("favourite.mark")));
        }
        if !shown.is_empty() {
            a11y += &format!(", {} {}", ui.tr(&k("on")), shown.join(", "));
        }
        let mut marks = kit::row().absolute().top(px(4.0)).left(px(4.0)).gap(px(3.0));
        if r.has("pair.role") {
            let text = ui.tr(&k(&format!("pair.{}", r.text("pair.role"))));
            marks = marks.child(badge(text, l));
        }
        if look {
            marks = marks.child(badge("★", l));
        }
        if !shown.is_empty() {
            marks = marks.child(badge(format!("● {}", shown.join(" ")), l));
        }
        let pick = put(at, move |p: &mut Picker| p.at = path.clone());
        grid = grid.child(
            kit::focusable(kit::col().id(("wall", i)).cursor_pointer(), l)
                .role(gpui::Role::ListItem)
                .aria_label(SharedString::from(a11y))
                .aria_selected(on)
                .relative()
                .w(px(172.0))
                .gap(px(2.0))
                .p(px(2.0))
                .rounded(px(l.r_sm + 2.0))
                .border_2()
                .border_color(if on { l.accent } else { l.line.opacity(0.0) })
                .child(thumb(r.text("thumb"), 100.0, l))
                .child(
                    kit::row()
                        .w_full()
                        .gap(px(l.xs))
                        .child(kit::text(name, l.caption, if r.has("error") { l.error } else { l.dim }).flex_1())
                        .child(dots(&r.list("palette")[..r.list("palette").len().min(4)], l)),
                )
                .child(marks)
                .on_click(move |_, _, cx| pick(cx)),
        );
    }
    el = el.child(div().id("wall-grid").w_full().max_h(px(430.0)).overflow_y_scroll().child(grid));
    if rows.len() < total && !out {
        let this = at.clone();
        let on: Do = std::rc::Rc::new(move |cx| load(&this, true, cx));
        el = el.child(kit::row().w_full().justify_center().child(button(
            "wall-more",
            "expand_more",
            &k("more"),
            false,
            on,
            ui,
        )));
    }
    if let Some(r) = rows.iter().find(|r| r.text("path") == chosen) {
        el = el.child(preview(r, d, at, ui));
    }
    el.into_any_element()
}

/// The chosen picture: what it would make of the theme, and the keys that set it.
fn preview(r: &Value, d: &Value, at: &Entity<Picker>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let path = r.text("path").to_owned();
    let (dark, plain) = {
        let p = at.read(ui.cx);
        let p = Picker { light: p.light, plain: p.plain, ..Default::default() };
        (dark(&p, ui), p.plain)
    };
    let scheme = if dark { "dark" } else { "light" };
    let look = d.list("favourites").iter().find(|f| f.text("image") == path).cloned();
    let usable = d.on("backend.available") && !r.has("error");
    let want = format!("{scheme} {path}");
    if !plain && usable && at.read_with(ui.cx, |p, _| p.theme.as_ref().is_none_or(|t| t.0 != want)) {
        at.update(ui.cx, |p, _| p.theme = Some((want.clone(), Value::Null)));
        let this = at.downgrade();
        let extraction = setting("theme.colors.extraction", ui);
        let want = want.clone();
        store::act_then(
            "wallpaper.preview",
            json!({ "path": path, "scheme": scheme, "extraction": extraction }),
            move |reply, cx| {
                let seen = match reply {
                    Ok(v) => v.get("data").cloned().unwrap_or(v),
                    Err(f) => json!({ "error": &*refusal(&f, "mod-wallpaper.image.unreadable", cx) }),
                };
                let _ = this.update(cx, |p, cx| {
                    if p.theme.as_ref().is_some_and(|t| t.0 == want) {
                        p.theme = Some((want, seen));
                        cx.notify();
                    }
                });
            },
            ui.cx,
        );
    }
    let mut words = Vec::new();
    if r.on("mono") {
        words.push(ui.tr(&k("mono.warning")).to_string());
    }
    let mut side = kit::col().flex_1().min_w_0().gap(px(l.sm)).child(
        kit::row()
            .w_full()
            .gap(px(l.sm))
            .child(kit::text(r.text("name").to_owned(), l.body, l.fg).font_weight(l.medium()).flex_1())
            .child(dots(r.list("palette"), l)),
    );
    if !plain {
        let seen = at.read(ui.cx).theme.as_ref().map(|t| t.1.clone()).unwrap_or_default();
        let mut row = kit::row().w_full().flex_wrap().gap(px(l.md));
        for (role, label, now) in [
            ("accent", "role.accent", l.accent),
            ("surface", "role.surface", l.surface),
            ("on_surface", "role.text", l.fg),
            ("secondary", "role.secondary", l.secondary),
        ] {
            let next = seen.get("roles").and_then(|v| Rgba::parse(v.text(role))).map(hsla);
            let label = ui.tr(&k(label));
            let dot =
                |ink: gpui::Hsla| div().size(px(16.0)).rounded(px(4.0)).border_1().border_color(l.line).bg(ink);
            row = row.child(
                kit::row()
                    .gap(px(3.0))
                    .child(dot(now))
                    .child(kit::text("→", l.caption, l.dim))
                    .child(dot(next.unwrap_or(l.high)))
                    .child(kit::text(label, l.caption, l.dim)),
            );
        }
        side = side.child(row);
        words.push(match () {
            _ if seen.has("error") => seen.text("error").to_owned(),
            _ if seen.is_null() => ui.tr(&k("theme.previewing")).to_string(),
            _ => ui.tr(&k("theme.axes")).to_string(),
        });
    }
    if !words.is_empty() {
        side = side.child(kit::para(words.join(" "), l.caption, l.dim, 3));
    }
    let mut chips = kit::row().flex_wrap().gap(px(l.xs));
    let label = ui.tr(&k(if plain { "theme.off" } else { "theme.on" }));
    let on = put(at, move |p: &mut Picker| p.plain = !plain);
    chips = chips.child(kit::chip("wall-theme", label, !plain, l).on_click(move |_, _, cx| on(cx)));
    if !plain {
        for (light, name) in [(false, "scheme.dark"), (true, "scheme.light")] {
            let label = ui.tr(&k(name));
            let on = put(at, move |p: &mut Picker| p.light = Some(light));
            chips = chips.child(
                kit::chip(SharedString::from(name), label, light != dark, l).on_click(move |_, _, cx| on(cx)),
            );
        }
    }
    side = side.child(chips);
    let mut keys = kit::row().flex_wrap().gap(px(l.sm));
    if usable {
        let all = at.read(ui.cx).target.is_empty();
        let on = set(at, &path, !plain, scheme, "wallpaper", ui);
        keys = keys.child(button("wall-set", "check", &k(if all { "apply.all" } else { "apply" }), true, on, ui));
        if !plain {
            let on = set(at, &path, false, scheme, "wallpaper", ui);
            keys = keys.child(button("wall-only", "", &k("apply.wallpaper_only"), false, on, ui));
        }
        let keep = go(
            "wallpaper",
            "wallpaper.favourite",
            json!({ "image": path, "scheme": scheme, "variant": "wallpaper" }),
        );
        keys = keys.child(button(
            "wall-keep",
            "",
            &k(if look.is_some() { "favourite.remove" } else { "favourite.add" }),
            false,
            keep,
            ui,
        ));
        if let Some(look) = &look {
            let on = set(
                at,
                &path,
                true,
                if look.text("scheme") == "light" { "light" } else { "dark" },
                or(look, "variant", "wallpaper"),
                ui,
            );
            keys = keys.child(button("wall-look", "", &k("look.apply"), false, on, ui));
        }
    }
    kit::block(l)
        .w_full()
        .child(
            kit::row()
                .w_full()
                .items_start()
                .gap(px(l.md))
                .child(div().w(px(208.0)).flex_none().child(thumb(r.text("thumb"), 118.0, l)))
                .child(side.child(keys)),
        )
        .into_any_element()
}

fn fetch(at: &Entity<Picker>, page: i64, cx: &mut App) {
    let (args, turn) = at.update(cx, |p, cx| {
        p.turn += 1;
        let w = &mut p.sites;
        (w.out, w.asked, w.page, w.error) = (true, true, page, String::new());
        cx.notify();
        let sort = if w.sort.is_empty() { "toplist" } else { w.sort };
        // (the site's own way to say which kinds: one digit each)
        let on: String = w.off.iter().map(|off| if *off { '0' } else { '1' }).collect();
        let mut args = json!({
            "query": w.query, "sorting": sort, "page": page, "categories": on,
            "purity": if w.sketchy { "110" } else { "100" },
        });
        if sort == "random" && !w.seed.is_empty() && page > 1 {
            args["seed"] = json!(w.seed);
        }
        (args, p.turn)
    });
    let this = at.downgrade();
    store::act_then(
        "wallpaper.wallhaven.search",
        args,
        move |reply, cx| {
            let _ = this.update(cx, |p, cx| {
                if p.turn != turn {
                    return;
                }
                let w = &mut p.sites;
                w.out = false;
                match reply {
                    Ok(v) => {
                        let data = v.get("data").unwrap_or(&v);
                        w.rows = data.list("rows").to_vec();
                        w.last = data.int("last_page").max(1);
                        w.seed = data.text("seed").to_owned();
                    }
                    Err(f) => {
                        w.rows.clear();
                        w.error = f.msg;
                    }
                }
                cx.notify();
            });
        },
        cx,
    );
}

fn wallhaven(at: &Entity<Picker>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let w = |s: &str| k(&format!("wallhaven.{s}"));
    let (query, sort, off, sketchy, page, last, rows, asked, out, chosen, error, getting, plain) = {
        let p = at.read(ui.cx);
        let w = &p.sites;
        (
            w.query.clone(),
            w.sort,
            w.off,
            w.sketchy,
            w.page.max(1),
            w.last.max(1),
            w.rows.clone(),
            w.asked,
            w.out,
            w.at.clone(),
            w.error.clone(),
            w.getting.clone(),
            p.plain,
        )
    };
    if !asked {
        fetch(at, 1, ui.cx);
    }
    let this = at.clone();
    let field = search(
        "haven-search",
        &w("search"),
        &query,
        move |text, done, cx| {
            let text = text.trim().to_owned();
            this.update(cx, |p, _| p.sites.query = text);
            if done {
                fetch(&this, 1, cx);
            }
        },
        ui,
    );
    let again = |f: Box<dyn Fn(&mut Web)>| {
        let this = at.clone();
        move |cx: &mut App| {
            this.update(cx, |p, _| f(&mut p.sites));
            fetch(&this, 1, cx);
        }
    };
    let mut chips = kit::row().w_full().flex_wrap().gap(px(l.xs));
    let now = if sort.is_empty() { "toplist" } else { sort };
    for name in ["toplist", "date_added", "random"] {
        let label = ui.tr(&w(&format!("sort.{name}")));
        let on = again(Box::new(move |w| w.sort = name));
        chips = chips
            .child(kit::chip(SharedString::from(name), label, now == name, l).on_click(move |_, _, cx| on(cx)));
    }
    chips = chips.child(div().w(px(l.md)));
    for (i, name) in ["general", "anime", "people"].into_iter().enumerate() {
        let label = ui.tr(&w(&format!("category.{name}")));
        // (one kind at least stays on)
        let on = again(Box::new(move |w| {
            w.off[i] = !w.off[i];
            if w.off == [true; 3] {
                w.off[i] = false;
            }
        }));
        chips =
            chips.child(kit::chip(SharedString::from(name), label, !off[i], l).on_click(move |_, _, cx| on(cx)));
    }
    let label = ui.tr(&w("purity.sketchy"));
    let on = again(Box::new(|w| w.sketchy = !w.sketchy));
    chips = chips.child(kit::chip("haven-sketchy", label, sketchy, l).on_click(move |_, _, cx| on(cx)));
    let mut el = kit::col().w_full().gap(px(l.sm)).child(field).child(chips);
    if rows.is_empty() {
        let (title, hint) = match () {
            _ if out || !asked => (ui.tr(&w("searching")), "".into()),
            _ if !error.is_empty() => {
                let hint = format!("{error}.hint");
                let hint = if store::strings(ui.cx).has(&hint) { ui.tr(&hint) } else { "".into() };
                (ui.tr(&error), hint)
            }
            _ => (ui.tr(&w("empty.title")), ui.tr(&w("empty.hint"))),
        };
        el = el.child(kit::empty("travel_explore", title, l).child(kit::para(hint, l.label, l.dim, 3)));
        if !error.is_empty() && !out {
            let this = at.clone();
            let on: Do = std::rc::Rc::new(move |cx| fetch(&this, page, cx));
            el = el.child(kit::row().w_full().justify_center().child(button(
                "haven-retry",
                "refresh",
                &w("retry"),
                false,
                on,
                ui,
            )));
        }
        return el.into_any_element();
    }
    let mut grid = kit::row().w_full().flex_wrap().items_start().gap(px(l.sm)).when(out, |el| el.opacity(0.5));
    for (i, r) in rows.iter().enumerate() {
        let id = r.text("id").to_owned();
        let on = id == chosen;
        let mut marks = kit::row().absolute().top(px(4.0)).left(px(4.0)).gap(px(3.0));
        let mut a11y = r.text("resolution").to_owned();
        if r.has("local") {
            a11y += &format!(", {}", ui.tr(&w("saved")));
            marks = marks.child(badge("✓", l));
        }
        if r.text("purity") == "sketchy" {
            let text = ui.tr(&w("purity.sketchy"));
            marks = marks.child(badge(text, l));
        }
        let size = if getting == id { ui.tr(&w("downloading")) } else { r.text("resolution").to_owned().into() };
        let pick = put(at, move |p: &mut Picker| p.sites.at = id.clone());
        grid = grid.child(
            kit::focusable(div().id(("haven", i)).cursor_pointer(), l)
                .role(gpui::Role::ListItem)
                .aria_label(SharedString::from(a11y))
                .aria_selected(on)
                .relative()
                .w(px(172.0))
                .p(px(2.0))
                .rounded(px(l.r_sm + 2.0))
                .border_2()
                .border_color(if on { l.accent } else { l.line.opacity(0.0) })
                .child(thumb(r.text("thumb"), 114.0, l))
                .child(marks)
                .child(div().absolute().bottom(px(6.0)).right(px(6.0)).child(badge(size, l)))
                .on_click(move |_, _, cx| pick(cx)),
        );
    }
    el = el.child(div().id("haven-grid").w_full().max_h(px(470.0)).overflow_y_scroll().child(grid));
    let turn = |to: i64| -> Do {
        let this = at.clone();
        std::rc::Rc::new(move |cx| fetch(&this, to, cx))
    };
    let mut foot = kit::row().w_full().gap(px(l.sm));
    if page > 1 {
        foot = foot.child(key("haven-prev", "chevron_left", &w("page.prev"), turn(page - 1), ui));
    }
    foot = foot.child(kit::text(format!("{page} / {last}"), l.label, l.dim).flex_none());
    if page < last {
        foot = foot.child(key("haven-next", "chevron_right", &w("page.next"), turn(page + 1), ui));
    }
    foot = foot.child(div().flex_1());
    if let Some(r) = rows.iter().find(|r| r.text("id") == chosen) {
        let id = r.text("id").to_owned();
        let set_to = {
            let this = at.clone();
            let output = at.read(ui.cx).target.clone();
            let palette = setting("theme.colors.palette", ui);
            move |path: &str, cx: &mut App| {
                let mut args = json!({ "path": path, "theme": !plain });
                if !output.is_empty() {
                    args["output"] = json!(output);
                }
                ask("wallpaper", "wallpaper.set", args, cx);
                if !plain && palette != "wallpaper" {
                    let ops = json!([{ "set": "theme.colors.palette", "value": "wallpaper" }]);
                    crate::local::apply(ops, "mod:wallpaper", "quick.options.refused", cx);
                }
                put(&this, |p: &mut Picker| p.sites.getting.clear())(cx);
            }
        };
        let this = at.clone();
        let on: Do = std::rc::Rc::new(move |cx| {
            let of = id.clone();
            put(&this, move |p: &mut Picker| p.sites.getting = of.clone())(cx);
            let (this, set_to) = (this.clone(), set_to.clone());
            store::act_then(
                "wallpaper.wallhaven.download",
                json!({ "id": id }),
                move |reply, cx| match reply {
                    Ok(v) => {
                        let path = v.get("data").unwrap_or(&v).text("path").to_owned();
                        set_to(&path, cx);
                    }
                    Err(f) => {
                        let text = refusal(&f, "mod-wallpaper.wallhaven.error.failed", cx);
                        put(&this, move |p: &mut Picker| {
                            p.sites.getting.clear();
                            p.said = text.clone();
                        })(cx);
                    }
                },
                cx,
            );
        });
        let busy = !getting.is_empty();
        let label = if busy {
            "downloading"
        } else if plain {
            "set"
        } else {
            "set.theme"
        };
        let nothing: Do = std::rc::Rc::new(|_| {});
        foot = foot.child(button("haven-set", "download", &w(label), true, if busy { nothing } else { on }, ui));
    }
    el.child(foot).into_any_element()
}
