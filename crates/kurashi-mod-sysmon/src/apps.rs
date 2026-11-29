//! Processes grouped by the app they belong to (W111, docs/ux/sysmon.md "The processes that matter"). A browser is
//! twenty processes and a terminal holds whatever runs in it: the question "what is eating my machine?" is answered by
//! the app, and its processes are the detail under it (GNOME Resources, Mission Center and the Windows Task Manager group
//! the same way).
//!
//! The group of a process is its **systemd scope** where it has one — `app[-<launcher>]-<id>[-<n>].scope` or
//! `app[-<launcher>]-<id>[@<n>].service`, the convention desktops and niri follow — or the user service it runs in; else
//! (no cgroup v2, a fixture, the session's own scope) its program's name. The key is read once per process (pid and
//! start time) and kept while the process lives, so a scan costs no more reads than before after its first one.

use crate::names::{self, Apps};
use crate::procs::Row;
use crate::roots::Roots;
use std::collections::HashMap;

/// How many groups the panel lists.
pub const TOP: usize = 8;
/// How many of a group's processes are named under it (the hottest first).
pub const MEMBERS: usize = 6;

/// The launchers that prefix an app's scope (`app-<launcher>-<id>-<n>.scope`).
const LAUNCHERS: &[&str] = &[
    "niri", "kurashi", "gnome", "kde", "plasma", "flatpak", "snap", "hyprland", "sway", "cosmic",
    "xfce", "mate", "budgie", "uwsm", "wayfire", "river", "labwc", "mango", "systemd",
];

/// The group keys of the processes seen, by identity (pid, start time).
#[derive(Default)]
pub struct Grouper {
    keys: HashMap<(i32, u64), String>,
}

impl Grouper {
    /// The key of every row, read for the rows not seen before; the keys of processes gone are dropped.
    pub fn keys(&mut self, roots: &Roots, rows: &[Row]) -> Vec<String> {
        let mut next = HashMap::with_capacity(rows.len());
        let out = rows
            .iter()
            .map(|r| {
                let id = (r.pid, r.start);
                let key = self
                    .keys
                    .remove(&id)
                    .unwrap_or_else(|| key_of(roots, r.pid, &r.comm));
                next.insert(id, key.clone());
                key
            })
            .collect();
        self.keys = next;
        out
    }

    /// The processes of group `key` in the last scan, as (pid, start).
    pub fn members(&self, key: &str) -> Vec<(i32, u64)> {
        let mut out: Vec<(i32, u64)> = self
            .keys
            .iter()
            .filter(|(_, k)| k.as_str() == key)
            .map(|(id, _)| *id)
            .collect();
        out.sort_unstable();
        out
    }

    /// Every key of the last scan.
    pub fn all(&self) -> impl Iterator<Item = &String> {
        self.keys.values()
    }
}

/// The group of one process: `app:<id>`, `svc:<name>` or `prog:<program>`.
pub fn key_of(roots: &Roots, pid: i32, comm: &str) -> String {
    if let Some(key) = roots
        .read(roots.proc.join(pid.to_string()).join("cgroup"))
        .and_then(|text| from_cgroup(&text))
    {
        return key;
    }
    let exe = names::exe_base(roots, pid);
    format!(
        "prog:{}",
        names::program_label(roots, pid, comm, exe.as_deref())
    )
}

/// The group a cgroup v2 line names (`0::/user.slice/…/app-niri-firefox-1234.scope`), or None when the process is in
/// no app's scope or service (the session's scope, `init.scope`, the user manager itself).
pub fn from_cgroup(text: &str) -> Option<String> {
    let path = text
        .lines()
        .find_map(|l| l.strip_prefix("0::"))
        .or_else(|| text.lines().last()?.rsplit_once(':').map(|(_, p)| p))?;
    let last = path.trim().rsplit('/').next()?;
    if let Some(rest) = last.strip_prefix("app-") {
        let id = if let Some(s) = rest.strip_suffix(".scope") {
            // `-<n>` at the end is the scope's random part.
            match s.rsplit_once('-') {
                Some((head, tail))
                    if !tail.is_empty()
                        && tail.bytes().all(|b| b.is_ascii_alphanumeric())
                        && tail.bytes().any(|b| b.is_ascii_digit()) =>
                {
                    head
                }
                _ => s,
            }
        } else {
            let s = rest.strip_suffix(".service")?;
            s.split_once('@').map_or(s, |(head, _)| head)
        };
        // `<launcher>-<id>`: the launcher is one word (an id's own dashes are escaped as \x2d). Not every app keeps
        // to it (ghostty names a tab's scope `app-ghostty-surface-transient-<n>`): a first word that is no launcher
        // is the app.
        let id = match id.split_once('-') {
            Some((first, rest)) if LAUNCHERS.contains(&first) => rest,
            Some((first, _)) => first,
            None => id,
        };
        let id = id.replace("\\x2d", "-");
        return (!id.is_empty()).then(|| format!("app:{id}"));
    }
    let service = last.strip_suffix(".service")?;
    if service.starts_with("user@") || service.is_empty() {
        return None;
    }
    // A D-Bus activated service (`dbus-:1.2-org.kde.kded6@0.service`) by its bus name.
    let service = match service.strip_prefix("dbus-:") {
        Some(rest) => rest.split_once('-').map_or(rest, |(_, name)| name),
        None => service,
    };
    let name = service.split_once('@').map_or(service, |(head, _)| head);
    Some(format!("svc:{name}"))
}

/// The name a group shows: the desktop entry's (by its id, then by its program), else the id or the program as it is.
/// `program` is the program of the group's hottest process (for an app id that names no entry).
pub fn name_of(roots: &Roots, apps: &Apps, key: &str, program: &str) -> String {
    let (kind, id) = key.split_once(':').unwrap_or(("prog", key));
    match kind {
        "app" => apps
            .name_of_id(roots, id)
            .or_else(|| apps.name_of(roots, last_segment(id)))
            .or_else(|| apps.name_of(roots, program))
            .unwrap_or_else(|| last_segment(id).to_string()),
        "svc" => id.to_string(),
        _ => apps.name_of(roots, id).unwrap_or_else(|| id.to_string()),
    }
}

/// The id an icon is looked up by (a desktop entry's id, or the program's name).
pub fn icon_id(key: &str) -> &str {
    key.split_once(':').map_or(key, |(_, id)| id)
}

/// `org.mozilla.firefox` → `firefox`.
fn last_segment(id: &str) -> &str {
    id.rsplit('.').next().unwrap_or(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_scope_names_its_app() {
        assert_eq!(
            from_cgroup(
                "0::/user.slice/user-1000.slice/user@1000.service/app.slice/app-niri-firefox-12345.scope\n"
            ),
            Some("app:firefox".into())
        );
        assert_eq!(
            from_cgroup(
                "0::/user.slice/user-1000.slice/user@1000.service/app.slice/app-flatpak-org.mozilla.firefox-4242.scope"
            ),
            Some("app:org.mozilla.firefox".into())
        );
        assert_eq!(
            from_cgroup(
                "0::/user.slice/user-1000.slice/user@1000.service/app.slice/app-gnome-org.gnome.Nautilus@a1b2.service"
            ),
            Some("app:org.gnome.Nautilus".into())
        );
        assert_eq!(
            from_cgroup("0::/user.slice/u/app.slice/app-kurashi-zen\\x2dtwilight-77.scope"),
            Some("app:zen-twilight".into())
        );
        assert_eq!(
            from_cgroup("0::/user.slice/u/app.slice/app-niri-zen-twilight-2245277.scope"),
            Some("app:zen-twilight".into())
        );
        assert_eq!(
            from_cgroup("0::/u/app.slice/app-ghostty-surface-transient-2245277.scope"),
            Some("app:ghostty".into())
        );
        assert_eq!(
            from_cgroup("0::/u/app.slice/app-vesktop-12.scope"),
            Some("app:vesktop".into())
        );
        assert_eq!(
            from_cgroup("0::/u/app.slice/app-blueman@autostart.service"),
            Some("app:blueman".into())
        );
        assert_eq!(from_cgroup("0::/u/app.slice/run-p77-i78.scope"), None);
        assert_eq!(
            from_cgroup("0::/u/session.slice/dbus-:1.2-org.kde.kded6@0.service"),
            Some("svc:org.kde.kded6".into())
        );
    }

    #[test]
    fn a_user_service_is_its_own_group_and_the_session_scope_is_none() {
        assert_eq!(
            from_cgroup(
                "0::/user.slice/user-1000.slice/user@1000.service/session.slice/pipewire.service"
            ),
            Some("svc:pipewire".into())
        );
        assert_eq!(
            from_cgroup("0::/user.slice/user-1000.slice/session-2.scope"),
            None
        );
        assert_eq!(from_cgroup("0::/init.scope"), None);
        assert_eq!(
            from_cgroup("0::/user.slice/user-1000.slice/user@1000.service/init.scope"),
            None
        );
    }

    #[test]
    fn a_process_without_a_cgroup_is_grouped_by_its_program() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("77");
        std::fs::create_dir_all(&p).unwrap();
        let roots = Roots::new(dir.path(), dir.path(), 1000);
        assert_eq!(key_of(&roots, 77, "stress"), "prog:stress");
    }
}
