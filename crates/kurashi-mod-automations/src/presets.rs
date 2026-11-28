//! The presets the panel offers (docs/ux/automations.md "Presets"): added switched off, with Ask first on, so nothing
//! happens until the user looked at them. Each reads (a test holds them to the grammar).

pub struct Preset {
    pub id: &'static str,
    /// i18n key.
    pub name: &'static str,
    /// Material Symbols name its card shows.
    pub icon: &'static str,
    pub when: &'static str,
    pub only_if: &'static str,
    pub then: &'static str,
    pub otherwise: &'static str,
}

pub const PRESETS: &[Preset] = &[
    Preset {
        id: "quiet-hours",
        name: "mod-automations.preset.quiet_hours",
        icon: "bedtime",
        when: "time 22:00-07:00",
        only_if: "",
        then: "notify.dnd {\"on\":true}",
        otherwise: "notify.dnd {\"on\":false}",
    },
    Preset {
        id: "focus-block",
        name: "mod-automations.preset.focus_block",
        icon: "timer",
        when: "pomodoro focus",
        only_if: "",
        then: "notify.dnd {\"on\":true}",
        otherwise: "notify.dnd {\"on\":false}",
    },
    Preset {
        id: "steam-discord",
        name: "mod-automations.preset.steam_discord",
        icon: "sports_esports",
        when: "app steam",
        only_if: "not app discord",
        then: "launch discord.desktop",
        otherwise: "",
    },
];

pub fn get(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Rule;
    use serde_json::json;

    #[test]
    fn every_preset_reads() {
        for p in PRESETS {
            let r = Rule::from_row(&json!({
                "id": p.id, "name": p.name, "when": p.when, "only_if": p.only_if, "then": p.then, "else": p.otherwise,
            }));
            assert!(r.sound(), "{}: {:?}", p.id, r.problems);
            assert_eq!(r.to_row()["when"], p.when);
            assert_eq!(r.to_row()["then"], p.then);
        }
    }
}
