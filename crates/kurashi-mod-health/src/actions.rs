//! The actions (K154: every view's operation is one, so `kurashi act`, the launcher and a key bind reach each) and the
//! launcher's rows (`> sleep`, `> hrv`, `> last run` answer in the launcher; K150).

use std::sync::Arc;

use kurashi_mod_api::{
    ActionError, Call, Follow, LauncherRow, ModCtx, ModError, Settings, SettingsWriter,
};
use kurashi_mod_kit::texts::Texts;
use serde_json::{Value, json};

use crate::garmin::Fault;
use crate::jobs;
use crate::settings::Cfg;
use crate::shared::{Shared, pattern};

/// What the actions use beyond the mod's own.
pub struct Uses {
    pub panel: Call,
    pub timer: Call,
    pub nightlight: Call,
    pub ai: Call,
    pub ai_doc: Follow,
    pub weather: Follow,
    pub calendar: Follow,
    /// The mod's own settings: giving Garmin's key switches the source to it.
    pub writer: SettingsWriter,
}

/// The panel's tabs.
pub const TABS: [&str; 5] = ["today", "sleep", "training", "trends", "week"];

fn arg_bool(args: &Value, key: &str, current: bool) -> Result<bool, ActionError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(!current),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(ActionError::Invalid("mod-health.error.args".into())),
    }
}

fn ok() -> Result<Option<Value>, ActionError> {
    Ok(None)
}

/// Where an export goes: the user's Downloads folder when there is one, else their home.
fn export_dir() -> std::path::PathBuf {
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let dl = std::env::var_os("XDG_DOWNLOAD_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| home.join("Downloads"));
    if dl.is_dir() { dl } else { home }
}

/// The question for the AI mod: the week in figures (no raw series, no names), and the user's words.
pub fn ask_prompt(doc: &Value, question: &str) -> String {
    let w = &doc["week"];
    let mut lines = vec![
        "You help me read my own health figures from my watch. Be brief, concrete and kind; do not diagnose.".to_string(),
        format!("My last 7 days ({} to {}), with the 7 days before in brackets:", w["from"].as_str().unwrap_or(""), w["to"].as_str().unwrap_or("")),
    ];
    for r in w["rows"].as_array().into_iter().flatten() {
        lines.push(format!(
            "- {}: {} ({}) {}",
            r["id"].as_str().unwrap_or(""),
            r["now"],
            r["before"],
            r["unit"].as_str().unwrap_or("")
        ));
    }
    lines.push(format!(
        "- stress by weekday Mon..Sun: {}",
        w["stress_by_weekday"]
    ));
    lines.push(format!(
        "- runs: {}, {} km ({} km)",
        w["runs"], w["km"], w["km_before"]
    ));
    for p in doc["patterns"]["items"].as_array().into_iter().flatten() {
        lines.push(format!(
            "- pattern {}: {} vs {} (n = {} vs {})",
            p["id"].as_str().unwrap_or(""),
            p["a"]["a"],
            p["a"]["b"],
            p["a"]["na"],
            p["a"]["nb"]
        ));
    }
    lines.push(String::new());
    lines.push(format!("My question: {question}"));
    lines.join("\n")
}

pub fn register(ctx: &mut ModCtx, shared: &Arc<Shared>, uses: Arc<Uses>) -> Result<(), ModError> {
    let settings = ctx.settings().clone();
    macro_rules! act {
        ($id:literal, $label:literal, |$s:ident, $cfg:ident, $args:ident, $uses:ident| $body:expr) => {{
            let s = shared.clone();
            let settings: Settings = settings.clone();
            let uses = uses.clone();
            ctx.action($id, $label, move |$args: Value| {
                let $s = s.clone();
                let $cfg = Cfg::read(&settings);
                let $uses = uses.clone();
                async move {
                    let _ = &$uses;
                    $body
                }
            })?;
        }};
    }

    act!(
        "health.refresh",
        "mod-health.action.refresh",
        |s, cfg, _a, _u| {
            s.sync(&cfg).await;
            ok()
        }
    );
    act!("health.live", "mod-health.action.live", |s, _cfg, a, _u| {
        let on = arg_bool(&a, "on", s.lock().live.manual)?;
        s.lock().live.manual = on;
        s.live_wake.notify_one();
        s.live_changed();
        Ok(Some(json!({"on": on})))
    });
    act!("health.show", "mod-health.action.show", |s, _cfg, a, u| {
        let tab = a["tab"].as_str().unwrap_or("today");
        if !TABS.contains(&tab) {
            return Err(ActionError::Invalid("mod-health.error.tab".into()));
        }
        s.lock().view = (
            tab.to_string(),
            a["activity"].as_str().unwrap_or("").to_string(),
        );
        s.live_changed();
        u.panel
            .call(json!({"id": "health", "panel": "health"}))
            .await?;
        ok()
    });
    act!(
        "health.breath.start",
        "mod-health.action.breath",
        |s, _cfg, a, _u| {
            let name = a["pattern"].as_str().unwrap_or("even");
            if pattern(name).is_none() {
                return Err(ActionError::Invalid("mod-health.error.pattern".into()));
            }
            let rounds = a["rounds"].as_u64().unwrap_or(6) as u32;
            jobs::start_breath(&s, name, rounds);
            ok()
        }
    );
    act!(
        "health.breath.stop",
        "mod-health.action.breath_stop",
        |s, _cfg, _a, _u| {
            jobs::end_breath(&s);
            ok()
        }
    );
    act!(
        "health.break.snooze",
        "mod-health.action.snooze",
        |s, _cfg, a, _u| {
            let minutes = a["minutes"].as_i64().unwrap_or(60).clamp(5, 240);
            jobs::snooze(&s, minutes);
            ok()
        }
    );
    act!(
        "health.break.off",
        "mod-health.action.break_off",
        |s, _cfg, _a, u| {
            jobs::answer_break(&s, &u.timer, "off").await;
            ok()
        }
    );
    act!(
        "health.break.dismiss",
        "mod-health.action.dismiss",
        |s, _cfg, _a, u| {
            jobs::answer_break(&s, &u.timer, "dismiss").await;
            ok()
        }
    );
    act!(
        "health.break.pause",
        "mod-health.action.pause",
        |s, _cfg, _a, u| {
            jobs::answer_break(&s, &u.timer, "pause").await;
            ok()
        }
    );
    act!(
        "health.walk.go",
        "mod-health.action.walk_go",
        |s, _cfg, _a, u| {
            jobs::answer_walk(&s, &u.timer, true).await;
            ok()
        }
    );
    act!(
        "health.winddown.warm",
        "mod-health.action.warm",
        |s, _cfg, _a, u| {
            jobs::answer_winddown(&s, &u.nightlight, true).await;
            ok()
        }
    );
    act!(
        "health.brief.show",
        "mod-health.action.brief",
        |s, cfg, _a, u| {
            if s.sync_due(&cfg) {
                s.sync(&cfg).await;
            }
            let weather = u.weather.watch().borrow().clone();
            let cal = u.calendar.watch().borrow().clone();
            let b = jobs_brief(&s, &weather, &cal);
            s.lock().brief = Some(b);
            s.live_changed();
            jobs::update_face(&s);
            ok()
        }
    );
    act!(
        "health.brief.dismiss",
        "mod-health.action.dismiss",
        |s, _cfg, _a, _u| {
            s.lock().brief = None;
            s.live_changed();
            jobs::update_face(&s);
            ok()
        }
    );
    act!(
        "health.walk.dismiss",
        "mod-health.action.dismiss",
        |s, _cfg, _a, u| {
            jobs::answer_walk(&s, &u.timer, false).await;
            ok()
        }
    );
    act!(
        "health.winddown.dismiss",
        "mod-health.action.dismiss",
        |s, _cfg, _a, u| {
            jobs::answer_winddown(&s, &u.nightlight, false).await;
            ok()
        }
    );
    act!(
        "health.privacy",
        "mod-health.action.privacy",
        |s, _cfg, a, _u| {
            let hidden = s.lock().hidden.is_some();
            let on = arg_bool(&a, "on", hidden)?;
            s.lock().hidden = on.then_some("manual");
            s.live_changed();
            Ok(Some(json!({"hidden": on})))
        }
    );
    act!(
        "health.forget",
        "mod-health.action.forget",
        |s, _cfg, _a, _u| {
            {
                let mut g = s.lock();
                g.history
                    .forget()
                    .map_err(|e| ActionError::Internal(e.to_string()))?;
                // The other source's folder too: "all data" is all of it.
                for dir in ["history", "history-demo"] {
                    let _ = std::fs::remove_dir_all(s.data_dir.join(dir));
                }
                g.last_sync_ms = 0;
                g.backfill_left = 0;
                g.live.minutes.clear();
            }
            s.changed();
            ok()
        }
    );
    act!(
        "health.export",
        "mod-health.action.export",
        |s, _cfg, a, _u| {
            let format = a["format"].as_str().unwrap_or("csv");
            let (text, ext) = {
                let g = s.lock();
                match format {
                    "csv" => (g.history.csv(), "csv"),
                    "json" => (g.history.json(), "json"),
                    _ => return Err(ActionError::Invalid("mod-health.error.format".into())),
                }
            };
            let name = format!(
                "health-{}{}.{ext}",
                if s.lock().demo { "demo-" } else { "" },
                s.today_str()
            );
            let dir = s.export_to.clone().unwrap_or_else(export_dir);
            // A folder of the mod's own is made private; the user's Downloads is left as it is.
            if !dir.exists() {
                crate::history::make_private_dir(&dir)
                    .map_err(|e| ActionError::Internal(e.to_string()))?;
            }
            let path = dir.join(name);
            crate::history::write_private(&path, text.as_bytes())
                .map_err(|e| ActionError::Internal(e.to_string()))?;
            Ok(Some(json!({"path": path.display().to_string()})))
        }
    );
    act!(
        "health.garmin.key",
        "mod-health.action.garmin_key",
        |s, cfg, a, u| {
            let key = a["key"].as_str().unwrap_or("").trim().to_string();
            if key.is_empty() {
                return Err(ActionError::Invalid("mod-health.garmin.key_empty".into()));
            }
            s.garmin.set_key(&key).await.map_err(refusal)?;
            s.lock().garmin_key = Some(true);
            let tested = test_garmin(&s).await;
            // The key is the user's answer to "use Garmin": the source follows (an undoable settings write, K38).
            if cfg.source != "garmin" {
                u.writer
                    .set("source", json!("garmin"))
                    .await
                    .map_err(|e| ActionError::Unavailable(e.i18n_key().into()))?;
            }
            s.sync_wake.notify_one();
            s.changed();
            Ok(Some(json!({"ok": tested.is_none(), "reason": tested})))
        }
    );
    act!(
        "health.garmin.test",
        "mod-health.action.garmin_test",
        |s, _cfg, _a, _u| {
            let tested = test_garmin(&s).await;
            s.changed();
            Ok(Some(json!({"ok": tested.is_none(), "reason": tested})))
        }
    );
    act!(
        "health.garmin.forget_key",
        "mod-health.action.garmin_forget_key",
        |s, _cfg, _a, _u| {
            s.garmin.clear_key().await.map_err(refusal)?;
            {
                let mut g = s.lock();
                g.garmin_key = Some(false);
                g.garmin_test = None;
            }
            s.changed();
            ok()
        }
    );
    act!(
        "health.garmin.sample",
        "mod-health.action.garmin_sample",
        |s, _cfg, a, _u| {
            let d = match a["date"].as_str() {
                Some(t) => chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d")
                    .map_err(|_| ActionError::Invalid("mod-health.error.args".into()))?,
                None => s.today(),
            };
            let dir = s
                .data_dir
                .join("garmin-sample")
                .join(d.format("%Y-%m-%d").to_string());
            let parts = s
                .garmin
                .sample(d, &dir)
                .await
                .map_err(ActionError::Unavailable)?;
            Ok(Some(
                json!({"path": dir.display().to_string(), "parts": parts}),
            ))
        }
    );
    act!("health.ask", "mod-health.action.ask", |s, cfg, a, u| {
        let question = a["text"].as_str().unwrap_or("").trim().to_string();
        if question.is_empty() {
            return Err(ActionError::Invalid("mod-health.ask.empty".into()));
        }
        let ai = u.ai_doc.watch().borrow().clone();
        if ai["available"] != true {
            return Err(ActionError::Unavailable("mod-health.ask.no_ai".into()));
        }
        // Health data never goes to a provider on someone else's server (docs/ux/health.md, Tier 3).
        if ai["provider"]["local"] != true {
            return Err(ActionError::Unavailable("mod-health.ask.cloud".into()));
        }
        let doc = s.document(&cfg);
        u.ai.call(json!({"text": ask_prompt(&doc, &question)}))
            .await?;
        let _ = u.panel.call(json!({"id": "ai", "panel": "ai"})).await;
        ok()
    });
    Ok(())
}

fn jobs_brief(s: &Shared, weather: &Value, cal: &Value) -> Value {
    // The brief's builder lives with the job that shows it on the first return of the day.
    let mut b = crate::jobs::brief_now(s, weather, cal);
    b["asked"] = json!(true);
    b
}

/// The launcher's answers: a figure the query names, from the figures in effect.
/// A Garmin refusal as an action's answer: the keyring or the key is the user's to fix (`Unavailable`).
fn refusal(f: Fault) -> ActionError {
    ActionError::Unavailable(f.reason().into())
}

/// Trades the key for a token now and keeps the answer for the panel: `None` when Garmin took the key.
async fn test_garmin(s: &Shared) -> Option<String> {
    let r = s.garmin.check().await;
    let reason = r.err().map(|f| f.reason().to_string());
    let mut g = s.lock();
    g.garmin_test = Some((s.clock.now_ms(), reason.clone()));
    if reason.as_deref() == Some(Fault::NoKey.reason()) {
        g.garmin_key = Some(false);
    }
    reason
}

pub fn launcher_rows(s: &Shared, t: &Texts, query: &str) -> Vec<LauncherRow> {
    let q = query.trim().to_lowercase();
    if q.len() < 3 {
        return Vec::new();
    }
    let hit = |key: &str| {
        t.t(key, &[]).split(',').any(|w| {
            let w = w.trim().to_lowercase();
            !w.is_empty() && (w.starts_with(&q) || q.starts_with(&w))
        })
    };
    let g = s.lock();
    if g.hidden.is_some() {
        return Vec::new();
    }
    let today = s.clock.today();
    let day = g.history.get(today);
    let demo = if g.demo {
        t.t("mod-health.launcher.demo", &[])
    } else {
        String::new()
    };
    let row =
        |key: &str, name: String, sub: String, icon: &str, action: &str, args: Value| LauncherRow {
            key: key.into(),
            name,
            sub: format!("{sub}{demo}"),
            icon: icon.into(),
            action: action.into(),
            args,
        };
    let mut out = Vec::new();
    if hit("mod-health.launcher.words.sleep")
        && let Some(sl) = day.and_then(|d| d.sleep.as_ref())
    {
        let (h, m) = (
            (sl.asleep() / 60).to_string(),
            (sl.asleep() % 60).to_string(),
        );
        let score = sl.score.to_string();
        out.push(row(
            "sleep",
            t.t(
                "mod-health.launcher.sleep",
                &[("score", &score), ("h", &h), ("m", &m)],
            ),
            t.t(
                &format!(
                    "mod-health.band.sleep.{}",
                    crate::insights::sleep_band(sl.score)
                ),
                &[],
            ),
            "bedtime",
            "health.show",
            json!({"tab": "sleep"}),
        ));
    }
    if hit("mod-health.launcher.words.hrv")
        && let Some(hv) = day.and_then(|d| d.hrv.as_ref())
    {
        let (v, w) = (hv.last_night.to_string(), hv.week_avg.to_string());
        out.push(row(
            "hrv",
            t.t("mod-health.launcher.hrv", &[("v", &v), ("week", &w)]),
            t.t(&format!("mod-health.hrv.{}", hv.status), &[]),
            "monitor_heart",
            "health.show",
            json!({"tab": "sleep"}),
        ));
    }
    if hit("mod-health.launcher.words.run") {
        let last = g
            .history
            .range(today - chrono::Duration::days(30), today)
            .rev()
            .flat_map(|(_, d)| d.activities.iter().rev())
            .next();
        if let Some(a) = last {
            let km = format!("{:.1}", a.distance_m.unwrap_or(0) as f64 / 1000.0);
            let min = (a.duration_s / 60).to_string();
            let when = s.clock.date_of(a.start_ms).format("%Y-%m-%d").to_string();
            out.push(row(
                "run",
                t.t("mod-health.launcher.run", &[("km", &km), ("min", &min)]),
                when,
                "directions_run",
                "health.show",
                json!({"tab": "training", "activity": a.id}),
            ));
        }
    }
    if hit("mod-health.launcher.words.stress")
        && let Some(d) = day
        && let Some((_, v)) = d.stress.last()
    {
        let (v, avg) = (v.to_string(), d.stress_avg.unwrap_or(0).to_string());
        out.push(row(
            "stress",
            t.t("mod-health.launcher.stress", &[("v", &v), ("avg", &avg)]),
            String::new(),
            "psychology",
            "health.show",
            json!({"tab": "today"}),
        ));
    }
    if hit("mod-health.launcher.words.battery")
        && let Some((_, v)) = day.and_then(|d| d.body_battery.last())
    {
        let v = v.to_string();
        out.push(row(
            "battery",
            t.t("mod-health.launcher.battery", &[("v", &v)]),
            String::new(),
            "battery_charging_full",
            "health.show",
            json!({"tab": "today"}),
        ));
    }
    if hit("mod-health.launcher.words.week") {
        out.push(row(
            "week",
            t.t("mod-health.launcher.week", &[]),
            String::new(),
            "date_range",
            "health.show",
            json!({"tab": "week"}),
        ));
    }
    if hit("mod-health.launcher.words.breathe") {
        out.push(row(
            "breathe",
            t.t("mod-health.launcher.breathe", &[]),
            String::new(),
            "air",
            "health.breath.start",
            json!({"pattern": "even", "rounds": 6}),
        ));
    }
    out
}
