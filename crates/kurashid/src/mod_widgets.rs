//! Each mod's bar widget is an entry of its own (K179; session 38, the user: "there shouldn't be an 'Other mods' widget,
//! but instead each mod should get their own pinnable widget").
//!
//! The `mods` catch-all of K71 (every enabled mod widget no list names) is retired: where a list still holds it, it is
//! replaced by the widgets it showed, at its place. A mod switched on gets its widgets added **once**, after the last mod
//! widget on a bar (else after the volume, else before the clock, else at the end of the first bar); from then on the
//! list is the user's — a widget taken out stays out, and Settings lists it as not placed (Shōjiki) with its offer to
//! pin it. Which widgets were offered their place is a record in the state dir, not a setting.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use kurashi_core::Source;
use kurashi_ipc::ApplyOp;
use kurashi_layout::{Edge, MODS, ModWidgets, ZONES};
use serde_json::{Value, json};

use crate::config::ConfigStore;
use crate::hub::Hub;

/// The four edges' three zones (`edges.<edge>.<zone>`), in `Edge::ALL` and `ZONES` order.
pub type Edges = [[Vec<String>; 3]; 4];

fn entry(id: &str, widget: &str) -> String {
    format!("mod:{id}:{widget}")
}

fn named(edges: &Edges) -> BTreeSet<String> {
    edges.iter().flatten().flatten().cloned().collect()
}

/// Where a newly placed widget goes: after the last mod widget on a bar, else after the volume, else before the clock,
/// else at the end of the first bar's end zone (the top's end without a bar).
fn spot(edges: &Edges, bars: [bool; 4]) -> (usize, usize, usize) {
    let order: Vec<usize> = (0..4)
        .filter(|e| bars[*e])
        .chain((0..4).filter(|e| !bars[*e]))
        .collect();
    let find = |pred: &dyn Fn(&String) -> bool, last: bool| {
        order.iter().find_map(|&e| {
            let hits: Vec<(usize, usize)> = (0..3)
                .flat_map(|z| {
                    edges[e][z]
                        .iter()
                        .enumerate()
                        .filter(|(_, m)| pred(m))
                        .map(move |(i, _)| (z, i))
                })
                .collect();
            let hit = if last { hits.last() } else { hits.first() };
            hit.map(|&(z, i)| (e, z, i))
        })
    };
    if let Some((e, z, i)) = find(&|m| m.starts_with("mod:"), true) {
        return (e, z, i + 1);
    }
    if let Some((e, z, i)) = find(&|m| m == "volume", false) {
        return (e, z, i + 1);
    }
    if let Some(at) = find(&|m| m == "clock", false) {
        return at;
    }
    let e = order[0];
    (e, 2, edges[e][2].len())
}

/// Places the enabled mods' widgets in `edges` and records them (`mod:<id>:<widget>`) in `placed`; true when `edges`
/// changed.
///
/// `first`: no record yet (the first start with this rule). `kept_out`: the user had taken the catch-all out of their
/// lists, so on that first start the widgets it no longer showed stay where they were (not placed).
pub fn place(
    edges: &mut Edges,
    bars: [bool; 4],
    mods: &[ModWidgets],
    placed: &mut BTreeSet<String>,
    first: bool,
    kept_out: bool,
) -> bool {
    let enabled: Vec<&ModWidgets> = mods
        .iter()
        .filter(|m| m.enabled && !m.widgets.is_empty())
        .collect();
    let mut changed = false;
    // The catch-all, where it stands: the widgets it showed take its place (the first one; a second showed nothing).
    let at = edges.iter().enumerate().find_map(|(e, zones)| {
        zones
            .iter()
            .enumerate()
            .find_map(|(z, l)| l.iter().position(|m| m == MODS).map(|i| (e, z, i)))
    });
    if let Some((e, z, i)) = at {
        let names = named(edges);
        let shown: Vec<String> = enabled
            .iter()
            .flat_map(|m| m.widgets.iter().map(|w| entry(&m.id, w)))
            .filter(|w| !names.contains(w))
            .collect();
        edges[e][z].splice(i..=i, shown);
        for l in edges.iter_mut().flatten() {
            l.retain(|m| m != MODS);
        }
        placed.extend(
            enabled
                .iter()
                .flat_map(|m| m.widgets.iter().map(|w| entry(&m.id, w))),
        );
        changed = true;
    }
    for m in enabled {
        // Recorded per widget: a mod that gains a widget in an update gets it placed once too.
        let fresh: Vec<String> = m
            .widgets
            .iter()
            .map(|w| entry(&m.id, w))
            .filter(|w| placed.insert(w.clone()))
            .collect();
        if fresh.is_empty() || (first && kept_out) {
            continue;
        }
        let names = named(edges);
        let missing: Vec<String> = fresh.into_iter().filter(|w| !names.contains(w)).collect();
        if missing.is_empty() {
            continue;
        }
        let (e, z, i) = spot(edges, bars);
        edges[e][z].splice(i..i, missing);
        changed = true;
    }
    changed
}

/// The record: the widgets (`mod:<id>:<widget>`) that were offered their place. `None` before the first start with this rule.
fn read(path: &Path) -> Option<BTreeSet<String>> {
    let text = std::fs::read_to_string(path).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    Some(
        v["placed"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m.as_str().map(str::to_owned))
            .collect(),
    )
}

fn write(path: &Path, placed: &BTreeSet<String>) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("tmp");
    let body = json!({ "placed": placed }).to_string();
    if std::fs::write(&tmp, body).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

/// One pass: the mods as the `mods` document has them against the global edge lists and the record.
pub fn run(hub: &Hub, store: &ConfigStore, record: &Path) {
    let Ok((_, doc)) = hub.snapshot("mods") else {
        return;
    };
    let mods = crate::wiring::layout_mods_of(&doc);
    if mods.is_empty() {
        return;
    }
    let get = |k: &str| store.get(k, None);
    let mut edges: Edges = Default::default();
    let mut bars = [false; 4];
    for (e, edge) in Edge::ALL.iter().enumerate() {
        bars[e] = get(&format!("edges.{}.bar", edge.name())).is_some_and(|p| p.value == true);
        for (z, zone) in ZONES.iter().enumerate() {
            edges[e][z] = get(&format!("edges.{}.{zone}", edge.name()))
                .and_then(|p| serde_json::from_value(p.value).ok())
                .unwrap_or_default();
        }
    }
    let known = read(record);
    let first = known.is_none();
    let mut placed = known.unwrap_or_default();
    let before_placed = placed.clone();
    // The old default held the catch-all in the top's end: a list the user set without it means they took it out.
    let kept_out = !named(&edges).contains(MODS)
        && get("edges.top.end").is_some_and(|p| p.source != Source::Default);
    let before = edges.clone();
    if place(&mut edges, bars, &mods, &mut placed, first, kept_out) {
        let mut ops = Vec::new();
        for (e, edge) in Edge::ALL.iter().enumerate() {
            for (z, zone) in ZONES.iter().enumerate() {
                if edges[e][z] != before[e][z] {
                    ops.push(ApplyOp::Set {
                        set: format!("edges.{}.{zone}", edge.name()),
                        value: json!(edges[e][z]),
                        output: None,
                    });
                }
            }
        }
        if let Err(errs) = store.apply(&ops) {
            tracing::warn!(
                ?errs,
                "mod widgets: the bar's lists could not take the mods' widgets"
            );
        }
    }
    if first || placed != before_placed {
        write(record, &placed);
    }
}

/// Follows the `mods` document for the daemon's life: a pass at start and one per change of the mods.
pub fn follow(hub: Arc<Hub>, store: Arc<ConfigStore>, record: PathBuf) {
    let Ok(rt) = tokio::runtime::Handle::try_current() else {
        return;
    };
    let mut rx = hub.events();
    run(&hub, &store, &record);
    rt.spawn(async move {
        loop {
            match rx.recv().await {
                Ok(m) => match &*m {
                    kurashi_ipc::ServerMsg::Patch { doc, .. }
                    | kurashi_ipc::ServerMsg::Snap { doc, .. }
                        if doc == "mods" => {}
                    _ => continue,
                },
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
            }
            run(&hub, &store, &record);
        }
    });
}

/// The record's place: `$XDG_STATE_HOME/kurashi/mod-widgets.json`.
pub fn record_path() -> PathBuf {
    crate::xdg_dir("state").join("mod-widgets.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: &str, on: bool) -> ModWidgets {
        ModWidgets {
            id: id.into(),
            enabled: on,
            widgets: vec![id.into()],
        }
    }

    fn top(end: &[&str]) -> Edges {
        let mut e: Edges = Default::default();
        e[0][0] = vec!["workspaces".into()];
        e[0][2] = end.iter().map(|s| (*s).to_string()).collect();
        e
    }

    const BARS: [bool; 4] = [true, false, false, false];

    #[test]
    fn the_catch_all_becomes_each_widget_at_its_place() {
        let mut e = top(&["volume", "mods", "clock"]);
        e[0][0].push("mod:timer:timer".into());
        let mut placed = BTreeSet::new();
        let mods = [m("timer", true), m("weather", true), m("anki", false)];
        assert!(place(&mut e, BARS, &mods, &mut placed, true, false));
        assert_eq!(e[0][2], ["volume", "mod:weather:weather", "clock"]);
        assert_eq!(e[0][0], ["workspaces", "mod:timer:timer"]);
        assert!(placed.contains("mod:weather:weather") && placed.contains("mod:timer:timer"));
        assert!(!placed.contains("mod:anki:anki"));
    }

    #[test]
    fn a_mod_switched_on_is_added_once_then_the_list_is_the_users() {
        let mut e = top(&["volume", "mod:timer:timer", "clock"]);
        let mut placed: BTreeSet<String> = ["mod:timer:timer".to_string()].into();
        let mut mods = vec![m("timer", true), m("anki", true)];
        assert!(place(&mut e, BARS, &mods, &mut placed, false, false));
        assert_eq!(
            e[0][2],
            ["volume", "mod:timer:timer", "mod:anki:anki", "clock"]
        );
        // Taken out by the user: it stays out, also after the mod goes off and on again.
        e[0][2].retain(|x| x != "mod:anki:anki");
        mods[1].enabled = false;
        assert!(!place(&mut e, BARS, &mods, &mut placed, false, false));
        mods[1].enabled = true;
        assert!(!place(&mut e, BARS, &mods, &mut placed, false, false));
        assert_eq!(e[0][2], ["volume", "mod:timer:timer", "clock"]);
    }

    #[test]
    fn without_a_mod_widget_the_first_goes_after_the_volume_or_before_the_clock() {
        let mut e = top(&["volume", "recorder", "clock"]);
        let mut placed = BTreeSet::new();
        place(&mut e, BARS, &[m("anki", true)], &mut placed, false, false);
        assert_eq!(e[0][2], ["volume", "mod:anki:anki", "recorder", "clock"]);
        let mut e = top(&["keyboard", "clock"]);
        let mut placed = BTreeSet::new();
        place(&mut e, BARS, &[m("anki", true)], &mut placed, false, false);
        assert_eq!(e[0][2], ["keyboard", "mod:anki:anki", "clock"]);
        let mut e = top(&["tray"]);
        let mut placed = BTreeSet::new();
        place(&mut e, BARS, &[m("anki", true)], &mut placed, false, false);
        assert_eq!(e[0][2], ["tray", "mod:anki:anki"]);
    }

    #[test]
    fn a_user_who_had_taken_the_catch_all_out_keeps_their_bar_on_the_first_start() {
        let mut e = top(&["volume", "clock"]);
        let mut placed = BTreeSet::new();
        assert!(!place(
            &mut e,
            BARS,
            &[m("anki", true)],
            &mut placed,
            true,
            true
        ));
        assert_eq!(e[0][2], ["volume", "clock"]);
        assert!(placed.contains("mod:anki:anki"));
    }

    #[test]
    fn a_widget_a_mod_gains_in_an_update_is_placed_once() {
        let mut e = top(&["volume", "mod:timer:timer", "clock"]);
        let mut placed: BTreeSet<String> = ["mod:timer:timer".to_string()].into();
        let timer = ModWidgets {
            id: "timer".into(),
            enabled: true,
            widgets: vec!["timer".into(), "pomodoro".into()],
        };
        assert!(place(&mut e, BARS, &[timer], &mut placed, false, false));
        assert_eq!(
            e[0][2],
            ["volume", "mod:timer:timer", "mod:timer:pomodoro", "clock"]
        );
    }

    #[test]
    fn a_widget_named_anywhere_is_not_added_again() {
        let mut e = top(&["volume", "clock"]);
        e[2][0] = vec!["mod:anki:anki".into()];
        let mut placed = BTreeSet::new();
        assert!(!place(
            &mut e,
            BARS,
            &[m("anki", true)],
            &mut placed,
            false,
            false
        ));
        assert!(placed.contains("mod:anki:anki"));
    }

    #[test]
    fn the_store_takes_the_widgets_and_the_record_holds_the_mods() {
        let (hub, store) = crate::config::test_store("mod-widgets");
        let record = std::env::temp_dir().join(format!("kurashid-mw-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&record);
        hub.register(
            "mods",
            json!({"mods": [{"id": "anki", "state": "enabled", "provides": ["widget:anki"]}]}),
            None,
        );
        run(&hub, &store, &record);
        let end: Vec<String> =
            serde_json::from_value(store.get("edges.top.end", None).unwrap().value).unwrap();
        assert!(end.contains(&"mod:anki:anki".to_string()), "{end:?}");
        assert!(!end.contains(&MODS.to_string()));
        assert_eq!(read(&record).unwrap(), ["mod:anki:anki".to_string()].into());
        let _ = std::fs::remove_file(&record);
    }
}
