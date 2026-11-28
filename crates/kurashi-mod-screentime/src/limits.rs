//! Limits and their reminders (docs/ux/screen-time.md "Limits and reminders"): opt-in, said once, "15 more minutes"
//! once more, never while nothing is counted. The moment is computed from what is left, so the job sleeps until it
//! instead of ticking.

use kurashi_mod_kit::notify::Notice;
use kurashi_mod_kit::texts::Texts;

use crate::model::{Day, Owner};
use crate::settings::Cfg;
use crate::shared::{DAY_KEY, Shared, State};

/// A limit that is reached at `at_ms` if the use goes on as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Due {
    pub key: String,
    pub at_ms: i64,
    pub used_ms: u64,
    pub limit_min: u32,
}

/// `org.mozilla.firefox` → "Firefox", `foot` → "Foot": the daemon's own name for an app (the views use the desktop
/// entry's).
pub fn app_name(id: &str) -> String {
    // `org.telegram.desktop` names its app in the part before a generic last one.
    let mut parts = id.rsplit('.');
    let mut last = parts.next().unwrap_or(id);
    if ["desktop", "app", "client", "bin"].contains(&last.to_ascii_lowercase().as_str()) {
        last = parts.next().unwrap_or(last);
    }
    let last = last.replace(['-', '_'], " ");
    let mut c = last.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => id.to_string(),
    }
}

/// "1 h 5 min", "45 min", "2 h" in the session's language.
pub fn duration(t: &Texts, ms: u64) -> String {
    let min = (ms + 30_000) / 60_000;
    let (h, m) = ((min / 60).to_string(), (min % 60).to_string());
    match (min / 60, min % 60) {
        (0, _) => t.t("mod-screentime.dur.m", &[("m", &m)]),
        (_, 0) => t.t("mod-screentime.dur.h", &[("h", &h)]),
        _ => t.t("mod-screentime.dur.hm", &[("h", &h), ("m", &m)]),
    }
}

fn candidate(
    key: &str,
    used: u64,
    limit_min: u32,
    today: &Day,
    g: &State,
    now: i64,
) -> Option<Due> {
    let limit = u64::from(limit_min) * 60_000;
    let threshold = if today.said.contains(key) {
        *g.more.get(key)?
    } else {
        limit
    };
    Some(Due {
        key: key.into(),
        at_ms: now + threshold.saturating_sub(used) as i64,
        used_ms: used,
        limit_min,
    })
}

/// The next limit the use now reaches, if any is set and still to say.
pub fn next(s: &Shared, g: &State, cfg: &Cfg) -> Option<Due> {
    if !g.scene.counting() {
        return None;
    }
    let now = s.clock.now_ms();
    let today = s.day_now(g, s.today());
    let mut list = Vec::new();
    if cfg.daily_limit > 0 {
        list.extend(candidate(
            DAY_KEY,
            today.total_ms,
            cfg.daily_limit,
            &today,
            g,
            now,
        ));
    }
    if let Some(Owner::App(app)) = &g.scene.owner
        && let Some(min) = cfg.limits.get(app)
    {
        let used = today.apps.get(app).copied().unwrap_or(0);
        list.extend(candidate(app, used, *min, &today, g, now));
    }
    list.into_iter().min_by_key(|d| d.at_ms)
}

/// The reminder's words and its two buttons.
pub fn notice(t: &Texts, due: &Due) -> Notice {
    let used = duration(t, due.used_ms);
    let limit = duration(t, u64::from(due.limit_min) * 60_000);
    let (summary, body) = if due.key == DAY_KEY {
        (
            t.t("mod-screentime.remind.day", &[("time", &used)]),
            t.t("mod-screentime.remind.day.body", &[("limit", &limit)]),
        )
    } else {
        let name = app_name(&due.key);
        (
            t.t(
                "mod-screentime.remind.app",
                &[("app", &name), ("time", &used)],
            ),
            t.t("mod-screentime.remind.app.body", &[("limit", &limit)]),
        )
    };
    Notice {
        app: t.t("mod-screentime.ui.name", &[]),
        summary,
        body,
        actions: vec![
            ("more".into(), t.t("mod-screentime.remind.more", &[])),
            ("ok".into(), t.t("mod-screentime.remind.ok", &[])),
        ],
        sound: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_names_and_durations_read_well() {
        assert_eq!(app_name("org.mozilla.firefox"), "Firefox");
        assert_eq!(app_name("org.gnome.Nautilus"), "Nautilus");
        assert_eq!(app_name("foot"), "Foot");
        assert_eq!(app_name("code-oss"), "Code oss");
        assert_eq!(app_name("org.telegram.desktop"), "Telegram");
        let t = Texts::default();
        assert_eq!(duration(&t, 65 * 60_000), "mod-screentime.dur.hm");
    }
}
