//! What the migration tests share (rule 10): a config file written as an older schema, opened by the store (which
//! migrates it), and read back.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use kurashi_config::{Options, Paths};
use kurashid::Hub;
use kurashid::config::ConfigStore;

fn root() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!("kurashid-mig-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("config")).unwrap();
    root
}

/// The file after the store opened (and migrated) it, and the store's effective values for `keys`.
pub fn migrated(src: &str, keys: &[&str]) -> (String, Vec<serde_json::Value>) {
    let root = root();
    let paths = Paths::rooted(&root);
    std::fs::write(paths.user_file(), src).unwrap();
    let store = ConfigStore::open(
        Hub::new(),
        kurashi_schema::v1::registry(),
        Paths::rooted(&root),
        Options::default(),
    );
    let values = keys
        .iter()
        .map(|k| store.get(k, None).unwrap().value)
        .collect();
    let out = std::fs::read_to_string(paths.user_file()).unwrap();
    let _ = std::fs::remove_dir_all(&root);
    (out, values)
}

/// The file after the store opened (and migrated) it, as a table (the mod-move migrations v8, v9).
#[allow(dead_code)] // (not every migration test reads the file as a table)
pub fn migrated_table(src: &str) -> toml::Table {
    let (out, _) = migrated(src, &[]);
    out.parse().unwrap_or_else(|e| panic!("{e}: {out}"))
}

/// A string list of the migrated file (`mods.enabled`, a desk column).
#[allow(dead_code)]
pub fn strings(v: &toml::Value) -> Vec<&str> {
    v.as_array()
        .unwrap()
        .iter()
        .filter_map(toml::Value::as_str)
        .collect()
}
