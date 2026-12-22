//! The polkit dialog (docs/ux/polkit.md of the main shell). gpui has no agent, so `kurashi-polkit` holds one; this draws what it
//! asks. The daemon learns only that a dialog is up (`ui.polkit`), so the island and the cards keep out of its way.

use std::rc::Rc;

use futures::{StreamExt, channel::mpsc};
use gpui::{
    App, Context, Entity, Focusable, Global, InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    Role as A11y, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use kurashi_client::{Role, json};
use kurashi_polkit::{Agent, Event, Request};

use crate::{
    decor,
    field::Field,
    icons::icon,
    keys, kit, lock, store,
    store::Base,
    ui::Ui,
    windows::{self, Kind},
};

#[derive(Default)]
struct Polkit {
    agent: Option<Rc<Agent>>,
    /// The request that is on screen, and the output it came up on: it stays there.
    now: Option<(Request, SharedString)>,
    prompt: String,
    echo: bool,
    busy: bool,
    wrong: i64,
    failed: bool,
    info: Option<(SharedString, bool)>,
}
impl Global for Polkit {}

/// `KURASHI_POLKIT_AGENT`: "0" never registers, "1" always does. Unset, it does except in the test sandbox, so an
/// invisible shell never answers the user's own requests.
fn wanted() -> bool {
    let var = |name| std::env::var(name).unwrap_or_default();
    match var("KURASHI_POLKIT_AGENT").as_str() {
        "1" => true,
        "0" => false,
        _ => var("KURASHI_SANDBOX_NETNS_ID").is_empty(),
    }
}

pub fn start(cx: &mut App) {
    cx.set_global(Polkit::default());
    if !wanted() {
        log::info!("polkit: agent off (KURASHI_POLKIT_AGENT, or the test sandbox)");
        return;
    }
    let (tx, mut events) = mpsc::unbounded();
    let locale = std::env::var("LANG").unwrap_or_else(|_| "C".into());
    let started = cx.background_executor().spawn(async move {
        let tell = move |event| {
            let _ = tx.unbounded_send(event);
        };
        match std::env::var_os("KURASHI_POLKIT_TEST_HELPER") {
            // (a stand-in for polkit's helper, in the sandbox only: elsewhere the variable means nothing)
            Some(socket) if std::env::var_os("KURASHI_SANDBOX_NETNS_ID").is_some() => {
                Agent::start_on(None, socket.into(), &locale, tell)
            }
            _ => Agent::start(&locale, tell),
        }
    });
    cx.spawn(async move |cx| {
        match started.await {
            Ok(agent) => {
                log::info!("polkit: agent registered");
                cx.update(|cx| cx.global_mut::<Polkit>().agent = Some(Rc::new(agent)));
            }
            Err(error) => {
                log::warn!("polkit: agent not registered ({error})");
                return;
            }
        }
        while let Some(event) = events.next().await {
            cx.update(|cx| arrived(event, cx));
        }
    })
    .detach();
}

fn arrived(event: Event, cx: &mut App) {
    match event {
        Event::Asked(request) => {
            let on = windows::focused(cx).unwrap_or_default();
            let p = cx.global_mut::<Polkit>();
            p.now = Some((request, on));
            p.prompt.clear();
            (p.busy, p.failed, p.wrong, p.info) = (true, false, 0, None);
            store::act("ui.polkit", json!({ "active": true }), cx);
            windows::reconcile(cx);
        }
        Event::Prompt { text, echo } => {
            let p = cx.global_mut::<Polkit>();
            (p.prompt, p.echo, p.busy) = (text, echo, false);
        }
        Event::Info { text, error } => cx.global_mut::<Polkit>().info = Some((text.into(), error)),
        Event::Failed => {
            let p = cx.global_mut::<Polkit>();
            p.failed = true;
            p.wrong += 1;
        }
        Event::Over => {
            cx.global_mut::<Polkit>().now = None;
            store::act("ui.polkit", json!({ "active": false }), cx);
            windows::reconcile(cx);
        }
    }
    windows::redraw(Kind::Polkit, cx);
}

pub fn on(cx: &App) -> Option<SharedString> {
    cx.global::<Polkit>().now.as_ref().map(|(_, output)| output.clone())
}

fn agent(cx: &App) -> Option<Rc<Agent>> {
    cx.global::<Polkit>().agent.clone()
}

fn cancel(cx: &App) {
    if let Some(agent) = agent(cx) {
        agent.cancel();
    }
}

pub struct View {
    output: SharedString,
    base: Base,
    field: Entity<Field>,
}

impl View {
    pub fn new(output: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let answer = |text, cx: &mut App| {
            let p = cx.global_mut::<Polkit>();
            (p.busy, p.failed, p.info) = (true, false, None);
            if let Some(agent) = &p.agent {
                agent.answer(text);
            }
            windows::redraw(Kind::Polkit, cx);
        };
        View { output, base: Base::default(), field: lock::secret(answer, window, cx) }
    }
}

impl Render for View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.base.begin(cx);
        let l = &*look;
        let output = self.output.clone();
        let view = cx.entity_id();
        let p = cx.global::<Polkit>();
        let Some((request, _)) = p.now.clone() else {
            self.base.end(window, cx);
            return div().into_any_element();
        };
        let (busy, failed, echo, wrong, info) = (p.busy, p.failed, p.echo, p.wrong, p.info.clone());
        let prompt = p.prompt.trim().trim_end_matches([':', ' ']).to_owned();
        let field = self.field.clone();
        let mut ui = Ui { l, m: &mut self.base.m, window, cx: &mut *cx, view, output: &output, tick: None };
        let shown = ui.m.enter("polkit", 0.0, 1.0, Role::Effects).clamp(0.0, 1.0);
        let prompt: SharedString = match prompt.as_str() {
            "" if echo => ui.tr("polkit.response"),
            "" | "Password" => ui.tr("polkit.password"),
            _ => prompt.into(),
        };
        field.update(ui.cx, |field, _| {
            field.placeholder = prompt;
            field.secret = !echo;
            field.held = busy;
        });
        let message = request.message.trim().trim_end_matches('.').to_owned();
        let title = ui.tr("polkit.title");
        let a11y = ui.trf("polkit.a11y.dialog", &[("message", &message)]);
        let user = request.users[request.chosen].clone();
        let who = if request.users.len() < 2 {
            let text = ui.trf("polkit.as", &[("user", &user)]);
            kit::text(text, l.label, l.dim).into_any_element()
        } else {
            let label = ui.tr("polkit.identity");
            let mut chips = kit::row().flex_wrap().justify_center().gap(px(l.xs));
            for (i, user) in request.users.iter().enumerate() {
                let lit = i == request.chosen;
                chips = chips.child(kit::chip(("user", i), user.clone(), lit, l).on_click(move |_, _, cx| {
                    if let Some((request, _)) = &mut cx.global_mut::<Polkit>().now {
                        request.chosen = i;
                    }
                    if let Some(agent) = agent(cx) {
                        agent.choose(i);
                    }
                    windows::redraw(Kind::Polkit, cx);
                }));
            }
            kit::col()
                .items_center()
                .gap(px(l.xs))
                .child(kit::text(label, l.caption, l.dim))
                .child(chips)
                .into_any_element()
        };
        let (says, bad) = match info {
            _ if failed && busy => (ui.tr("polkit.failed"), true),
            _ if busy => (ui.tr("polkit.checking"), false),
            Some((text, error)) => (text, error),
            None if failed => (ui.tr("polkit.failed"), true),
            None => ("".into(), false),
        };
        let well = lock::well(field.clone(), "key", failed, wrong, busy, &mut ui);
        let (go, no) = (ui.tr("polkit.authenticate"), ui.tr("polkit.cancel"));
        let (ground, _) = ui.ground("popup.bg", l.surface);
        self.base.end(window, cx);
        let radius = l.t.num("popup.radius", l.r_lg);
        let card = decor::surface(
            kit::col().w(px(420.0)).p(px(l.xl)).gap(px(l.md)).items_center(),
            "frame",
            ground.opacity(1.0),
            false,
            radius,
            l,
        )
        .children(decor::over("frame", radius, false, l))
        .id("polkit")
        .role(A11y::Dialog)
        .aria_label(a11y)
        .relative()
        .top(px(12.0 * (1.0 - shown)))
        .opacity(shown)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .size(px(48.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(24.0_f32.min(l.r_full)))
                .bg(l.high)
                .child(icon("lock", 26.0, l.accent, true, l)),
        )
        .child(kit::text(title, l.title + 2.0, l.fg).font_weight(l.bold()))
        .child(kit::para(message, l.body, l.fg, 6).text_center())
        .child(who)
        .child(well)
        .when(!says.is_empty(), |el| el.child(kit::para(says, l.label, if bad { l.error } else { l.dim }, 3)))
        .child(
            kit::row()
                .w_full()
                .justify_end()
                .gap(px(l.sm))
                .child(kit::button("no", no, false, l).on_click(|_, _, cx| cancel(cx)))
                .child(kit::button("go", go, true, l).on_click({
                    let field = field.clone();
                    move |_, _, cx| field.update(cx, |field, cx| field.done(cx))
                })),
        )
        .child(kit::text(request.action, l.caption, l.dim.opacity(0.8)));
        let focus = field.focus_handle(cx);
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .font(l.font.clone())
            .text_color(l.fg)
            .bg(gpui::black().opacity(0.4 * shown))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| window.focus(&focus, cx))
            .on_key_down(|e, window, cx| match e.keystroke.key.as_str() {
                "escape" => cancel(cx),
                _ => keys::tab(e, window, cx),
            })
            .child(card)
            .into_any_element()
    }
}
