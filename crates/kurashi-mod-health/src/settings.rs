//! The mod's settings in effect (K22, `mods.health.*`; the manifest declares them). A value outside the declared range
//! falls back to its default: Settings refuses one, so only a hand-edited file gets here.

use kurashi_mod_api::Settings;

/// Every figure the glance, the card and the desk can show, in the Settings list's order.
pub const METRICS: [&str; 13] = [
    "hr",
    "body_battery",
    "stress",
    "sleep_score",
    "sleep_duration",
    "resting_hr",
    "hrv",
    "steps",
    "vo2max",
    "spo2",
    "respiration",
    "training_status",
    "last_activity",
];

/// Most figures the glance shows: a bar module stays short.
pub const GLANCE_MAX: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct Cfg {
    pub source: String,
    pub glance: Vec<String>,
    pub card: Vec<String>,
    pub refresh_min: u64,
    pub live_auto: bool,
    /// Desk hours as minutes of the day, `[from, to)`.
    pub live_hours: (u16, u16),
    pub max_hr: u16,
    pub breaks: bool,
    pub break_stress: u16,
    pub break_minutes: u16,
    pub break_hr_margin: u16,
    pub break_cooldown_min: u16,
    pub brief: bool,
    pub walk: bool,
    pub walk_steps: u32,
    pub winddown: bool,
    pub bedtime: u16,
    pub daymarks: bool,
    pub hide_when_sharing: bool,
    pub keep_days: u32,
    pub backfill_days: u32,
}

impl Default for Cfg {
    fn default() -> Self {
        Self {
            source: "demo".into(),
            glance: vec!["hr".into(), "body_battery".into()],
            card: vec![
                "sleep_score".into(),
                "body_battery".into(),
                "stress".into(),
                "resting_hr".into(),
                "hrv".into(),
                "steps".into(),
            ],
            refresh_min: 15,
            live_auto: false,
            live_hours: (9 * 60, 17 * 60),
            max_hr: 190,
            breaks: false,
            break_stress: 60,
            break_minutes: 30,
            break_hr_margin: 20,
            break_cooldown_min: 90,
            brief: true,
            walk: false,
            walk_steps: 4000,
            winddown: false,
            bedtime: 23 * 60,
            daymarks: true,
            hide_when_sharing: true,
            keep_days: 0,
            backfill_days: 365,
        }
    }
}

/// `"09:00"` → 540.
pub fn minute(text: &str) -> Option<u16> {
    let (h, m) = text.trim().split_once(':')?;
    let (h, m): (u16, u16) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

impl Cfg {
    pub fn read(settings: &Settings) -> Self {
        let d = Cfg::default();
        let int = |key: &str, default: u64, min: u64, max: u64| -> u64 {
            settings
                .get(key)
                .and_then(|v| v.as_u64())
                .filter(|n| (min..=max).contains(n))
                .unwrap_or(default)
        };
        let flag = |key: &str, default: bool| {
            settings
                .get(key)
                .and_then(|v| v.as_bool())
                .unwrap_or(default)
        };
        let list = |key: &str, default: &[String], max: usize| -> Vec<String> {
            settings
                .get(key)
                .and_then(|v| {
                    v.as_array().map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str())
                            .filter(|x| METRICS.contains(x))
                            .take(max)
                            .map(String::from)
                            .collect()
                    })
                })
                .unwrap_or_else(|| default.to_vec())
        };
        let text = |key: &str| settings.get(key).and_then(|v| v.as_str().map(String::from));
        let live_hours = text("live_hours")
            .and_then(|t| {
                let (a, b) = t.split_once('-')?;
                let (a, b) = (minute(a)?, minute(b)?);
                (a < b).then_some((a, b))
            })
            .unwrap_or(d.live_hours);
        Cfg {
            source: text("source")
                .filter(|s| s == "garmin" || s == "demo")
                .unwrap_or(d.source),
            glance: list("glance", &d.glance, GLANCE_MAX),
            card: list("card", &d.card, METRICS.len()),
            refresh_min: int("refresh", d.refresh_min, 5, 60),
            live_auto: flag("live_auto", d.live_auto),
            live_hours,
            max_hr: int("max_hr", d.max_hr as u64, 120, 230) as u16,
            breaks: flag("breaks", d.breaks),
            break_stress: int("break_stress", d.break_stress as u64, 40, 90) as u16,
            break_minutes: int("break_minutes", d.break_minutes as u64, 10, 120) as u16,
            break_hr_margin: int("break_hr_margin", d.break_hr_margin as u64, 10, 50) as u16,
            break_cooldown_min: int("break_cooldown", d.break_cooldown_min as u64, 30, 240) as u16,
            brief: flag("brief", d.brief),
            walk: flag("walk", d.walk),
            walk_steps: int("walk_steps", d.walk_steps as u64, 1000, 10_000) as u32,
            winddown: flag("winddown", d.winddown),
            bedtime: text("bedtime")
                .and_then(|t| minute(&t))
                .unwrap_or(d.bedtime),
            daymarks: flag("daymarks", d.daymarks),
            hide_when_sharing: flag("hide_when_sharing", d.hide_when_sharing),
            keep_days: int("keep_days", 0, 0, 3650) as u32,
            backfill_days: int("backfill_days", d.backfill_days as u64, 30, 730) as u32,
        }
    }
}
