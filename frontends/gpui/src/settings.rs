//! Settings: a window of its own in a process of its own (`kurashi-gpui settings`), drawn from `schema.settings` (rule 3).
//! Beside the schema's pages it has the changed settings, the profiles and the mods.

use std::{cell::Cell, collections::HashSet, rc::Rc};

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, Role as A11y, ScrollHandle, SharedString, StatefulInteractiveElement,
    Styled, WeakEntity, Window, WindowBounds, WindowKind, WindowOptions, canvas, div,
    layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions},
    prelude::FluentBuilder,
    px, size,
};
use kurashi_client::{Edge, Look as _, Value, json};

use crate::{
    field::Field,
    icons::icon,
    keys, kit, local, schema,
    store::{self, Base},
    ui::{self, Ui, setting_on},
};

const CHANGED: &str = "@changed";
const PROFILES: &str = "@profiles";
const MODS: &str = "@mods";
/// A search shows the best of its hits: a short word matches hundreds, and each would be a full control.
const HITS: usize = 30;

pub fn start(cx: &mut App) {
    let env = |name| std::env::var(name).ok().filter(|v: &String| !v.is_empty());
    let (key, page) = (env("KURASHI_SETTINGS_KEY"), env("KURASHI_SETTINGS_PAGE"));
    let config = store::entity("config", cx);
    let opened = Rc::new(Cell::new(false));
    let show = move |cx: &mut App| {
        if opened.replace(true) {
            return;
        }
        open(key.clone(), page.clone(), cx);
    };
    // The config says which kind of window it is; without a daemon it comes after a moment, and says so.
    let late = show.clone();
    cx.observe(&config, move |_, cx| show(cx)).detach();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(std::time::Duration::from_millis(1500)).await;
        cx.update(late);
    })
    .detach();
}

fn open(key: Option<String>, page: Option<String>, cx: &mut App) {
    let sheet = setting_on("settings.window", "", cx) == "sheet";
    let title = store::tr("settings.ui.title", cx);
    let kind = if sheet {
        WindowKind::LayerShell(LayerShellOptions {
            namespace: "kurashi-settings".into(),
            layer: Layer::Top,
            anchor: Anchor::empty(),
            keyboard_interactivity: KeyboardInteractivity::Exclusive,
            ..Default::default()
        })
    } else {
        WindowKind::Normal
    };
    let options = WindowOptions {
        titlebar: Some(gpui::TitlebarOptions { title: Some(title), ..Default::default() }),
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(Default::default(), size(px(980.0), px(720.0))))),
        window_min_size: Some(size(px(560.0), px(400.0))),
        app_id: Some("kurashi-settings".into()),
        kind,
        ..Default::default()
    };
    let opened = cx.open_window(options, move |window, cx| {
        cx.new(|cx| {
            let mut view = Settings::new(window, cx);
            view.sheet = sheet;
            if let Some(page) = page {
                view.page = page_of(&page);
            }
            view.wanted = key;
            view
        })
    });
    cx.spawn(async move |cx| {
        if let Err(error) = opened.await {
            log::error!("settings: {error:#}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}

/// A page as a link names it.
fn page_of(link: &str) -> SharedString {
    match link.strip_prefix("mod:") {
        Some(id) => format!("mods.{id}").into(),
        None if link.starts_with("mods") && !link.starts_with("mods.") => MODS.into(),
        None if link == "mods.new" => MODS.into(),
        None => link.to_owned().into(),
    }
}

struct Settings {
    base: Base,
    focus: FocusHandle,
    sheet: bool,
    page: SharedString,
    search: Entity<Field>,
    advanced: bool,
    /// The sections whose advanced rows were asked for.
    opened: HashSet<String>,
    edge: Edge,
    scroll: ScrollHandle,
    nav: ScrollHandle,
    /// The row a link leads to: lit until something else is opened, and brought into view once.
    lit: SharedString,
    /// The setting to open at, until the schema that knows its page is there.
    wanted: Option<String>,
    bring: Rc<Cell<bool>>,
    /// What undo, redo or a profile answered.
    note: SharedString,
    profiles: Option<Result<Value, SharedString>>,
    review: Option<(SharedString, Value)>,
    name: Entity<Field>,
    file: Entity<Field>,
    /// The mod whose program is asked about before it is switched on.
    asking: SharedString,
}

impl Focusable for Settings {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Settings {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = |cx: &mut Context<Self>| {
            let field = cx.new(|cx| Field::new("", cx));
            cx.observe(&field, |_, _, cx| cx.notify()).detach();
            field
        };
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Settings {
            base: Base::default(),
            focus,
            sheet: false,
            page: "appearance".into(),
            search: field(cx),
            advanced: false,
            opened: HashSet::new(),
            edge: Edge::Top,
            scroll: ScrollHandle::new(),
            nav: ScrollHandle::new(),
            lit: "".into(),
            wanted: None,
            bring: Rc::default(),
            note: "".into(),
            profiles: None,
            review: None,
            name: field(cx),
            file: field(cx),
            asking: "".into(),
        }
    }

    fn go(&mut self, page: SharedString, cx: &mut Context<Self>) {
        self.page = page;
        self.lit = "".into();
        self.review = None;
        self.asking = "".into();
        self.scroll.set_offset(Default::default());
        self.search.update(cx, |field, cx| field.set("", cx));
        local::change(cx, |l| {
            l.unfolded = "".into();
            l.recording = "".into();
            l.taken = None;
            l.draft = None;
        });
        cx.notify();
    }

    /// Opens the page of a setting and lights its row.
    fn jump(&mut self, key: &str, cx: &mut Context<Self>) {
        let schema = store::doc("schema.settings", cx);
        for page in schema.list("pages") {
            for section in page.list("sections") {
                if let Some(row) = section.list("rows").iter().find(|r| r.text("key") == key) {
                    self.go(page.text("id").to_owned().into(), cx);
                    if row.on("advanced") {
                        self.opened.insert(section_id(page, section));
                    }
                    if let Some(edge) = section.text("id").strip_suffix("_edge").and_then(Edge::parse) {
                        self.edge = edge;
                    }
                    break;
                }
            }
        }
        self.lit = key.to_owned().into();
        self.bring.set(true);
    }

    fn undo(&mut self, back: bool, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        let then = move |reply: kurashi_client::client::Reply, cx: &mut App| {
            let note = match reply {
                Ok(_) => "".into(),
                Err(e) => ui::refusal(&e, if back { "settings.err.undo" } else { "settings.err.redo" }, cx),
            };
            let _ = this.update(cx, |this, cx| {
                this.note = note;
                cx.notify();
            });
        };
        store::undo(back, then, cx);
    }

    /// An action whose answer belongs to the page.
    fn ask(
        &mut self,
        action: &str,
        args: Value,
        failed: &'static str,
        then: impl FnOnce(&mut Self, Value, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let this = cx.weak_entity();
        let done = move |reply: kurashi_client::client::Reply, cx: &mut App| {
            let reply = reply.map_err(|e| ui::refusal(&e, failed, cx));
            let _ = this.update(cx, |this, cx| {
                match reply {
                    Ok(data) => {
                        this.note = "".into();
                        then(this, data, cx);
                    }
                    Err(why) => this.note = why,
                }
                cx.notify();
            });
        };
        store::act_then(action, args, done, cx);
    }

    fn list_profiles(&mut self, cx: &mut Context<Self>) {
        self.ask(
            "profile.list",
            json!({}),
            "settings.err.profile_list",
            |this, data, _| this.profiles = Some(Ok(data)),
            cx,
        );
    }

    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let m = k.modifiers;
        match k.key.as_str() {
            "escape" => {
                if local::of(cx).draft.is_some() {
                    local::change(cx, |l| l.draft = None);
                } else if !local::of(cx).unfolded.is_empty() {
                    local::change(cx, |l| l.unfolded = "".into());
                } else if !self.search.read(cx).text().is_empty() {
                    self.search.update(cx, |field, cx| field.set("", cx));
                    window.focus(&self.focus, cx);
                } else if self.sheet {
                    window.remove_window();
                }
            }
            "f" if m.control => window.focus(&self.search.focus_handle(cx), cx),
            "z" if m.control => self.undo(!m.shift, cx),
            "pagedown" | "pageup" => {
                let page = self.scroll.bounds().size.height * 0.9;
                let mut at = self.scroll.offset();
                let most = self.scroll.max_offset().y;
                at.y = (if k.key == "pagedown" { at.y - page } else { at.y + page }).clamp(-most, px(0.0));
                self.scroll.set_offset(at);
                cx.notify();
            }
            // Written while nothing takes it, text is a search.
            _ => match k.key_char.clone().filter(|c| !c.trim().is_empty() && !m.control && !m.alt && !m.platform) {
                Some(c) if self.focus.is_focused(window) => {
                    self.search.update(cx, |field, cx| field.set(&c, cx));
                    window.focus(&self.search.focus_handle(cx), cx);
                }
                // (left alone, so that a field gets its letters)
                _ => return keys::tab(e, window, cx),
            },
        }
        cx.stop_propagation();
    }
}

fn section_id(page: &Value, section: &Value) -> String {
    format!("{}.{}", page.text("id"), section.text("id"))
}

fn page_label(page: &Value, ui: &mut Ui) -> SharedString {
    let label = ui.tr(page.text("label"));
    if page.text("id").starts_with("mods.") { ui.trf("settings.ui.mod_page", &[("name", &label)]) } else { label }
}

/// The settings that differ from the defaults, with their pages.
fn changed<'a>(schema: &'a Value, config: &Value) -> Vec<(&'a Value, &'a Value)> {
    let mut out = Vec::new();
    for page in schema.list("pages") {
        for row in page.list("sections").iter().flat_map(|s| s.list("rows")) {
            let entry = config.get("values").and_then(|v| v.get(row.text("key")));
            let kind = entry.map(|e| (e.text("source.kind"), e.text("source.name"))).unwrap_or_default();
            if matches!(kind, ("user" | "gui" | "profile" | "nix", _) | ("forced", "nix")) {
                out.push((page, row));
            }
        }
    }
    out
}

/// This view, for the listeners of what the drawing functions make.
#[derive(Clone)]
struct Me(WeakEntity<Settings>);

impl Me {
    fn on<E>(
        &self,
        f: impl Fn(&mut Settings, &E, &mut Window, &mut Context<Settings>) + 'static,
    ) -> impl Fn(&E, &mut Window, &mut App) + 'static {
        let me = self.0.clone();
        move |e, window, cx| {
            let _ = me.update(cx, |this, cx| f(this, e, window, cx));
        }
    }
}

impl Settings {
    fn nav(&mut self, n: usize, ui: &mut Ui, me: &Me) -> AnyElement {
        let l = ui.l;
        let schema = ui.doc("schema.settings");
        let mut el = kit::col().gap(px(2.0)).p(px(l.sm));
        let searching = !self.search.read(ui.cx).text().trim().is_empty();
        let at = self.page.clone();
        let entry = |id: &str, name: &str, label: SharedString| {
            let id: SharedString = id.to_owned().into();
            let lit = !searching && at == id;
            let open = id.clone();
            kit::line(id, Some(name), label, "", lit, l)
                .role(A11y::Tab)
                .aria_selected(lit)
                .on_click(me.on(move |this, _, _, cx| this.go(open.clone(), cx)))
        };
        let heading = |s| kit::heading(s, l).px(px(l.sm)).pt(px(l.md)).pb(px(2.0));
        for group in schema.list("groups") {
            let label = ui.tr(group.text("label"));
            el = el.child(heading(label));
            for page in schema.list("pages").iter().filter(|p| p.get("group") == group.get("id")) {
                let label = ui.tr(page.text("label"));
                el = el.child(entry(page.text("id"), page.text("icon"), label));
            }
        }
        let label = ui.tr("settings.group.mods");
        el = el.child(heading(label));
        let mods = ui.doc("mods");
        for page in schema.list("pages").iter().filter(|p| p.has("mod")) {
            let id = page.text("mod");
            let icon = mods.list("mods").iter().find(|m| m.text("id") == id).map(|m| m.text("icon"));
            let label = ui.tr(page.text("label"));
            el = el.child(entry(page.text("id"), icon.filter(|i| !i.is_empty()).unwrap_or("extension"), label));
        }
        let label = ui.tr("settings.ui.mods_manage");
        el = el.child(entry(MODS, "extension", label)).child(kit::separator(l).my(px(l.sm)));
        let label = ui.trf("settings.ui.changed_count", &[("n", &n.to_string())]);
        el = el.child(entry(CHANGED, "edit_note", label));
        let label = ui.tr("settings.ui.profiles");
        el = el.child(entry(PROFILES, "folder_special", label));
        el.into_any_element()
    }

    /// A row of a card; the one a link led to is lit, and brought into view once it has its place.
    fn row(&self, row: &Value, schema: &Value, crumb: Option<String>, ui: &mut Ui) -> AnyElement {
        let l = ui.l;
        let lit = self.lit == row.text("key");
        let drawn = schema::row(row, schema, true, ui);
        let el = kit::col()
            .relative()
            .w_full()
            .px(px(l.sm))
            .py(px(l.xs))
            .rounded(px(l.r_sm))
            .when(lit, |el| el.bg(l.selected))
            .children(crumb.map(|t| kit::text(t, l.caption, l.dim)))
            .child(drawn);
        if !lit || !self.bring.get() {
            return el.into_any_element();
        }
        let (bring, scroll) = (self.bring.clone(), self.scroll.clone());
        el.child(
            canvas(
                move |b, window, _| {
                    let view = scroll.bounds();
                    if view.size.height <= px(0.0) || !bring.replace(false) {
                        return window.request_animation_frame();
                    }
                    let mut at = scroll.offset();
                    at.y = (at.y - (b.top() - view.top() - px(80.0))).clamp(-scroll.max_offset().y, px(0.0));
                    scroll.set_offset(at);
                    window.request_animation_frame();
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        )
        .into_any_element()
    }

    fn section(&self, page: &Value, section: &Value, schema: &Value, ui: &mut Ui, me: &Me) -> AnyElement {
        let l = ui.l;
        let id = section_id(page, section);
        let opened = self.advanced || self.opened.contains(&id);
        let rows = section.list("rows");
        let more = rows.iter().filter(|r| r.on("advanced")).count();
        let label = ui.tr(section.text("label"));
        let mut el = kit::block(l).w_full().child(
            kit::row()
                .gap(px(l.sm))
                .when(section.has("icon"), |el| el.child(icon(section.text("icon"), l.icon, l.accent, false, l)))
                .child(kit::text(label, l.title, l.fg).font_weight(l.medium())),
        );
        for row in rows.iter().filter(|r| opened || !r.on("advanced")) {
            el = el.child(self.row(row, schema, None, ui));
        }
        if more > 0 && !self.advanced {
            let text = if opened {
                ui.tr("settings.ui.adv_fewer")
            } else {
                ui.trf("settings.ui.adv_more", &[("n", &more.to_string())])
            };
            el = el.child(kit::row().child(
                kit::button(SharedString::from(format!("{id}+")), text, false, l).on_click(me.on(
                    move |this, _, _, cx| {
                        if !this.opened.remove(&id) {
                            this.opened.insert(id.clone());
                        }
                        cx.notify();
                    },
                )),
            ));
        }
        el.into_any_element()
    }

    fn page(&mut self, ui: &mut Ui, me: &Me) -> Vec<AnyElement> {
        let l = ui.l;
        let schema = ui.doc("schema.settings");
        let Some(page) = schema.list("pages").iter().find(|p| p.text("id") == &*self.page) else {
            // (a mod that was removed, or no daemon yet)
            let text = ui.tr(if schema.is_null() { "settings.ui.disconnected" } else { "settings.ui.mod_gone" });
            return vec![kit::empty("link_off", text, l).into_any_element()];
        };
        let title = page_label(page, ui);
        let mut head =
            kit::row().gap(px(l.md)).child(kit::text(title, l.display, l.fg).font_weight(l.bold()).flex_1());
        if let Some(open) = page.get("open").filter(|o| !o.is_null()) {
            let known = format!("settings.page_open.{}", page.text("id"));
            let known = if store::strings(ui.cx).has(&known) { &known } else { "settings.ui.mod_open" };
            let label = ui.tr(known);
            let (action, args) = (open.text("action").to_owned(), open.get("args").cloned().unwrap_or(json!({})));
            head = head.child(kit::button("page-open", label, false, l).on_click(me.on(move |this, _, _, cx| {
                this.ask(&action, args.clone(), "settings.ui.open_failed", |_, _, _| {}, cx)
            })));
        }
        let mut out = vec![head.into_any_element()];
        if page.has("mod") {
            out.push(self.mod_head(page.text("mod"), ui, me));
        }
        let edges = page.list("sections").iter().filter_map(|s| s.text("id").strip_suffix("_edge")).count();
        if edges > 1 {
            // One edge at a time (K71): the four are the same rows.
            let mut chips = kit::row().gap(px(l.xs));
            for edge in Edge::ALL {
                let label = ui.tr(&format!("settings.section.{}_edge", edge.name()));
                chips = chips.child(kit::chip(("edge", edge as usize), label, edge == self.edge, l).on_click(
                    me.on(move |this, _, _, cx| {
                        this.edge = edge;
                        cx.notify();
                    }),
                ));
            }
            out.push(chips.into_any_element());
        }
        let edge_of = |s: &Value| s.text("id").strip_suffix("_edge").and_then(Edge::parse);
        let (first, rest): (Vec<_>, Vec<_>) = page.list("sections").iter().partition(|s| edge_of(s).is_some());
        for section in first.into_iter().filter(|s| edge_of(s) == Some(self.edge)).chain(rest) {
            out.push(self.section(page, section, &schema, ui, me));
        }
        if page.list("sections").is_empty() {
            let text = ui.tr("settings.mods.no_settings");
            out.push(kit::text(text, l.body, l.dim).into_any_element());
        }
        let related = page.list("related");
        if !related.is_empty() {
            let label = ui.tr("settings.ui.related");
            let mut row = kit::row().flex_wrap().gap(px(l.xs)).child(kit::text(label, l.label, l.dim).flex_none());
            for id in related.iter().filter_map(Value::as_str) {
                let Some(page) = schema.list("pages").iter().find(|p| p.text("id") == id) else { continue };
                let (label, id) = (page_label(page, ui), SharedString::from(id.to_owned()));
                row = row.child(
                    kit::chip(SharedString::from(format!("to-{id}")), label, false, l)
                        .on_click(me.on(move |this, _, _, cx| this.go(id.clone(), cx))),
                );
            }
            out.push(row.into_any_element());
        }
        out
    }

    fn hits(&mut self, query: &str, ui: &mut Ui) -> Vec<AnyElement> {
        let l = ui.l;
        let schema = ui.doc("schema.settings");
        let query = query.to_lowercase();
        let (mut named, mut told, mut all) = (Vec::new(), Vec::new(), 0);
        for page in schema.list("pages") {
            for section in page.list("sections") {
                for row in section.list("rows") {
                    all += 1;
                    let name = format!("{} {}", ui.tr(row.text("label")), row.text("key")).to_lowercase();
                    if name.contains(&query) {
                        named.push((page, section, row));
                    } else if row.has("help") && ui.tr(row.text("help")).to_lowercase().contains(&query) {
                        told.push((page, section, row));
                    }
                }
            }
        }
        let count = named.len() + told.len();
        if count == 0 {
            let text = ui.trf("settings.ui.no_match_scope", &[("query", &query), ("count", &all.to_string())]);
            return vec![kit::empty("search_off", text, l).into_any_element()];
        }
        let mut card = kit::block(l).w_full();
        for (page, section, row) in named.into_iter().chain(told).take(HITS) {
            let crumb = format!("{} › {}", page_label(page, ui), ui.tr(section.text("label")));
            card = card.child(self.row(row, &schema, Some(crumb), ui));
        }
        let mut out = vec![card.into_any_element()];
        if count > HITS {
            let values = [("shown", &*HITS.to_string()), ("count", &*count.to_string())];
            let text = ui.trf("settings.ui.search_more", &values);
            out.push(kit::text(text, l.label, l.dim).into_any_element());
        }
        out
    }

    fn changed(&mut self, ui: &mut Ui, me: &Me) -> Vec<AnyElement> {
        let l = ui.l;
        let (schema, config) = (ui.doc("schema.settings"), ui.doc("config"));
        let list = changed(&schema, &config);
        let (title, help) = (ui.tr("settings.ui.changed"), ui.tr("settings.ui.changed_help"));
        let mut out = vec![
            kit::text(title, l.display, l.fg).font_weight(l.bold()).into_any_element(),
            kit::para(help, l.body, l.dim, 4).into_any_element(),
        ];
        if list.is_empty() {
            let text = ui.tr("settings.ui.changed_empty");
            out.push(kit::empty("check_circle", text, l).into_any_element());
            return out;
        }
        let user: Vec<String> = list
            .iter()
            .map(|(_, row)| row.text("key").to_owned())
            .filter(|key| {
                config.get("values").and_then(|v| v.get(key)).is_some_and(|e| e.text("source.kind") == "user")
            })
            .collect();
        if !user.is_empty() {
            // What it does is on this page; the second press is it, and undo takes it back.
            let armed = &*local::of(ui.cx).armed == "reset-all";
            let text = ui.trf("settings.ui.reset_all", &[("n", &user.len().to_string())]);
            let sure = ui.tr("settings.ui.reset_confirm");
            let label = if armed { format!("{sure}?").into() } else { text };
            out.push(
                kit::row()
                    .child(kit::button("reset-all", label, armed, l).on_click(me.on(move |_, _, _, cx| {
                        if local::armed("reset-all", cx) {
                            let ops: Vec<Value> = user.iter().map(|key| json!({ "reset": key })).collect();
                            local::apply(json!(ops), "reset-all", "settings.ui.reset_failed", cx);
                        }
                    })))
                    .into_any_element(),
            );
        }
        out.extend(crate::cards::error("reset-all", ui));
        let mut last = "";
        let mut card = kit::block(l).w_full();
        for (page, row) in list {
            if page.text("id") != last {
                if !last.is_empty() {
                    out.push(std::mem::replace(&mut card, kit::block(l).w_full()).into_any_element());
                }
                last = page.text("id");
                let label = page_label(page, ui);
                card = card.child(kit::text(label, l.title, l.fg).font_weight(l.medium()));
            }
            card = card.child(self.row(row, &schema, None, ui));
        }
        out.push(card.into_any_element());
        out
    }

    fn profiles(&mut self, ui: &mut Ui, me: &Me) -> Vec<AnyElement> {
        let l = ui.l;
        let (title, help) = (ui.tr("settings.ui.profiles"), ui.tr("settings.ui.profiles_help"));
        let mut out = vec![
            kit::text(title, l.display, l.fg).font_weight(l.bold()).into_any_element(),
            kit::para(help, l.body, l.dim, 6).into_any_element(),
        ];
        let sure = &*local::of(ui.cx).armed == "profile-save";
        let save = if sure { "settings.ui.profile_replace" } else { "settings.ui.save" };
        let (label, save) = (ui.tr("settings.ui.save_current"), ui.tr(save));
        let name = self.name.clone();
        out.push(
            kit::block(l)
                .w_full()
                .child(kit::text(label, l.title, l.fg).font_weight(l.medium()))
                .child(kit::row().gap(px(l.sm)).child(div().w(px(280.0)).child(name.clone())).child(
                    kit::button("profile-save", save, true, l).on_click(me.on(move |this, _, _, cx| {
                        let text = name.read(cx).text().trim().to_owned();
                        if text.is_empty() {
                            return;
                        }
                        let taken = this.profiles.as_ref().and_then(|p| p.as_ref().ok()).is_some_and(|p| {
                            p.list("profiles").iter().any(|p| p.text("name") == text && !p.on("bundled"))
                        });
                        if taken && !local::armed("profile-save", cx) {
                            let ask = &[("name", &*text)];
                            this.note = store::trf("settings.ui.profile_replace_ask", ask, cx);
                            return cx.notify();
                        }
                        let args = json!({ "name": text });
                        let done = |this: &mut Settings, _, cx: &mut Context<Settings>| {
                            this.name.update(cx, |field, cx| field.set("", cx));
                            this.note = store::tr("settings.ui.profile_saved", cx);
                            this.profiles = None;
                        };
                        this.ask("profile.save", args, "settings.err.profile_save", done, cx);
                    })),
                ))
                .into_any_element(),
        );
        let list = match &self.profiles {
            Some(Ok(list)) => list.list("profiles").to_vec(),
            Some(Err(_)) => Vec::new(),
            None => {
                self.profiles = Some(Ok(Value::Null));
                let me = me.clone();
                ui.cx.defer(move |cx| {
                    let _ = me.0.update(cx, |this, cx| this.list_profiles(cx));
                });
                Vec::new()
            }
        };
        let mut card = kit::block(l).w_full();
        for profile in &list {
            let name: SharedString = profile.text("name").to_owned().into();
            let from = ui.tr(if profile.on("bundled") {
                "settings.ui.origin_bundled"
            } else {
                "settings.ui.origin_yours"
            });
            let hint = if profile.on("bundled") {
                "settings.ui.profile_keep_hint"
            } else {
                "settings.ui.profile_snapshot_hint"
            };
            let shown = self.review.as_ref().filter(|(n, _)| *n == name).map(|(_, r)| r.clone());
            let label =
                ui.tr(if shown.is_some() { "settings.ui.profile_hide" } else { "settings.ui.profile_show" });
            let n = name.clone();
            let hide = shown.is_some();
            card = card.child(
                kit::row()
                    .gap(px(l.sm))
                    .child(kit::text(name.clone(), l.body, l.fg))
                    .child(kit::text(from, l.caption, l.dim).flex_1())
                    .child(kit::button(SharedString::from(format!("show-{name}")), label, false, l).on_click(
                        me.on(move |this, _, _, cx| {
                            if hide {
                                this.review = None;
                                return cx.notify();
                            }
                            let n = n.clone();
                            this.ask(
                                "profile.preview",
                                json!({ "name": &*n }),
                                "settings.err.profile_preview",
                                move |this, data, _| this.review = Some((n, data)),
                                cx,
                            );
                        }),
                    )),
            );
            card = card.children(shown.map(|review| diff(&name, &review, hint, ui, me)));
        }
        out.push(card.into_any_element());
        let (label, help, go) = (
            ui.tr("settings.ui.import_head"),
            ui.tr("settings.ui.import_help"),
            ui.tr("settings.ui.import_review"),
        );
        let file = self.file.clone();
        out.push(
            kit::block(l)
                .w_full()
                .child(kit::text(label, l.title, l.fg).font_weight(l.medium()))
                .child(kit::para(help, l.label, l.dim, 3))
                .child(kit::row().gap(px(l.sm)).child(div().w(px(380.0)).child(file.clone())).child(
                    kit::button("profile-import", go, false, l).on_click(me.on(move |this, _, _, cx| {
                        let path = file.read(cx).text().trim().to_owned();
                        if path.is_empty() {
                            return;
                        }
                        let args = json!({ "path": path });
                        let shown = move |this: &mut Settings, data, _: &mut Context<Settings>| {
                            this.review = Some((format!("file:{path}").into(), data));
                        };
                        this.ask("profile.import", args, "settings.err.profile_import", shown, cx);
                    })),
                ))
                .children(
                    self.review
                        .clone()
                        .filter(|(name, _)| name.starts_with("file:"))
                        .map(|(name, review)| diff(&name, &review, "", ui, me)),
                )
                .into_any_element(),
        );
        out
    }

    fn switch(&mut self, id: &str, on: bool, sure: bool, cx: &mut Context<Self>) {
        let mods = store::doc("mods", cx);
        let entry = mods.list("mods").iter().find(|m| m.text("id") == id);
        if on && !sure && entry.is_some_and(asks) {
            self.asking = id.to_owned().into();
            return cx.notify();
        }
        self.asking = "".into();
        let action = if on { "mod.enable" } else { "mod.disable" };
        local::request(&format!("mod:{id}"), action, json!({ "id": id }), "settings.ui.mods_failed", cx);
        cx.notify();
    }

    /// The switch of a mod with what it is and what it reaches; asked first where it runs a program of its own.
    fn mod_card(&mut self, entry: &Value, full: bool, ui: &mut Ui, me: &Me) -> AnyElement {
        let l = ui.l;
        let id: SharedString = entry.text("id").to_owned().into();
        let name = ui.tr(entry.text("name"));
        let state = entry.text("state").to_owned();
        let on = state == "enabled";
        let words = ui.tr(&format!("settings.ui.mod_state.{state}"));
        let forced = {
            let entry = schema::entry("mods.enabled", ui);
            entry.has("forced_by") || entry.text("source.kind") == "forced"
        };
        let inert = state == "invalid" || forced;
        let p = ui.m.on(("mod", &id), on);
        let facts: Vec<String> = [
            Some(format!("v{}", entry.text("version"))),
            entry.has("tier").then(|| ui.tr(&format!("settings.ui.tier.{}", entry.text("tier"))).to_string()),
            entry.has("cost").then(|| ui.tr(&format!("settings.ui.cost.{}", entry.text("cost"))).to_string()),
        ]
        .into_iter()
        .flatten()
        .collect();
        let known = |key: String, plain: &str, ui: &mut Ui| {
            if store::strings(ui.cx).has(&key) { ui.tr(&key).to_string() } else { plain.to_owned() }
        };
        let words_of = |list: &[Value], head: &str, ui: &mut Ui| {
            let list = list.iter().filter_map(Value::as_str);
            list.map(|w| known(format!("{head}{w}"), w, ui)).collect::<Vec<_>>().join(", ")
        };
        let mut adds = Vec::new();
        for provide in entry.list("provides").iter().filter_map(Value::as_str) {
            let (kind, of) = provide.split_once(':').unwrap_or((provide, ""));
            let key = format!("settings.adds.{kind}");
            let text = if store::strings(ui.cx).has(&key) {
                ui.trf(&key, &[("id", of)]).to_string()
            } else {
                provide.to_owned()
            };
            if !adds.contains(&text) {
                adds.push(text);
            }
        }
        let none = ui.tr("settings.ui.mod_none").to_string();
        let or = |s: String| if s.is_empty() { none.clone() } else { s };
        let caps = or(words_of(entry.list("capabilities"), "settings.ui.cap.", ui));
        let reach = format!(
            "{}: {caps}   {}: {}",
            ui.tr("settings.ui.mod_caps"),
            ui.tr("settings.ui.mod_adds"),
            or(adds.join(", "))
        );
        let running = match words_of(entry.list("running_reasons"), "", ui) {
            why if !why.is_empty() => ui.trf("settings.mods.running_now", &[("reasons", &why)]),
            _ if on => ui.tr("settings.mods.idle"),
            _ => ui.tr("settings.mods.not_running"),
        };
        let about = entry.has("description").then(|| ui.tr(entry.text("description")));
        let errors: Vec<SharedString> = entry
            .list("errors")
            .iter()
            .map(|e| ui.tr(&format!("mods.error.{}", e.as_str().unwrap_or(e.text("code")))))
            .collect();
        let failed = local::failed(&format!("mod:{id}"), ui.cx);
        let preview = entry.on("preview").then(|| ui.tr("settings.ui.mod_preview"));
        let has_page = !full && ui.doc("schema.settings").list("pages").iter().any(|p| p.text("mod") == &*id);
        let settings = ui.tr("settings.ui.mod_open");
        // Its page here, apart from whether it runs. (A mod that is on has it anyway.)
        let page = (!on && state != "invalid").then(|| {
            let (action, key) = if has_page || full { ("mod.unload", "unload") } else { ("mod.load", "load") };
            let label = ui.tr(&format!("settings.mods.{key}"));
            let id = id.clone();
            kit::button(SharedString::from(format!("load-{id}")), label, false, l).on_click(move |_, _, cx| {
                local::request(&format!("mod:{id}"), action, json!({ "id": &*id }), "settings.ui.mods_failed", cx)
            })
        });
        let toggle = {
            let id = id.clone();
            kit::toggle(SharedString::from(format!("mod-{id}")), on, p, inert, name.clone(), l)
                .when(!inert, |el| el.on_click(me.on(move |this, _, _, cx| this.switch(&id, !on, false, cx))))
        };
        let to = SharedString::from(format!("mods.{id}"));
        let mut el = kit::block(l).w_full().child(
            kit::row()
                .gap(px(l.md))
                .items_start()
                .child(icon(
                    match entry.text("icon") {
                        "" => "extension",
                        name => name,
                    },
                    24.0,
                    if on { l.accent } else { l.dim },
                    on,
                    l,
                ))
                .child(
                    kit::col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.0))
                        .child(
                            kit::row()
                                .gap(px(l.sm))
                                .child(kit::text(name.clone(), l.body, l.fg).font_weight(l.bold()))
                                .child(kit::text(words, l.caption, if on { l.accent } else { l.dim }))
                                .children(preview.map(|t| kit::text(t, l.caption, l.warning))),
                        )
                        .children(about.map(|t| kit::para(t, l.label, l.dim, 12)))
                        .child(kit::text(facts.join(" · "), l.caption, l.dim))
                        .child(kit::para(reach, l.caption, l.dim, 6))
                        .child(kit::text(running, l.caption, if entry.on("running") { l.fg } else { l.dim }))
                        .children(errors.into_iter().map(|t| kit::para(t, l.caption, l.error, 2)))
                        .children(failed.map(|t| kit::para(t, l.caption, l.error, 3))),
                )
                .when(has_page, |el| {
                    el.child(
                        kit::button(SharedString::from(format!("page-{id}")), settings, false, l)
                            .on_click(me.on(move |this, _, _, cx| this.go(to.clone(), cx))),
                    )
                })
                .children(page)
                .child(toggle),
        );
        if self.asking == id {
            let programs = programs(entry);
            let text = if programs.is_empty() {
                ui.trf("settings.mods.automate_ask", &[("name", &name)])
            } else {
                ui.trf("settings.mods.program_ask", &[("name", &name), ("program", &programs)])
            };
            let (yes, no) = (ui.tr("settings.mods.program_yes"), ui.tr("settings.mods.program_no"));
            let id = id.clone();
            el = el.child(kit::para(text, l.label, l.fg, 6)).child(
                kit::row()
                    .gap(px(l.sm))
                    .child(
                        kit::button("mod-yes", yes, true, l)
                            .on_click(me.on(move |this, _, _, cx| this.switch(&id, true, true, cx))),
                    )
                    .child(kit::button("mod-no", no, false, l).on_click(me.on(|this, _, _, cx| {
                        this.asking = "".into();
                        cx.notify();
                    }))),
            );
        }
        el.into_any_element()
    }

    fn mod_head(&mut self, id: &str, ui: &mut Ui, me: &Me) -> AnyElement {
        let mods = ui.doc("mods");
        match mods.list("mods").iter().find(|m| m.text("id") == id) {
            Some(entry) => self.mod_card(entry, true, ui, me),
            None => gpui::Empty.into_any_element(),
        }
    }

    fn mods(&mut self, ui: &mut Ui, me: &Me) -> Vec<AnyElement> {
        let l = ui.l;
        let (title, help) = (ui.tr("settings.ui.mods"), ui.tr("settings.ui.mods_help"));
        let mut out = vec![
            kit::text(title, l.display, l.fg).font_weight(l.bold()).into_any_element(),
            kit::para(help, l.body, l.dim, 4).into_any_element(),
        ];
        let mods = ui.doc("mods");
        if mods.list("mods").is_empty() {
            let text = ui.tr("settings.ui.mods_empty");
            out.push(kit::empty("extension", text, l).into_any_element());
        }
        for entry in mods.list("mods") {
            out.push(self.mod_card(entry, false, ui, me));
        }
        out
    }
}

/// The programs a mod starts as the user.
fn programs(entry: &Value) -> String {
    entry.list("hosts").iter().map(|h| h.text("exec")).filter(|e| !e.is_empty()).collect::<Vec<_>>().join(", ")
}

fn asks(entry: &Value) -> bool {
    !programs(entry).is_empty() || entry.list("capabilities").iter().any(|c| c == "automate")
}

/// What a profile would change, and the button that loads it.
fn diff(name: &SharedString, review: &Value, hint: &str, ui: &mut Ui, me: &Me) -> AnyElement {
    let l = ui.l;
    let schema = ui.doc("schema.settings");
    let list: Vec<&Value> = review.list("diff").iter().filter(|d| !d.on("same_value")).collect();
    let mut el = kit::col().w_full().gap(px(2.0)).p(px(l.sm)).rounded(px(l.r_sm)).bg(l.high.opacity(0.5));
    let file = name.strip_prefix("file:").map(str::to_owned);
    let title = match &file {
        Some(_) => review.text("name").to_owned(),
        None => name.to_string(),
    };
    let head = if list.is_empty() {
        ui.trf("settings.ui.profile_none_differ", &[("name", &title)])
    } else if file.is_some() {
        ui.trf("settings.ui.import_title", &[("name", &title), ("n", &list.len().to_string())])
    } else {
        ui.trf("settings.ui.profile_differ", &[("name", &title), ("n", &list.len().to_string())])
    };
    el = el.child(kit::text(head, l.label, l.fg).font_weight(l.medium()));
    for d in &list {
        let key = d.text("key");
        let named = schema.list("pages").iter().flat_map(|p| p.list("sections")).find_map(|section| {
            let row = section.list("rows").iter().find(|r| r.text("key") == key)?;
            Some((section.text("label"), row.text("label")))
        });
        // (four edges have a bar each)
        let label = match named {
            Some((section, row)) => format!("{} › {}", ui.tr(section), ui.tr(row)),
            None => key.to_owned(),
        };
        let value = |side: &str| d.get(side).and_then(|s| s.get("value")).map(said).unwrap_or_else(|| "—".into());
        let (before, after) = (value("before"), value("after"));
        let text = ui.trf("settings.ui.reset_line", &[("name", &label), ("before", &before), ("after", &after)]);
        el = el.child(kit::para(text, l.caption, l.dim, 2));
    }
    let not = review.list("not_applied");
    if !not.is_empty() {
        let label = ui.tr("settings.ui.not_applied_head");
        el = el.child(kit::text(label, l.label, l.warning));
        for d in not {
            el = el.child(kit::text(d.as_str().unwrap_or(d.text("key")).to_owned(), l.caption, l.dim));
        }
    }
    if !hint.is_empty() {
        let hint = ui.tr(hint);
        el = el.child(kit::para(hint, l.caption, l.dim, 6).pt(px(l.xs)));
    }
    let go = ui.tr(if file.is_some() { "settings.ui.import_apply" } else { "settings.ui.profile_revert" });
    let name = name.clone();
    el.child(kit::row().pt(px(l.xs)).child(kit::button("profile-load", go, true, l).on_click(me.on(
        move |this, _, _, cx| {
            let done = |this: &mut Settings, _, cx: &mut Context<Settings>| {
                this.review = None;
                this.profiles = None;
                this.note = store::tr("settings.ui.profile_loaded", cx);
            };
            match &file {
                Some(path) => {
                    let args = json!({ "path": path, "apply": true });
                    this.ask("profile.import", args, "settings.err.profile_import", done, cx)
                }
                None => this.ask("profile.load", json!({ "name": &*name }), "settings.err.profile_load", done, cx),
            }
        },
    ))))
    .into_any_element()
}

/// A value in a line of text.
fn said(v: &Value) -> String {
    match v {
        Value::String(s) if s.is_empty() => "—".into(),
        Value::Array(list) if list.is_empty() => "—".into(),
        Value::String(s) => s.clone(),
        Value::Array(list) => list.iter().map(said).collect::<Vec<_>>().join(", "),
        Value::Object(_) => "…".into(),
        v => v.to_string(),
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.base.begin(cx);
        let l = &*look;
        let view = cx.entity_id();
        for (field, key) in [
            (&self.search, "settings.ui.search"),
            (&self.name, "settings.ui.save_name"),
            (&self.file, "settings.ui.import_placeholder"),
        ] {
            let text = store::tr(key, cx);
            if field.read(cx).placeholder != text {
                field.update(cx, |field, _| field.placeholder = text);
            }
        }
        if !store::doc("schema.settings", cx).is_null()
            && let Some(key) = self.wanted.take()
        {
            self.jump(&key, cx);
        }
        let live = !store::stale(cx);
        let mut m = std::mem::take(&mut self.base.m);
        let me = Me(cx.weak_entity());
        let query = self.search.read(cx).text().trim().to_owned();
        let (schema, config) = (store::doc("schema.settings", cx), store::doc("config", cx));
        let n = changed(&schema, &config).len();
        let scope = local::of(cx).scope.clone();
        let output = scope.clone();
        let mut ui = Ui { l, m: &mut m, window, cx: &mut *cx, view, output: &output, tick: None };
        let nav = self.nav(n, &mut ui, &me);
        let body = match &*self.page.clone() {
            _ if !query.is_empty() => self.hits(&query, &mut ui),
            CHANGED => self.changed(&mut ui, &me),
            PROFILES => self.profiles(&mut ui, &me),
            MODS => self.mods(&mut ui, &me),
            _ => self.page(&mut ui, &me),
        };
        let tick = ui.tick;
        self.base.m = m;
        let history = config.get("history").cloned().unwrap_or_default();
        let step = |back: bool, name: &str, flag: &str, cx: &mut Context<Self>| {
            let on = live && history.on(flag);
            let label = store::tr(&format!("settings.ui.{name}"), cx);
            kit::icon_button(SharedString::from(name.to_owned()), name, label, 32.0, false, l)
                .when(!on, |el| el.opacity(0.4))
                .when(on, |el| el.on_click(cx.listener(move |this, _, _, cx| this.undo(back, cx))))
        };
        let (undo, redo) = (step(true, "undo", "can_undo", cx), step(false, "redo", "can_redo", cx));
        let advanced = store::tr("settings.ui.advanced", cx);
        let on = self.advanced;
        let p = self.base.m.on("advanced", on);
        let title = store::tr("settings.ui.title", cx);
        let outputs: Vec<String> = store::doc("svc.workspaces", cx)
            .at("outputs")
            .and_then(Value::as_object)
            .map(|o| o.keys().filter(|k| *k != "*").cloned().collect())
            .unwrap_or_default();
        let mut scopes = kit::row().gap(px(l.xs)).px(px(l.lg)).py(px(l.xs));
        if !outputs.is_empty() {
            let (label, all) = (store::tr("settings.ui.output", cx), store::tr("settings.ui.all_outputs", cx));
            scopes = scopes.child(kit::text(label, l.label, l.dim).flex_none());
            let list = std::iter::once((all, SharedString::default()));
            for (name, value) in list.chain(outputs.into_iter().map(|o| (o.clone().into(), o.into()))) {
                scopes = scopes.child(
                    kit::chip(SharedString::from(format!("on-{value}")), name, scope == value, l)
                        .on_click(move |_, _, cx| local::change(cx, |l| l.scope = value.clone())),
                );
            }
        }
        let note = if live { self.note.clone() } else { store::tr("settings.ui.disconnected", cx) };
        if let Some(ms) = tick {
            self.base.tick(ms, view, cx);
        }
        self.base.end(window, cx);
        let wide = window.viewport_size().width > px(720.0);
        let radius = if self.sheet { l.r_lg } else { 0.0 };
        kit::col()
            .id("settings")
            .role(A11y::Application)
            .aria_label(title.clone())
            .track_focus(&self.focus)
            .size_full()
            .font(l.font.clone())
            .text_color(l.fg)
            .bg(l.surface)
            .rounded(px(radius))
            .overflow_hidden()
            .capture_key_down(|e, _, cx| {
                if schema::record(e, cx) {
                    cx.stop_propagation();
                }
            })
            .on_key_down(cx.listener(Self::key))
            .child(
                kit::row()
                    .flex_none()
                    .h(px(56.0))
                    .px(px(l.lg))
                    .gap(px(l.md))
                    .bg(l.low)
                    .when(wide, |el| el.child(kit::text(title, l.title, l.fg).font_weight(l.bold()).flex_none()))
                    .child(div().w(px(260.0)).child(self.search.clone()))
                    .child(undo)
                    .child(redo)
                    .child(kit::text(note, l.label, if live { l.dim } else { l.error }).flex_1())
                    .child(kit::text(advanced.clone(), l.label, l.dim).flex_none())
                    .child(kit::toggle("advanced", on, p, false, advanced, l).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.advanced = !this.advanced;
                            cx.notify();
                        },
                    ))),
            )
            .child(scopes.flex_none())
            .child(
                kit::row()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .child(
                        div()
                            .id("nav")
                            .role(A11y::Navigation)
                            .flex_none()
                            .w(px(if wide { 220.0 } else { 170.0 }))
                            .h_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.nav)
                            .child(nav),
                    )
                    .child(
                        div()
                            .id("page")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .when(!live, |el| el.opacity(0.6))
                            .child(kit::col().max_w(px(860.0)).p(px(l.lg)).gap(px(l.md)).children(body)),
                    ),
            )
    }
}
