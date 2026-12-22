//! Writes the levels of the view tree (ui/level.slint.in) and compiles them.

use std::{fmt::Write, path::PathBuf};

/// How deep a view may be. A component of Slint cannot contain itself, so each level is one of its own.
const DEPTH: usize = 12;

/// The template without what stands between `//kids` and `//end`: the deepest level has none.
fn childless(level: &str) -> String {
    let mut out = String::new();
    let mut kids = false;
    for line in level.lines() {
        match line.trim() {
            "//kids" => kids = true,
            "//end" => kids = false,
            _ if kids => {}
            _ => out += &format!("{line}\n"),
        }
    }
    out
}

fn main() {
    println!("cargo:rerun-if-changed=ui");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let level = std::fs::read_to_string("ui/level.slint.in").unwrap();
    let last = childless(&level);
    let ui = std::env::current_dir().unwrap().join("ui");
    let mut tree = String::from(
        "import { Skin, Leaf, Kit, LeafView, Press, Scroller, Tab, Stands } from \"kit.slint\";\nexport { Kit }\n\n",
    );
    let mut levels = format!(
        "pub const DEPTH: usize = {DEPTH};\n#[macro_export]\nmacro_rules! levels {{ ($level:ident $last:ident) => {{\n"
    );
    for k in (0..=DEPTH).rev() {
        let level = if k == DEPTH { &last } else { &level };
        // (the whole tree lies in nothing)
        let level = if k == 0 { level.split("component Free").next().unwrap() } else { level };
        tree += &level.replace("@K@", &k.to_string()).replace("@N@", &(k + 1).to_string());
        tree += "\n";
        if k == DEPTH {
            writeln!(levels, "$last!(Node{k});").unwrap();
        } else {
            writeln!(levels, "$level!(Node{k}, Node{});", k + 1).unwrap();
        }
    }
    tree += "export component Surface inherits Window {
    no-frame: true;
    background: transparent;
    in property <Node0> tree;
    in property <string> family <=> self.default-font-family;
    View0 { n: root.tree; width: root.width; height: root.height; }
}
";
    let path = out.join("tree.slint");
    std::fs::write(&path, tree).unwrap();
    let config = slint_build::CompilerConfiguration::new().with_include_paths(vec![ui]).with_edition((1, 19));
    slint_build::compile_with_config(path, config).unwrap();
    levels += "} }\n";
    std::fs::write(out.join("levels.rs"), levels).unwrap();
}
