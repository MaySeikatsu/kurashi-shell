//! An icon's file by its name. pleamar looks names up in one theme and knows nothing of the user's profile paths.

use std::path::{Path, PathBuf};

pub struct Icons {
    dirs: Vec<PathBuf>,
}

const SIZES: [&str; 12] = [
    "scalable", "64x64", "48x48", "96x96", "128x128", "256x256", "512x512", "64", "48", "32x32", "24x24",
    "symbolic",
];
const KINDS: [&str; 5] = ["apps", "devices", "status", "categories", "places"];

impl Icons {
    pub fn new() -> Self {
        let var = |name| std::env::var_os(name).map(PathBuf::from);
        let home = var("KURASHI_USER_HOME").or(var("HOME")).unwrap_or_default();
        let mut dirs =
            vec![var("KURASHI_USER_DATA").unwrap_or(home.join(".local/share")), home.join(".nix-profile/share")];
        if let Some(user) = std::env::var_os("USER") {
            dirs.push(Path::new("/etc/profiles/per-user").join(user).join("share"));
        }
        let data = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
        dirs.extend(data.split(':').map(PathBuf::from));
        dirs.push("/run/current-system/sw/share".into());
        Icons { dirs }
    }

    /// The name as it is, in lower case, and its last part (`org.gnome.Nautilus` → `nautilus`).
    pub fn find(&self, name: &str) -> Option<String> {
        let bare = name.strip_prefix("file://").unwrap_or(name);
        if bare.starts_with('/') {
            return Path::new(bare).exists().then(|| bare.to_owned());
        }
        let lower = name.to_lowercase();
        let last = lower.rsplit('.').next().unwrap_or(&lower);
        [name, &lower, last].into_iter().find_map(|n| self.named(n))
    }

    fn named(&self, name: &str) -> Option<String> {
        if name.is_empty() || name.contains('/') {
            return None;
        }
        for dir in &self.dirs {
            let mut themes: Vec<PathBuf> =
                std::fs::read_dir(dir.join("icons")).into_iter().flatten().flatten().map(|e| e.path()).collect();
            // The one every application installs to first; then whatever else is there, in a fixed order.
            themes.sort_by_key(|t| (!t.ends_with("hicolor"), t.clone()));
            for theme in themes {
                for size in SIZES {
                    for kind in KINDS {
                        for at in [theme.join(size).join(kind), theme.join(kind).join(size)] {
                            if let Some(found) = there(&at, name) {
                                return Some(found);
                            }
                        }
                    }
                }
            }
            if let Some(found) = there(&dir.join("pixmaps"), name) {
                return Some(found);
            }
        }
        None
    }
}

/// The drawing of a symbolic icon, for the scene to paint in its own ink: pleamar's tint is a fixed colour.
pub fn drawing(path: &str) -> Option<String> {
    let small = std::fs::metadata(path).is_ok_and(|m| m.len() < 64 * 1024);
    if !small || !path.ends_with("-symbolic.svg") {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    Some(text[text.find("<svg")?..].to_owned())
}

fn there(dir: &Path, name: &str) -> Option<String> {
    ["svg", "png"].iter().find_map(|ext| {
        let path = dir.join(format!("{name}.{ext}"));
        path.exists().then(|| path.to_string_lossy().into_owned())
    })
}
