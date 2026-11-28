//! The actions (K154: each view's operation is one, so `kurashi act`, the launcher's `>` mode, a key bind and a menu row
//! reach it) and the launcher's rows (K150). The manifest declares each with its typed arguments; the daemon checks them
//! before a handler runs, so a handler reads them plainly.

use std::sync::Arc;

use kurashi_mod_api::{
    ActionError, Call, Follow, LauncherRow, ModCtx, ModError, Settings, SettingsWriter,
};
use kurashi_mod_kit::history::{downloads, make_private_dir, write_private};
use kurashi_mod_kit::texts::Texts;
use serde_json::{Value, json};

use crate::doc;
use crate::limits::{app_name, duration};
use crate::model::Day;
use crate::settings::Cfg;
use crate::shared::Shared;

pub struct Uses {
    pub panel: Call,
    /// `runtime.ui`: whether the panel is open already (`mod.panel.open` toggles it).
    pub ui: Follow,
    pub writer: SettingsWriter,
}

/// Every action of the mod, with its label's key.
pub const ACTIONS: [(&str, &str); 8] = [
    ("screentime.show", "mod-screentime.action.show"),
    ("screentime.pause", "mod-screentime.action.pause"),
    ("screentime.privacy", "mod-screentime.action.privacy"),
    ("screentime.day", "mod-screentime.action.day"),
    ("screentime.week", "mod-screentime.action.week"),
    ("screentime.export", "mod-screentime.action.export"),
    ("screentime.forget", "mod-screentime.action.forget"),
    ("screentime.limit", "mod-screentime.action.limit"),
];

type Answer = Result<Option<Value>, ActionError>;

fn invalid(key: &str) -> ActionError {
    ActionError::Invalid(format!("mod-screentime.error.{key}"))
}

/// `{on}` or, without it, the other way round.
fn flip(args: &Value, now: bool) -> bool {
    args.get("on").and_then(Value::as_bool).unwrap_or(!now)
}

/// The record as CSV, one line per figure: `date,item,value` (seconds, counts, local times; `app:<id>` per app).
pub fn csv(days: &[&Day], clock: &crate::clock::Clock) -> String {
    let mut out = String::from("date,item,value\n");
    let hm = |ms: Option<i64>| {
        ms.map(|m| {
            let min = (m - clock.midnight(clock.date_of(m))) / 60_000;
            format!("{:02}:{:02}", min / 60, min % 60)
        })
    };
    for d in days {
        let s = |ms: u64| (ms / 1000).to_string();
        let mut rows = vec![
            ("total_s", s(d.total_ms)),
            ("no_window_s", s(d.bare_ms)),
            ("kept_awake_s", s(d.awake_ms)),
            ("private_s", s(d.private_ms)),
            ("pickups", d.pickups.to_string()),
            ("unlocks", d.unlocks.to_string()),
            ("longest_s", s(d.longest_ms)),
        ];
        rows.extend(hm(d.first_ms).map(|t| ("first_use", t)));
        rows.extend(hm(d.last_ms).map(|t| ("last_use", t)));
        for (item, value) in rows {
            out.push_str(&format!("{},{item},{value}\n", d.date));
        }
        for (app, ms) in d.ranked() {
            out.push_str(&format!(
                "{},app:{},{}\n",
                d.date,
                app.replace(',', " "),
                ms / 1000
            ));
        }
    }
    out
}

async fn handle(s: Arc<Shared>, cfg: Cfg, u: Arc<Uses>, id: &'static str, a: Value) -> Answer {
    match id {
        "screentime.show" => {
            {
                let mut g = s.lock();
                g.view.tab = a["tab"].as_str().unwrap_or("day").into();
                g.view.date = a["date"].as_str().map(String::from);
                g.view.seq += 1;
            }
            s.changed();
            // An open panel stays open and turns to what was asked.
            let shown = u.ui.watch().borrow()["panel"] == "mod:screentime:screentime";
            if !shown {
                let _ = u
                    .panel
                    .call(json!({"id": "screentime", "panel": "screentime"}))
                    .await;
            }
            Ok(None)
        }
        "screentime.pause" => {
            let on = {
                let mut g = s.lock();
                g.paused = flip(&a, g.paused);
                g.paused
            };
            s.keep_state();
            s.nudge.notify_one();
            s.changed();
            Ok(Some(json!({"paused": on})))
        }
        "screentime.privacy" => {
            let hidden = {
                let mut g = s.lock();
                let on = flip(&a, g.hidden.is_some());
                g.hidden = if on {
                    Some("manual")
                } else if cfg.hide_when_sharing && g.sharing == Some(true) {
                    // Sharing goes on: the names stay hidden until it ends.
                    Some("sharing")
                } else {
                    None
                };
                g.hidden
            };
            s.keep_state();
            s.changed();
            Ok(Some(json!({"hidden": hidden.unwrap_or("")})))
        }
        "screentime.day" => {
            let date = a["date"]
                .as_str()
                .and_then(|t| s.parse(t))
                .ok_or_else(|| invalid("date"))?;
            let g = s.lock();
            let day = if date == s.today() {
                s.day_now(&g, date)
            } else {
                g.history
                    .get(date)
                    .cloned()
                    .unwrap_or_else(|| Day::new(&date.format("%Y-%m-%d").to_string()))
            };
            Ok(Some(
                json!({"day": doc::day_view(&day, &cfg, g.hidden.is_some())}),
            ))
        }
        "screentime.week" => {
            let offset = a["offset"].as_i64().unwrap_or(0).min(0);
            let g = s.lock();
            Ok(Some(
                json!({"week": doc::week_view(&s, &g, offset, g.hidden.is_some())}),
            ))
        }
        "screentime.export" => {
            let format = a["format"].as_str().unwrap_or("csv");
            let text = {
                let g = s.lock();
                let days: Vec<&Day> = g.history.values().collect();
                match format {
                    "csv" => csv(&days, &s.clock),
                    "json" => serde_json::to_string_pretty(&days).unwrap_or_default(),
                    _ => return Err(invalid("format")),
                }
            };
            let dir = s.export_to.clone().unwrap_or_else(downloads);
            if !dir.exists() {
                make_private_dir(&dir).map_err(|e| ActionError::Internal(e.to_string()))?;
            }
            let path = dir.join(format!(
                "screen-time-{}.{format}",
                s.today().format("%Y-%m-%d")
            ));
            write_private(&path, text.as_bytes())
                .map_err(|e| ActionError::Internal(e.to_string()))?;
            Ok(Some(json!({"path": path.display().to_string()})))
        }
        "screentime.forget" => {
            let app = a["app"].as_str().map(str::trim).filter(|x| !x.is_empty());
            let result = {
                let mut g = s.lock();
                match app {
                    Some(app) => {
                        // The stretch being counted is closed first, so the app's running time goes too.
                        s.step(&mut g);
                        g.history.update_all(|d| d.forget_app(app));
                        g.history.flush()
                    }
                    None => g.history.forget(),
                }
            };
            result.map_err(|e| ActionError::Internal(e.to_string()))?;
            s.changed();
            Ok(None)
        }
        "screentime.limit" => {
            let minutes = a["minutes"].as_u64().unwrap_or(0);
            match a["app"].as_str().map(str::trim).filter(|x| !x.is_empty()) {
                None => u.writer.set("daily_limit", json!(minutes)).await,
                Some(app) => {
                    let mut rows: Vec<Value> = cfg
                        .limits
                        .iter()
                        .filter(|(k, _)| k.as_str() != app)
                        .map(|(k, m)| json!({"app": k, "minutes": m}))
                        .collect();
                    if minutes > 0 {
                        rows.push(json!({"app": app, "minutes": minutes}));
                    }
                    u.writer.set("limits", Value::Array(rows)).await
                }
            }
            .map_err(|e| ActionError::Invalid(e.i18n_key().into()))?;
            Ok(None)
        }
        _ => Err(ActionError::Invalid("mod-screentime.error.unknown".into())),
    }
}

pub fn register(ctx: &mut ModCtx, shared: &Arc<Shared>, uses: Uses) -> Result<(), ModError> {
    let uses = Arc::new(uses);
    let settings: Settings = ctx.settings().clone();
    for (id, label) in ACTIONS {
        let (s, settings, uses) = (shared.clone(), settings.clone(), uses.clone());
        ctx.action(id, label, move |args: Value| {
            handle(s.clone(), Cfg::read(&settings), uses.clone(), id, args)
        })?;
    }
    Ok(())
}

/// The launcher's rows (no prefix: after the apps) for "screen time", "uptime" and an app counted today.
pub fn launcher_rows(s: &Shared, t: &Texts, query: &str) -> Vec<LauncherRow> {
    let q = query.trim().to_lowercase();
    if q.chars().count() < 3 {
        return Vec::new();
    }
    let words = |key: &str| -> bool {
        t.t(key, &[])
            .split(',')
            .map(|w| w.trim().to_lowercase())
            .any(|w| !w.is_empty() && (w.starts_with(&q) || q.starts_with(&w)))
    };
    let g = s.lock();
    let today = s.day_now(&g, s.today());
    let mut rows = Vec::new();
    let show = |key: &str, name: String, sub: String, icon: &str, args: Value| LauncherRow {
        key: key.into(),
        name,
        sub,
        icon: icon.into(),
        action: "screentime.show".into(),
        args,
    };
    if words("mod-screentime.launcher.words") {
        let mut sub = duration(t, today.total_ms);
        if today.pickups > 0 {
            sub = t.t(
                "mod-screentime.launcher.sub",
                &[("time", &sub), ("n", &today.pickups.to_string())],
            );
        }
        rows.push(show(
            "today",
            t.t("mod-screentime.launcher.today", &[]),
            sub,
            "hourglass_top",
            json!({"tab": "day"}),
        ));
    }
    if words("mod-screentime.launcher.words.uptime")
        && let Some(boot) = g.boot_ms
    {
        let up = (s.clock.now_ms() - boot).max(0) as u64;
        let days = up / 86_400_000;
        let rest = duration(t, up % 86_400_000);
        let sub = if days > 0 {
            t.t(
                "mod-screentime.launcher.uptime.days",
                &[("d", &days.to_string()), ("time", &rest)],
            )
        } else {
            rest
        };
        rows.push(show(
            "uptime",
            t.t("mod-screentime.launcher.uptime", &[]),
            sub,
            "timer",
            json!({"tab": "day"}),
        ));
    }
    if g.hidden.is_none() {
        for (app, ms) in today.ranked().into_iter().take(doc::LISTED) {
            let name = app_name(app);
            if name.to_lowercase().starts_with(&q) || app.to_lowercase().contains(&q) {
                rows.push(show(
                    &format!("app:{app}"),
                    t.t("mod-screentime.launcher.app", &[("app", &name)]),
                    t.t(
                        "mod-screentime.launcher.app.sub",
                        &[("time", &duration(t, ms))],
                    ),
                    "hourglass_top",
                    json!({"tab": "day"}),
                ));
            }
        }
    }
    rows
}
