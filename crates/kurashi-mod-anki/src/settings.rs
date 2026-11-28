//! The mod's settings in effect (K22, `mods.anki.*`; `mods/anki/mod.toml` declares them). A value outside its range
//! falls back to the default: Settings refuses one, so only a hand-edited file gets here.

use kurashi_mod_api::Settings;

use crate::connect::DEFAULT_URL;

/// Who starts Anki (docs/ux/anki.md "Running Anki").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// The mod starts it when a review, an add or a sync needs it, and closes the one it started.
    Auto,
    /// The mod never starts it: the views say it is closed.
    Ask,
    /// A service keeps it running (Home-Manager): never started nor closed by the mod.
    Service,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cfg {
    /// The deck a review takes its cards from; "" = all decks.
    pub deck: String,
    pub start: Start,
    /// Anki started by the mod: on no screen (`QT_QPA_PLATFORM=offscreen`) or shown.
    pub hidden: bool,
    /// Minutes after the last use before the mod closes the Anki it started; 0 = never.
    pub close_after_min: u64,
    pub sync_after: bool,
    pub autoplay: bool,
    pub glance_streak: bool,
    pub island_due: bool,
    pub refresh_min: u64,
    pub url: String,
    /// The hour Anki's day starts (Anki's "Next day starts at"): which date "today" is for the streak.
    pub rollover: u64,
    /// Minutes a learning card may be shown early when nothing else is left (Anki's "learn ahead limit").
    pub learn_ahead_min: u64,
    pub add_deck: String,
    pub add_model: String,
    pub add_tags: String,
    pub large: bool,
    pub prefix: String,
}

impl Default for Cfg {
    fn default() -> Self {
        Self {
            deck: String::new(),
            start: Start::Auto,
            hidden: true,
            close_after_min: 10,
            sync_after: true,
            autoplay: true,
            glance_streak: true,
            island_due: false,
            refresh_min: 5,
            url: DEFAULT_URL.into(),
            rollover: 4,
            learn_ahead_min: 20,
            add_deck: String::new(),
            add_model: String::new(),
            add_tags: String::new(),
            large: false,
            prefix: String::new(),
        }
    }
}

impl Cfg {
    pub fn read(s: &Settings) -> Self {
        let d = Self::default();
        let text = |k: &str, def: &str| s.text(k).unwrap_or_else(|| def.to_string());
        Self {
            deck: text("deck", &d.deck),
            start: match s.text("start").as_deref() {
                Some("ask") => Start::Ask,
                Some("service") => Start::Service,
                _ => Start::Auto,
            },
            hidden: s.text("window").as_deref() != Some("shown"),
            close_after_min: s.int("close_after", d.close_after_min, 0..=240),
            sync_after: s.flag("sync_after", d.sync_after),
            autoplay: s.flag("autoplay", d.autoplay),
            glance_streak: s.flag("glance_streak", d.glance_streak),
            island_due: s.flag("island_due", d.island_due),
            refresh_min: s.int("refresh", d.refresh_min, 1..=60),
            url: s
                .text("url")
                .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
                .unwrap_or(d.url),
            rollover: s.int("rollover", d.rollover, 0..=23),
            learn_ahead_min: s.int("learn_ahead", d.learn_ahead_min, 0..=120),
            add_deck: text("add_deck", ""),
            add_model: text("add_model", ""),
            add_tags: text("add_tags", ""),
            large: s.flag("large", d.large),
            prefix: text("launcher_prefix", ""),
        }
    }
}
