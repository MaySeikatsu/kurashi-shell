//! K167: what a saved profile carries beside the settings, in its `_profile` table.
//!
//! - `files`: the packs of the user's own that the saved state names (a palette, a style, a look, a motion pack made in
//!   Settings or by hand, under `~/.config/kurashi/<folder>/`), so a machine that lacks them shows the same thing.
//!   A pack a pack names (a style's look and palette, a recipe's motion, a motion pack's base) comes along.
//! - `state`: the mods' own state (`profile:<name>`, `ModCtx::profile`), keyed `<mod>:<name>`: the wallpaper's pictures.
//!
//! A load writes `files` back before the settings take effect. A file already there with other text is kept beside as
//! `<file>.bak-<date>` (the profile is what the user asked for; nothing of theirs is lost).

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Map, Value};

/// Where a profile's own state lives in its `_profile` table.
pub const FILES: &str = "files";
pub const STATE: &str = "state";

/// The keys whose value names a pack the user may have made, and the folder (under the config dir) it lives in.
const PACK_KEYS: [(&str, &str); 4] = [
    ("theme.style", "styles"),
    ("theme.look", "looks"),
    ("theme.colors.palette", "palettes"),
    ("theme.motion.profile", "motion"),
];

/// Bounds the walk over packs that name packs (a cycle is cut by the visited set already).
const MAX_FILES: usize = 32;

fn folder_of_key(key: &str) -> Option<&'static str> {
    PACK_KEYS.iter().find(|(k, _)| *k == key).map(|(_, d)| *d)
}

/// The packs one pack file names: its top-level `look`, `palette` (and a motion pack's `base`), and the pack keys its
/// `[recipe]` sets.
fn named_by(folder: &str, text: &str) -> Vec<(&'static str, String)> {
    let Ok(doc) = text.parse::<toml::Table>() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut top = |field: &str, to: &'static str| {
        if let Some(name) = doc.get(field).and_then(toml::Value::as_str) {
            out.push((to, name.to_string()));
        }
    };
    top("look", "looks");
    top("palette", "palettes");
    if folder == "motion" {
        top("base", "motion");
    }
    if let Some(recipe) = doc.get("recipe").and_then(toml::Value::as_table) {
        for (key, v) in recipe {
            if let (Some(to), Some(name)) = (folder_of_key(key), v.as_str()) {
                out.push((to, name.to_string()));
            }
        }
    }
    out
}

/// A pack name that stays inside its folder.
fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains(['/', '\\', '\0'])
        && name.len() <= 128
}

/// A `files` entry's path, `<folder>/<name>.toml`, checked: a profile from elsewhere writes nothing outside the
/// four pack folders.
fn safe_rel(rel: &str) -> bool {
    let Some((folder, file)) = rel.split_once('/') else {
        return false;
    };
    PACK_KEYS.iter().any(|(_, d)| *d == folder) && file.strip_suffix(".toml").is_some_and(safe_name)
}

/// The user's own packs that the values in effect name (`value_of` answers a key's value), with the packs they name,
/// as `{"<folder>/<name>.toml": text}`. A name the user has no file for is bundled: nothing to carry.
pub fn capture_files(
    config_dir: &Path,
    value_of: impl Fn(&str) -> Option<Value>,
) -> Map<String, Value> {
    let mut queue: Vec<(&'static str, String)> = PACK_KEYS
        .iter()
        .filter_map(|(key, folder)| {
            let v = value_of(key)?;
            Some((*folder, v.as_str()?.to_string()))
        })
        .collect();
    let mut seen = BTreeSet::new();
    let mut files = Map::new();
    while let Some((folder, name)) = queue.pop() {
        if !safe_name(&name) || !seen.insert((folder, name.clone())) || files.len() >= MAX_FILES {
            continue;
        }
        let rel = format!("{folder}/{name}.toml");
        let Ok(text) = std::fs::read_to_string(config_dir.join(&rel)) else {
            continue;
        };
        queue.extend(named_by(folder, &text));
        files.insert(rel, Value::String(text));
    }
    files
}

/// Writes a loaded profile's `files` under `config_dir` (K167). A file with the same text is left; one with other
/// text is kept beside as `<file>.bak-<date>` first. Answers the paths written (relative), and the entries refused or
/// not written with why.
pub fn restore_files(
    config_dir: &Path,
    files: &Map<String, Value>,
) -> (Vec<String>, Vec<(String, String)>) {
    let mut written = Vec::new();
    let mut refused = Vec::new();
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    for (rel, text) in files {
        let Some(text) = text.as_str().filter(|_| safe_rel(rel)) else {
            refused.push((rel.clone(), "config.profile.file_refused".to_string()));
            continue;
        };
        let path = config_dir.join(rel);
        match std::fs::read_to_string(&path) {
            Ok(now) if now == text => continue,
            Ok(_) => {
                let backup = path.with_file_name(format!(
                    "{}.bak-{stamp}",
                    path.file_name().and_then(|n| n.to_str()).unwrap_or("pack")
                ));
                if std::fs::rename(&path, &backup).is_err() {
                    refused.push((rel.clone(), "config.profile.file_unwritable".to_string()));
                    continue;
                }
            }
            Err(_) => {}
        }
        let ok = path
            .parent()
            .is_some_and(|dir| std::fs::create_dir_all(dir).is_ok())
            && std::fs::write(&path, text).is_ok();
        if ok {
            written.push(rel.clone());
        } else {
            refused.push((rel.clone(), "config.profile.file_unwritable".to_string()));
        }
    }
    (written, refused)
}

/// `v` with every string that starts with `~/` made absolute under `home`: a profile from another machine names the
/// home folder that way (`Config::export_profile`); a mod's restore gets paths it can open.
pub fn expand_home(v: &Value, home: Option<&Path>) -> Value {
    let Some(home) = home else {
        return v.clone();
    };
    match v {
        Value::String(s) => match s.strip_prefix("~/") {
            Some(rest) => Value::String(home.join(rest).display().to_string()),
            None => v.clone(),
        },
        Value::Array(a) => Value::Array(a.iter().map(|x| expand_home(x, Some(home))).collect()),
        Value::Object(m) => Value::Object(
            m.iter()
                .map(|(k, x)| (k.clone(), expand_home(x, Some(home))))
                .collect(),
        ),
        _ => v.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_style_brings_its_look_and_palette_and_bundled_names_stay_out() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("styles")).unwrap();
        std::fs::create_dir_all(root.join("palettes")).unwrap();
        std::fs::write(
            root.join("styles/mine.toml"),
            "name = \"mine\"\nlook = \"kami\"\npalette = \"wa\"\n[recipe]\n\"theme.motion.profile\" = \"calm\"\n",
        )
        .unwrap();
        std::fs::write(root.join("palettes/wa.toml"), "name = \"wa\"\n").unwrap();
        let files = capture_files(root, |key| match key {
            "theme.style" => Some(json!("mine")),
            "theme.look" => Some(json!("kami")),
            _ => None,
        });
        let keys: Vec<&str> = files.keys().map(String::as_str).collect();
        assert_eq!(keys, ["palettes/wa.toml", "styles/mine.toml"]);
    }

    #[test]
    fn a_restore_keeps_a_different_file_beside_and_refuses_paths_outside_the_packs() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("palettes")).unwrap();
        std::fs::write(root.join("palettes/wa.toml"), "old").unwrap();
        let files = json!({
            "palettes/wa.toml": "new",
            "styles/same.toml": "s",
            "../config.toml": "x",
            "palettes/../../evil.toml": "x",
        });
        let (written, refused) = restore_files(root, files.as_object().unwrap());
        assert_eq!(written, ["palettes/wa.toml", "styles/same.toml"]);
        assert_eq!(refused.len(), 2);
        assert_eq!(
            std::fs::read_to_string(root.join("palettes/wa.toml")).unwrap(),
            "new"
        );
        let backups = std::fs::read_dir(root.join("palettes"))
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("wa.toml.bak-"))
            .count();
        assert_eq!(backups, 1);
        assert!(!root.join("config.toml").exists());
        // The same text again: nothing written, no second backup.
        let (written, _) = restore_files(root, files.as_object().unwrap());
        assert!(written.is_empty());
    }

    #[test]
    fn home_paths_come_back_absolute() {
        let v = expand_home(
            &json!({"all": "~/Pictures/a.jpg", "outputs": {"DP-1": "/srv/b.png"}}),
            Some(Path::new("/home/u")),
        );
        assert_eq!(
            v,
            json!({"all": "/home/u/Pictures/a.jpg", "outputs": {"DP-1": "/srv/b.png"}})
        );
    }
}
