//! A chat with the user's own model (docs/ux/ai.md of the main shell). The daemon talks to the provider and keeps the
//! conversations; an answer arrives in parts as `reply`.

use std::ops::Range;

use crate::el::{AnyElement, IntoElement, ScrollHandle, SharedString, div, px};
use kurashi_client::{Look as _, Value, json};

use super::{BASE, Native, button, field, go, key, note, or, own, put, state};
use crate::{
    icons::icon,
    kit,
    ui::{Ui, hhmm},
};

pub const MOD: Native = Native { id: "ai", width: 560.0, panel: Some(panel), ..BASE };

#[derive(Default)]
struct Chat {
    history: bool,
    picking: bool,
    /// The thoughts that are unfolded: message and block.
    open: Vec<(i64, usize)>,
    view: ScrollHandle,
    /// How much was there at the last frame: more of it scrolls to the end.
    len: usize,
}

fn provider(id: &str, ui: &mut Ui) -> SharedString {
    ui.tr(&format!("mods.ai.provider.{}", if id.is_empty() { "ollama" } else { id }))
}

fn why(key: &str, detail: &str, p: &Value, ui: &mut Ui) -> String {
    let name = provider(p.text("id"), ui);
    let of = if detail.is_empty() { p.text("key") } else { detail };
    let text = ui.trf(key, &[("url", p.text("url")), ("provider", &name), ("key", of)]);
    if detail.is_empty() || key == "mod-ai.error.no_key" { text.to_string() } else { format!("{text}\n{detail}") }
}

/// The marks of Markdown that carry meaning inside a line: strong, slanted, code; and a line's own (a heading, a list).
fn marked(text: &str) -> (String, Vec<(Range<usize>, Mark)>) {
    let (mut out, mut marks) = (String::new(), Vec::new());
    for (i, line) in text.lines().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let start = out.len();
        let bare = line.trim_start();
        let level = bare.chars().take_while(|c| *c == '#').count();
        let line = match () {
            _ if (1..=6).contains(&level) && bare[level..].starts_with(' ') => {
                bare[level..].trim_start().to_owned()
            }
            _ if bare.starts_with("- ") || bare.starts_with("* ") => {
                format!("{}• {}", &line[..line.len() - bare.len()], &bare[2..])
            }
            _ => line.to_owned(),
        };
        let mut rest = line.as_str();
        while let Some(at) = rest.find(['*', '`', '_']) {
            let (mark, kind) = match &rest[at..] {
                s if s.starts_with("**") => ("**", Mark::Strong),
                s if s.starts_with('`') => ("`", Mark::Code),
                s if s.starts_with('*') => ("*", Mark::Slant),
                // (an underscore inside a word is a name's)
                _ if rest[..at].ends_with(|c: char| c.is_alphanumeric()) => ("", Mark::Slant),
                _ => ("_", Mark::Slant),
            };
            out.push_str(&rest[..at]);
            let inner = &rest[at + mark.len()..];
            match inner.find(mark).filter(|end| !mark.is_empty() && *end > 0 && !inner.starts_with(' ')) {
                Some(end) => {
                    let from = out.len();
                    out.push_str(&inner[..end]);
                    marks.push((from..out.len(), kind));
                    rest = &inner[end + mark.len()..];
                }
                None => {
                    let step = mark.len().max(1);
                    out.push_str(&rest[at..at + step]);
                    rest = &rest[at + step..];
                }
            }
        }
        out.push_str(rest);
        if level > 0 && marks.last().is_none_or(|m| m.0.start < start) && out.len() > start {
            marks.push((start..out.len(), Mark::Strong));
        }
    }
    (out, marks)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mark {
    Strong,
    Slant,
    Code,
}

/// The same text as markdown: Slint takes no list of runs, so what is not a mark is escaped.
fn markdown(text: &str, marks: &[(std::ops::Range<usize>, Mark)]) -> String {
    let mut out = String::new();
    let mut at = 0;
    while at < text.len() {
        let mark = marks.iter().find(|m| m.0.contains(&at));
        let next = match mark {
            Some(m) => m.0.end,
            None => marks.iter().map(|m| m.0.start).filter(|s| *s > at).min().unwrap_or(text.len()),
        };
        let part = &text[at..next.min(text.len())];
        at = next;
        // (a mark holds only round a word, not round the space beside it)
        let (word, sign) = (part.trim(), mark.map(|m| m.1));
        let (before, rest) = part.split_at(part.len() - part.trim_start().len());
        let after = &rest[word.len()..];
        let plain = |s: &str| {
            s.chars().fold(String::new(), |mut out, c| {
                match c {
                    '\n' => out += "\\\n",
                    c if c.is_ascii_punctuation() => out.extend(['\\', c]),
                    c => out.push(c),
                }
                out
            })
        };
        out += &plain(before);
        out += &match sign.filter(|_| !word.is_empty()) {
            Some(Mark::Strong) => format!("**{}**", plain(word)),
            Some(Mark::Slant) => format!("*{}*", plain(word)),
            Some(Mark::Code) if !word.contains(['`', '\n']) => format!("`{word}`"),
            _ => plain(word),
        };
        out += &plain(after);
    }
    out
}

fn words(text: &str, marks: &[(std::ops::Range<usize>, Mark)]) -> crate::el::Div {
    let rich = slint::StyledText::from_markdown(&markdown(text, marks))
        .unwrap_or_else(|_| slint::StyledText::from_plain_text(text));
    crate::el::rich(rich).w_full()
}

fn blocks(list: &[Value], message: i64, chat: &crate::el::Entity<Chat>, ui: &mut Ui) -> crate::el::Div {
    let l = ui.l;
    let mut el = kit::col().w_full().gap(px(l.sm));
    for (i, b) in list.iter().enumerate() {
        let text = b.text("text").to_owned();
        el = match b.text("kind") {
            "code" => {
                let lang = if b.has("lang") { b.text("lang").to_owned().into() } else { ui.tr("mod-ai.code") };
                let mut top = kit::row().w_full().px(px(l.sm)).child(kit::text(lang, l.caption, l.dim).flex_1());
                if message >= 0 {
                    let on = go("ai", "ai.copy", json!({ "message": message, "block": i }));
                    top = top.child(key(
                        SharedString::from(format!("code-{message}-{i}")),
                        "content_copy",
                        "mod-ai.a11y.copy_code",
                        on,
                        ui,
                    ));
                }
                el.child(
                    kit::col()
                        .w_full()
                        .rounded(px(l.r_sm))
                        .border_1()
                        .border_color(l.line)
                        .bg(l.low)
                        .child(top)
                        .child(kit::separator(l))
                        .child(
                            div()
                                .id(SharedString::from(format!("code-body-{message}-{i}")))
                                .w_full()
                                .overflow_x_scroll()
                                .p(px(l.sm))
                                .font_family(l.mono())
                                .text_size(px(l.label))
                                .line_height(px(l.label * 1.45))
                                .child(div().whitespace_nowrap().child(text)),
                        ),
                )
            }
            "think" => {
                let open = chat.read(ui.cx).open.contains(&(message, i));
                let word = ui.tr(if b.on("open") { "mod-ai.thinking" } else { "mod-ai.thought" });
                let text = if open { text } else { text.lines().take(2).collect::<Vec<_>>().join("\n") };
                let toggle = put(chat, move |c: &mut Chat| match c.open.iter().position(|o| *o == (message, i)) {
                    Some(at) => {
                        c.open.remove(at);
                    }
                    None => c.open.push((message, i)),
                });
                el.child(
                    kit::focusable(
                        kit::col().id(SharedString::from(format!("think-{message}-{i}"))).cursor_pointer(),
                    )
                    .role(crate::el::Role::Button)
                    .aria_label(word.clone())
                    .aria_expanded(open)
                    .w_full()
                    .rounded(px(l.r_sm))
                    .child(kit::text(format!("{} {word}", if open { "▾" } else { "▸" }), l.label, l.dim))
                    .child(kit::para(text, l.label, l.dim, if open { 1000 } else { 2 }).pl(px(l.md)))
                    .on_click(move |_, _, cx| toggle(cx)),
                )
            }
            _ => {
                let (text, marks) = marked(&text);
                el.child(
                    div()
                        .w_full()
                        .text_size(px(l.body))
                        .line_height(px((l.body * 1.5).round()))
                        .text_color(l.fg)
                        .child(words(&text, &marks)),
                )
            }
        };
    }
    el
}

fn panel(ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let d = own("ai", ui);
    let chat = state::<Chat>("ai-chat", ui);
    if !d.has("provider") {
        let text = ui.tr("mod-ai.loading");
        return note(text, ui);
    }
    let p = &d["provider"];
    let (history, picking) = {
        let c = chat.read(ui.cx);
        (c.history, c.picking)
    };
    let busy = d.on("busy");
    let messages = d.list("current.messages");
    let title: SharedString = match () {
        _ if history => ui.tr("mod-ai.history"),
        _ if d.has("current.title") => d.text("current.title").to_owned().into(),
        _ => ui.tr("mod-ai.new_chat"),
    };
    let mut top = kit::row()
        .w_full()
        .gap(px(l.xs))
        .child(kit::text(title, l.title, l.fg).font_weight(l.bold()).flex_1())
        .child(key(
            "ai-history",
            "history",
            "mod-ai.a11y.history",
            put(&chat, |c: &mut Chat| (c.history, c.picking) = (!c.history, false)),
            ui,
        ));
    if !busy && (!messages.is_empty() || history) {
        let (new, back) = (go("ai", "ai.new", json!({})), put(&chat, |c: &mut Chat| c.history = false));
        top = top.child(key(
            "ai-new",
            "edit_square",
            "mod-ai.a11y.new",
            std::rc::Rc::new(move |cx| {
                new(cx);
                back(cx)
            }),
            ui,
        ));
    }
    // Which model answers.
    let name = provider(p.text("id"), ui);
    let model = match p.text("model") {
        "" => ui.tr(if p.text("id") == "ollama" { "mod-ai.model.auto" } else { "mod-ai.model.none" }),
        model => model.to_owned().into(),
    };
    let label = ui.trf("mod-ai.a11y.model", &[("model", &model)]);
    let flip = put(&chat, |c: &mut Chat| c.picking = !c.picking);
    let chip = kit::press("ai-model", l.high, l.highest, l.highest, l)
        .role(crate::el::Role::Button)
        .aria_label(label)
        .aria_expanded(picking)
        .max_w_full()
        .h(px(28.0))
        .px(px(l.sm))
        .gap(px(l.xs))
        .rounded(px(14.0_f32.min(l.r_full)))
        .child(icon(
            if p.at("local").and_then(Value::as_bool) == Some(false) { "cloud" } else { "computer" },
            l.label + 2.0,
            l.dim,
            false,
            l,
        ))
        .child(kit::text(format!("{name} · {model}"), l.label, l.fg))
        .child(icon(if picking { "expand_less" } else { "expand_more" }, l.icon, l.dim, false, l))
        .on_click(move |_, _, cx| {
            if !picking {
                super::ask("ai", "ai.models", json!({}), cx);
            }
            flip(cx);
        });
    let mut el = kit::col().w_full().gap(px(l.md)).child(top).child(kit::row().w_full().child(chip));
    if p.has("key") {
        let text = ui.trf("mod-ai.key_from", &[("key", p.text("key"))]);
        el = el.child(kit::text(text, l.caption, l.dim));
    }
    if picking {
        el = el.child(models(&d, &chat, ui));
    }
    el = el.child(if history { conversations(&d, &chat, ui) } else { conversation(&d, &chat, ui) });
    if !history {
        let hint = ui.trf("mod-ai.input.hint", &[("provider", &name)]);
        let view = chat.read(ui.cx).view.clone();
        let input = field(
            "ai-input",
            "mod-ai.send",
            move |text, cx| {
                super::ask("ai", "ai.ask", json!({ "text": text }), cx);
                view.scroll_to_bottom();
            },
            ui,
        );
        input.update(ui.cx, |f, _| {
            f.placeholder = hint;
            f.held = busy;
        });
        let send = input.clone();
        let (glyph, label) = if busy { ("stop_circle", "mod-ai.stop") } else { ("arrow_upward", "mod-ai.send") };
        let on: super::Do = std::rc::Rc::new(move |cx| {
            if busy {
                super::ask("ai", "ai.stop", json!({}), cx);
            } else {
                let (on, text) = send.read_with(cx, |f, _| (f.on.clone(), f.text().to_owned()));
                if let Some(on) = on {
                    on(&text, true, cx);
                }
            }
        });
        el = el.child(
            kit::row()
                .w_full()
                .gap(px(l.xs))
                .child(div().flex_1().min_w_0().child(input))
                .child(key("ai-send", glyph, label, on, ui)),
        );
    }
    el.into_any_element()
}

fn models(d: &Value, chat: &crate::el::Entity<Chat>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let p = &d["provider"];
    let ollama = p.text("id") == "ollama";
    let list = d.list("models.list");
    let words = match d.text("models.state") {
        "error" => why(or(d, "models.reason", "mod-ai.error.provider"), d.text("models.detail"), p, ui),
        "ready" if list.is_empty() => {
            ui.tr(if ollama { "mod-ai.error.no_models" } else { "mod-ai.models.empty" }).to_string()
        }
        "ready" => String::new(),
        _ => ui.tr("mod-ai.models.loading").to_string(),
    };
    let mut el = kit::col()
        .id("ai-models")
        .w_full()
        .max_h(px(240.0))
        .overflow_y_scroll()
        .p(px(l.xs))
        .rounded(px(l.r_sm))
        .bg(l.low)
        .border_1()
        .border_color(l.line);
    if !words.is_empty() {
        el = el.child(note(words.into(), ui));
    } else {
        let auto = json!({ "id": "" });
        for m in ollama.then_some(&auto).into_iter().chain(list) {
            let id = m.text("id").to_owned();
            let lit = if id.is_empty() { p.on("auto") } else { !p.on("auto") && p.text("model") == id };
            let name = if id.is_empty() { ui.tr("mod-ai.models.auto") } else { id.clone().into() };
            let (pick, close) =
                (go("ai", "ai.model", json!({ "model": id })), put(chat, |c: &mut Chat| c.picking = false));
            el = el.child(
                kit::line(
                    SharedString::from(format!("model-{id}")),
                    None,
                    name,
                    m.text("detail").to_owned(),
                    lit,
                    l,
                )
                .on_click(move |_, _, cx| {
                    pick(cx);
                    close(cx);
                }),
            );
        }
    }
    el.into_any_element()
}

fn conversations(d: &Value, chat: &crate::el::Entity<Chat>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let list = d.list("conversations");
    if list.is_empty() {
        let off = d.at("saving").and_then(Value::as_bool) == Some(false);
        let text = ui.tr(if off { "mod-ai.history.off" } else { "mod-ai.history.empty" });
        return kit::empty("history", text, l).into_any_element();
    }
    let mut el = kit::col().id("ai-list").w_full().max_h(px(460.0)).overflow_y_scroll();
    for c in list {
        let id = c["id"].clone();
        let here = d.at("current.id") == Some(&id);
        let on = super::day_of(c.num("updated"));
        let when = if on == super::today() { hhmm(c.num("updated") * 1000.0) } else { on.to_string() };
        let name = c.text("title").to_owned();
        let (open, back) = (go("ai", "ai.open", json!({ "id": id })), put(chat, |c: &mut Chat| c.history = false));
        let a11y = ui.trf("mod-ai.a11y.delete", &[("title", &name)]);
        let drop = go("ai", "ai.delete", json!({ "id": id }));
        el = el.child(
            kit::row()
                .w_full()
                .gap(px(l.xs))
                .child(
                    kit::line(SharedString::from(format!("chat-{id}")), None, name, when, here, l)
                        .flex_1()
                        .on_click(move |_, _, cx| {
                            open(cx);
                            back(cx);
                        }),
                )
                .when(!(here && d.on("busy")), |el| {
                    el.child(
                        kit::icon_button(SharedString::from(format!("drop-{id}")), "delete", a11y, 28.0, false, l)
                            .on_click(move |_, _, cx| drop(cx)),
                    )
                }),
        );
    }
    el.into_any_element()
}

fn conversation(d: &Value, chat: &crate::el::Entity<Chat>, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let p = &d["provider"];
    let messages = d.list("current.messages");
    let reply = d.get("reply").filter(|r| !r.is_null());
    if messages.is_empty() && reply.is_none() {
        let title = ui.tr("mod-ai.empty.title");
        let cloud = p.at("local").and_then(Value::as_bool) == Some(false);
        let name = provider(p.text("id"), ui);
        let line = ui.trf(if cloud { "mod-ai.empty.cloud" } else { "mod-ai.empty.local" }, &[("provider", &name)]);
        let mut el = kit::col()
            .w_full()
            .items_center()
            .gap(px(l.sm))
            .py(px(l.lg * 2.0))
            .child(icon("auto_awesome", 32.0, l.accent, false, l))
            .child(kit::text(title, l.title, l.fg).font_weight(l.medium()))
            .child(kit::para(line, l.label, l.dim, 3));
        if p.text("state") == "error" {
            let text = why(or(p, "reason", "mod-ai.error.provider"), p.text("detail"), p, ui);
            el = el.child(kit::para(text, l.label, l.error, 4)).child(button(
                "ai-check",
                "",
                "mod-ai.check",
                false,
                go("ai", "ai.models", json!({})),
                ui,
            ));
        }
        if d.at("saving").and_then(Value::as_bool) == Some(false) {
            let text = ui.tr("mod-ai.history.off");
            el = el.child(kit::text(text, l.caption, l.dim));
        }
        return el.into_any_element();
    }
    let view = chat.read(ui.cx).view.clone();
    let parts = reply.map_or(&[][..], |r| r.list("blocks"));
    let len = messages.len() * 1_000_000 + parts.iter().map(|b| b.text("text").len()).sum::<usize>();
    let end = f32::from(view.max_offset().y) + f32::from(view.offset().y) < 40.0;
    chat.update(ui.cx, |c, _| {
        // It follows the answer unless the user has scrolled up to read.
        if c.len != len && (end || c.len / 1_000_000 != messages.len()) {
            c.view.scroll_to_bottom();
        }
        c.len = len;
    });
    let mut el = kit::col().w_full().gap(px(l.md));
    for (i, m) in messages.iter().enumerate() {
        let at = i as i64;
        if m.text("role") == "user" {
            let text = m.text("text").to_owned();
            let a11y = ui.trf("mod-ai.a11y.user", &[("text", &text)]);
            el = el.child(
                kit::row().w_full().justify_end().child(
                    div()
                        .id(("mine", i))
                        .role(crate::el::Role::ListItem)
                        .aria_label(a11y)
                        .max_w(px(420.0))
                        .px(px(l.md))
                        .py(px(l.sm))
                        .rounded(px(l.r_md))
                        .bg(l.selected)
                        .child(kit::para(text, l.body, l.fg, 1000)),
                ),
            );
            continue;
        }
        let mut one = blocks(m.list("blocks"), at, chat, ui);
        if m.has("error") {
            let text = why(m.text("error"), m.text("detail"), p, ui);
            one = one.child(kit::para(text, l.label, l.error, 6));
        }
        let mut foot = kit::row().w_full().gap(px(l.xs));
        if m.on("stopped") {
            let text = ui.tr("mod-ai.stopped");
            foot = foot.child(kit::text(text, l.caption, l.dim).flex_none());
        }
        foot = foot.child(kit::text(m.text("model").to_owned(), l.caption, l.dim).flex_1());
        if !m.list("blocks").is_empty() {
            foot = foot.child(key(
                SharedString::from(format!("ai-copy-{i}")),
                "content_copy",
                "mod-ai.copy",
                go("ai", "ai.copy", json!({ "message": at })),
                ui,
            ));
        }
        if i + 1 == messages.len() && !d.on("busy") {
            let label = if m.has("error") { "mod-ai.retry" } else { "mod-ai.regenerate" };
            foot = foot.child(key("ai-again", "refresh", label, go("ai", "ai.regenerate", json!({})), ui));
        }
        el = el.child(one.child(foot));
    }
    if let Some(reply) = reply {
        if reply.on("waiting") {
            let text = ui.tr("mod-ai.thinking");
            el = el.child(kit::text(text, l.label, l.dim));
        }
        el = el.child(blocks(parts, -1, chat, ui));
    }
    div()
        .id("ai-view")
        .w_full()
        .max_h(px(520.0))
        .overflow_y_scroll()
        .track_scroll(&view)
        .child(el)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Mark, markdown, marked};

    #[test]
    fn the_marks_leave_the_text() {
        let (text, marks) = marked("# Title\n- a **bold** `word` of my_own_name * 2");
        assert_eq!(text, "Title\n• a bold word of my_own_name * 2");
        let of: Vec<_> = marks.iter().map(|(r, m)| (&text[r.clone()], *m)).collect();
        assert_eq!(of, [("Title", Mark::Strong), ("bold", Mark::Strong), ("word", Mark::Code)]);
    }

    #[test]
    fn marks_become_markdown_and_the_rest_stays_text() {
        let text = "a *b* [c] and d_e";
        assert_eq!(markdown(text, &[(10..13, Mark::Strong)]), r"a \*b\* \[c\] **and** d\_e");
        for text in ["1. x\n# y", "<b>&amp;", "a `b` ~c~ | d"] {
            let rich = slint::StyledText::from_markdown(&markdown(text, &[])).unwrap();
            assert_eq!(i_slint_core::styled_text::get_raw_text(&rich).trim_end(), text);
        }
    }
}
