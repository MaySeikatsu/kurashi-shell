//! The words of the song that plays, line by line (docs/ux/lyrics.md of the main shell). Which line is sung is reckoned
//! from the player's clock, and the view draws again when the next one is due.

use gpui::{
    AnyElement, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};
use kurashi_client::{Look as _, Role, Value, json};

use super::{BASE, Glance, Native, button, go, own};
use crate::{
    icons::icon,
    kit, store,
    ui::{Ui, now_ms, setting_on},
};

pub const MOD: Native = Native { id: "lyrics", elastic: true, glance, desk: |_, ui| desk(ui), slot, ..BASE };

fn position(media: &Value, now: f64, offset: f64) -> Option<f64> {
    let (at, seen) = (media.maybe("position_us")?, media.maybe("position_at_ms")?);
    let mut p = at / 1000.0;
    if media.on("playing") {
        p += (now - seen).max(0.0) * media.maybe("rate").unwrap_or(1.0);
    }
    let length = media.num("length_us") / 1000.0;
    Some(if length > 0.0 { p.min(length) } else { p } + offset)
}

/// The line that is sung, None before the first.
fn line_at(lines: &[Value], ms: f64) -> Option<usize> {
    lines.partition_point(|l| l.num("t_ms") <= ms).checked_sub(1)
}

struct Now {
    phase: &'static str,
    doc: std::sync::Arc<Value>,
    media: std::sync::Arc<Value>,
    at: Option<usize>,
    offset: f64,
}

impl Now {
    fn lines(&self) -> &[Value] {
        if self.phase == "synced" { self.doc.list("lines") } else { &[] }
    }

    fn text(&self, i: Option<usize>) -> SharedString {
        match i.and_then(|i| self.lines().get(i)).map_or("", |l| l.text("text")) {
            "" => "♪".into(),
            text => text.to_owned().into(),
        }
    }
}

fn now(ui: &mut Ui) -> Now {
    let doc = own("lyrics", ui);
    let media = ui.doc("svc.media");
    let offset = setting_on("mods.lyrics.offset_ms", ui.output, ui.cx).as_f64().unwrap_or(0.0);
    let title = media.text("title").trim();
    let track = !title.is_empty() && media.at("available").and_then(Value::as_bool) != Some(false);
    let same = doc.text("track.title") == title && doc.text("track.artist") == media.text("artist").trim();
    let phase = match doc.text("state") {
        _ if !track => "hidden",
        _ if !same => "searching",
        "searching" => "searching",
        "ready" if doc.on("synced") => "synced",
        "ready" if doc.on("instrumental") => "instrumental",
        "ready" => "plain",
        "offline" => "offline",
        "error" => "error",
        _ => "none",
    };
    let mut now = Now { phase, doc, media, at: None, offset };
    if let Some(ms) = position(&now.media, now_ms(), offset) {
        now.at = line_at(now.lines(), ms);
        let next = now.at.map_or(0, |i| i + 1);
        if now.media.on("playing")
            && let Some(line) = now.lines().get(next)
        {
            let rate = now.media.maybe("rate").filter(|r| *r > 0.0).unwrap_or(1.0);
            let wait = ((line.num("t_ms") - ms) / rate + 15.0).clamp(40.0, 30_000.0) as u64;
            ui.tick = Some(ui.tick.map_or(wait, |t| t.min(wait)));
        }
    }
    now
}

fn glance(ui: &mut Ui) -> Option<Glance> {
    let now = now(ui);
    if now.phase != "synced" {
        return None;
    }
    let line = now.text(now.at);
    let shown = setting_on("mods.lyrics.bar_line", ui.output, ui.cx).as_bool() != Some(false);
    let said = if &*line == "♪" { ui.tr("mod-lyrics.a11y.pause") } else { line.clone() };
    let press = go("lyrics", "island.expand", json!({}));
    let mut g = Glance::new("lyrics", if shown { line } else { "".into() }, press, ui);
    g.a11y = ui.trf("mod-lyrics.a11y.widget", &[("line", &said)]);
    Some(g)
}

/// The lines around the sung one, which glide as it moves on.
fn roll(now: &Now, rows: usize, centred: bool, ui: &mut Ui) -> AnyElement {
    let l = ui.l;
    let (big, small) = if centred { (l.title + 1.0, l.body) } else { (l.body + 3.0, l.body - 1.0) };
    let tall = (big * 1.9).round();
    let at = now.at.unwrap_or(0) as f32;
    let shift = ui.m.to(if centred { "lyrics-card" } else { "lyrics-desk" }, at, Role::Auto);
    let lines = now.lines();
    let first = (shift.floor() as i64 - rows as i64 / 2 - 1).max(0) as usize;
    let seek = now.media.on("can.seek");
    let mut el = div().relative().w_full().h(px(tall * rows as f32)).overflow_hidden();
    for (i, line) in lines.iter().enumerate().skip(first).take(rows + 3) {
        let away = (i as f32 - shift).abs();
        let sung = Some(i) == now.at;
        let us = ((line.num("t_ms") - now.offset) * 1000.0).round().max(0.0);
        el = el.child(
            div()
                .id(("line", i))
                .absolute()
                .left_0()
                .w_full()
                .top(px((i as f32 - shift + (rows / 2) as f32) * tall))
                .h(px(tall))
                .flex()
                .items_center()
                .when(centred, |el| el.justify_center())
                .opacity(if sung { 1.0 } else { (0.85 - 0.25 * away).max(0.35) })
                .child(kit::text(now.text(Some(i)), if sung { big } else { small }, l.fg).font_weight(if sung {
                    l.bold()
                } else {
                    FontWeight::NORMAL
                }))
                .when(seek, |el| {
                    el.cursor_pointer()
                        .on_click(move |_, _, cx| store::act("media.set_position", json!({ "us": us }), cx))
                }),
        );
    }
    el.into_any_element()
}

fn slot(_: &str, _: &str, ui: &mut Ui) -> Option<AnyElement> {
    let l = ui.l;
    let now = now(ui);
    let text = match now.phase {
        "hidden" => return None,
        "synced" => return Some(roll(&now, 3, true, ui)),
        "plain" => {
            let text = now.doc.text("plain").to_owned();
            let body = div().text_size(px(l.body)).line_height(px(l.body * 1.5)).text_color(l.fg).child(text);
            return Some(
                div()
                    .id("lyrics-plain")
                    .w_full()
                    .max_h(px(160.0))
                    .overflow_y_scroll()
                    .child(body)
                    .into_any_element(),
            );
        }
        "searching" => ui.tr("mod-lyrics.searching"),
        "instrumental" => ui.tr("mod-lyrics.instrumental"),
        _ if now.doc.has("reason") => ui.tr(now.doc.text("reason")),
        _ => ui.tr("mod-lyrics.none"),
    };
    let glyph = match now.phase {
        "offline" => "cloud_off",
        "error" => "error",
        _ => "lyrics",
    };
    let mut row = kit::row()
        .w_full()
        .gap(px(l.sm))
        .child(icon(glyph, l.body + 2.0, l.dim, false, l))
        .child(kit::para(text, l.label, l.dim, 2).flex_1());
    if matches!(now.phase, "offline" | "error") {
        row = row.child(button(
            "lyrics-retry",
            "refresh",
            "mod-lyrics.retry",
            false,
            go("lyrics", "lyrics.retry", json!({})),
            ui,
        ));
    }
    Some(row.into_any_element())
}

fn desk(ui: &mut Ui) -> Option<AnyElement> {
    let l = ui.l;
    let now = now(ui);
    let body = match now.phase {
        "synced" => roll(&now, 5, false, ui),
        "plain" => kit::para(now.doc.text("plain").to_owned(), l.body, l.fg, 6).into_any_element(),
        _ => return None,
    };
    let title = ui.tr("mod-lyrics.title");
    let artist = now.media.text("artist");
    let song = if artist.is_empty() {
        now.media.text("title").to_owned()
    } else {
        format!("{} — {artist}", now.media.text("title"))
    };
    Some(
        kit::col()
            .w_full()
            .gap(px(l.sm))
            .child(
                kit::row()
                    .w_full()
                    .gap(px(l.sm))
                    .child(kit::text(title, l.label, l.fg).font_weight(l.bold()).flex_none())
                    .child(kit::text(song, l.caption, l.dim).flex_1()),
            )
            .child(body)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use kurashi_client::json;

    #[test]
    fn the_line_follows_the_players_clock() {
        let lines = [json!({ "t_ms": 1000 }), json!({ "t_ms": 3000 })];
        assert_eq!(
            [500.0, 1000.0, 2999.0, 9000.0].map(|ms| super::line_at(&lines, ms)),
            [None, Some(0), Some(0), Some(1)]
        );
        let media = json!({ "position_us": 1_000_000, "position_at_ms": 100, "playing": true, "rate": 2.0 });
        assert_eq!(super::position(&media, 600.0, 50.0), Some(2050.0));
    }
}
