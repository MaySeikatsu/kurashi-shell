//! Config store (M1.5): the schema registry behind `kurashi-config`, published as the `config`
//! and `schema.settings` documents, answering `cfg.*` / `apply` / `undo` / `redo`, the `profile.*`
//! actions (PROTOCOL §5, §6) and `settings.open` (I25, the Settings window).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::{OsStr, OsString};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use kurashi_config::{
    Config, ConfigError, DiagnosticReason, Op, Options, Paths, ProfileReview, SchemaView, Source,
};
use kurashi_core::Provenanced;
use kurashi_ipc::{ApplyOp, DiffEntry, LayerValue, OpError};
use kurashi_mods::{Manifest, ModState, Provide, Setting, SettingType};
use kurashi_schema::{Choice, CmpOp, Coupling, KeyMeta, Registry, Ty, validate_value};
use serde_json::{Map, Value, json};

use crate::actions::{ActionError, ActionRegistry};
use crate::hub::Hub;

pub const DOC: &str = "config";
pub const SETTINGS_DOC: &str = "schema.settings";
/// Reason of a `restart` key whose value differs from the one its service started with (K21).
pub const REASON_PENDING_RESTART: &str = "settings.pending.restart";
/// Reason of a mod setting whose mod is off: the value is kept and has no effect (K22, K21).
pub const REASON_MOD_DISABLED: &str = "mods.disabled";
/// Reason of a value outside the options its `choices_from` source offers (I9, K21).
pub const REASON_CHOICE_UNAVAILABLE: &str = "settings.choice.unavailable";
/// K83 (rows 643/644): a motion axis while nothing moves — reduce motion's fades, or a profile that does not move.
pub const REASON_MOTION_REDUCED: &str = "settings.inert.motion.reduced";
pub const REASON_MOTION_STILL: &str = "settings.inert.motion.still";
/// K83 (row 644): a surface's form that cannot serve that surface (the forms meta's `surfaces`).
pub const REASON_MOTION_SURFACE: &str = "settings.inert.motion.surface";
/// The island instance the `island.main.*` keys configure; its document lists the faces.
const ISLAND_DOC: &str = "runtime.island.main";
/// System faces: transient-only, governed by `island.main.system_events` and never by the list, so they are no
/// option of `island.*.faces` (island.rs `apply_config`, K9, K68).
const TRANSIENT_FACES: [&str; 4] = ["volume", "brightness", "power", "bluetooth"];
/// The choice sources the core offers (I9). A mod's `choices:<source>` may not take one of these
/// names: its offers would replace the core's.
pub const CORE_SOURCES: [&str; 18] = [
    "lock.faces",
    "actions",
    "modules",
    "palettes",
    "icon_themes",
    "island.faces",
    "theme.export",
    "styles",
    "looks",
    "sidebar.sections",
    "sidebar.tabs",
    "motion.profiles",
    "motion.timings",
    "motion.forms",
    "motion.still",
    "fonts.installed",
    "desktop.cards",
    "quick.tiles",
];

/// The forced layers the `overridden_by` modes write (W108): the a11y modes' and the Lightweight mode's.
pub const MODE_LAYERS: [&str; 2] = ["accessibility", "lightweight"];
/// The layer that holds the Lightweight mode on by itself (`lightweight.auto`, W108).
pub const POWER_LAYER: &str = "power";
pub const LIGHTWEIGHT_KEY: &str = "lightweight.on";
pub const LIGHTWEIGHT_AUTO_KEY: &str = "lightweight.auto";
/// The reason `lightweight.on` reads while the battery holds it on.
pub const REASON_ON_BATTERY: &str = "settings.inert.on_battery";
/// The reason it reads while a low battery holds it on (until plugged in).
pub const REASON_LOW_BATTERY: &str = "settings.inert.low_battery";
/// The charge at which `lightweight.auto = low` holds the mode on.
pub const LIGHTWEIGHT_LOW_AT_KEY: &str = "lightweight.low_at";

/// The forced layer an `overridden_by` mode key writes: `lightweight.*` → `lightweight`, every other (the a11y modes) →
/// `accessibility`.
pub fn mode_layer(mode: &str) -> &'static str {
    if mode.starts_with("lightweight.") {
        MODE_LAYERS[1]
    } else {
        MODE_LAYERS[0]
    }
}

/// The config files' migrations (user file, profiles, managed.toml; `schema_version`).
pub fn migrations() -> Vec<kurashi_config::Migration> {
    vec![
        kurashi_config::Migration {
            from: 1,
            to: 2,
            apply: v1_to_v2,
        },
        kurashi_config::Migration {
            from: 2,
            to: 3,
            apply: v2_to_v3,
        },
        kurashi_config::Migration {
            from: 3,
            to: 4,
            apply: v3_to_v4,
        },
        kurashi_config::Migration {
            from: 4,
            to: 5,
            apply: v4_to_v5,
        },
        kurashi_config::Migration {
            from: 5,
            to: 6,
            apply: v5_to_v6,
        },
        kurashi_config::Migration {
            from: 6,
            to: 7,
            apply: v6_to_v7,
        },
        kurashi_config::Migration {
            from: 7,
            to: 8,
            apply: v7_to_v8,
        },
        kurashi_config::Migration {
            from: 8,
            to: 9,
            apply: v8_to_v9,
        },
    ]
}

/// W108 (docs/ux/light-core.md): the pointer decoration became the pointer effects mod (`mods/pointer`). A file keeps
/// what it drew: `cursor.decoration = "<kind>"` other than `off` becomes the mod switched on (`mods.loaded` and
/// `mods.enabled` gain `pointer`) with `[mods.pointer] decoration = "<kind>"`; `off` turns nothing on. The key goes
/// either way. Root table only (the key was never per output).
fn v8_to_v9(doc: &mut kurashi_config::DocumentMut) -> Result<(), String> {
    let root = doc.as_table_mut();
    let kind = root
        .get_mut("cursor")
        .and_then(toml_edit::Item::as_table_like_mut)
        .and_then(|c| c.remove("decoration"))
        .and_then(|v| v.as_str().map(str::to_owned));
    if root
        .get("cursor")
        .and_then(toml_edit::Item::as_table_like)
        .is_some_and(toml_edit::TableLike::is_empty)
    {
        root.remove("cursor");
    }
    let Some(kind) = kind.filter(|k| k != "off") else {
        return Ok(());
    };
    let mods = root
        .entry("mods")
        .or_insert_with(|| toml_edit::Item::Table(toml_edit::Table::new()))
        .as_table_like_mut()
        .ok_or("mods is not a table")?;
    for list in ["loaded", "enabled"] {
        let item = mods
            .entry(list)
            .or_insert_with(|| toml_edit::value(toml_edit::Array::new()));
        let a = item
            .as_array_mut()
            .ok_or_else(|| format!("mods.{list} is not a list"))?;
        if !a.iter().any(|v| v.as_str() == Some(POINTER_MOD)) {
            a.push(POINTER_MOD);
        }
    }
    let pointer = mods
        .entry(POINTER_MOD)
        .or_insert_with(|| toml_edit::Item::Table(toml_edit::Table::new()))
        .as_table_like_mut()
        .ok_or("mods.pointer is not a table")?;
    if pointer.get("decoration").is_none() {
        pointer.insert("decoration", toml_edit::value(kind));
    }
    Ok(())
}

/// The pointer effects mod's id (W108): what the v8 → v9 migration switches on for a file that drew a decoration.
const POINTER_MOD: &str = "pointer";

/// The desk card id the weather mod's own card has (W92 row 2).
const WEATHER_CARD: &str = "mod:weather:weather";

/// Session 35 (W92 row 2, K28): the desk's weather card is the weather mod's own (`desk:weather`), no longer a core
/// card with a switch. A file keeps what it showed: `"weather"` in `desktop.left`, `desktop.right` and
/// `desktop.hidden` becomes the mod card's id, and `desktop.weather = false` (the key is gone) becomes an entry in
/// `desktop.hidden`. Root and `[outputs.*]` tables.
fn v7_to_v8(doc: &mut kurashi_config::DocumentMut) -> Result<(), String> {
    fn one(t: &mut dyn toml_edit::TableLike) {
        let Some(desk) = t
            .get_mut("desktop")
            .and_then(toml_edit::Item::as_table_like_mut)
        else {
            return;
        };
        for list in ["left", "right", "hidden"] {
            let Some(a) = desk.get_mut(list).and_then(toml_edit::Item::as_array_mut) else {
                continue;
            };
            for v in a.iter_mut() {
                if v.as_str() == Some("weather") {
                    let decor = v.decor().clone();
                    *v = WEATHER_CARD.into();
                    *v.decor_mut() = decor;
                }
            }
        }
        let off = desk.get("weather").and_then(toml_edit::Item::as_bool) == Some(false);
        desk.remove("weather");
        if off {
            match desk
                .get_mut("hidden")
                .and_then(toml_edit::Item::as_array_mut)
            {
                Some(a) => {
                    if !a.iter().any(|v| v.as_str() == Some(WEATHER_CARD)) {
                        a.push(WEATHER_CARD);
                    }
                }
                None => {
                    let mut a = toml_edit::Array::new();
                    a.push(WEATHER_CARD);
                    desk.insert("hidden", toml_edit::value(a));
                }
            }
        }
    }
    let root = doc.as_table_mut();
    one(root);
    if let Some(outputs) = root
        .get_mut("outputs")
        .and_then(toml_edit::Item::as_table_like_mut)
    {
        for (_, t) in outputs.iter_mut() {
            if let Some(t) = t.as_table_like_mut() {
                one(t);
            }
        }
    }
    Ok(())
}

/// Session 17 (I297): the material `glass` became `translucent` with its blur switch on, and blur's default became off
/// (translucent never blurred before). A file keeps what it showed: `kind = "glass"` turns `translucent` and gets
/// `blur = true` unless it says; a file that says `translucent` and `blur = true` had that switch inert, so it becomes
/// `false`. Root and `[outputs.*]` tables.
fn v6_to_v7(doc: &mut kurashi_config::DocumentMut) -> Result<(), String> {
    fn one(t: &mut dyn toml_edit::TableLike) {
        let material = t
            .get("theme")
            .and_then(|th| th.get("material"))
            .and_then(toml_edit::Item::as_table_like);
        let kind = material
            .and_then(|m| m.get("kind"))
            .and_then(toml_edit::Item::as_str)
            .map(str::to_owned);
        let blur = material
            .and_then(|m| m.get("blur"))
            .and_then(toml_edit::Item::as_bool);
        match (kind.as_deref(), blur) {
            (Some("glass"), _) => {
                set(t, &["theme", "material", "kind"], "translucent".into());
                put(t, &["theme", "material", "blur"], toml_edit::value(true));
            }
            (Some("translucent"), Some(true)) => {
                set(t, &["theme", "material", "blur"], false.into());
            }
            _ => {}
        }
    }
    // Replaces a value in place, so its comments and position stay.
    fn set(t: &mut dyn toml_edit::TableLike, path: &[&str], v: toml_edit::Value) {
        let mut cur = Some(t);
        let (last, parents) = path.split_last().expect("a path");
        for p in parents {
            cur = cur
                .and_then(|c| c.get_mut(p))
                .and_then(toml_edit::Item::as_table_like_mut);
        }
        if let Some(item) = cur.and_then(|c| c.get_mut(last))
            && let Some(old) = item.as_value_mut()
        {
            let decor = old.decor().clone();
            *old = v;
            *old.decor_mut() = decor;
        }
    }
    let root = doc.as_table_mut();
    one(root);
    if let Some(outputs) = root
        .get_mut("outputs")
        .and_then(toml_edit::Item::as_table_like_mut)
    {
        for (_, t) in outputs.iter_mut() {
            if let Some(t) = t.as_table_like_mut() {
                one(t);
            }
        }
    }
    Ok(())
}

/// Session 16 (user): the styles that were only a palette — catppuccin, rose-pine, tokyo-night — became palette choices.
/// A file that names one keeps its appearance: `theme.style` becomes `none` (your own), and the style's look, palette
/// and recipe are written as its own values wherever the file sets none. Root and `[outputs.*]` tables.
fn v5_to_v6(doc: &mut kurashi_config::DocumentMut) -> Result<(), String> {
    fn style_values(name: &str) -> Option<Vec<(&'static [&'static str], toml_edit::Item)>> {
        use toml_edit::value;
        let fonts = |v: &[&str]| {
            let mut a = toml_edit::Array::new();
            for f in v {
                a.push(*f);
            }
            value(a)
        };
        Some(match name {
            "catppuccin" => vec![
                (&["theme", "look"][..], value("soft")),
                (&["theme", "colors", "palette"][..], value("catppuccin")),
                (&["theme", "motion", "profile"][..], value("lively")),
                (&["theme", "material", "opacity"][..], value(0.92)),
                (&["theme", "shape", "radius"][..], value(23)),
                (&["theme", "colors", "scheme"][..], value("dark")),
            ],
            "rose-pine" => vec![
                (&["theme", "look"][..], value("soft")),
                (&["theme", "colors", "palette"][..], value("rose-pine")),
                (&["theme", "shape", "radius"][..], value(21)),
                (
                    &["theme", "typography", "family"][..],
                    fonts(&["Nunito", "Noto Sans CJK JP", "sans-serif"]),
                ),
                (&["theme", "colors", "scheme"][..], value("dark")),
            ],
            "tokyo-night" => vec![
                (&["theme", "look"][..], value("kanso")),
                (&["theme", "colors", "palette"][..], value("tokyo-night")),
                (&["theme", "motion", "speed"][..], value(1.25)),
                (&["theme", "material", "opacity"][..], value(0.88)),
                (&["theme", "shape", "radius"][..], value(15)),
                (
                    &["theme", "typography", "family"][..],
                    fonts(&[
                        "JetBrainsMono Nerd Font",
                        "JetBrains Mono",
                        "Noto Sans Mono CJK JP",
                        "monospace",
                    ]),
                ),
                (&["theme", "colors", "scheme"][..], value("dark")),
                (&["theme", "density"][..], value("compact")),
            ],
            _ => return None,
        })
    }
    fn one(t: &mut dyn toml_edit::TableLike) {
        let style = t
            .get("theme")
            .and_then(|th| th.get("style"))
            .and_then(toml_edit::Item::as_str)
            .map(str::to_owned);
        let Some(values) = style.as_deref().and_then(style_values) else {
            return;
        };
        take(t, &["theme", "style"]);
        put(t, &["theme", "style"], toml_edit::value("none"));
        // (`put` writes only where the file has nothing: a value of the user's own stays)
        for (path, item) in values {
            put(t, path, item);
        }
    }
    let root = doc.as_table_mut();
    one(root);
    if let Some(outputs) = root
        .get_mut("outputs")
        .and_then(toml_edit::Item::as_table_like_mut)
    {
        for (_, t) in outputs.iter_mut() {
            if let Some(t) = t.as_table_like_mut() {
                one(t);
            }
        }
    }
    Ok(())
}

/// K74 (session 16): the screen's corners follow the corner radius by default (`theme.shape.screen_corners_follow`). A
/// file that set `theme.shape.screen_corners` chose its own size (0 included), so it gets `screen_corners_follow = false`
/// unless it already says. Root only: the key is not per output.
fn v4_to_v5(doc: &mut kurashi_config::DocumentMut) -> Result<(), String> {
    let root = doc.as_table_mut();
    let shape = root
        .get("theme")
        .and_then(|t| t.get("shape"))
        .and_then(toml_edit::Item::as_table_like);
    if shape.is_some_and(|s| {
        s.contains_key("screen_corners") && !s.contains_key("screen_corners_follow")
    }) {
        put(
            root,
            &["theme", "shape", "screen_corners_follow"],
            toml_edit::value(false),
        );
    }
    Ok(())
}

/// K74: one corner radius. `theme.shape.radius_scale` (× the 18 px step) became `theme.shape.radius` (px, rounded);
/// `layout.frame.radius` went: the frame's inner corners follow the radius less the frame's thickness. Runs on the root
/// and on every `[outputs.<name>]` table; a file that already says `radius` keeps it.
fn v3_to_v4(doc: &mut kurashi_config::DocumentMut) -> Result<(), String> {
    fn one(t: &mut dyn toml_edit::TableLike) {
        if let Some(item) = take(t, &["theme", "shape", "radius_scale"])
            && let Some(k) = item
                .as_float()
                .or_else(|| item.as_integer().map(|i| i as f64))
        {
            let px = (k.max(0.0) * 18.0).round().min(48.0) as i64;
            put(t, &["theme", "shape", "radius"], toml_edit::value(px));
        }
        take(t, &["layout", "frame", "radius"]);
    }
    let root = doc.as_table_mut();
    one(root);
    if let Some(outputs) = root
        .get_mut("outputs")
        .and_then(toml_edit::Item::as_table_like_mut)
    {
        for (_, t) in outputs.iter_mut() {
            if let Some(t) = t.as_table_like_mut() {
                one(t);
            }
        }
    }
    Ok(())
}

/// K53: `theme.decor` (a whole look, K42/K50) became `theme.style`; every bundled decor is a style of the same name,
/// and `none` stays `none`.
fn v1_to_v2(doc: &mut kurashi_config::DocumentMut) -> Result<(), String> {
    if let Some(theme) = doc.get_mut("theme").and_then(|t| t.as_table_like_mut())
        && let Some(item) = theme.remove("decor")
    {
        theme.insert("style", item);
    }
    Ok(())
}

/// K71: one bar per edge, a screen frame, draw modes, one reveal model. Runs on the root and on every
/// `[outputs.<name>]` table. A file without `schema_version` reads as v1 and runs every migration — Home-Manager's
/// `managed.toml` has none and may already use the v3 names — so keys already in the new shape are left as they are and
/// a new key is only written where the file has none.
/// - `bar.enabled = false` → no edge has a bar (and that edge's zones are written empty: an edge without a bar shows
///   its zones as edge modules, so the screen stays as it was); `bar.edge = E` (≠ top) → `edges.E.bar`, E's zones
///   are the top bar's, the top's written empty. An output table writes only what differs from the root's result.
/// - `sidebar.bar_buttons = false` → the zones are written without `sidebar_left` / `sidebar_right`.
/// - `dock.autohide = false` → `dock.visibility = "always"` (true was what `empty_desktop`, the default, does).
/// - `sidebar.style = "floating"` → both sides `draw = "floating"`; `sidebar.width` → both widths;
///   `sidebar.right` / `sidebar.left` (lists) → `.sections`.
/// - `desktop.order` → `desktop.<side>` (the side the cards stand on; the other side's list too when an output puts
///   them there).
fn v2_to_v3(doc: &mut kurashi_config::DocumentMut) -> Result<(), String> {
    let root = doc.as_table_mut();
    let buttons = match take(root, &["sidebar", "bar_buttons"]) {
        Some(item) => item.as_bool().unwrap_or(true),
        None => true,
    };
    let root_enabled = get(root, &["bar", "enabled"]).and_then(toml_edit::Item::as_bool);
    let root_edge = get(root, &["bar", "edge"])
        .and_then(toml_edit::Item::as_str)
        .map(str::to_owned);
    // The outputs' desk sides, so an order moves to every list a desk reads.
    let root_side = get(root, &["desktop", "side"])
        .and_then(toml_edit::Item::as_str)
        .unwrap_or("right")
        .to_owned();
    let mut sides = BTreeSet::from([root_side.clone()]);
    let output_names: Vec<String> = root
        .get("outputs")
        .and_then(toml_edit::Item::as_table_like)
        .map(|o| o.iter().map(|(k, _)| k.to_owned()).collect())
        .unwrap_or_default();
    if let Some(outputs) = root.get("outputs").and_then(toml_edit::Item::as_table_like) {
        for (_, t) in outputs.iter() {
            if let Some(s) = t
                .as_table_like()
                .and_then(|t| get(t, &["desktop", "side"]))
                .and_then(toml_edit::Item::as_str)
            {
                sides.insert(s.to_owned());
            }
        }
    }

    let defaults = BarState::defaults();
    let root_state = BarState::of(root_enabled.unwrap_or(true), root_edge.as_deref(), buttons);
    migrate_table(root, &defaults, &root_state, &sides);
    for name in output_names {
        let Some(t) = root
            .get_mut("outputs")
            .and_then(toml_edit::Item::as_table_like_mut)
            .and_then(|o| o.get_mut(&name))
            .and_then(toml_edit::Item::as_table_like_mut)
        else {
            continue;
        };
        let enabled = get(t, &["bar", "enabled"]).and_then(toml_edit::Item::as_bool);
        let edge = get(t, &["bar", "edge"])
            .and_then(toml_edit::Item::as_str)
            .map(str::to_owned);
        let state = BarState::of(
            enabled.or(root_enabled).unwrap_or(true),
            edge.as_deref().or(root_edge.as_deref()),
            buttons,
        );
        let own_side = get(t, &["desktop", "side"])
            .and_then(toml_edit::Item::as_str)
            .unwrap_or(&root_side)
            .to_owned();
        migrate_table(t, &root_state, &state, &BTreeSet::from([own_side]));
    }
    Ok(())
}

/// Where the bar stands and what each edge's zones hold, as v2 had it (for the root, and per output).
#[derive(PartialEq)]
struct BarState {
    bar: Option<&'static str>,
    zones: BTreeMap<&'static str, [Vec<&'static str>; 3]>,
}

impl BarState {
    const EDGES: [&'static str; 4] = ["top", "bottom", "left", "right"];

    /// What v3's defaults say: a top bar with today's modules.
    fn defaults() -> Self {
        Self::of(true, None, true)
    }

    fn of(enabled: bool, edge: Option<&str>, buttons: bool) -> Self {
        use kurashi_schema::v1::{TOP_CENTER, TOP_START};
        // v3's top end as it was (frozen: K179 took the `mods` catch-all out of today's default; the daemon turns it into
        // each mod's widget at its place, so a migrated bar keeps its mods).
        const TOP_END: [&str; 8] = [
            "volume",
            "mods",
            "recorder",
            "keyboard",
            "clock",
            "quick",
            "tray",
            "sidebar_right",
        ];
        let bar = enabled.then(|| {
            Self::EDGES
                .into_iter()
                .find(|e| Some(*e) == edge)
                .unwrap_or("top")
        });
        let keep = |id: &&str| buttons || (*id != "sidebar_left" && *id != "sidebar_right");
        let bar_zones = [
            TOP_START.iter().copied().filter(keep).collect(),
            TOP_CENTER.to_vec(),
            TOP_END.iter().copied().filter(keep).collect(),
        ];
        let zones = Self::EDGES
            .into_iter()
            .map(|e| {
                let z = if Some(e) == bar {
                    bar_zones.clone()
                } else {
                    Default::default()
                };
                (e, z)
            })
            .collect();
        Self { bar, zones }
    }
}

/// Rewrites one table (the root or an output's) from v2 to v3. `inherited` is what the table gets without writing
/// anything (the schema's defaults for the root, the root's result for an output); `want` what v2 had in effect there.
fn migrate_table(
    t: &mut dyn toml_edit::TableLike,
    inherited: &BarState,
    want: &BarState,
    desk_sides: &BTreeSet<String>,
) {
    use toml_edit::{Array, Item, value};
    let strings =
        |v: &[&str]| Item::Value(toml_edit::Value::Array(Array::from_iter(v.iter().copied())));

    take(t, &["bar", "enabled"]);
    take(t, &["bar", "edge"]);
    take(t, &["sidebar", "bar_buttons"]);
    for e in BarState::EDGES {
        let has = |s: &BarState| s.bar == Some(e);
        if has(inherited) != has(want) {
            put(t, &["edges", e, "bar"], value(has(want)));
        }
        for (i, zone) in ["start", "center", "end"].into_iter().enumerate() {
            let (a, b) = (&inherited.zones[e][i], &want.zones[e][i]);
            if a != b {
                put(t, &["edges", e, zone], strings(b));
            }
        }
    }

    if let Some(item) = take(t, &["dock", "autohide"])
        && item.as_bool() == Some(false)
    {
        put(t, &["dock", "visibility"], value("always"));
    }
    // The lists first: they become the tables the other sidebar keys go into.
    for side in ["right", "left"] {
        if get(t, &["sidebar", side]).is_some_and(Item::is_array)
            && let Some(list) = take(t, &["sidebar", side])
        {
            put(t, &["sidebar", side, "sections"], list);
        }
    }
    if let Some(style) = take(t, &["sidebar", "style"])
        && style.as_str() == Some("floating")
    {
        for side in ["right", "left"] {
            put(t, &["sidebar", side, "draw"], value("floating"));
        }
    }
    if get(t, &["sidebar", "width"]).is_some_and(|i| i.as_integer().is_some())
        && let Some(width) = take(t, &["sidebar", "width"])
    {
        for side in ["right", "left"] {
            put(t, &["sidebar", side, "width"], width.clone());
        }
    }
    if get(t, &["desktop", "order"]).is_some_and(Item::is_array)
        && let Some(order) = take(t, &["desktop", "order"])
    {
        for side in desk_sides {
            put(t, &["desktop", side.as_str()], order.clone());
        }
    }
}

/// The item at `path` (a dotted key, a `[table]` or an inline table alike).
fn get<'a>(t: &'a dyn toml_edit::TableLike, path: &[&str]) -> Option<&'a toml_edit::Item> {
    let (last, parents) = path.split_last()?;
    let mut cur = t;
    for p in parents {
        cur = cur.get(p)?.as_table_like()?;
    }
    cur.get(last)
}

/// Removes the item at `path`; a table it leaves empty goes too.
fn take(t: &mut dyn toml_edit::TableLike, path: &[&str]) -> Option<toml_edit::Item> {
    let (first, rest) = path.split_first()?;
    if rest.is_empty() {
        return t.remove(first);
    }
    let child = t.get_mut(first)?.as_table_like_mut()?;
    let out = take(child, rest);
    if out.is_some() && child.is_empty() {
        t.remove(first);
    }
    out
}

/// Writes `item` at `path` unless something is there already (a file may hold the new shape: it wins). Missing tables
/// are created; a path through a value that is not a table is left alone.
fn put(t: &mut dyn toml_edit::TableLike, path: &[&str], item: toml_edit::Item) {
    let Some((last, parents)) = path.split_last() else {
        return;
    };
    let mut cur = t;
    for p in parents {
        if !cur.contains_key(p) {
            let mut table = toml_edit::Table::new();
            table.set_implicit(true);
            cur.insert(p, toml_edit::Item::Table(table));
        }
        let Some(next) = cur.get_mut(p).and_then(toml_edit::Item::as_table_like_mut) else {
            return;
        };
        cur = next;
    }
    if !cur.contains_key(last) {
        cur.insert(last, item);
    }
}
/// The right sidebar's core sections (W29, docs/ux/sidebar.md), offered before the mods' panels.
const SIDEBAR_SECTIONS: [&str; 8] = [
    "header",
    "toggles",
    "sliders",
    "notifications",
    "calendar",
    "media",
    // Session 30 (I501): the launcher's search as a section.
    "launcher",
    // W77 (I501, K146): Settings itself, docked over the section's well.
    "settings",
];

/// `kurashi-config` is schema-agnostic; this is the only place the two meet. Core keys come from
/// the static schema; the mods' lists `mods.loaded` / `mods.enabled` (K25) are hidden keys of
/// their own; mod settings (`mods.<id>.<key>`, K22) come from `mods`, rebuilt by
/// [`ConfigStore::sync_mods`] whenever the mods registry changes.
pub struct SchemaAdapter {
    core: &'static Registry,
    lists: Registry,
    mods: ModTable,
    /// Options of each `choices_from` source (I9), by source name. A source that is missing here
    /// is not known yet, so its values are not judged.
    offers: BTreeMap<String, Vec<Offer>>,
}

/// A mod's free string list (I54): `type = "list"` with neither choices nor a choice source.
fn is_free_list(meta: &KeyMeta) -> bool {
    meta.ty == Ty::StringList
        && meta.constraints.choices.is_empty()
        && meta.constraints.choices_from.is_none()
}

/// I54: a free list stored the way such settings were written before manifests had lists — one
/// `:`-joined string (the wallpaper's `folders`) — reads as that list; blank parts are dropped.
fn legacy_list(v: &Value) -> Option<Value> {
    let joined = v.as_str()?;
    let parts: Vec<&str> = joined
        .split(':')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    Some(json!(parts))
}

/// An entry of a path list (`unit = "path"`, I54): absolute, or under the home directory (`~`,
/// `~/…`). Whether it exists is the mod's to say; a relative path has no meaning for the daemon.
fn is_path(entry: &str) -> bool {
    entry.starts_with('/') || entry == "~" || entry.starts_with("~/")
}

/// A path list entry that is not a path (catalogue: settings domain, next to the schema's errors).
const NOT_A_PATH: &str = "error.config.not_a_path";

impl SchemaAdapter {
    /// `v` as a `records` setting keeps it (K38): every row with every declared field, absent optional
    /// fields filled from their defaults; a free list given as its old `:`-joined string, as the list
    /// (I54). `None` for any other key and for a value with problems: kurashi-config rejects what is
    /// wrong, and [`SchemaAdapter::record_path`] names the field.
    fn normalised(&self, key: &str, v: &Value) -> Option<Value> {
        let (_, meta) = self.mods.find(key)?;
        if is_free_list(meta) {
            return legacy_list(v);
        }
        if meta.ty != Ty::Records {
            return None;
        }
        meta.constraints
            .record
            .clone()
            .unwrap_or_default()
            .check(key, v)
            .ok()
    }

    /// The path a records value is wrong at, `mods.<id>.<key>[<n>].<field>` (K38); `None` for any
    /// other key, or a value that is fine.
    fn record_path(&self, key: &str, v: &Value) -> Option<String> {
        let (_, meta) = self.mods.find(key)?;
        if meta.ty != Ty::Records {
            return None;
        }
        match validate_value(meta, v) {
            Err(kurashi_schema::ValidationError::Record { key, .. }) => Some(key),
            _ => None,
        }
    }
}

impl SchemaView for SchemaAdapter {
    fn version(&self) -> u32 {
        self.core.version()
    }
    fn default(&self, key: &str) -> Option<Value> {
        self.core
            .get(key)
            .or_else(|| self.lists.get(key))
            .map(|m| m.default.clone())
            .or_else(|| self.mods.find(key).map(|(_, m)| m.default.clone()))
    }
    fn validate(&self, key: &str, v: &Value) -> Result<(), String> {
        let checked = match self.mods.find(key) {
            Some((_, meta)) if is_free_list(meta) => {
                // I54: the old `:`-joined form is the list it stands for; a path list holds paths.
                let list = legacy_list(v).unwrap_or_else(|| v.clone());
                validate_value(meta, &list).map_err(|e| e.i18n_key().to_owned())?;
                let paths = meta.constraints.unit.as_deref() == Some("path");
                let entries = list
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str);
                return if paths && entries.into_iter().any(|e| !is_path(e)) {
                    Err(NOT_A_PATH.into())
                } else {
                    Ok(())
                };
            }
            Some((_, meta)) => validate_value(meta, v),
            None if self.lists.get(key).is_some() => self.lists.validate(key, v),
            None => self.core.validate(key, v),
        };
        checked.map_err(|e| e.i18n_key().into())
    }
    fn per_output(&self, key: &str) -> bool {
        self.core.get(key).is_some_and(|m| m.flags.per_output)
    }
    fn keys(&self) -> Vec<String> {
        self.core
            .keys()
            .chain(self.lists.keys())
            .map(String::from)
            .chain(self.mods.keys())
            .collect()
    }
}

/// `mods.loaded` and `mods.enabled` (K25): lists of mod ids, `enabled ⊆ loaded`. Both default to
/// empty: no bundled mod is on by default (CONTRACT row 61 — `easter-eggs` has no code in this build,
/// B15). Hidden from the generated pages: the Mods page and the mod pages drive them.
fn list_keys(version: u32) -> Registry {
    let key = |name: &str| {
        let mut m = KeyMeta::new(format!("mods.{name}"), Ty::StringList, json!([]));
        m.flags.hidden = true;
        m
    };
    Registry::from_keys(version, vec![key("loaded"), key("enabled")])
        .unwrap_or_else(|errs| panic!("mods list keys are inconsistent: {errs:?}"))
}

/// One option of a `choices_from` source (I9, PROTOCOL §5): what `schema.settings` lists.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub value: String,
    /// i18n key of the label.
    pub label: String,
    /// `false` with a `reason` for an option that cannot work now (a backend not installed).
    pub enabled: bool,
    pub reason: Option<String>,
    /// The category Settings groups the offer under (styles and looks: `modern`, `inspired`, …; K53).
    pub group: Option<String>,
}

impl Offer {
    fn on(value: &str, label: String) -> Self {
        Self {
            value: value.into(),
            label,
            enabled: true,
            reason: None,
            group: None,
        }
    }

    /// Offered but not selectable now, with the reason (a value naming it is not in effect: `offered`).
    fn unavailable(mut self, reason: &str) -> Self {
        self.enabled = false;
        self.reason = Some(reason.into());
        self
    }

    fn in_group(mut self, group: &str) -> Self {
        self.group = Some(group.into());
        self
    }

    fn json(&self) -> Value {
        let mut v = json!({"value": self.value, "label": self.label});
        if !self.enabled {
            v["enabled"] = json!(false);
        }
        if let Some(g) = &self.group {
            v["group"] = json!(g);
        }
        if let Some(r) = &self.reason {
            v["reason"] = json!(r);
        }
        v
    }
}

/// The options of every source the daemon can resolve now. `palettes` are the bundled palettes
/// (a mod's palette file cannot be loaded yet, so it is no option); `island.faces` are the faces
/// the island registered (`runtime.island.main`), without the OSD faces. `mod_faces` names the
/// faces a mod provides, with the mod's name as their label (I37); a core face has its catalogue key.
/// `mod_panels` are the loaded mods' panels as `mod:<id>:<panel>` offers (W29): the left sidebar's tabs, and the right
/// sidebar's sections after the core ones.
/// I183: the names of the icon themes installed for this user: `icons/<name>/index.theme` under `$XDG_DATA_HOME`,
/// `~/.icons` and `$XDG_DATA_DIRS`, sorted, without the cursor-only and fallback themes.
fn icon_themes() -> Vec<String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let mut dirs = vec![
        crate::xdg_dir("data")
            .parent()
            .map(|d| d.join("icons"))
            .unwrap_or_default(),
        home.join(".icons"),
    ];
    let data_dirs =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    dirs.extend(
        data_dirs
            .split(':')
            .filter(|d| !d.is_empty())
            .map(|d| PathBuf::from(d).join("icons")),
    );
    let mut names = std::collections::BTreeSet::new();
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            let index = e.path().join("index.theme");
            let Ok(text) = std::fs::read_to_string(&index) else {
                continue;
            };
            // A theme with directories of icons, not a cursor theme (no `Directories=`) or the hicolor fallback.
            let name = e.file_name().to_string_lossy().into_owned();
            if name != "hicolor"
                && name != "default"
                && text.lines().any(|l| l.starts_with("Directories="))
            {
                names.insert(name);
            }
        }
    }
    names.into_iter().collect()
}

/// I39: the daemon's action registry, for the binding keys' choices (`choices_from = "actions"`). The registry's table
/// is shared, so actions a native mod registers later are offered from its next refresh on.
static ACTIONS: OnceLock<crate::actions::ActionRegistry> = OnceLock::new();

pub fn set_action_registry(actions: crate::actions::ActionRegistry) {
    let _ = ACTIONS.set(actions);
}

fn offers_now(
    hub: &Hub,
    mod_faces: &BTreeMap<String, String>,
    mod_panels: &[Offer],
    mod_widgets: &[Offer],
    mod_desks: &[Offer],
) -> BTreeMap<String, Vec<Offer>> {
    let mut offers: BTreeMap<String, Vec<Offer>> = BTreeMap::new();
    // The desk's cards for its two columns (`desktop.left`, `desktop.right`): the core ones, then the mods'.
    offers.insert(
        "desktop.cards".to_string(),
        ["clock", "calendar", "media"]
            .iter()
            .map(|c| Offer::on(c, format!("config.desktop.{c}.label")))
            .chain(mod_desks.iter().cloned())
            .collect(),
    );
    // K72: what an edge's zones may list — the core modules, every loaded mod's glance (`widget:`), and `mods` for the
    // enabled mod widgets no zone names.
    offers.insert(
        "modules".to_string(),
        kurashi_layout::CORE_MODULES
            .iter()
            .map(|m| Offer::on(m, format!("layout.module.{m}")))
            .chain(mod_widgets.iter().cloned())
            // K179: the catch-all is retired (each mod's widget is its own entry); offered as unavailable so a list that
            // still holds it (a Nix-managed one) reads by name and says why.
            .chain(std::iter::once(
                Offer::on(kurashi_layout::MODS, "layout.module.mods".into())
                    .unavailable("layout.module.mods.retired"),
            ))
            .collect(),
    );
    // I643: the control centre's tiles by name, with the two it can show and does not by default.
    offers.insert(
        "quick.tiles".to_string(),
        kurashi_schema::v1::QUICK_TILES
            .iter()
            .chain(&["mic", "airplane"])
            .map(|t| Offer::on(t, format!("layout.module.{t}")))
            .collect(),
    );
    // W29: the sidebars' sections, core and the mods' panels.
    offers.insert(
        "sidebar.sections".to_string(),
        SIDEBAR_SECTIONS
            .iter()
            .map(|s| Offer::on(s, format!("config.choice.sidebar_section.{s}")))
            .chain(mod_panels.iter().cloned())
            // Session 30 (I501, "every module hosted by any surface"): a mod's desk card is a section too where the mod
            // has no panel of that name (notes, lyrics); the shell loads the card in the sidebar's card.
            .chain(
                mod_desks
                    .iter()
                    .filter(|d| !mod_panels.iter().any(|p| p.value == d.value))
                    .cloned(),
            )
            .collect(),
    );
    // Both sidebars offer every section (session 20); `sidebar.tabs` stays, the same list, for configs that name it.
    let sections = offers["sidebar.sections"].clone();
    offers.insert("sidebar.tabs".to_string(), sections);
    // W53.0b (K80): the lock faces the package ships, after "follow the style" and "plain".
    offers.insert(
        "lock.faces".to_string(),
        crate::lock::face_offers()
            .into_iter()
            .map(|(v, label)| Offer::on(&v, label))
            .collect(),
    );
    let mut palettes: Vec<Offer> = kurashi_theme::bundled_names()
        .into_iter()
        .map(|name| {
            let o = Offer::on(name, format!("config.choice.palette.{name}"));
            // I452: Kurashi's own, common, inspired; the wallpaper's stays a lead card in front of them.
            match kurashi_theme::bundled_category(name) {
                Some(c) => o.in_group(&c),
                None => o,
            }
        })
        .collect();
    // I453: the user's own palettes (`palettes/*.toml`), by their names in words; a file that does not load is listed,
    // not selectable, with its reason (a value naming it is not in effect).
    palettes.extend(crate::palettes_user::entries().into_iter().map(|e| {
        let o = Offer::on(&e.name, e.label.clone().unwrap_or_else(|| e.name.clone()))
            .in_group("custom");
        match &e.problem {
            Some(p) => o.unavailable(p.key),
            None => o,
        }
    }));
    // K34: the wallpaper's own colours, offered while the wallpaper mod serves its document.
    if hub.snapshot(crate::theme::WALLPAPER_DOC).is_ok() {
        palettes.push(Offer::on(
            crate::theme::WALLPAPER_PALETTE,
            "config.choice.palette.wallpaper".into(),
        ));
    }
    offers.insert("palettes".to_string(), palettes);
    // K53: the styles (after "none": your own settings) and the looks, files bundled and the user's, by category.
    {
        use kurashi_theme::appearance::{Kind, all};
        offers.insert(
            "styles".to_string(),
            std::iter::once(Offer::on("none", "config.choice.style.none".into()))
                .chain(
                    all(Kind::Style)
                        .into_iter()
                        .map(|d| Offer::on(&d.name, d.label).in_group(&d.category)),
                )
                .collect(),
        );
        offers.insert(
            "looks".to_string(),
            all(Kind::Look)
                .into_iter()
                .map(|d| Offer::on(&d.name, d.label).in_group(&d.category))
                .collect(),
        );
    }
    // A pack that only times the style's forms (no `[form]`, not still): calm, lively, expressive, a user's curve pack.
    fn timing_only(p: &kurashi_theme::kurashi_motion::pack::Pack) -> bool {
        use kurashi_theme::kurashi_motion::pack::Base;
        p.forms.is_none() && !matches!(p.base, Some(Base::None | Base::Reduced))
    }
    // K93: the installed families, for the font mix (a family's own name is its label).
    offers.insert(
        "fonts.installed".to_string(),
        crate::font_mix::installed()
            .into_iter()
            .map(|f| Offer::on(&f, f.clone()))
            .collect(),
    );
    // K83: the motion profiles are the motion packs (built in and the user's, `$XDG_CONFIG_HOME/kurashi/motion`); the
    // forms are kurashi-motion's forms meta. A form whose frontend has not landed yet is no option (a value naming one is
    // not in effect); a pack built on such forms is offered disabled, with the reason, until they have.
    {
        use kurashi_theme::kurashi_motion::{forms, pack};
        let packs = pack::Registry::load(&pack::user_dir().into_iter().collect::<Vec<_>>());
        offers.insert(
            "motion.profiles".to_string(),
            packs
                .packs
                .iter()
                .map(|p| {
                    // S21 (the user's three tiers): a pack that names forms (or is still) is a whole profile; one with
                    // only timing is offered as a timing preset too (`motion.timings`) and grouped so in the gallery.
                    let group = if timing_only(p) { "timing" } else { "full" };
                    let o = Offer::on(&p.id, p.label.clone()).in_group(group);
                    if p.available() {
                        o
                    } else {
                        o.unavailable(forms::REASON_UNAVAILABLE)
                    }
                })
                .collect(),
        );
        offers.insert(
            "motion.timings".to_string(),
            std::iter::once(Offer::on("", "config.choice.motion.timing.profile".into()))
                .chain(
                    packs
                        .packs
                        .iter()
                        .filter(|p| timing_only(p))
                        .map(|p| Offer::on(&p.id, p.label.clone())),
                )
                .collect(),
        );
        offers.insert(
            "motion.forms".to_string(),
            std::iter::once(Offer::on("", "config.choice.motion.form.profile".into()))
                .chain(
                    forms::FORMS
                        .iter()
                        .filter(|m| m.available)
                        .map(|m| Offer::on(m.id, format!("config.choice.motion.form.{}", m.id))),
                )
                // W59.7: the packs' valid recipes, by their own label, after the built-in forms (a skipped one is no
                // option; Settings' recipe list says why).
                .chain(
                    kurashi_theme::kurashi_motion::recipe::collect(&packs)
                        .0
                        .into_iter()
                        .filter(|r| r.ok())
                        .map(|r| Offer::on(&r.id, r.label)),
                )
                .collect(),
        );
        // The profiles under which nothing moves but fades or nothing at all (base `none` or `reduced`): every other
        // motion axis is not in effect under them (rows 643; `decorate`). No key offers from it; it is read only there.
        offers.insert(
            "motion.still".to_string(),
            packs
                .packs
                .iter()
                .filter(|p| matches!(p.base, Some(pack::Base::None | pack::Base::Reduced)))
                .map(|p| Offer::on(&p.id, p.label.clone()))
                .collect(),
        );
    }
    // I39: what a binding slot can run — every registered action, by id; unbound ("") first.
    if let Some(reg) = ACTIONS.get() {
        let mut list = reg.list();
        list.sort_by(|a, b| a.id.cmp(&b.id));
        offers.insert(
            "actions".to_string(),
            std::iter::once(Offer::on("", "config.choice.action.none".into()))
                .chain(list.into_iter().map(|m| Offer::on(&m.id, m.label)))
                .collect(),
        );
    }
    // I183: the icon themes installed (an `index.theme` under an `icons/` data dir), after "leave as is".
    offers.insert(
        "icon_themes".to_string(),
        std::iter::once(Offer::on("", "config.choice.icon_theme.keep".into()))
            .chain(icon_themes().into_iter().map(|n| {
                let label = n.clone();
                Offer::on(&n, label)
            }))
            .collect(),
    );
    // K49: the apps the theme can be exported to.
    offers.insert(
        "theme.export".to_string(),
        kurashi_theme::export::TARGETS
            .iter()
            .map(|t| Offer::on(t.name, format!("config.choice.export.{}", t.name)))
            .collect(),
    );
    if let Ok((_, doc)) = hub.snapshot(ISLAND_DOC) {
        // The faces in effect, then the ones the list leaves out (K68, row 450): a removed face can be added back.
        let faces = doc["faces"]
            .as_array()
            .into_iter()
            .flatten()
            .chain(doc["unlisted"].as_array().into_iter().flatten())
            .filter_map(Value::as_str)
            .filter(|f| !TRANSIENT_FACES.contains(f))
            .map(|f| {
                let label = mod_faces
                    .get(f)
                    .cloned()
                    .unwrap_or_else(|| format!("config.face.{f}"));
                Offer::on(f, label)
            })
            .collect();
        offers.insert("island.faces".to_string(), faces);
    }
    offers
}

/// The settings of every mod with a valid manifest (K22). A mod that is off keeps its entries, so
/// its stored values stay valid and are reported inert instead of being dropped.
#[derive(Default)]
struct ModTable {
    mods: Vec<ModSettings>,
}

struct ModSettings {
    id: String,
    /// The manifest's name: an i18n key or plain text. It titles the mod's settings page.
    name: String,
    /// Loaded (K25): the mod has a settings page, on or off.
    loaded: bool,
    /// On: its contributions are live, its settings take effect.
    enabled: bool,
    keys: Vec<KeyMeta>,
    /// The island faces it provides (`island-face:<name>`): labelled with its name (I37).
    faces: Vec<String>,
    /// The panels it provides (`panel:<name>`): sidebar tabs and sections (W29).
    panels: Vec<String>,
    /// Its glances (`widget:<name>`): modules for the edges' zones (K72).
    widgets: Vec<String>,
    /// Its desk cards (`desk:<name>`): the desktop's columns (K48).
    desks: Vec<String>,
}

impl ModTable {
    fn from_registry(reg: &kurashi_mods::Registry) -> Self {
        let mods = reg
            .iter()
            .filter_map(|e| {
                let m = e.manifest.as_ref()?;
                let faces = m
                    .provides
                    .iter()
                    .filter_map(|p| match p {
                        Provide::IslandFace(f) => Some(f.clone()),
                        _ => None,
                    })
                    .collect();
                let panels = m
                    .provides
                    .iter()
                    .filter_map(|p| match p {
                        Provide::Panel(name) => Some(name.clone()),
                        _ => None,
                    })
                    .collect();
                let widgets = m
                    .provides
                    .iter()
                    .filter_map(|p| match p {
                        Provide::Widget(name) => Some(name.clone()),
                        _ => None,
                    })
                    .collect();
                let desks = m
                    .provides
                    .iter()
                    .filter_map(|p| match p {
                        Provide::Desk(name) => Some(name.clone()),
                        _ => None,
                    })
                    .collect();
                Some(ModSettings {
                    id: m.id.clone(),
                    name: m.name.clone(),
                    loaded: matches!(e.state, ModState::Disabled | ModState::Enabled),
                    enabled: e.state == ModState::Enabled,
                    keys: m.settings.iter().map(|s| setting_meta(m, s)).collect(),
                    faces,
                    panels,
                    widgets,
                    desks,
                })
            })
            .collect();
        Self { mods }
    }

    /// I215: each mod's name as its manifest gives it, with the key of its own translated name (`mods.<id>.name`): an
    /// offer is labelled by that key where the session's strings have it, so a mod's face, panel, widget and desk card
    /// read in the session's language, as its page in Settings' sidebar does.
    fn name_keys(&self) -> Vec<(String, String)> {
        self.mods
            .iter()
            .map(|m| (m.name.clone(), format!("mods.{}.name", m.id)))
            .collect()
    }

    /// Face id → the name of the mod that provides it (the label of its island offer).
    fn face_names(&self) -> BTreeMap<String, String> {
        self.mods
            .iter()
            .flat_map(|m| m.faces.iter().map(move |f| (f.clone(), m.name.clone())))
            .collect()
    }

    /// Every loaded mod's panel as a sidebar offer `mod:<id>:<panel>`, labelled with the mod's name (W29). A mod that is
    /// off offers its panels disabled, with the reason, so a value naming one is inert and Settings says why.
    fn panel_offers(&self) -> Vec<Offer> {
        self.mods
            .iter()
            .filter(|m| m.loaded)
            .flat_map(|m| {
                m.panels.iter().map(move |p| Offer {
                    value: format!("mod:{}:{p}", m.id),
                    label: m.name.clone(),
                    enabled: m.enabled,
                    reason: (!m.enabled).then(|| REASON_MOD_DISABLED.to_string()),
                    group: None,
                })
            })
            .collect()
    }

    /// Every loaded mod's desk card as `mod:<id>:<name>` (K48), labelled with the mod's name; disabled with the reason
    /// while the mod is off, like its panels.
    fn desk_offers(&self) -> Vec<Offer> {
        self.mods
            .iter()
            .filter(|m| m.loaded)
            .flat_map(|m| {
                m.desks.iter().map(move |d| Offer {
                    value: format!("mod:{}:{d}", m.id),
                    label: m.name.clone(),
                    enabled: m.enabled,
                    reason: (!m.enabled).then(|| REASON_MOD_DISABLED.to_string()),
                    group: None,
                })
            })
            .collect()
    }

    /// Every loaded mod's glance as a module offer `mod:<id>:<name>` (K72), labelled with the mod's name; disabled with
    /// the reason while the mod is off, like its panels.
    fn widget_offers(&self) -> Vec<Offer> {
        self.mods
            .iter()
            .filter(|m| m.loaded)
            .flat_map(|m| {
                m.widgets.iter().map(move |w| Offer {
                    value: format!("mod:{}:{w}", m.id),
                    label: m.name.clone(),
                    enabled: m.enabled,
                    reason: (!m.enabled).then(|| REASON_MOD_DISABLED.to_string()),
                    group: None,
                })
            })
            .collect()
    }

    /// The mod that owns `key`, and the key's metadata.
    fn find(&self, key: &str) -> Option<(&ModSettings, &KeyMeta)> {
        self.mods
            .iter()
            .find_map(|m| m.keys.iter().find(|k| k.key == key).map(|k| (m, k)))
    }

    fn keys(&self) -> impl Iterator<Item = String> + '_ {
        self.mods
            .iter()
            .flat_map(|m| m.keys.iter().map(|k| k.key.clone()))
    }

    fn is_disabled(&self, key: &str) -> bool {
        self.find(key).is_some_and(|(m, _)| !m.enabled)
    }
}

/// Whether the offers of a `choices_from` source take `value`, a string or a list of strings.
/// `None` while the source is not known (nothing to judge).
/// K83 (CONTRACT-CHANGE 643, 644): why a `theme.motion.*` row is not in effect, beyond its `requires`. Under the
/// `reduced` profile (reduce motion) or a profile that does not move (`motion.still`: base none, e.g. win95's) no other
/// motion axis applies — the resolver ignores them; a surface's own form that the forms meta does not let serve that
/// surface is skipped by the resolver (it falls back along the chain).
fn motion_inert(
    key: &str,
    value: &Value,
    value_of: &dyn Fn(&str) -> Option<Value>,
    offers: &BTreeMap<String, Vec<Offer>>,
) -> Option<&'static str> {
    const PROFILE: &str = "theme.motion.profile";
    let rest = key.strip_prefix("theme.motion.")?;
    if key == PROFILE {
        return None;
    }
    let profile = value_of(PROFILE)?;
    if profile.as_str() == Some("reduced") {
        return Some(REASON_MOTION_REDUCED);
    }
    if offered(offers, "motion.still", &profile) == Some(true) {
        return Some(REASON_MOTION_STILL);
    }
    // `form.<surface>.open|close` naming a form that cannot serve the surface.
    let surface = rest
        .strip_prefix("form.")
        .and_then(|r| r.strip_suffix(".open").or_else(|| r.strip_suffix(".close")))?;
    let id = value.as_str().filter(|s| !s.is_empty())?;
    let meta = kurashi_theme::kurashi_motion::forms::form(id)?;
    (kurashi_theme::kurashi_motion::forms::SURFACES.contains(&surface) && !meta.serves(surface))
        .then_some(REASON_MOTION_SURFACE)
}

fn offered(offers: &BTreeMap<String, Vec<Offer>>, source: &str, value: &Value) -> Option<bool> {
    let options = offers.get(source)?;
    let ok = |v: &Value| {
        v.as_str()
            .is_some_and(|s| options.iter().any(|o| o.enabled && o.value == s))
    };
    Some(match value {
        Value::Array(items) => items.iter().all(ok),
        v => ok(v),
    })
}

/// One manifest setting as the schema sees it. Same types, bounds and choices as the manifest, so
/// the schema's one validator (`validate_value`) rejects what the manifest rejects (K22).
fn setting_meta(m: &Manifest, s: &Setting) -> KeyMeta {
    let key = m.config_key(&s.key);
    let ty = match s.ty {
        SettingType::Bool => Ty::Bool,
        SettingType::Int => Ty::Int,
        SettingType::Float => Ty::Float,
        SettingType::String => Ty::String,
        SettingType::Enum => Ty::Choice,
        SettingType::Color => Ty::Color,
        // A `list` is a string list with fixed choices (I26): the schema's validator and `pick_list`.
        SettingType::List => Ty::StringList,
        // A list of tables with declared fields (K38): the schema's validator and the records editor.
        SettingType::Records => Ty::Records,
    };
    let default = json!(s.default);
    let mut meta = KeyMeta::new(key.clone(), ty, default);
    // Labels are i18n keys like core keys; without one the derived key names the setting.
    meta.label = s.label.clone().unwrap_or_else(|| key.clone());
    meta.help = s.help.clone();
    meta.page = format!("mods.{}", m.id);
    meta.section = s.section.clone().unwrap_or_else(|| "general".into());
    // K189: what it waits for is a coupling as a core key's: inert with its reason, folded into that setting's row.
    meta.couplings = s
        .requires
        .iter()
        .map(|r| Coupling::Requires {
            key: m.config_key(&r.key),
            op: if r.equal { CmpOp::Eq } else { CmpOp::Ne },
            value: json!(r.value),
        })
        .collect();
    // K166: a mod's tuning knobs sit behind Advanced, as the core's do.
    meta.flags.advanced = s.advanced;
    meta.constraints.unit = s.unit.clone();
    if let Some((lo, hi)) = s.range {
        meta.constraints.min = Some(bound(s.ty, lo));
        meta.constraints.max = Some(bound(s.ty, hi));
    }
    meta.constraints.choices = s
        .choices
        .iter()
        .map(|c| Choice {
            value: c.clone(),
            label: format!("{key}.{c}"),
            text: String::new(),
        })
        .collect();
    // I9: the options come from the source at publish time, not from the manifest.
    meta.constraints.choices_from = s.choices_from.clone();
    // K38: a records setting's fields, checked by the schema like the manifest checked its default.
    meta.constraints.record = m.record_spec(&s.key).cloned();
    meta
}

/// A range bound in the setting's own type: whole numbers for an int setting, so the page shows
/// `1`, not `1.0`.
fn bound(ty: SettingType, x: f64) -> Value {
    if ty == SettingType::Int && x.fract() == 0.0 {
        json!(x as i64)
    } else {
        json!(x)
    }
}

/// `schema.settings`: the core pages, then one page per loaded mod (K25), with or without
/// settings. The page id is `mods.<id>`, its title the mod's name (the frontend shows "Mods ›
/// name"), and `mod` names the mod so the sidebar can find its state. Rows whose `choices_from`
/// names a source carry that source's options (I9).
fn settings_document(
    core: &Registry,
    mods: &ModTable,
    offers: &BTreeMap<String, Vec<Offer>>,
) -> Value {
    let mut doc = kurashi_schema::settings_meta(core);
    let pages = doc["pages"]
        .as_array_mut()
        .expect("settings_meta lists its pages");
    for m in mods.mods.iter().filter(|m| m.loaded) {
        let mut page = json!({"id": format!("mods.{}", m.id), "label": m.name, "sections": []});
        if !m.keys.is_empty() {
            match Registry::from_keys(core.version(), m.keys.clone()) {
                Ok(reg) => {
                    page["sections"] =
                        kurashi_schema::settings_meta(&reg)["pages"][0]["sections"].take();
                    // K189: a mod's card carries its own name (`section`); General is the shell's word.
                    for s in page["sections"].as_array_mut().into_iter().flatten() {
                        if s["id"] != "general" {
                            s["label"] = s["id"].clone();
                        }
                    }
                }
                Err(errs) => tracing::warn!(mod_id = %m.id, ?errs, "mod settings left out"),
            }
        }
        page["mod"] = json!(m.id);
        pages.push(page);
    }
    for page in pages.iter_mut() {
        for section in page["sections"].as_array_mut().into_iter().flatten() {
            for row in section["rows"].as_array_mut().into_iter().flatten() {
                let Some(source) = row["choices_from"].as_str().map(String::from) else {
                    continue;
                };
                let options = offers
                    .get(&source)
                    .map_or_else(Vec::new, |o| o.iter().map(Offer::json).collect());
                row["choices"] = Value::Array(options);
            }
        }
    }
    doc
}

/// `mods.<id>.<key>` (K22): a mod's setting. `mods.loaded` and `mods.enabled` are the lists, which
/// are always known and so keep their diagnostics.
fn is_mod_key(key: &str) -> bool {
    key.strip_prefix("mods.")
        .is_some_and(|rest| rest.contains('.'))
}

type Listener = Box<dyn Fn(&ConfigStore) + Send + Sync>;

/// K55: the light/dark key, and the state file holding the user's mode from before a style took it over.
const SCHEME_KEY: &str = "theme.colors.scheme";
const SCHEME_BEFORE_FILE: &str = "scheme-before";
/// K59: the user's material before a look or style took it over (JSON: key → value).
const TEXTURE_BEFORE_FILE: &str = "texture-before.json";

pub struct ConfigStore {
    cfg: Mutex<Config<SchemaAdapter>>,
    hub: Arc<Hub>,
    registry: &'static Registry,
    /// `forced:accessibility` entries currently applied (only rewritten when they change).
    a11y_forced: Mutex<Vec<(String, Value, String)>>,
    /// Effective value of each `restart` key when the daemon started: what its service runs with.
    started: OnceLock<HashMap<String, Value>>,
    listeners: Mutex<Vec<Listener>>,
    /// Options of the mods' choice sources (K28 (3)), by source name. A source a manifest declares
    /// is known here even while its mod is off (no options): its values are then inert, not unjudged.
    mod_sources: Mutex<BTreeMap<String, Vec<Offer>>>,
    /// W92: the places the enabled mods offer (`location:<name>`), keyed `<mod>:<name>`.
    place_feeds: Mutex<BTreeMap<String, kurashi_mod_api::Location>>,
    /// The place in effect (`svc.location`): its followers hear a change of the setting or of a mod's offer.
    place: tokio::sync::watch::Sender<Option<crate::location::Place>>,
    /// The (style, look) whose recipes are the `theme:` layer now (K42, K53).
    appearance: Mutex<(String, String)>,
    /// K167: the enabled mods' state a saved profile carries (`profile:<name>`), keyed `<mod>:<name>`.
    keepers: Mutex<BTreeMap<String, Keeper>>,
    /// K167: a loaded profile's state for a mod that was not on: handed over at the enable the load brought.
    pending_state: Mutex<BTreeMap<String, Value>>,
}

/// K167: a mod's way to give its state to a saved profile and to take it back.
#[derive(Clone)]
struct Keeper {
    capture: kurashi_mod_api::CaptureFn,
    restore: kurashi_mod_api::RestoreFn,
}

/// What a committed transaction answers on the wire.
pub struct Committed {
    pub rev: u64,
    pub undo: String,
}

fn op_error(e: kurashi_config::OpError, schema: &SchemaAdapter, ops: &[Op]) -> OpError {
    use kurashi_config::OpError as E;
    let msg = e.to_string();
    match e {
        E::UnknownKey { key, .. } => OpError {
            key: Some(key),
            output: None,
            code: "config.diag.unknown_key".into(),
            msg,
        },
        E::NotPerOutput { key, output, .. } => OpError {
            key: Some(key),
            output: Some(output),
            code: "config.diag.not_per_output".into(),
            msg,
        },
        // `message` is already the schema's i18n key (SchemaAdapter::validate). A records value names
        // the field it is wrong at (K38), so the Settings editor can show the error there.
        E::Invalid {
            index,
            key,
            message,
        } => {
            let named = match ops.get(index) {
                Some(Op::Set { value, .. }) => schema.record_path(&key, value),
                _ => None,
            };
            OpError {
                key: Some(named.unwrap_or(key)),
                output: None,
                code: message,
                msg,
            }
        }
        E::Persist { message } => OpError {
            key: None,
            output: None,
            code: "config.error.user_file_unreadable".into(),
            msg: message,
        },
    }
}

fn refused(code: &str, msg: impl Into<String>) -> Vec<OpError> {
    vec![OpError {
        key: None,
        output: None,
        code: code.into(),
        msg: msg.into(),
    }]
}

/// The ops as kurashi-config applies them: a records value in its normalised form (K38), so what is
/// checked and stored is what the schema describes.
fn prepared(schema: &SchemaAdapter, ops: &[ApplyOp]) -> Vec<Op> {
    to_ops(ops)
        .into_iter()
        .map(|op| match op {
            Op::Set { key, output, value } => {
                let value = schema.normalised(&key, &value).unwrap_or(value);
                Op::Set { key, output, value }
            }
            other => other,
        })
        .collect()
}

fn to_ops(ops: &[ApplyOp]) -> Vec<Op> {
    ops.iter()
        .map(|o| match o {
            ApplyOp::Set { set, value, output } => Op::Set {
                key: set.clone(),
                output: output.clone(),
                value: value.clone(),
            },
            ApplyOp::Reset { reset, output } => Op::Reset {
                key: reset.clone(),
                output: output.clone(),
            },
        })
        .collect()
}

fn diff_entries(d: &kurashi_config::Diff) -> Vec<DiffEntry> {
    d.entries
        .iter()
        .map(|e| DiffEntry {
            key: e.key.clone(),
            output: e.output.clone(),
            before: e.before.clone(),
            after: e.after.clone(),
            same_value: matches!((&e.before, &e.after), (Some(b), Some(a)) if b.value == a.value),
        })
        .collect()
}

/// `profile.list`'s answer and the `config` document's `profiles` (K27): one list, one order.
fn profile_entries(cfg: &Config<SchemaAdapter>) -> Vec<Value> {
    cfg.list_profiles()
        .into_iter()
        .map(|(name, _, bundled)| {
            let mut e = json!({"name": name, "bundled": bundled});
            // W53.0b (K80): a style's layout preset, `<style>-desk`, which Settings offers with that style.
            if let Some(style) = name.strip_suffix("-desk")
                && kurashi_theme::appearance::find(kurashi_theme::appearance::Kind::Style, style)
                    .is_some()
            {
                e["preset_of"] = json!(style);
            }
            e
        })
        .collect()
}

/// A profile request without a usable name is refused as an invalid name.
const PROFILE_INVALID_NAME: &str = "config.error.profile_invalid_name";
/// A profile file path that is missing or not absolute: the daemon does not resolve it against its
/// own working directory.
const PROFILE_PATH: &str = "config.error.profile_path";
/// Arguments of an action missing or of the wrong type (catalogue: session domain).
const ARGS_INVALID: &str = "error.args.invalid";
/// `settings.open` of a key no layer knows (catalogue: schema domain, with `{key}`).
const UNKNOWN_KEY: &str = "error.config.unknown_key";
/// `settings.open` without a Settings directory (`shell.qml` missing) or without `qs` on the PATH.
const SETTINGS_NOT_INSTALLED: &str = "error.settings.not_installed";
const SETTINGS_NO_RUNTIME: &str = "error.settings.no_runtime";
/// `settings.open` while the process already started does not answer yet (B130).
const SETTINGS_STARTING: &str = "error.settings.starting";
/// `settings.open {page}` naming no page of the published `schema.settings` (I40, K65).
const SETTINGS_UNKNOWN_PAGE: &str = "error.settings.unknown_page";

/// The profile review as the actions answer it: the effective changes, the entries a forced layer
/// holds back (`not_applied`, PROTOCOL §6), and how many of your changes a load keeps (B13,
/// `kept_user`).
fn review_json(r: &ProfileReview) -> Value {
    json!({
        "diff": diff_entries(&r.diff),
        "not_applied": r.not_applied,
        "kept_user": r.kept_user,
        "kind": r.kind.as_str(),
    })
}

/// A profile file path argument: absolute, or refused.
fn absolute_path(v: &Value) -> Result<PathBuf, ActionError> {
    let path = PathBuf::from(v.get("path").and_then(Value::as_str).unwrap_or_default());
    if path.is_absolute() {
        Ok(path)
    } else {
        Err(ActionError::Invalid(PROFILE_PATH.into()))
    }
}

/// `apply` of `profile.import`: absent means review only; anything but a boolean is refused.
fn apply_flag(v: &Value) -> Result<bool, ActionError> {
    match v.get("apply") {
        None => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(ActionError::Invalid(ARGS_INVALID.into())),
    }
}

/// A refused profile action as its i18n key (K27, B5). The engine's text is English detail and
/// never goes on the wire: the key says what is wrong, the catalog says what to do about it.
/// `profile.import` of a file named like a saved profile (row 101).
const PROFILE_NAME_TAKEN: &str = "config.error.profile_name_taken";

fn profile_refusal(e: ConfigError) -> ActionError {
    let key = match &e {
        ConfigError::ProfileNotFound(_) => "config.error.profile_not_found",
        ConfigError::InvalidProfileName(_) => PROFILE_INVALID_NAME,
        // A syntax error is for the user to fix; any other read failure is the file itself.
        ConfigError::Unreadable(diags)
            if diags
                .iter()
                .any(|d| matches!(d.reason, DiagnosticReason::Parse { .. })) =>
        {
            "config.error.profile_parse"
        }
        ConfigError::Unreadable(_) => "config.error.profile_unreadable",
        ConfigError::Io { .. } => "config.error.profile_write",
        // The engine refuses with a catalog key when config.toml itself cannot be used.
        ConfigError::Refused(key) if key == "config.error.user_file_unreadable" => {
            "config.error.user_file_unreadable"
        }
        ConfigError::Refused(_) => "config.error.profile_write",
    };
    ActionError::Invalid(key.into())
}

impl ConfigStore {
    pub fn open(
        hub: Arc<Hub>,
        registry: &'static Registry,
        paths: Paths,
        mut opts: Options,
    ) -> Arc<Self> {
        // The schema's own migrations always apply, whoever opens the store (tests, tools).
        if opts.migrations.is_empty() {
            opts.migrations = migrations();
        }
        // No mods yet: their face labels follow with `sync_mods`.
        let offers = offers_now(&hub, &BTreeMap::new(), &[], &[], &[]);
        let schema = SchemaAdapter {
            core: registry,
            lists: list_keys(registry.version()),
            mods: ModTable::default(),
            offers: offers.clone(),
        };
        let cfg = Config::open(schema, paths, opts);
        // Mod keys are unknown until the mods registry is discovered (`sync_mods`); their
        // diagnostics wait for that instead of warning on every start.
        for d in cfg.diagnostics().iter().filter(|d| !is_mod_key(&d.key)) {
            tracing::warn!(file = %d.file.display(), key = %d.key, reason = d.reason.i18n_key(), "config diagnostic");
        }
        hub.register(
            SETTINGS_DOC,
            settings_document(registry, &ModTable::default(), &offers),
            None,
        );
        let store = Arc::new(ConfigStore {
            cfg: Mutex::new(cfg),
            hub: hub.clone(),
            registry,
            a11y_forced: Mutex::new(Vec::new()),
            started: OnceLock::new(),
            listeners: Mutex::new(Vec::new()),
            mod_sources: Mutex::new(BTreeMap::new()),
            place_feeds: Mutex::new(BTreeMap::new()),
            place: tokio::sync::watch::channel(None).0,
            appearance: Mutex::new((String::new(), String::new())),
            keepers: Mutex::new(BTreeMap::new()),
            pending_state: Mutex::new(BTreeMap::new()),
        });
        store.apply_couplings();
        store.apply_appearance();
        store.remember_started();
        hub.register(DOC, store.document(), None);
        // K71: where the edge surfaces stand follows the values (and the theme, mods and outputs) from here.
        crate::wiring::layout_doc(&hub, &store);
        store
    }

    /// The hub the store publishes to.
    pub fn hub(&self) -> &Arc<Hub> {
        &self.hub
    }

    /// Records the `restart` keys' effective values once, after the couplings forced what they
    /// force: a later difference is pending until the next start (K21). Restart keys are global;
    /// a per-output one would need per-output starts (the honesty test asserts there is none).
    fn remember_started(&self) {
        let cfg = self.cfg.lock().expect("config lock");
        let started = self
            .registry
            .iter()
            .filter(|m| m.flags.restart)
            .filter_map(|m| cfg.resolve(&m.key, None).map(|p| (m.key.clone(), p.value)))
            .collect();
        self.started
            .set(started)
            .expect("restart values are taken once, at open");
    }

    /// Run `f` after every effective change (theme recompute, island config, …).
    pub fn on_change(&self, f: impl Fn(&ConfigStore) + Send + Sync + 'static) {
        self.listeners.lock().expect("listeners").push(Box::new(f));
    }

    /// Schema couplings the daemon evaluates (ARCHITECTURE §3): `overridden_by` modes — the a11y modes and the
    /// Lightweight mode (W108) — become forced entries with `forced_by` = the mode key, each family in its own layer
    /// ([`mode_layer`]: `forced:accessibility`, `forced:lightweight`), so the UI shows why a control is inert instead of
    /// silently ignoring it (Shōjiki).
    fn apply_couplings(&self) {
        let mut cfg = self.cfg.lock().expect("config lock");
        let mut want: Vec<(String, Value, String)> = Vec::new();
        for key in self.registry.keys() {
            let Some(meta) = self.registry.get(key) else {
                continue;
            };
            for c in &meta.couplings {
                if let Coupling::OverriddenBy {
                    key: mode,
                    forces: Some(v),
                    except,
                } = c
                    && cfg
                        .resolve(mode, None)
                        .is_some_and(|p| p.value == Value::Bool(true))
                    // K80: a value the mode leaves alone (high contrast keeps a bevel) — read beneath the old force.
                    && !(!except.is_empty()
                        && cfg
                            .resolve_beneath(mode_layer(mode), key, None)
                            .is_some_and(|p| except.contains(&p.value)))
                {
                    want.push((key.to_string(), v.clone(), mode.clone()));
                    break; // first active mode wins (declaration order)
                }
            }
        }
        let mut have = self.a11y_forced.lock().expect("a11y lock");
        if *have == want {
            return;
        }
        for layer in MODE_LAYERS {
            cfg.clear_forced(layer, None);
        }
        for (key, value, mode) in &want {
            let forced = kurashi_config::Forced {
                value: value.clone(),
                forced_by: Some(mode.clone()),
                reason: Some("settings.inert.overridden_by".into()),
            };
            if let Err(e) = cfg.set_forced(mode_layer(mode), (key.clone(), None), forced) {
                tracing::warn!(%key, error = %e, "cannot force a mode's coupling");
            }
        }
        *have = want;
    }

    /// W108 (I608): the Lightweight mode's automatic hold — `lightweight.on` forced on (`Some(reason)`, layer
    /// `forced:power`, `forced_by` = `lightweight.auto`) or released (`None`), then everything republished; the mode's own
    /// couplings follow in the same pass. A no-op when nothing changes.
    pub fn hold_lightweight(&self, reason: Option<&str>) {
        {
            let mut cfg = self.cfg.lock().expect("config lock");
            let slot = (LIGHTWEIGHT_KEY.to_string(), None);
            let now = cfg
                .resolve(LIGHTWEIGHT_KEY, None)
                .filter(|p| p.source == Source::Forced(POWER_LAYER.into()))
                .and_then(|p| p.reason);
            if now.as_deref() == reason {
                return;
            }
            match reason {
                Some(r) => {
                    let forced = kurashi_config::Forced {
                        value: Value::Bool(true),
                        forced_by: Some(LIGHTWEIGHT_AUTO_KEY.into()),
                        reason: Some(r.into()),
                    };
                    if let Err(e) = cfg.set_forced(POWER_LAYER, slot, forced) {
                        tracing::warn!(error = %e, "cannot hold the lightweight mode");
                        return;
                    }
                }
                None => {
                    cfg.clear_forced(POWER_LAYER, Some(&slot));
                }
            }
        }
        self.publish();
    }

    /// The style's and the look's recipes become the `theme:` layer (K42, K53), rewritten only when either changes. It
    /// sits under the profile's and the user's own values, so a pinned palette still wins, and each recommended value
    /// names its pack (`style:<name>`, `look:<name>`).
    fn apply_appearance(&self) {
        use kurashi_theme::appearance::{Kind, find, layer};
        let mut cfg = self.cfg.lock().expect("config lock");
        let text = |cfg: &Config<SchemaAdapter>, key: &str| {
            cfg.resolve(key, None)
                .map(|p| (p.value.as_str().unwrap_or_default().to_owned(), p.source))
        };
        let style_name = text(&cfg, "theme.style")
            .map(|(v, _)| v)
            .unwrap_or_default();
        let style = find(Kind::Style, &style_name);
        // The look in effect: one set outside the theme layer (by the user, a profile, Nix) wins; else the style's;
        // else the schema's default. The theme layer's own `theme.look` is what this recomputes, so it is not asked.
        let look_name = match text(&cfg, "theme.look") {
            Some((v, src)) if !matches!(src, Source::Theme(_) | Source::Default) => v,
            _ => style.as_ref().map(|s| s.look.clone()).unwrap_or_else(|| {
                cfg.schema()
                    .default("theme.look")
                    .and_then(|v| v.as_str().map(String::from))
                    .unwrap_or_default()
            }),
        };
        let want = (style_name, look_name);
        let mut have = self.appearance.lock().expect("appearance lock");
        if *have == want {
            return;
        }
        let look = find(Kind::Look, &want.1);
        let entries = layer(style.as_ref(), look.as_ref())
            .into_iter()
            .map(|(k, v, src)| ((k, None), (src, v)))
            .collect();
        let diff = cfg.set_theme_layer(entries);
        for d in &diff.diagnostics {
            tracing::warn!(key = %d.key, reason = d.reason.i18n_key(), "appearance recipe entry refused");
        }
        *have = want;
    }

    /// K55: the light/dark mode the user had chosen before a style took it over, while the style's still holds (the
    /// user has not picked one since). Settings offers "Back to …" with it.
    pub fn scheme_before(&self) -> Option<String> {
        let cfg = self.cfg.lock().expect("config lock");
        if cfg
            .resolve(SCHEME_KEY, None)
            .is_some_and(|p| p.source == Source::User)
        {
            return None;
        }
        let mode = std::fs::read_to_string(cfg.paths().state_dir.join(SCHEME_BEFORE_FILE)).ok()?;
        let mode = mode.trim();
        ["auto", "wallpaper", "dark", "light"]
            .contains(&mode)
            .then(|| mode.to_owned())
    }

    /// K59: the material the user had chosen before a look or style took it over (its keys and values), while the
    /// pack's still holds (the user has not picked a material since). Settings offers "Back to …" with it.
    pub fn texture_before(&self) -> Option<serde_json::Map<String, Value>> {
        let cfg = self.cfg.lock().expect("config lock");
        if cfg
            .resolve("theme.texture.kind", None)
            .is_some_and(|p| p.source == Source::User)
        {
            return None;
        }
        let text = std::fs::read_to_string(cfg.paths().state_dir.join(TEXTURE_BEFORE_FILE)).ok()?;
        let map: serde_json::Map<String, Value> = serde_json::from_str(&text).ok()?;
        map.keys()
            .all(|k| kurashi_theme::appearance::TEXTURE_KEYS.contains(&k.as_str()))
            .then_some(map)
            .filter(|m| m.contains_key("theme.texture.kind"))
    }

    /// K53: the appearance keys that differ from the style — set by the user or a profile — for Settings' "changed
    /// from the style" line and its reset.
    pub fn appearance_overrides(&self) -> Vec<String> {
        let cfg = self.cfg.lock().expect("config lock");
        kurashi_theme::appearance::STYLE_KEYS
            .iter()
            .filter(|k| {
                cfg.resolve(k, None)
                    .is_some_and(|p| matches!(p.source, Source::User | Source::Profile(_)))
            })
            .map(|k| (*k).to_owned())
            .collect()
    }

    /// K53: applies a style (`theme.style.apply`) or a look (`theme.look.apply`) as one undoable change: every
    /// appearance key of its kind the user set is reset, and every one a loaded profile set is released from the
    /// profile layer (K81: a profile saved with a `[theme]` held the look, so no style could show), then the choice is
    /// set — so the pack is recreated exactly. The profile file itself is not touched.
    fn apply_pack(
        &self,
        kind: kurashi_theme::appearance::Kind,
        name: &str,
    ) -> Result<Committed, Vec<OpError>> {
        use kurashi_theme::appearance::{Kind, LOOK_KEYS, STYLE_KEYS};
        let (keys, key) = match kind {
            Kind::Style => (STYLE_KEYS, "theme.style"),
            Kind::Look => (LOOK_KEYS, "theme.look"),
        };
        let (user, held): (Vec<&str>, Vec<&str>) = {
            let cfg = self.cfg.lock().expect("config lock");
            // K55: a style makes light or dark follow it; the user's own mode is kept to come back to. A second style
            // keeps the first remembered mode (the user's, not the style's).
            if kind == Kind::Style
                && let Some(p) = cfg.resolve(SCHEME_KEY, None)
                && p.source == Source::User
                && let Some(mode) = p.value.as_str()
            {
                let file = cfg.paths().state_dir.join(SCHEME_BEFORE_FILE);
                let _ = std::fs::create_dir_all(&cfg.paths().state_dir);
                if let Err(e) = std::fs::write(&file, mode) {
                    tracing::warn!(file = %file.display(), error = %e, "cannot keep the scheme before the style");
                }
            }
            // K59: the same for the material, for a look as for a style — the user's own keys, as they were.
            if cfg
                .resolve("theme.texture.kind", None)
                .is_some_and(|p| p.source == Source::User)
            {
                let mine: serde_json::Map<String, Value> = kurashi_theme::appearance::TEXTURE_KEYS
                    .iter()
                    .filter_map(|k| {
                        cfg.resolve(k, None)
                            .filter(|p| p.source == Source::User)
                            .map(|p| ((*k).to_owned(), p.value))
                    })
                    .collect();
                let file = cfg.paths().state_dir.join(TEXTURE_BEFORE_FILE);
                let _ = std::fs::create_dir_all(&cfg.paths().state_dir);
                if let Err(e) = std::fs::write(&file, Value::Object(mine).to_string()) {
                    tracing::warn!(file = %file.display(), error = %e, "cannot keep the material before the pack");
                }
            }
            let user = keys
                .iter()
                .copied()
                .filter(|k| {
                    *k != key
                        && cfg
                            .resolve(k, None)
                            .is_some_and(|p| p.source == Source::User)
                })
                .collect();
            let held = std::iter::once(key)
                .chain(keys.iter().copied())
                .filter(|k| cfg.profile_holds(k))
                .collect();
            (user, held)
        };
        let mut ops: Vec<ApplyOp> = user
            .into_iter()
            .map(|k| ApplyOp::Reset {
                reset: k.into(),
                output: None,
            })
            .collect();
        ops.push(ApplyOp::Set {
            set: key.into(),
            value: json!(name),
            output: None,
        });
        let release = held
            .into_iter()
            .map(|k| Op::Release { key: k.into() })
            .collect();
        self.apply_with(&ops, release)
    }

    /// `{"values":{key: Provenanced}, "outputs":{name:{key: Provenanced}}, "history":{can_undo,
    /// can_redo}, "profiles":[{name, bundled}]}` — rebuilt whole and diffed by the hub, so patches
    /// carry exactly what changed (K17). An output with values of its own lists every per-output
    /// key, so a key inert on that output alone says so without an override of its own: the view
    /// falls back to the global entry, and must not have to evaluate `requires` itself (K21).
    /// `history` and `profiles` are the daemon's own state, pushed so no client keeps a copy (K27).
    pub fn document(&self) -> Value {
        let cfg = self.cfg.lock().expect("config lock");
        let keys = cfg.schema().keys();
        let mut values = Map::new();
        for key in &keys {
            if let Some(p) = cfg.resolve(key, None) {
                values.insert(key.clone(), json!(self.decorate(&cfg, key, None, p)));
            }
        }
        let explicit: Vec<(&String, BTreeSet<String>)> =
            keys.iter().map(|k| (k, cfg.outputs_for(k))).collect();
        let named: BTreeSet<String> = explicit
            .iter()
            .flat_map(|(_, outs)| outs.iter().cloned())
            .collect();
        let mut outputs: Map<String, Value> = Map::new();
        for out in &named {
            let mut scope = Map::new();
            for (key, own) in &explicit {
                if !(own.contains(out) || cfg.schema().per_output(key)) {
                    continue;
                }
                let scoped = Some(out.as_str());
                if let Some(p) = cfg.resolve(key, scoped) {
                    scope.insert(key.to_string(), json!(self.decorate(&cfg, key, scoped, p)));
                }
            }
            outputs.insert(out.clone(), Value::Object(scope));
        }
        json!({
            "values": values,
            "outputs": outputs,
            "history": {"can_undo": cfg.can_undo(), "can_redo": cfg.can_redo(), "rev": cfg.rev()},
            "profiles": profile_entries(&cfg),
        })
    }

    /// K21: the provenance `cfg.get`, `cfg.explain` and the `config` document all report, so they
    /// agree. A reason a forced layer already gave stays: the value was replaced, which is the
    /// stronger statement, and the honesty test pins that reason. Otherwise a `requires` coupling
    /// that does not hold makes the key inert, `inert_by` naming the key it waits on (read in the
    /// same output scope). Failing that, a restart key running another value than at start is
    /// pending. The value and source never change.
    fn decorate(
        &self,
        cfg: &Config<SchemaAdapter>,
        key: &str,
        output: Option<&str>,
        mut p: Provenanced,
    ) -> Provenanced {
        // K38: a records value is read with every declared field present, whichever layer it came
        // from (a Nix or hand-written row may leave the optional fields out).
        if let Some(v) = cfg.schema().normalised(key, &p.value) {
            p.value = v;
        }
        if p.reason.is_some() {
            return p;
        }
        // K22: a mod that is off keeps its settings. They are configured, not in effect.
        if cfg.schema().mods.is_disabled(key) {
            p.reason = Some(REASON_MOD_DISABLED.into());
            return p;
        }
        let value_of = |k: &str| cfg.resolve(k, output).map(|q| q.value);
        // A mod's setting is not in the core registry: its metadata is the mod table's (K22).
        let meta = self
            .registry
            .get(key)
            .or_else(|| cfg.schema().mods.find(key).map(|(_, m)| m));
        let requires = meta.and_then(|m| {
            m.couplings.iter().find_map(|c| match c {
                Coupling::Requires { key: by, .. } if c.blocks(&value_of, &|_: &str| true) => {
                    Some((c.reason_key(), by.clone()))
                }
                _ => None,
            })
        });
        let choice_gone = meta
            .and_then(|m| m.constraints.choices_from.as_deref())
            .and_then(|source| offered(&cfg.schema().offers, source, &p.value))
            == Some(false);
        if let Some((reason, by)) = requires {
            p.reason = Some(reason.into());
            p.inert_by = Some(by);
        } else if choice_gone {
            // I9: never rejected, just not in effect while the source does not offer it.
            p.reason = Some(REASON_CHOICE_UNAVAILABLE.into());
        } else if let Some(reason) = motion_inert(key, &p.value, &value_of, &cfg.schema().offers) {
            // (No `inert_by`: K21 keeps it for `requires`; the reason's own text names reduce motion or the profile.)
            p.reason = Some(reason.into());
        } else if self
            .started
            .get()
            .and_then(|s| s.get(key))
            .is_some_and(|start| *start != p.value)
        {
            p.reason = Some(REASON_PENDING_RESTART.into());
        }
        p
    }

    pub fn registry(&self) -> &'static Registry {
        self.registry
    }

    /// Pins (`Some`) or unpins (`None`) `key` in `forced:capability` and republishes.
    /// Used by `capabilities::apply`.
    pub fn force_capability(&self, key: &str, forced: Option<kurashi_config::Forced>) {
        {
            let mut cfg = self.cfg.lock().expect("config lock");
            let slot = (key.to_string(), None);
            match forced {
                Some(f) => {
                    if let Err(e) = cfg.set_forced("capability", slot, f) {
                        tracing::warn!(%key, error = %e, "cannot force capability coupling");
                        return;
                    }
                }
                None => {
                    cfg.clear_forced("capability", Some(&slot));
                }
            }
        }
        self.publish();
    }

    /// Mod settings (K22): the keys of every valid mod (`mods.<id>.<key>`) join the schema, the
    /// loaded mods get their pages, and stored values are read again and validated. Call after
    /// discovery (and after a rescan of the mods registry); changes of state go through
    /// [`ConfigStore::adopt_mods`] instead.
    pub fn sync_mods(&self, reg: &kurashi_mods::Registry) {
        {
            let mut cfg = self.cfg.lock().expect("config lock");
            cfg.schema_mut().mods = ModTable::from_registry(reg);
            cfg.refresh_keys();
            for d in cfg.diagnostics().iter().filter(|d| is_mod_key(&d.key)) {
                tracing::warn!(file = %d.file.display(), key = %d.key, reason = d.reason.i18n_key(), "config diagnostic");
            }
        }
        self.publish();
    }

    /// A mod was loaded, enabled, disabled or unloaded: its pages and the reasons of its values
    /// follow. Unlike [`ConfigStore::sync_mods`] this neither re-reads files nor runs the change
    /// listeners, so a listener (the mods reconcile) may call it.
    pub fn adopt_mods(&self, reg: &kurashi_mods::Registry) {
        self.cfg.lock().expect("config lock").schema_mut().mods = ModTable::from_registry(reg);
        self.publish_settings();
        self.publish_document();
    }

    /// The string list at `key` as it takes effect (`mods.loaded`, `mods.enabled`); empty when
    /// there is none.
    pub fn string_list(&self, key: &str) -> Vec<String> {
        self.get(key, None)
            .and_then(|p| p.value.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect()
    }

    /// Whether a forced layer (managed `_managed.enforce`, a capability pin) decides `key`: a
    /// change written to it has no effect, so the caller refuses it.
    pub fn is_forced(&self, key: &str) -> bool {
        self.get(key, None)
            .is_some_and(|p| matches!(p.source, Source::Forced(_)))
    }

    /// Whether Settings has the page `page` (I40, K65): a page id of the published `schema.settings`
    /// (what Settings shows, Shōjiki), or `mod:<id>` for a loaded mod's page `mods.<id>`. Settings'
    /// own views (`@changed`, `@mods`, `@profiles`) are not pages — but for the Mod Editor, `mods.new` (W94), which
    /// the launcher's `> new mod` and a link open.
    pub fn has_settings_page(&self, page: &str) -> bool {
        // `mods`: the Mods view itself (K162: the launcher's row for a prefix whose mod is switched off opens it).
        if page == "mods.new" || page == "mods" {
            return true;
        }
        let id = match page.strip_prefix("mod:") {
            Some(m) if !m.is_empty() => format!("mods.{m}"),
            Some(_) => return false,
            None if page.starts_with("mods.") => return false,
            None => page.to_owned(),
        };
        self.hub.snapshot(SETTINGS_DOC).is_ok_and(|(_, d)| {
            d["pages"]
                .as_array()
                .is_some_and(|pages| pages.iter().any(|p| p["id"] == id.as_str()))
        })
    }

    fn publish(&self) {
        self.apply_couplings();
        self.apply_appearance();
        self.publish_settings();
        let _ = self.hub.set(DOC, self.document(), None);
        self.sync_place();
        for l in self.listeners.lock().expect("listeners").iter() {
            l(self);
        }
    }

    /// Republishes `schema.settings` with the sources' current options, for a source that changed
    /// without a config change (the island registered a face, a mod's palette came and went). The
    /// `config` document follows, since a value may now be outside its options (I9).
    /// A motion pack was added, edited or removed (I358): offers, inert reasons and the theme (a listener) follow.
    pub fn packs_changed(&self) {
        self.publish();
    }

    pub fn refresh_choices(&self) {
        self.publish_settings();
        self.publish_document();
    }

    /// Replaces the options of every mod choice source (K28 (3)). The native mods send the whole
    /// table after each registry change: a declared source offers what its enabled mod returns, and
    /// an empty list when the mod is off, so the values that name it are inert, not unjudged.
    pub fn set_mod_sources(&self, sources: BTreeMap<String, Vec<Offer>>) {
        *self.mod_sources.lock().expect("mod sources") = sources;
        self.refresh_choices();
    }

    /// W92: the place in effect — set by hand, else the first an enabled mod offers ([`crate::location::resolve`]).
    pub fn location(&self) -> Option<crate::location::Place> {
        let on = self
            .get("location.manual", None)
            .is_some_and(|p| p.value == true);
        let num = |key: &str| self.get(key, None).and_then(|p| p.value.as_f64());
        let manual = match (on, num("location.latitude"), num("location.longitude")) {
            (true, Some(lat), Some(lon)) => Some((lat, lon)),
            _ => None,
        };
        let mut place =
            crate::location::resolve(manual, &self.place_feeds.lock().expect("place feeds"));
        // I601: a place set by hand carries the name the user gave it.
        if let Some(p) = place.as_mut().filter(|p| p.source == "config") {
            p.name = self
                .get("location.name", None)
                .and_then(|v| v.value.as_str().map(|s| s.trim().to_owned()))
                .unwrap_or_default();
        }
        place
    }

    /// The place in effect, for a follower: a new value on every change of it.
    pub fn location_feed(&self) -> tokio::sync::watch::Receiver<Option<crate::location::Place>> {
        self.sync_place();
        self.place.subscribe()
    }

    /// A mod's offer for `svc.location` (`<mod>:<name>`); `None` takes it back.
    pub fn set_place_feed(&self, key: &str, place: Option<kurashi_mod_api::Location>) {
        {
            let mut feeds = self.place_feeds.lock().expect("place feeds");
            match place {
                Some(p) => feeds.insert(key.to_string(), p),
                None => feeds.remove(key),
            };
        }
        self.sync_place();
    }

    /// K167: mod state `key` (`<mod>:<name>`) can be saved and restored now. State a load brought before the mod was on
    /// is handed over here.
    pub fn set_keeper(
        &self,
        key: &str,
        capture: kurashi_mod_api::CaptureFn,
        restore: kurashi_mod_api::RestoreFn,
    ) {
        let pending = {
            let mut keepers = self.keepers.lock().expect("keepers");
            keepers.insert(
                key.to_string(),
                Keeper {
                    capture,
                    restore: restore.clone(),
                },
            );
            self.pending_state
                .lock()
                .expect("pending state")
                .remove(key)
        };
        if let Some(state) = pending
            && let Err(reason) = restore(state)
        {
            tracing::warn!(key, reason, "profile state not restored");
        }
    }

    /// K167: mod `id` is off; its state is no longer saved.
    pub fn drop_keepers(&self, id: &str) {
        let prefix = format!("{id}:");
        self.keepers
            .lock()
            .expect("keepers")
            .retain(|k, _| !k.starts_with(&prefix));
    }

    /// K167: what `profile.save` writes beside the settings of `sections`: the user's own packs the theme names
    /// (when the theme is saved) and the enabled mods' state (when their section is).
    fn profile_extras(&self, sections: Option<&[&str]>) -> serde_json::Map<String, Value> {
        let covers = |key: &str| {
            sections.is_none_or(|list| {
                list.iter()
                    .any(|s| key == *s || key.strip_prefix(*s).is_some_and(|r| r.starts_with('.')))
            })
        };
        let mut extras = serde_json::Map::new();
        if covers("theme.style") {
            let (dir, values) = {
                let cfg = self.cfg.lock().expect("config lock");
                let values: BTreeMap<&str, Value> = [
                    "theme.style",
                    "theme.look",
                    "theme.colors.palette",
                    "theme.motion.profile",
                ]
                .into_iter()
                .filter_map(|k| Some((k, cfg.resolve(k, None)?.value)))
                .collect();
                (cfg.paths().config_dir.clone(), values)
            };
            let files = crate::profile_extras::capture_files(&dir, |k| values.get(k).cloned());
            if !files.is_empty() {
                extras.insert(crate::profile_extras::FILES.into(), Value::Object(files));
            }
        }
        let keepers: Vec<(String, Keeper)> = self
            .keepers
            .lock()
            .expect("keepers")
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut state = serde_json::Map::new();
        for (key, keeper) in keepers {
            let id = key.split(':').next().unwrap_or_default();
            if covers(&format!("mods.{id}.state"))
                && let Some(v) = (keeper.capture)()
            {
                state.insert(key, v);
            }
        }
        if !state.is_empty() {
            extras.insert(crate::profile_extras::STATE.into(), Value::Object(state));
        }
        extras
    }

    /// K167: before a profile's settings take effect, the packs it carries are written, so the names it sets are
    /// there. Answers what was not written, as `not_restored` entries.
    fn restore_profile_files(&self, meta: &kurashi_config::ProfileMeta) -> Vec<Value> {
        let Some(Value::Object(files)) = meta.extras.get(crate::profile_extras::FILES) else {
            return Vec::new();
        };
        let dir = self.paths().config_dir;
        let (written, refused) = crate::profile_extras::restore_files(&dir, files);
        if !written.is_empty() {
            tracing::info!(?written, "profile packs written");
        }
        refused
            .into_iter()
            .map(|(file, reason)| json!({"file": file, "reason": reason}))
            .collect()
    }

    /// K167, before a load's settings take effect: its mods' state waits for them. State of an earlier load that
    /// never found its mod is dropped first, so a mod this load switches on gets this load's state, never an older one.
    fn stage_profile_state(&self, meta: &kurashi_config::ProfileMeta, sections: Option<&[&str]>) {
        let covers = |key: &str| {
            sections.is_none_or(|list| {
                list.iter()
                    .any(|s| key == *s || key.strip_prefix(*s).is_some_and(|r| r.starts_with('.')))
            })
        };
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let mut pending = self.pending_state.lock().expect("pending state");
        pending.clear();
        let Some(Value::Object(state)) = meta.extras.get(crate::profile_extras::STATE) else {
            return;
        };
        for (key, v) in state {
            let id = key.split(':').next().unwrap_or_default();
            if covers(&format!("mods.{id}.state")) {
                pending.insert(
                    key.clone(),
                    crate::profile_extras::expand_home(v, home.as_deref()),
                );
            }
        }
    }

    /// K167, after a load took effect: the staged state goes to each mod that is on; a mod that is not on yet gets
    /// it at its enable (`set_keeper`). Answers what a mod refused, as `not_restored` entries.
    fn restore_profile_state(&self) -> Vec<Value> {
        let now: Vec<_> = {
            let keepers = self.keepers.lock().expect("keepers");
            let mut pending = self.pending_state.lock().expect("pending state");
            let ready: Vec<String> = pending
                .keys()
                .filter(|k| keepers.contains_key(*k))
                .cloned()
                .collect();
            ready
                .into_iter()
                .filter_map(|key| {
                    let v = pending.remove(&key)?;
                    Some((key.clone(), keepers[&key].restore.clone(), v))
                })
                .collect()
        };
        now.into_iter()
            .filter_map(|(key, restore, v)| {
                restore(v)
                    .err()
                    .map(|reason| json!({"state": key, "reason": reason}))
            })
            .collect()
    }

    /// Every offer of mod `id` goes (it was switched off).
    pub fn drop_place_feeds(&self, id: &str) {
        let prefix = format!("{id}:");
        self.place_feeds
            .lock()
            .expect("place feeds")
            .retain(|k, _| !k.starts_with(&prefix));
        self.sync_place();
    }

    fn sync_place(&self) {
        let now = self.location();
        self.place.send_if_modified(|p| {
            let changed = *p != now;
            if changed {
                *p = now;
            }
            changed
        });
    }

    /// One mod choice source's options changed (`ChoicesHandle::changed`, K28 (3)).
    pub fn set_mod_source(&self, source: &str, options: Vec<Offer>) {
        self.mod_sources
            .lock()
            .expect("mod sources")
            .insert(source.to_string(), options);
        self.refresh_choices();
    }

    /// `schema.settings` with the sources' current options: the island's faces change with what
    /// it registers, the mods' pages with their state. Republished whole; an unchanged document is
    /// no patch (hub).
    fn publish_settings(&self) {
        // The mods' face names and panels are read under their own lock first: `offers_now` reads the hub.
        let (mut mod_faces, mut mod_panels, mut mod_widgets, mut mod_desks, name_keys) = {
            let cfg = self.cfg.lock().expect("config lock");
            let mods = &cfg.schema().mods;
            (
                mods.face_names(),
                mods.panel_offers(),
                mods.widget_offers(),
                mods.desk_offers(),
                mods.name_keys(),
            )
        };
        // I215: a mod's offers carry the key of its translated name where the session's strings have one.
        let strings = self
            .hub
            .snapshot("i18n")
            .map(|(_, d)| d["strings"].clone())
            .unwrap_or_default();
        let translated = |label: &mut String| {
            if let Some((_, key)) = name_keys
                .iter()
                .find(|(name, key)| name == label && strings.get(key).is_some())
            {
                *label = key.clone();
            }
        };
        mod_faces.values_mut().for_each(translated);
        for offers in [&mut mod_panels, &mut mod_widgets, &mut mod_desks] {
            offers.iter_mut().for_each(|o| translated(&mut o.label));
        }
        let mut offers = offers_now(&self.hub, &mod_faces, &mod_panels, &mod_widgets, &mod_desks);
        // Session 30 (I502, `layout.groups`): each named group is something a bar zone and a sidebar can list, as
        // `group:<id>`, named by its name (or its id).
        let groups = {
            let cfg = self.cfg.lock().expect("config lock");
            cfg.resolve("layout.groups", None).map(|p| p.value)
        };
        let group_offers: Vec<Offer> = groups
            .as_ref()
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|g| {
                let id = g["id"].as_str().filter(|s| !s.is_empty())?;
                let name = g["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(id);
                Some(Offer::on(&format!("group:{id}"), name.to_string()))
            })
            .collect();
        for source in ["modules", "sidebar.sections", "sidebar.tabs"] {
            if let Some(list) = offers.get_mut(source) {
                list.extend(group_offers.iter().cloned());
            }
        }
        for (source, options) in self.mod_sources.lock().expect("mod sources").iter() {
            // A core source keeps its own options (the native mods refuse those names).
            offers
                .entry(source.clone())
                .or_insert_with(|| options.clone());
        }
        let page = {
            let mut cfg = self.cfg.lock().expect("config lock");
            cfg.schema_mut().offers = offers;
            let schema = cfg.schema();
            settings_document(self.registry, &schema.mods, &schema.offers)
        };
        let _ = self.hub.set(SETTINGS_DOC, page, None);
    }

    /// Republishes the `config` document alone, for a change of the profiles only: no value in
    /// effect moved, so the couplings and the listeners stay as they are.
    fn publish_document(&self) {
        let _ = self.hub.set(DOC, self.document(), None);
    }

    pub fn get(&self, key: &str, output: Option<&str>) -> Option<Provenanced> {
        let cfg = self.cfg.lock().expect("config lock");
        let p = cfg.resolve(key, output)?;
        Some(self.decorate(&cfg, key, output, p))
    }

    pub fn explain(&self, key: &str, output: Option<&str>) -> Vec<LayerValue> {
        let cfg = self.cfg.lock().expect("config lock");
        let layers = cfg.explain(key, output);
        // The active layer states the reason `cfg.get` reports, so the two cannot disagree (K21).
        let shown = cfg
            .resolve(key, output)
            .map(|p| self.decorate(&cfg, key, output, p));
        let n = layers.len();
        layers
            .into_iter()
            .enumerate()
            .map(|(i, l)| {
                let active = i + 1 == n;
                let reason = match (active, &shown) {
                    (true, Some(p)) => p.reason.clone().or_else(|| p.forced_by.clone()),
                    _ => l.reason.or(l.forced_by),
                };
                // K38: a records layer shows its rows with every field present, as `cfg.get` does.
                let value = cfg.schema().normalised(key, &l.value).unwrap_or(l.value);
                LayerValue {
                    source: l.source,
                    value,
                    active,
                    reason,
                }
            })
            .collect()
    }

    pub fn apply(&self, ops: &[ApplyOp]) -> Result<Committed, Vec<OpError>> {
        self.apply_with(ops, Vec::new())
    }

    /// [`Self::apply`] plus engine ops no wire op names (`Op::Release`), committed as the same transaction.
    fn apply_with(&self, ops: &[ApplyOp], extra: Vec<Op>) -> Result<Committed, Vec<OpError>> {
        let applied = {
            let mut cfg = self.cfg.lock().expect("config lock");
            let mut wire = prepared(cfg.schema(), ops);
            wire.extend(extra);
            let result = cfg.apply(&wire);
            result.map_err(|errs| {
                errs.into_iter()
                    .map(|e| op_error(e, cfg.schema(), &wire))
                    .collect::<Vec<_>>()
            })?
        };
        self.publish();
        Ok(Committed {
            rev: applied.rev,
            undo: applied.tx_id.unwrap_or_default(),
        })
    }

    /// Effective changes a batch would cause, without committing (PROTOCOL §5 `dry_run`).
    pub fn preview(&self, ops: &[ApplyOp]) -> Result<Vec<DiffEntry>, Vec<OpError>> {
        let cfg = self.cfg.lock().expect("config lock");
        let wire = prepared(cfg.schema(), ops);
        let diff = cfg.preview(&wire).map_err(|errs| {
            errs.into_iter()
                .map(|e| op_error(e, cfg.schema(), &wire))
                .collect::<Vec<_>>()
        })?;
        Ok(diff_entries(&diff))
    }

    pub fn undo(&self, redo: bool) -> Result<Committed, Vec<OpError>> {
        let step = {
            let mut cfg = self.cfg.lock().expect("config lock");
            if redo { cfg.redo() } else { cfg.undo() }
        };
        match step {
            Ok(Some(a)) => {
                self.publish();
                Ok(Committed {
                    rev: a.rev,
                    undo: a.tx_id.unwrap_or_default(),
                })
            }
            Ok(None) => Err(refused(
                if redo {
                    "config.error.nothing_to_redo"
                } else {
                    "config.error.nothing_to_undo"
                },
                "nothing to do",
            )),
            Err(e) => Err(refused("config.error.user_file_unreadable", e.to_string())),
        }
    }

    /// External edit of `config.toml` / `managed.toml` (file watcher).
    pub fn reload(&self) {
        let diags = {
            let mut cfg = self.cfg.lock().expect("config lock");
            let mut d = cfg.reload_user_file().diagnostics;
            d.extend(cfg.reload_managed_file().diagnostics);
            d
        };
        for d in diags {
            tracing::warn!(file = %d.file.display(), key = %d.key, reason = d.reason.i18n_key(), "config diagnostic");
        }
        self.publish();
    }

    /// Current file diagnostics (`kurashi doctor`).
    pub fn diagnostics(&self) -> Vec<kurashi_config::Diagnostic> {
        self.cfg.lock().expect("config lock").diagnostics()
    }

    pub fn paths(&self) -> Paths {
        self.cfg.lock().expect("config lock").paths().clone()
    }

    /// `profile.*` and `settings.open` (the daemon's Settings launcher, [`SettingsApp::from_env`]).
    pub fn register_actions(self: &Arc<Self>, actions: &mut ActionRegistry) {
        self.register_actions_with(actions, SettingsApp::from_env());
    }

    /// `profile.list` / `profile.preview` / `profile.load` / `profile.save` / `profile.export` /
    /// `profile.import` (PROTOCOL §6) and `settings.open` through `app`. Refusals carry i18n keys
    /// (`config.error.profile_*`, K27); the list is also pushed in the `config` document.
    pub fn register_actions_with(self: &Arc<Self>, actions: &mut ActionRegistry, app: SettingsApp) {
        fn args(v: &Value) -> (Option<String>, Option<Vec<String>>) {
            let name = v.get("name").and_then(Value::as_str).map(String::from);
            let sections = v.get("sections").and_then(Value::as_array).map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect()
            });
            (name, sections)
        }
        let no_name = || ActionError::Invalid(PROFILE_INVALID_NAME.into());
        // K71: `layout.toggle` and `layout.bar.move` act on the values this store holds.
        crate::wiring::layout_actions(self, actions);

        // K53: `theme.style.apply {name}` / `theme.look.apply {name}` — one undoable change that resets the kind's
        // appearance keys the user set and picks the pack ("reset to style" is applying the current one again).
        for (id, kind) in [
            ("theme.style.apply", kurashi_theme::appearance::Kind::Style),
            ("theme.look.apply", kurashi_theme::appearance::Kind::Look),
        ] {
            let me = self.clone();
            actions.register(id, &format!("action.{id}"), move |v| {
                let me = me.clone();
                async move {
                    let name = v
                        .get("name")
                        .and_then(Value::as_str)
                        .filter(|n| !n.is_empty())
                        .ok_or_else(|| ActionError::Invalid("config.error.appearance_name".into()))?
                        .to_owned();
                    let done = me.apply_pack(kind, &name).map_err(|errs| {
                        let code = errs
                            .first()
                            .map_or("config.error.unrepresentable", |e| e.code.as_str());
                        ActionError::Invalid(code.into())
                    })?;
                    Ok(Some(json!({"rev": done.rev, "undo": done.undo})))
                }
            });
        }

        // K55: `theme.scheme.restore {}` — back to the light/dark mode the user had before a style took it over.
        let me = self.clone();
        actions.register(
            "theme.scheme.restore",
            "action.theme.scheme.restore",
            move |_| {
                let me = me.clone();
                async move {
                    let mode = me.scheme_before().ok_or_else(|| {
                        ActionError::Invalid("config.error.no_scheme_before".into())
                    })?;
                    let done = me
                        .apply(&[ApplyOp::Set {
                            set: SCHEME_KEY.into(),
                            value: json!(mode),
                            output: None,
                        }])
                        .map_err(|errs| {
                            let code = errs
                                .first()
                                .map_or("config.error.unrepresentable", |e| e.code.as_str());
                            ActionError::Invalid(code.into())
                        })?;
                    Ok(Some(json!({"rev": done.rev, "undo": done.undo})))
                }
            },
        );

        // K59: `theme.texture.restore {}` — back to the material the user had before a look or style took it over.
        let me = self.clone();
        actions.register(
            "theme.texture.restore",
            "action.theme.texture.restore",
            move |_| {
                let me = me.clone();
                async move {
                    let before = me.texture_before().ok_or_else(|| {
                        ActionError::Invalid("config.error.no_texture_before".into())
                    })?;
                    let ops: Vec<ApplyOp> = before
                        .into_iter()
                        .map(|(set, value)| ApplyOp::Set {
                            set,
                            value,
                            output: None,
                        })
                        .collect();
                    let done = me.apply(&ops).map_err(|errs| {
                        let code = errs
                            .first()
                            .map_or("config.error.unrepresentable", |e| e.code.as_str());
                        ActionError::Invalid(code.into())
                    })?;
                    Ok(Some(json!({"rev": done.rev, "undo": done.undo})))
                }
            },
        );

        let me = self.clone();
        actions.register("profile.list", "action.profile.list", move |_| {
            let me = me.clone();
            async move {
                let list = profile_entries(&me.cfg.lock().expect("config lock"));
                Ok(Some(json!({"profiles": list})))
            }
        });
        let me = self.clone();
        actions.register("profile.preview", "action.profile.preview", move |v| {
            let me = me.clone();
            async move {
                let (name, sections) = args(&v);
                let name = name.ok_or_else(no_name)?;
                let secs: Option<Vec<&str>> = sections
                    .as_ref()
                    .map(|s| s.iter().map(String::as_str).collect());
                let review = me
                    .cfg
                    .lock()
                    .expect("config lock")
                    .preview_profile(&name, secs.as_deref())
                    .map_err(profile_refusal)?;
                Ok(Some(review_json(&review)))
            }
        });
        let me = self.clone();
        actions.register("profile.load", "action.profile.load", move |v| {
            let me = me.clone();
            async move {
                let (name, sections) = args(&v);
                let name = name.ok_or_else(no_name)?;
                let secs: Option<Vec<&str>> = sections
                    .as_ref()
                    .map(|s| s.iter().map(String::as_str).collect());
                // K167: the packs it carries first, so the names it sets are there when they take effect.
                let meta = me
                    .cfg
                    .lock()
                    .expect("config lock")
                    .profile_meta(&name)
                    .map_err(profile_refusal)?;
                let mut not_restored = me.restore_profile_files(&meta);
                me.stage_profile_state(&meta, secs.as_deref());
                let loaded = me
                    .cfg
                    .lock()
                    .expect("config lock")
                    .load_profile(&name, secs.as_deref())
                    .map_err(|e| {
                        me.pending_state.lock().expect("pending state").clear();
                        profile_refusal(e)
                    })?;
                me.publish();
                not_restored.extend(me.restore_profile_state());
                Ok(Some(json!({
                    "rev": loaded.applied.rev,
                    "undo": loaded.applied.tx_id,
                    "not_applied": loaded.not_applied,
                    "kept_user": loaded.kept_user,
                    "kind": loaded.meta.kind.as_str(),
                    "not_restored": not_restored,
                })))
            }
        });
        let me = self.clone();
        actions.register("profile.save", "action.profile.save", move |v| {
            let me = me.clone();
            async move {
                let (name, sections) = args(&v);
                let name = name.ok_or_else(no_name)?;
                let secs: Option<Vec<&str>> = sections
                    .as_ref()
                    .map(|s| s.iter().map(String::as_str).collect());
                // K167: a snapshot, with the user's own packs and the mods' state beside the settings.
                let extras = me.profile_extras(secs.as_deref());
                let path = me
                    .cfg
                    .lock()
                    .expect("config lock")
                    .save_profile_with(&name, secs.as_deref(), extras)
                    .map_err(profile_refusal)?;
                // The file is listed now; the watcher's (debounced) publish would only repeat this.
                me.publish_document();
                Ok(Some(json!({"path": path})))
            }
        });
        let me = self.clone();
        actions.register("profile.export", "action.profile.export", move |v| {
            let me = me.clone();
            async move {
                let (name, _) = args(&v);
                let name = name.ok_or_else(no_name)?;
                let path = absolute_path(&v)?;
                let exported = me
                    .cfg
                    .lock()
                    .expect("config lock")
                    .export_profile(&name, &path)
                    .map_err(profile_refusal)?;
                Ok(Some(
                    json!({"path": exported.path, "left_out": exported.left_out}),
                ))
            }
        });
        let me = self.clone();
        actions.register("profile.import", "action.profile.import", move |v| {
            let me = me.clone();
            async move {
                let path = absolute_path(&v)?;
                let apply = apply_flag(&v)?;
                let (_, sections) = args(&v);
                let secs: Option<Vec<&str>> = sections
                    .as_ref()
                    .map(|s| s.iter().map(String::as_str).collect());
                let name = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_string();
                // Row 101 (I64 (1)): the imported values would carry the name of a saved profile they are not.
                let taken = me
                    .cfg
                    .lock()
                    .expect("config lock")
                    .list_profiles()
                    .iter()
                    .any(|(saved, _, _)| *saved == name);
                if taken {
                    return Err(ActionError::Invalid(PROFILE_NAME_TAKEN.into()));
                }
                if !apply {
                    let review = me
                        .cfg
                        .lock()
                        .expect("config lock")
                        .review_profile_file(&path, secs.as_deref())
                        .map_err(profile_refusal)?;
                    let mut out = review_json(&review);
                    out["name"] = json!(name);
                    out["diagnostics"] = json!(review.diff.diagnostics);
                    return Ok(Some(out));
                }
                let meta = me
                    .cfg
                    .lock()
                    .expect("config lock")
                    .profile_file_meta(&path)
                    .map_err(profile_refusal)?;
                let mut not_restored = me.restore_profile_files(&meta);
                me.stage_profile_state(&meta, secs.as_deref());
                let loaded = me
                    .cfg
                    .lock()
                    .expect("config lock")
                    .load_profile_file(&path, secs.as_deref())
                    .map_err(|e| {
                        me.pending_state.lock().expect("pending state").clear();
                        profile_refusal(e)
                    })?;
                me.publish();
                not_restored.extend(me.restore_profile_state());
                Ok(Some(json!({
                    "name": name,
                    "rev": loaded.applied.rev,
                    "undo": loaded.applied.tx_id,
                    "not_applied": loaded.not_applied,
                    "kept_user": loaded.kept_user,
                    "diagnostics": loaded.diagnostics,
                    "kind": loaded.meta.kind.as_str(),
                    "not_restored": not_restored,
                })))
            }
        });
        // K83 (row 664, rule 1): Settings' "Open the pack file" — the daemon opens a motion pack in the user's editor
        // (xdg-open), and only a `.toml` inside the user's motion folder, never any other path a client names.
        actions.register(
            "motion.pack.open",
            "action.motion.pack.open",
            move |v| async move {
                use kurashi_theme::kurashi_motion::pack::user_dir;
                let path = v
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ActionError::Invalid(ARGS_INVALID.into()))?;
                let dir = user_dir()
                    .and_then(|d| d.canonicalize().ok())
                    .ok_or_else(|| {
                        ActionError::Unavailable("motion: no user motion folder".into())
                    })?;
                let file = std::path::Path::new(path)
                    .canonicalize()
                    .map_err(|_| ActionError::Invalid(ARGS_INVALID.into()))?;
                if file.parent() != Some(dir.as_path())
                    || file.extension().is_none_or(|x| x != "toml")
                {
                    return Err(ActionError::Invalid(ARGS_INVALID.into()));
                }
                tokio::process::Command::new("xdg-open")
                    .arg(&file)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .map(|_| Some(json!({"opened": file})))
                    .map_err(|e| ActionError::Unavailable(format!("xdg-open: {e}")))
            },
        );
        let app = Arc::new(app);
        // W77 (K146): Settings docked over a sidebar section's well. The rect goes into `runtime.settings.dock`
        // (absent while undocked); a rest starts Settings when it does not run. `life` holds the process the daemon
        // started (W79): every start and every write of the dock goes through its lock, so calls at once start one.
        self.hub.register(SETTINGS_RUNTIME_DOC, json!({}), None);
        let life = Arc::new(SettingsLife::new(self.hub.clone()));
        let (dock_app, dock_life) = (app.clone(), life.clone());
        actions.register("settings.dock", "action.settings.dock", move |v| {
            let app = dock_app.clone();
            let life = dock_life.clone();
            async move {
                let Some(dock) = settings_dock_of(&v)? else {
                    tokio::task::spawn_blocking(move || life.undock())
                        .await
                        .map_err(|e| ActionError::Internal(e.to_string()))?;
                    return Ok(Some(json!({"docked": false})));
                };
                // Started (or found running) first: a dock nothing will draw is not written (Shōjiki).
                let how = tokio::task::spawn_blocking(move || app.dock(&life, dock))
                    .await
                    .map_err(|e| ActionError::Internal(e.to_string()))??;
                Ok(Some(json!({"docked": true, "opened": how})))
            }
        });
        // B127 (session 32, K149): the pointer on the docked Settings. Its dock is another process's window over the
        // sidebar, so a sidebar opened by hover took the pointer's arrival there for a leave and closed. Settings
        // reports it (`{inside}`); `runtime.settings.hover` is true while it is inside and a dock is there, absent
        // otherwise, and the sidebar holds as it does for its own column.
        let hover_hub = self.hub.clone();
        actions.register(
            "settings.dock_hover",
            "action.settings.dock_hover",
            move |v| {
                let hub = hover_hub.clone();
                async move {
                    let inside = v["inside"]
                        .as_bool()
                        .ok_or_else(|| ActionError::Invalid(ARGS_INVALID.into()))?;
                    let _ = hub.update(SETTINGS_RUNTIME_DOC, None, |d| {
                        if let Some(o) = d.as_object_mut() {
                            if inside && o.get("dock").is_some_and(Value::is_object) {
                                o.insert("hover".into(), json!(true));
                            } else {
                                o.remove("hover");
                            }
                        }
                    });
                    Ok(None)
                }
            },
        );
        let (me, life) = (self.clone(), life.clone());
        actions.register("settings.open", "action.settings.open", move |v| {
            let me = me.clone();
            let app = app.clone();
            let life = life.clone();
            async move {
                let text = |field: &str| match v.get(field) {
                    None | Some(Value::Null) => Ok(None),
                    Some(Value::String(t)) if !t.is_empty() => Ok(Some(t.clone())),
                    Some(_) => Err(ActionError::Invalid(ARGS_INVALID.into())),
                };
                let (key, page) = (text("key")?, text("page")?);
                // A key wins over a page (PROTOCOL §6: the page only "when no key is given").
                let target = match (key, page) {
                    (Some(k), _) if me.get(&k, None).is_none() => {
                        return Err(ActionError::Invalid(UNKNOWN_KEY.into()));
                    }
                    (Some(k), _) => SettingsTarget::Key(k),
                    (None, Some(p)) => {
                        let p = settings_page_alias(&p).to_owned();
                        if !me.has_settings_page(&p) {
                            return Err(ActionError::Invalid(SETTINGS_UNKNOWN_PAGE.into()));
                        }
                        SettingsTarget::Page(p)
                    }
                    (None, None) => SettingsTarget::Window,
                };
                // Probing and starting block (a `qs` call that waits for its reply): off the runtime.
                let how = tokio::task::spawn_blocking(move || app.open(&target, &life))
                    .await
                    .map_err(|e| ActionError::Internal(e.to_string()))??;
                Ok(Some(json!({"opened": how})))
            }
        });
    }
}

/// The Settings window (`settings/`, a Quickshell config; I25, I36): the daemon opens it on a
/// setting, or jumps the window that already runs. The window starts as a program with its
/// arguments, never through a shell, and outside the daemon's process group.
#[derive(Debug, Clone)]
pub struct SettingsApp {
    /// What `qs -p` loads: `<data dir>/settings`, the package's copy.
    pub dir: PathBuf,
    /// Where `qs` is looked up: the PATH the daemon runs with (tests pass their own).
    pub path: OsString,
}

/// How long one `qs ipc` probe may take before it counts as "no window".
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
/// How long `settings.open` waits for a Settings process the daemon started that does not answer yet (W79), and the
/// pause between two such probes.
const JOIN_TIMEOUT: Duration = Duration::from_secs(5);
const JOIN_POLL: Duration = Duration::from_millis(100);

impl SettingsApp {
    pub fn from_env() -> Self {
        Self {
            dir: crate::i18n::data_dir().join("settings"),
            path: std::env::var_os("PATH").unwrap_or_default(),
        }
    }

    /// Opens Settings on `target`. Answers `jumped` (a running window moved to the key or page),
    /// `open` (a running window, no target) or `launched` (a new window, with
    /// `KURASHI_SETTINGS_KEY` or `KURASHI_SETTINGS_PAGE` set). A process the daemon started and has
    /// not seen exit (a dock's, or a window still starting) is waited for, never doubled (W79): its
    /// window answers the target once it is up.
    pub fn open(
        &self,
        target: &SettingsTarget,
        life: &Arc<SettingsLife>,
    ) -> Result<&'static str, ActionError> {
        let qs = self.qs()?;
        let deadline = Instant::now() + JOIN_TIMEOUT;
        loop {
            let mut running = life.lock();
            if let Some(how) = self.ask(&qs, target) {
                return Ok(how);
            }
            if !*running {
                let child = self.launch(&qs, target)?;
                life.track(&mut running, child);
                return Ok("launched");
            }
            drop(running);
            if Instant::now() >= deadline {
                return Err(ActionError::Unavailable(SETTINGS_STARTING.into()));
            }
            std::thread::sleep(JOIN_POLL);
        }
    }

    /// W77 (K146) / W79: makes sure a Settings process runs for a sidebar's dock, then writes `dock` into
    /// `runtime.settings`. Answers `running` (the process the daemon started has not exited, or a window
    /// answers) or `launched` (a new process with `KURASHI_SETTINGS_DOCK=1`: it maps no window of its own and
    /// ends a minute after the dock goes). The lock is held through the write, so a process that exits at
    /// once clears the dock after it was written, never before.
    pub fn dock(&self, life: &Arc<SettingsLife>, dock: Value) -> Result<&'static str, ActionError> {
        let qs = self.qs()?;
        let mut running = life.lock();
        let how = if *running || probe(&qs, &self.dir, &["current"]) {
            "running"
        } else {
            let child = self.launch_dock(&qs)?;
            life.track(&mut running, child);
            "launched"
        };
        life.write_dock(Some(dock));
        Ok(how)
    }

    /// The `qs` that runs Settings: `shell.qml` must be in the Settings folder and `qs` on the PATH.
    fn qs(&self) -> Result<PathBuf, ActionError> {
        if !self.dir.join("shell.qml").is_file() {
            return Err(ActionError::Unavailable(SETTINGS_NOT_INSTALLED.into()));
        }
        find_program("qs", &self.path)
            .ok_or_else(|| ActionError::Unavailable(SETTINGS_NO_RUNTIME.into()))
    }

    /// Asks a running Settings window for `target`: `jumped` or `open`, or `None` when no window answers.
    fn ask(&self, qs: &Path, target: &SettingsTarget) -> Option<&'static str> {
        match target {
            SettingsTarget::Key(key) => probe(qs, &self.dir, &["jump", key]).then_some("jumped"),
            SettingsTarget::Page(page) => probe(qs, &self.dir, &["page", page]).then_some("jumped"),
            // (`open` also shows the window of a process that runs only for a sidebar's dock, W77)
            SettingsTarget::Window => probe(qs, &self.dir, &["open"]).then_some("open"),
        }
    }

    /// A new Settings window for `target`.
    fn launch(&self, qs: &Path, target: &SettingsTarget) -> Result<Child, ActionError> {
        let mut cmd = Command::new(qs);
        cmd.arg("-p")
            .arg(&self.dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .env_remove("KURASHI_SETTINGS_KEY")
            .env_remove("KURASHI_SETTINGS_PAGE");
        match target {
            SettingsTarget::Key(key) => cmd.env("KURASHI_SETTINGS_KEY", key),
            SettingsTarget::Page(page) => cmd.env("KURASHI_SETTINGS_PAGE", page),
            SettingsTarget::Window => &mut cmd,
        };
        cmd.spawn().map_err(|e| {
            tracing::warn!(error = %e, "settings window did not start");
            ActionError::Unavailable(SETTINGS_NO_RUNTIME.into())
        })
    }

    /// The process a sidebar's dock starts: no window of its own (`KURASHI_SETTINGS_DOCK=1`).
    fn launch_dock(&self, qs: &Path) -> Result<Child, ActionError> {
        Command::new(qs)
            .arg("-p")
            .arg(&self.dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .env_remove("KURASHI_SETTINGS_KEY")
            .env_remove("KURASHI_SETTINGS_PAGE")
            .env("KURASHI_SETTINGS_DOCK", "1")
            .spawn()
            .map_err(|e| {
                tracing::warn!(error = %e, "settings for the dock did not start");
                ActionError::Unavailable(SETTINGS_NO_RUNTIME.into())
            })
    }
}

/// W79 (K146): the Settings process the daemon started, for as long as it runs. `running` and the dock's entry in
/// `runtime.settings` change under one lock: every start, every check and every write holds it, so two calls at once
/// start one process (the second joins it), and the thread that waits for the process clears both when it exits
/// (a crash or a quit), so the well never shows "Opening Settings…" for a process that is gone.
pub struct SettingsLife {
    hub: Arc<Hub>,
    running: Mutex<bool>,
}

impl SettingsLife {
    pub fn new(hub: Arc<Hub>) -> Self {
        Self {
            hub,
            running: Mutex::new(false),
        }
    }

    fn lock(&self) -> MutexGuard<'_, bool> {
        self.running.lock().expect("settings life lock")
    }

    /// `settings.dock {}`: the dock goes, whichever process runs.
    pub fn undock(&self) {
        let _running = self.lock();
        self.write_dock(None);
    }

    /// Writes `dock` (`None` removes it) into `runtime.settings`.
    fn write_dock(&self, dock: Option<Value>) {
        let _ = self.hub.update(SETTINGS_RUNTIME_DOC, None, |d| {
            if !d.is_object() {
                *d = json!({});
            }
            let o = d.as_object_mut().expect("object");
            match dock {
                Some(dock) => {
                    o.insert("dock".into(), dock);
                }
                None => {
                    o.remove("dock");
                    // (no dock, no pointer on it)
                    o.remove("hover");
                }
            }
        });
    }

    /// Keeps `child` as the process the daemon runs: `running` (the flag of the caller's guard) is set, and a thread
    /// waits for the exit, which clears the flag and the dock under the same lock.
    fn track(self: &Arc<Self>, running: &mut bool, child: Child) {
        let life = self.clone();
        let spawned = std::thread::Builder::new()
            .name("settings-window".into())
            .spawn(move || {
                let mut child = child;
                let _ = child.wait();
                let mut running = life.lock();
                *running = false;
                life.write_dock(None);
            });
        match spawned {
            Ok(_) => *running = true,
            Err(e) => tracing::warn!(error = %e, "settings window not reaped"),
        }
    }
}

/// The Settings runtime document (W77, K146): `dock` while a sidebar section shows Settings, absent otherwise.
pub const SETTINGS_RUNTIME_DOC: &str = "runtime.settings";

/// `settings.dock` args: `{}` (the dock goes) or the well's rect on the output, `{output, x, y, width, height, radius?}`
/// (logical px from the output's top-left corner, zones ignored). Anything else is `error.args.invalid`.
pub fn settings_dock_of(v: &Value) -> Result<Option<Value>, ActionError> {
    let bad = || ActionError::Invalid(ARGS_INVALID.into());
    let Some(o) = v.as_object() else {
        return if v.is_null() { Ok(None) } else { Err(bad()) };
    };
    if o.is_empty() {
        return Ok(None);
    }
    let output = o
        .get("output")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(bad)?;
    let int = |k: &str, lo: i64| {
        o.get(k)
            .and_then(Value::as_f64)
            .filter(|n| n.fract() == 0.0 && *n >= lo as f64 && *n <= 100_000.0)
            .map(|n| n as i64)
            .ok_or_else(bad)
    };
    let (x, y) = (int("x", 0)?, int("y", 0)?);
    let (width, height) = (int("width", 1)?, int("height", 1)?);
    let mut dock = json!({"output": output, "x": x, "y": y, "width": width, "height": height});
    if !matches!(o.get("radius"), None | Some(Value::Null)) {
        dock["radius"] = json!(int("radius", 0)?);
    }
    Ok(Some(dock))
}

/// Where `settings.open` takes Settings: a setting's row, a page (`keys`, `mod:<id>`; I40), or
/// just the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsTarget {
    Window,
    Key(String),
    Page(String),
}

/// Page ids Settings no longer has, with the page that took their place (I241): `bar`, the bar's page before K71 moved
/// the bar's settings into `layout`, opens `layout`.
const SETTINGS_PAGE_ALIASES: [(&str, &str); 1] = [("bar", "layout")];

/// The page `settings.open {page}` opens for the id it names: a renamed page's old id maps to its new one.
pub fn settings_page_alias(page: &str) -> &str {
    SETTINGS_PAGE_ALIASES
        .iter()
        .find(|(old, _)| *old == page)
        .map_or(page, |(_, new)| new)
}

/// The first executable `name` on `path`.
fn find_program(name: &str, path: &OsStr) -> Option<PathBuf> {
    std::env::split_paths(path)
        .map(|dir| dir.join(name))
        .find(|p| {
            p.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}

/// Whether `qs -p <dir> ipc call settings <args>` answers, i.e. a Settings window runs. A probe
/// that does not finish within [`PROBE_TIMEOUT`] counts as no window.
fn probe(qs: &Path, dir: &Path, args: &[&str]) -> bool {
    let spawned = Command::new(qs)
        .arg("-p")
        .arg(dir)
        .args(["ipc", "call", "settings"])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = spawned else {
        return false;
    };
    let deadline = Instant::now() + PROBE_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// K167: a mod's state goes into a saved profile and back to the mod at the load — at once while it is on, at
    /// the enable the load brings otherwise; a section filter that leaves the mod out leaves its state alone.
    #[test]
    fn profile_state_reaches_the_mod_now_or_at_its_enable() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::open(
            Hub::new(),
            kurashi_schema::v1::registry(),
            kurashi_config::Paths::rooted(dir.path()),
            kurashi_config::Options::default(),
        );
        let got: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
        let keeper = |name: &'static str, refuse: bool| {
            let got = got.clone();
            let capture: kurashi_mod_api::CaptureFn = Arc::new(move || Some(json!({"of": name})));
            let restore: kurashi_mod_api::RestoreFn = Arc::new(move |v| {
                got.lock().unwrap().push((name.to_string(), v));
                if refuse {
                    Err("mod-x.gone".into())
                } else {
                    Ok(())
                }
            });
            (capture, restore)
        };
        let (c, r) = keeper("m", true);
        store.set_keeper("m:pics", c, r);
        let extras = store.profile_extras(None);
        assert_eq!(extras["state"], json!({"m:pics": {"of": "m"}}));
        assert!(
            store
                .profile_extras(Some(&["theme"]))
                .get("state")
                .is_none()
        );

        let meta = kurashi_config::ProfileMeta {
            kind: kurashi_config::ProfileKind::Snapshot,
            sections: None,
            extras: json!({"state": {"m:pics": {"p": "~/a.png"}, "n:pics": {"p": 2}}})
                .as_object()
                .unwrap()
                .clone(),
        };
        store.stage_profile_state(&meta, Some(&["theme"]));
        assert!(store.restore_profile_state().is_empty());
        assert!(
            got.lock().unwrap().is_empty(),
            "the mod's section was not loaded"
        );
        store.stage_profile_state(&meta, None);
        let refused = store.restore_profile_state();
        assert_eq!(
            refused,
            [json!({"state": "m:pics", "reason": "mod-x.gone"})]
        );
        let home = std::env::var("HOME").unwrap();
        assert_eq!(
            got.lock().unwrap().clone(),
            [("m".to_string(), json!({"p": format!("{home}/a.png")}))]
        );
        // Mod n comes on after the load: it gets its state at its enable.
        let (c, r) = keeper("n", false);
        store.set_keeper("n:pics", c, r);
        assert_eq!(
            got.lock().unwrap().last().unwrap(),
            &("n".to_string(), json!({"p": 2}))
        );
        // A later load without n's state drops what an earlier one left waiting.
        store.drop_keepers("n");
        store.stage_profile_state(&meta, None);
        store.stage_profile_state(&kurashi_config::ProfileMeta::default(), None);
        let seen = got.lock().unwrap().len();
        let (c, r) = keeper("n", false);
        store.set_keeper("n:pics", c, r);
        assert_eq!(
            got.lock().unwrap().len(),
            seen,
            "no stale state at the enable"
        );
        store.drop_keepers("m");
        assert_eq!(
            store.profile_extras(None)["state"],
            json!({"n:pics": {"of": "n"}})
        );
    }

    /// K83 rows 643/644: the motion axes read inert under reduce motion and a profile that does not move, and a
    /// surface's form the forms meta does not let serve it reads inert; the profile row itself never.
    #[test]
    fn motion_axes_are_inert_where_nothing_of_theirs_moves() {
        use kurashi_theme::kurashi_motion::forms;
        let mut offers = BTreeMap::new();
        offers.insert(
            "motion.still".to_string(),
            vec![Offer::on("win95", String::new())],
        );
        let cfg = |profile: &'static str, a11y: bool| {
            move |k: &str| match k {
                "theme.motion.profile" => Some(json!(profile)),
                "a11y.reduce_motion" => Some(json!(a11y)),
                _ => None,
            }
        };
        let inert = |key: &str, v: Value, f: &dyn Fn(&str) -> Option<Value>| {
            motion_inert(key, &v, f, &offers)
        };

        assert_eq!(
            inert(
                "theme.motion.profile",
                json!("reduced"),
                &cfg("reduced", true)
            ),
            None
        );
        assert_eq!(
            inert("theme.motion.timing.open", json!(""), &cfg("reduced", true)),
            Some(REASON_MOTION_REDUCED)
        );
        assert_eq!(
            inert("theme.motion.jelly", json!(0.4), &cfg("reduced", false)),
            Some(REASON_MOTION_REDUCED)
        );
        assert_eq!(
            inert("theme.motion.speed", json!(1.0), &cfg("win95", false)),
            Some(REASON_MOTION_STILL)
        );
        assert_eq!(
            inert("theme.motion.speed", json!(1.0), &cfg("expressive", false)),
            None
        );

        // A form and a surface it does not serve, as the meta says; the same form on a surface it serves is in effect.
        let (form, not, yes) = forms::FORMS
            .iter()
            .find_map(|m| {
                let not = forms::SURFACES.iter().find(|s| !m.serves(s))?;
                let yes = forms::SURFACES.iter().find(|s| m.serves(s))?;
                Some((m.id, *not, *yes))
            })
            .expect("some form serves only some surfaces");
        assert_eq!(
            inert(
                &format!("theme.motion.form.{not}.open"),
                json!(form),
                &cfg("expressive", false)
            ),
            Some(REASON_MOTION_SURFACE)
        );
        assert_eq!(
            inert(
                &format!("theme.motion.form.{yes}.close"),
                json!(form),
                &cfg("expressive", false)
            ),
            None
        );
        // The defaults for every surface are never refused for one surface.
        assert_eq!(
            inert(
                "theme.motion.form.open",
                json!(form),
                &cfg("expressive", false)
            ),
            None
        );
        assert_eq!(
            inert(
                &format!("theme.motion.form.{not}.open"),
                json!(""),
                &cfg("expressive", false)
            ),
            None
        );
    }

    /// I241: `settings.open {page: "bar"}` opens `layout`; every other page keeps its id, a mod's page included.
    #[test]
    fn the_bar_page_opens_layout() {
        assert_eq!(settings_page_alias("bar"), "layout");
        assert_eq!(settings_page_alias("keys"), "keys");
        assert_eq!(settings_page_alias("layout"), "layout");
        assert_eq!(settings_page_alias("mod:bar"), "mod:bar");
        assert_eq!(settings_page_alias("mods.bar"), "mods.bar");
    }

    /// A schema with one loaded mod `pics` and its free lists (I54): `folders` holds paths
    /// (`unit = "path"`), `tags` any strings; `pick` has fixed choices.
    fn free_lists() -> SchemaAdapter {
        let list = |name: &str, default: Value| {
            KeyMeta::new(format!("mods.pics.{name}"), Ty::StringList, default)
        };
        let mut folders = list("folders", json!(["~/Pictures"]));
        folders.constraints.unit = Some("path".into());
        let mut pick = list("pick", json!([]));
        pick.constraints.choices = vec![Choice {
            value: "a".into(),
            label: "a".into(),
            text: String::new(),
        }];
        SchemaAdapter {
            core: kurashi_schema::v1::registry(),
            lists: list_keys(1),
            mods: ModTable {
                mods: vec![ModSettings {
                    id: "pics".into(),
                    name: "Pics".into(),
                    loaded: true,
                    enabled: true,
                    keys: vec![folders, list("tags", json!([])), pick],
                    faces: Vec::new(),
                    panels: Vec::new(),
                    widgets: Vec::new(),
                    desks: Vec::new(),
                }],
            },
            offers: BTreeMap::new(),
        }
    }

    /// I54: a free list takes any strings; a path list only absolute and `~` paths.
    #[test]
    fn a_path_list_refuses_entries_that_are_not_paths() {
        let s = free_lists();
        let ok = |key: &str, v: Value| s.validate(key, &v);
        assert_eq!(
            ok(
                "mods.pics.folders",
                json!(["/srv/pics", "~", "~/Wallpapers"])
            ),
            Ok(())
        );
        assert_eq!(ok("mods.pics.folders", json!([])), Ok(()));
        assert_eq!(
            ok("mods.pics.folders", json!(["~/a", "Pictures/b"])),
            Err(NOT_A_PATH.into())
        );
        assert_eq!(
            ok("mods.pics.folders", json!(["~user/x"])),
            Err(NOT_A_PATH.into())
        );
        assert_eq!(ok("mods.pics.tags", json!(["Pictures", "x y"])), Ok(()));
        assert_eq!(
            ok("mods.pics.tags", json!([1])),
            Err("error.config.wrong_type".into())
        );
        // A list with choices keeps its member check and is not read from a string.
        assert_eq!(
            ok("mods.pics.pick", json!("a")),
            Err("error.config.wrong_type".into())
        );
    }

    /// I54: the old `:`-joined string of a free list (the wallpaper's `folders` before lists)
    /// passes as the list it stands for and is read as that list; a bad part is still refused.
    #[test]
    fn a_free_list_reads_its_old_colon_string_as_the_list() {
        let s = free_lists();
        let old = json!("~/Pictures/Wallpapers: /srv/pics ::");
        assert_eq!(s.validate("mods.pics.folders", &old), Ok(()));
        assert_eq!(
            s.normalised("mods.pics.folders", &old),
            Some(json!(["~/Pictures/Wallpapers", "/srv/pics"]))
        );
        assert_eq!(
            s.validate("mods.pics.folders", &json!("~/a:relative")),
            Err(NOT_A_PATH.into())
        );
        assert_eq!(s.normalised("mods.pics.folders", &json!(["/a"])), None);
        assert_eq!(s.normalised("mods.pics.pick", &json!("a")), None);
    }

    #[test]
    fn a_mod_face_is_labelled_with_the_mod_name() {
        let hub = Hub::new();
        hub.register(
            "runtime.island.main",
            json!({"faces": ["clock", "weather", "bluetooth", "volume"], "unlisted": ["media"]}),
            None,
        );
        let mods = BTreeMap::from([("weather".to_string(), "mods.weather.name".to_string())]);
        let offers = offers_now(&hub, &mods, &[], &[], &[]);
        let faces = &offers["island.faces"];
        let label = |v: &str| faces.iter().find(|o| o.value == v).map(|o| o.label.clone());
        assert_eq!(label("weather").as_deref(), Some("mods.weather.name"));
        // K68: system faces follow `island.main.system_events`, never the list, so they are no option.
        assert_eq!(label("bluetooth"), None, "system faces are not offered");
        assert_eq!(label("volume"), None, "OSD faces are not offered");
        // Row 450: a face the list leaves out is offered, so it can be added back.
        assert_eq!(label("media").as_deref(), Some("config.face.media"));
    }

    /// W29: the right sidebar offers the core sections, then the mods' panels; the left one the panels only. A panel of a
    /// mod that is off is offered disabled with its reason, so a value naming it is inert, not unjudged.
    #[test]
    fn sidebar_offers_core_sections_and_mod_panels() {
        let hub = Hub::new();
        let ai = Offer::on("mod:ai:ai", "mods.ai.name".into());
        let tasks = Offer {
            value: "mod:tasks:tasks".into(),
            label: "mods.tasks.name".into(),
            enabled: false,
            reason: Some(REASON_MOD_DISABLED.into()),
            group: None,
        };
        let offers = offers_now(&hub, &BTreeMap::new(), &[ai, tasks], &[], &[]);
        let values = |src: &str| {
            offers[src]
                .iter()
                .map(|o| o.value.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            values("sidebar.sections"),
            [
                "header",
                "toggles",
                "sliders",
                "notifications",
                "calendar",
                "media",
                "launcher",
                "settings",
                "mod:ai:ai",
                "mod:tasks:tasks"
            ]
        );
        assert_eq!(values("sidebar.tabs"), values("sidebar.sections"));
        assert_eq!(values("desktop.cards"), ["clock", "calendar", "media"]);
        let ok = |src: &str, v: Value| offered(&offers, src, &v);
        assert_eq!(ok("sidebar.tabs", json!(["mod:ai:ai"])), Some(true));
        assert_eq!(ok("sidebar.tabs", json!(["mod:tasks:tasks"])), Some(false));
        assert_eq!(ok("sidebar.tabs", json!(["mod:gone:x"])), Some(false));
        assert_eq!(
            ok("sidebar.sections", json!(["header", "media"])),
            Some(true)
        );
        assert_eq!(
            offers["sidebar.tabs"][9].json()["reason"],
            REASON_MOD_DISABLED
        );
    }
}

/// What a burst of file events touched: a config file (everything is reloaded), or only files in
/// the profiles directory (the `profiles` list is republished).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Touched {
    Config,
    Profiles,
    /// K83 (I358): a motion pack in `motion/` changed — the offers and the theme follow without a config change.
    Motion,
    /// I453: a palette file in `palettes/` changed — read again, then as for a motion pack.
    Palettes,
}

/// `profiles/<name>.toml`, or the profiles directory itself (created or removed: the list changes).
fn is_profile_event(path: &std::path::Path, profiles: &std::path::Path) -> bool {
    path == profiles
        || (path.parent() == Some(profiles) && path.extension().is_some_and(|x| x == "toml"))
}

/// Watch the config directory and reload on external edits of `config.toml` / `managed.toml`
/// (debounced; our own writes produce an empty diff). Files in `profiles/` (K27) are watched too,
/// so the `profiles` list follows them without a reconnect. The watch is recursive because
/// `profiles/` may not exist yet: a watch on it alone would have to wait for its creation. Keep the
/// returned watcher alive.
pub fn watch(store: Arc<ConfigStore>) -> notify::Result<notify::RecommendedWatcher> {
    use notify::{RecursiveMode, Watcher};
    let paths = store.paths();
    let names = [paths.user_file(), paths.managed_file()];
    let profiles = paths.user_profiles_dir();
    let motion = paths.config_dir.join("motion");
    let palettes = paths.config_dir.join(crate::palettes_user::DIR);
    let palettes_dir = palettes.clone();
    let dir = paths.config_dir.clone();
    std::fs::create_dir_all(&dir).ok();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Touched>();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(ev) = res else { return };
        // Our own reload opens the file, and inotify reports opens: without this every reload woke the next one
        // (~5 a second, ~8 % CPU idle; W33 bench). Only changes count.
        if ev.kind.is_access() {
            return;
        }
        if ev.paths.iter().any(|p| names.contains(p)) {
            let _ = tx.send(Touched::Config);
        } else if ev.paths.iter().any(|p| is_profile_event(p, &profiles)) {
            let _ = tx.send(Touched::Profiles);
        } else if ev.paths.iter().any(|p| is_profile_event(p, &motion)) {
            let _ = tx.send(Touched::Motion);
        } else if ev.paths.iter().any(|p| is_profile_event(p, &palettes)) {
            let _ = tx.send(Touched::Palettes);
        }
    })?;
    watcher.watch(&dir, RecursiveMode::Recursive)?;
    tokio::spawn(async move {
        while let Some(first) = rx.recv().await {
            // Editors write in bursts (temp file, rename, chmod): settle, then act once.
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            let mut burst = vec![first];
            while let Ok(next) = rx.try_recv() {
                burst.push(next);
            }
            // B66: every kind the burst touched is acted on; the palettes are read before the config that may name them.
            let palettes = burst.contains(&Touched::Palettes);
            if palettes {
                crate::palettes_user::reload(&palettes_dir);
            }
            if burst.contains(&Touched::Config) {
                // Reloads and publishes the whole `config` document.
                store.reload();
            } else if burst.contains(&Touched::Profiles) {
                store.publish_document();
            }
            // The packs are read again by the offers and the theme on a publish (both load them fresh).
            if palettes || burst.contains(&Touched::Motion) {
                store.packs_changed();
            }
        }
    });
    Ok(watcher)
}

/// A store over a fresh directory, for a unit test of a module that reads or holds config (rule 10: the setup was
/// copied into each such module). `tag` keeps parallel tests apart.
#[cfg(test)]
pub(crate) fn test_store(tag: &str) -> (Arc<crate::hub::Hub>, Arc<ConfigStore>) {
    let root = std::env::temp_dir().join(format!("kurashid-test-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let hub = crate::hub::Hub::new();
    let s = ConfigStore::open(
        hub.clone(),
        kurashi_schema::v1::registry(),
        kurashi_config::Paths::rooted(&root),
        kurashi_config::Options::default(),
    );
    (hub, s)
}
