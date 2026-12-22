//! The switches of quick settings and of the bar, each read from its service's document. One reading for the tile, the
//! bar's glyph and the status line, so they cannot disagree.

use crate::el::{App, SharedString};
use kurashi_client::{Look as _, Value, json};

use crate::{
    local, store,
    ui::{self, Ui, hhmm},
};

pub struct Control {
    pub id: &'static str,
    pub label: SharedString,
    pub icon: String,
    /// The glyph in the bar, which has no words beside it.
    pub glance: String,
    /// Why it cannot be used, empty when it can.
    pub reason: SharedString,
    pub forced: bool,
    pub on: bool,
    pub toggles: bool,
    pub value: SharedString,
    pub status: SharedString,
    pub page: &'static str,
    /// The page of Settings with the rest of it.
    pub settings: &'static str,
    action: &'static str,
    args: Value,
    fallback: &'static str,
}

pub const TILES: [&str; 12] = [
    "wifi",
    "bluetooth",
    "focus",
    "volume",
    "mic",
    "power",
    "brightness",
    "caffeine",
    "nightlight",
    "recorder",
    "darkmode",
    "airplane",
];
pub const WIDE: [&str; 3] = ["volume_level", "brightness_level", "session"];

impl Control {
    fn new(id: &'static str, label: SharedString, icon: &str, page: &'static str) -> Self {
        Control {
            id,
            label,
            icon: icon.into(),
            glance: icon.into(),
            reason: "".into(),
            forced: false,
            on: false,
            toggles: true,
            value: "".into(),
            status: "".into(),
            page,
            settings: "",
            action: "",
            args: Value::Null,
            fallback: "power.quick.failed",
        }
    }

    pub fn inert(&self) -> bool {
        !self.reason.is_empty()
    }

    pub fn can_switch(&self) -> bool {
        self.toggles && !self.inert() && !self.forced
    }

    /// The line under the name: what waits, what failed, why it is off limits, or what is.
    pub fn line(&self, cx: &mut App) -> SharedString {
        if local::pending(self.id, cx) {
            return store::tr("island.quick.changing", cx);
        }
        if let Some(why) = local::failed(self.id, cx) {
            return why;
        }
        if self.inert() { self.reason.clone() } else { self.value.clone() }
    }

    /// What a press on it does; it can be handed to a handler of its own.
    pub fn switch(&self) -> impl Fn(&mut App) + 'static + use<> {
        let (id, action, args, fallback) = (self.id, self.action, self.args.clone(), self.fallback);
        let able = self.can_switch();
        move |cx| {
            if !able {
                return;
            }
            if id == "darkmode" {
                local::set("theme.colors.scheme", args.clone(), id, fallback, cx);
            } else {
                local::request(id, action, args.clone(), fallback, cx);
            }
        }
    }
}

fn on_off(on: bool, ui: &mut Ui) -> SharedString {
    ui.tr(if on { "island.quick.on" } else { "island.quick.off" })
}

pub fn percent(v: f32) -> SharedString {
    format!("{} %", (v * 100.0).round()).into()
}

/// The level the slider shows; the document may say more than 1 (amplified).
pub fn level(doc: &Value) -> f32 {
    if doc.on("available") { (doc.num("volume") as f32).clamp(0.0, 1.0) } else { 0.0 }
}

pub fn minutes(seconds: f32, ui: &mut Ui) -> SharedString {
    let m = (seconds / 60.0).round().max(1.0) as i64;
    if m >= 60 {
        ui.trf("island.quick.power.hm", &[("h", &(m / 60).to_string()), ("m", &(m % 60).to_string())])
    } else {
        ui.trf("island.quick.power.m", &[("m", &m.to_string())])
    }
}

pub fn time_left(d: &Value, ui: &mut Ui) -> SharedString {
    for (field, key) in
        [("time_to_empty_s", "island.quick.power.to_empty"), ("time_to_full_s", "island.quick.power.to_full")]
    {
        if d.has(field) {
            let t = minutes(d.num(field) as f32, ui);
            return ui.trf(key, &[("t", &t)]);
        }
    }
    "".into()
}

pub fn battery_icon(d: &Value) -> String {
    let percent = d.num("percent") as f32;
    if d.text("state") == "charging" {
        "battery_charging_full".into()
    } else if percent >= 95.0 {
        "battery_full".into()
    } else {
        format!("battery_{}_bar", (percent / 100.0 * 7.0).floor().clamp(0.0, 6.0))
    }
}

pub fn profile_name(name: &str, ui: &mut Ui) -> SharedString {
    let key = format!("island.quick.power.profile.{name}");
    if store::strings(ui.cx).has(&key) { ui.tr(&key) } else { name.to_owned().into() }
}

pub fn control(id: &str, ui: &mut Ui) -> Option<Control> {
    let mut c = match id {
        "wifi" => {
            let d = ui.doc("svc.network");
            let mut c = Control::new("wifi", ui.tr("island.quick.tile.wifi"), "wifi", "wifi");
            let ok = !matches!(d.text("state"), "" | "unavailable");
            c.on = d.on("wifi_enabled");
            c.icon = if c.on { "wifi" } else { "wifi_off" }.into();
            let kind = d.text("primary.kind");
            c.glance = match kind {
                "" if c.on => "signal_wifi_0_bar",
                "" => "wifi_off",
                "ethernet" => "lan",
                "vpn" => "vpn_key",
                _ => "wifi",
            }
            .into();
            c.value = if !c.on {
                ui.tr("island.quick.off")
            } else if kind.is_empty() {
                ui.tr("island.quick.status.not_connected")
            } else if kind == "wifi" {
                match d.text("primary.name") {
                    "" => c.label.clone(),
                    name => name.to_owned().into(),
                }
            } else {
                let known = ["ethernet", "vpn", "bluetooth"].contains(&kind);
                ui.tr(&format!("island.quick.network.kind.{}", if known { kind } else { "other" }))
            };
            c.status = match (ok, c.on) {
                (false, _) => ui.tr("island.quick.status.network_unavailable"),
                (true, true) => c.value.clone(),
                (true, false) => ui.tr("island.quick.status.wifi_off"),
            };
            if !ok {
                c.reason = ui.tr("island.quick.tile.no_network");
            }
            c.forced = d.has("forced_by");
            (c.action, c.args, c.fallback) =
                ("network.wifi", json!({ "on": !c.on }), "island.quick.network.failed");
            c
        }
        "airplane" => {
            let d = ui.doc("svc.network");
            let mut c = Control::new("airplane", ui.tr("island.quick.wifi.airplane"), "flight", "wifi");
            c.on = d.on("airplane");
            c.value = on_off(c.on, ui);
            if !d.has("airplane") {
                c.reason = ui.tr("quick.airplane.none");
            }
            c.forced = d.has("forced_by");
            (c.action, c.args, c.fallback) =
                ("network.airplane", json!({ "on": !c.on }), "island.quick.wifi.airplane_failed");
            c
        }
        "bluetooth" => {
            let d = ui.doc("svc.bluetooth");
            let mut c = Control::new("bluetooth", ui.tr("island.quick.tile.bluetooth"), "bluetooth", "bluetooth");
            c.on = d.on("powered");
            let connected = d.list("devices").iter().filter(|d| d.on("connected")).count();
            c.icon = if c.on { "bluetooth" } else { "bluetooth_disabled" }.into();
            c.glance = if c.on && connected > 0 { "bluetooth_connected".into() } else { c.icon.clone() };
            c.value = if c.on && connected > 0 {
                ui.trf("island.quick.tile.connected_n", &[("n", &connected.to_string())])
            } else {
                on_off(c.on, ui)
            };
            if !d.on("available") {
                c.reason = ui.tr("island.quick.tile.no_bluetooth");
            }
            c.forced = d.has("forced_by");
            (c.action, c.args, c.fallback) =
                ("bluetooth.power", json!({ "on": !c.on }), "island.quick.bluetooth.failed");
            c
        }
        "focus" => {
            let d = ui.doc("svc.notifications");
            let mut c = Control::new("focus", ui.tr("island.quick.tile.focus"), "bedtime", "focus");
            c.glance = "do_not_disturb_on".into();
            c.on = d.on("dnd");
            let hold = d.list("held_by").iter().find(|h| !h.on("waived")).filter(|_| c.on && !d.on("dnd_own"));
            let until = d.has("dnd_until").then(|| hhmm(d.num("dnd_until")));
            (c.value, c.status) = match (hold, until) {
                _ if !c.on => (ui.tr("island.quick.off"), "".into()),
                (Some(hold), _) => {
                    let label = SharedString::from(hold.text("label").to_owned());
                    (label.clone(), label)
                }
                (None, Some(t)) => (
                    ui.trf("island.quick.tile.until", &[("t", &t)]),
                    ui.trf("island.quick.status.dnd_until", &[("t", &t)]),
                ),
                _ => (ui.tr("island.quick.on"), ui.tr("island.quick.status.dnd_on")),
            };
            if d.is_null() {
                c.reason = ui.tr("island.quick.tile.no_notify");
            }
            c.forced = d.has("forced_by");
            (c.action, c.args, c.fallback) = ("notify.dnd", json!({ "on": !c.on }), "island.quick.focus.failed");
            c
        }
        "volume" | "audio" => {
            let d = ui.doc("svc.audio");
            let muted = d.on("muted");
            let v = d.num("volume") as f32;
            let mut c = Control::new(
                "volume",
                ui.tr("island.quick.tile.audio"),
                if muted { "volume_off" } else { "volume_up" },
                "audio",
            );
            c.glance = match v {
                _ if muted => "volume_off",
                v if v <= 0.0 => "volume_mute",
                v if v < 0.5 => "volume_down",
                _ => "volume_up",
            }
            .into();
            c.on = !muted;
            c.value = if muted { ui.tr("island.quick.status.muted") } else { percent(v) };
            let sink = ui::first(d.list("sinks"), "default").map(|s| s.text("description")).unwrap_or_default();
            c.status =
                if muted || sink.is_empty() { c.value.clone() } else { format!("{sink} {}", c.value).into() };
            if !d.on("available") {
                c.reason = ui.tr("island.quick.tile.no_audio");
                c.status = ui.tr("island.quick.status.audio_unavailable");
            }
            c.forced = d.has("forced_by");
            (c.action, c.args, c.fallback) = ("audio.mute.toggle", json!({}), "island.quick.audio.failed");
            c
        }
        "mic" => {
            let d = ui.doc("svc.audio");
            let muted = d.on("source.muted");
            let name = ui.tr("island.quick.audio.microphone");
            let mut c = Control::new("mic", name, if muted { "mic_off" } else { "mic" }, "audio");
            c.on = !muted;
            c.value =
                if muted { ui.tr("island.quick.status.muted") } else { percent(d.num("source.volume") as f32) };
            if !d.on("available") {
                c.reason = ui.tr("island.quick.tile.no_audio");
            } else if !d.has("source") {
                c.reason = ui.tr("quick.mic.none");
            }
            c.forced = d.has("forced_by");
            (c.action, c.args, c.fallback) = ("audio.mic.mute.toggle", json!({}), "island.quick.audio.mic_failed");
            c
        }
        "power" => {
            let d = ui.doc("svc.power");
            let saver = d.text("profile") == "power-saver";
            let icon = if saver { "energy_savings_leaf" } else { "bolt" };
            let mut c = Control::new("power", ui.tr("island.quick.tile.power"), icon, "power");
            let battery = d.on("present") && d.has("percent");
            if battery {
                c.glance = battery_icon(&d);
            }
            c.on = saver;
            c.toggles = d.list("profiles").iter().any(|p| p == "power-saver");
            c.value = if battery {
                format!("{} %", d.num("percent").round()).into()
            } else if d.text("profile").is_empty() {
                ui.tr("island.quick.power.ac")
            } else {
                profile_name(d.text("profile"), ui)
            };
            let left = if battery { time_left(&d, ui) } else { "".into() };
            c.status = if left.is_empty() { c.value.clone() } else { format!("{} · {left}", c.value).into() };
            if !d.on("available") {
                c.reason = ui.tr("island.quick.tile.no_power");
                c.status = ui.tr("island.quick.status.power_unavailable");
            }
            c.forced = d.has("forced_by");
            (c.action, c.args, c.fallback) = (
                "power.profile",
                json!({ "name": if saver { "balanced" } else { "power-saver" } }),
                "island.quick.power.failed",
            );
            c
        }
        "brightness" => {
            let d = ui.doc("svc.brightness");
            let mut c = Control::new("brightness", ui.tr("island.quick.tile.display"), "light_mode", "display");
            let v = d.num("percent") as f32;
            c.glance = match v {
                v if v < 34.0 => "brightness_5",
                v if v < 67.0 => "brightness_6",
                _ => "brightness_7",
            }
            .into();
            c.toggles = false;
            if d.on("present") {
                c.value = format!("{} %", v.round()).into();
            } else {
                c.reason = ui.tr("island.quick.tile.no_backlight");
            }
            c
        }
        "caffeine" => {
            let d = ui.doc("svc.idle");
            let mut c = Control::new("caffeine", ui.tr("power.quick.caffeine"), "coffee", "caffeine");
            c.on = d.on("caffeine");
            c.value = if c.on {
                ui.tr("power.quick.caffeine.on")
            } else if d.at("enabled") == Some(&Value::Bool(false)) {
                ui.tr("power.quick.caffeine.idle_off")
            } else if let Some(who) = d.list("inhibitors").first().filter(|_| d.on("inhibited")) {
                ui.trf("power.quick.caffeine.kept_by", &[("who", who.text("who"))])
            } else {
                ui.tr("island.quick.off")
            };
            if d.is_null() {
                c.reason = ui.tr("power.quick.caffeine.no_idle");
            } else if d.has("reason") {
                c.reason = ui.tr(d.text("reason"));
            }
            c.forced = d.has("forced_by");
            (c.action, c.args) = ("idle.caffeine", json!({ "on": !c.on }));
            c.settings = "power";
            c
        }
        "nightlight" => {
            let d = ui.doc("svc.nightlight");
            let mut c = Control::new("nightlight", ui.tr("power.night.title"), "nightlight", "night");
            c.on = d.on("enabled");
            let next = d.text("next_change");
            c.value = if !c.on {
                ui.tr("island.quick.off")
            } else if d.text("schedule") == "always" || next.is_empty() {
                ui.tr("island.quick.on")
            } else if d.on("active") {
                ui.trf("island.quick.tile.until", &[("t", next)])
            } else {
                ui.trf("power.quick.night.from", &[("t", next)])
            };
            if d.is_null() {
                c.reason = ui.tr("power.quick.night.none");
            } else if !d.on("available") && d.has("reason") {
                c.reason = ui.tr(d.text("reason"));
            }
            c.forced = d.has("forced_by");
            (c.action, c.args) = ("nightlight.toggle", json!({ "on": !c.on }));
            c.settings = "power";
            c
        }
        "darkmode" => {
            let ap = ui.l.t.appearance().clone();
            let scheme = ap.text("scheme");
            let shown = if ap.has("scheme_effective") { ap.text("scheme_effective") } else { scheme };
            let dark = shown == "dark";
            let mut c = Control::new("darkmode", ui.tr("island.quick.tile.dark"), "dark_mode", "dark");
            c.glance = if dark { "dark_mode" } else { "light_mode" }.into();
            c.on = dark;
            c.value = if matches!(scheme, "auto" | "wallpaper") {
                ui.tr(&format!("island.quick.tile.dark.{scheme}"))
            } else {
                on_off(dark, ui)
            };
            let config = ui.doc("config");
            c.forced =
                config.get("values").and_then(|v| v.get("theme.colors.scheme")).is_some_and(|v| v.has("forced_by"));
            c.args = json!(if dark { "light" } else { "dark" });
            c.settings = "appearance";
            c
        }
        "recorder" => {
            let d = ui.doc("svc.recorder");
            let on = d.on("recording");
            let icon = if on { "stop_circle" } else { "screen_record" };
            let mut c = Control::new("recorder", ui.tr("power.quick.record"), icon, "recorder");
            c.on = on;
            c.value = if on {
                let since = d.at("since_ms").and_then(Value::as_f64).unwrap_or_else(ui::now_ms);
                ui.trf("power.quick.record.since", &[("t", &hhmm(since))])
            } else if d.text("reason") == "power.recorder.reason.failed" {
                ui.tr("power.recorder.reason.failed")
            } else {
                ui.tr("power.quick.record.screen")
            };
            if d.is_null() {
                c.reason = ui.tr("power.quick.record.none");
            } else if !on && d.text("reason") == "power.recorder.reason.missing" {
                c.reason = ui.tr("power.recorder.reason.missing");
            }
            c.forced = d.has("forced_by");
            (c.action, c.args, c.fallback) =
                (if on { "recorder.stop" } else { "recorder.start" }, json!({}), "power.quick.record.failed");
            c.settings = "quick";
            c
        }
        _ => return None,
    };
    if c.forced && !c.inert() {
        let by = match c.id {
            "darkmode" => ui.doc("config")["values"]["theme.colors.scheme"].text("forced_by").to_owned(),
            "wifi" | "airplane" => ui.doc("svc.network").text("forced_by").to_owned(),
            "volume" | "mic" => ui.doc("svc.audio").text("forced_by").to_owned(),
            "focus" => ui.doc("svc.notifications").text("forced_by").to_owned(),
            "caffeine" => ui.doc("svc.idle").text("forced_by").to_owned(),
            other => ui.doc(&format!("svc.{other}")).text("forced_by").to_owned(),
        };
        c.value = ui.trf("island.quick.forced", &[("by", &by)]);
    }
    Some(c)
}
