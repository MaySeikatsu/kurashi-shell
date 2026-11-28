//! The mod's settings in effect (K22, `mods.screentime.*`; `mods/screentime/mod.toml` declares them). A value outside
//! its range falls back to the default: Settings refuses one, so only a hand-edited file gets here.

use std::collections::BTreeMap;

use kurashi_mod_api::Settings;

#[derive(Clone, Debug, PartialEq)]
pub struct Cfg {
    /// What the glance shows: `total` (today's) or `app` (the focused app's today).
    pub glance: String,
    /// Minutes a day, 0 = no daily limit.
    pub daily_limit: u32,
    /// App id → minutes a day.
    pub limits: BTreeMap<String, u32>,
    /// App ids whose time counts without their names.
    pub private: Vec<String>,
    pub hide_when_sharing: bool,
    pub daymarks: bool,
    /// Days kept, 0 = all.
    pub keep_days: u32,
}

impl Default for Cfg {
    fn default() -> Self {
        Cfg {
            glance: "total".into(),
            daily_limit: 0,
            limits: BTreeMap::new(),
            private: Vec::new(),
            hide_when_sharing: true,
            daymarks: false,
            keep_days: 365,
        }
    }
}

impl Cfg {
    pub fn read(s: &Settings) -> Self {
        let d = Cfg::default();
        let limits = s
            .get("limits")
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|r| {
                let app = r.get("app")?.as_str()?.trim();
                let min = r.get("minutes")?.as_u64()?;
                (!app.is_empty() && (1..=1440).contains(&min))
                    .then(|| (app.to_string(), min as u32))
            })
            .collect();
        let private = s
            .get("private")
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|x| x.as_str().map(|t| t.trim().to_string()))
            .filter(|t| !t.is_empty())
            .collect();
        Cfg {
            glance: s
                .text("glance")
                .filter(|g| g == "total" || g == "app")
                .unwrap_or(d.glance),
            daily_limit: s.int("daily_limit", 0, 0..=1440) as u32,
            limits,
            private,
            hide_when_sharing: s.flag("hide_when_sharing", d.hide_when_sharing),
            daymarks: s.flag("daymarks", d.daymarks),
            keep_days: s.int("keep_days", u64::from(d.keep_days), 0..=3650) as u32,
        }
    }

    pub fn is_private(&self, app: &str) -> bool {
        self.private.iter().any(|p| p.eq_ignore_ascii_case(app))
    }
}
