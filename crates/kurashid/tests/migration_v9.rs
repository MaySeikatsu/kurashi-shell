//! Schema v9 (W108, docs/ux/light-core.md): the pointer decoration is the pointer effects mod's; `v8_to_v9` keeps what a
//! file drew — the mod switched on with the same decoration — and drops the core key.

mod migkit;

/// The file after the store opened (and migrated) it.
fn migrated(src: &str) -> toml::Table {
    let (out, _) = migkit::migrated(src, &[]);
    out.parse().unwrap_or_else(|e| panic!("{e}: {out}"))
}

fn strings(v: &toml::Value) -> Vec<&str> {
    v.as_array()
        .unwrap()
        .iter()
        .filter_map(toml::Value::as_str)
        .collect()
}

#[test]
fn a_decoration_becomes_the_mod_switched_on_with_it() {
    let doc = migrated(
        "schema_version = 8\n\n[cursor]\ntheme = true\ndecoration = \"sparkles\"\n\n[mods]\nloaded = [\"timer\"]\nenabled = [\"timer\"]\n",
    );
    assert_eq!(
        doc["schema_version"].as_integer(),
        Some(i64::from(kurashi_schema::v1::VERSION))
    );
    assert!(doc["cursor"].get("decoration").is_none(), "{doc}");
    assert_eq!(doc["cursor"]["theme"].as_bool(), Some(true));
    assert_eq!(strings(&doc["mods"]["loaded"]), ["timer", "pointer"]);
    assert_eq!(strings(&doc["mods"]["enabled"]), ["timer", "pointer"]);
    assert_eq!(
        doc["mods"]["pointer"]["decoration"].as_str(),
        Some("sparkles")
    );
}

#[test]
fn no_decoration_turns_nothing_on_and_the_key_is_gone() {
    let doc = migrated("schema_version = 8\n\n[cursor]\ndecoration = \"off\"\n");
    assert!(doc.get("cursor").is_none(), "{doc}");
    assert!(doc.get("mods").is_none(), "{doc}");
    let doc = migrated("schema_version = 8\n\n[cursor]\nsize = 32\n");
    assert_eq!(doc["cursor"]["size"].as_integer(), Some(32));
    assert!(doc.get("mods").is_none(), "{doc}");
}
