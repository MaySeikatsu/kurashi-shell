//! The mod's settings in effect (`mods.automations.*`, mods/automations/mod.toml).

use kurashi_mod_api::Settings;
use serde_json::Value;

use crate::model::Rule;

#[derive(Debug, Clone, PartialEq)]
pub struct Cfg {
    /// The rows of `rules`, as the config holds them.
    pub rows: Vec<Value>,
    pub paused: bool,
    /// Runs of one rule within a minute before it is held.
    pub storm: usize,
    pub ask_timeout_s: u64,
    pub log_size: usize,
}

impl Cfg {
    pub fn read(s: &Settings) -> Cfg {
        Cfg {
            rows: s
                .get("rules")
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default(),
            paused: s.flag("paused", false),
            storm: s.int("storm", 5, 2..=50) as usize,
            ask_timeout_s: s.int("ask_timeout", 120, 10..=600),
            log_size: s.int("log_size", 100, 10..=500) as usize,
        }
    }

    pub fn rules(&self) -> Vec<Rule> {
        self.rows.iter().map(Rule::from_row).collect()
    }
}
