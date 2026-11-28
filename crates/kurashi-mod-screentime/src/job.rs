//! The job `count` (no setting gate: it runs while the mod is on). It wakes on what changes the count — the idle stage,
//! the lock, the focused app, screen sharing, the idle timeouts in the config, the settings, a reminder's button, an
//! action's nudge — and otherwise only for the 5-minute save while use goes on and a limit's computed moment. While the
//! session is idle or locked it sleeps without a deadline (Ma).

use std::sync::Arc;
use std::time::Duration;

use kurashi_mod_api::{Follow, JobCtx};
use kurashi_mod_kit::notify::Signal;
use serde_json::Value;

use crate::count::Scene;
use crate::limits;
use crate::model::Owner;
use crate::settings::Cfg;
use crate::shared::{MORE_MS, SAVE_EVERY_MS, Shared, State};

/// The shell's documents the count follows.
#[derive(Clone)]
pub struct Uses {
    pub idle: Follow,
    pub lock: Follow,
    pub workspaces: Follow,
    pub config: Follow,
}

/// `Some` of the focused window's app id (`?` for a window without one) or of `None` for no window; `None` when the
/// document does not list windows at all.
pub fn focused(ws: &Value) -> Option<Option<String>> {
    let list = ws.get("windows").and_then(Value::as_array)?;
    Some(list.iter().find(|w| w["focused"] == true).map(|w| {
        let id = w["app_id"].as_str().unwrap_or("").trim();
        if id.is_empty() { "?".into() } else { id.into() }
    }))
}

/// The idle policy's first timeout in ms: the first of dim, lock and screens off that is set (0 = none).
pub fn idle_back_ms(config: &Value) -> u64 {
    let v = |key: &str, default: u64| config["values"][key]["value"].as_u64().unwrap_or(default);
    let enabled = config["values"]["idle.enabled"]["value"]
        .as_bool()
        .unwrap_or(true);
    if !enabled {
        return 0;
    }
    [
        v("idle.dim_after", 240),
        v("idle.lock_after", 300),
        v("idle.screen_off_after", 600),
    ]
    .into_iter()
    .filter(|s| *s > 0)
    .min()
    .unwrap_or(0)
        * 1000
}

/// What the documents say now, put in the state. True when the scene changed.
pub fn read_scene(
    g: &mut State,
    cfg: &Cfg,
    idle: &Value,
    lock: &Value,
    ws: &Value,
    config: &Value,
) -> bool {
    let stage = idle.get("stage").and_then(Value::as_str);
    let app = focused(ws);
    let owner = match &app {
        Some(Some(a)) if cfg.is_private(a) => Owner::Private,
        Some(Some(a)) => Owner::App(a.clone()),
        _ => Owner::Bare,
    };
    let scene = Scene {
        active: stage.is_none_or(|s| s == "active"),
        locked: lock["locked"] == true,
        paused: g.paused,
        owner: Some(owner),
        awake: idle["caffeine"] == true
            || idle["inhibitors"].as_array().is_some_and(|l| !l.is_empty()),
    };
    g.idle_known = stage.is_some() && idle["enabled"] != false && idle.get("reason").is_none();
    g.apps_known = app.is_some();
    g.idle_back_ms = idle_back_ms(config);
    let sharing = ws.get("sharing").and_then(Value::as_bool);
    g.sharing = sharing;
    if g.hidden != Some("manual") {
        g.hidden = (cfg.hide_when_sharing && sharing == Some(true)).then_some("sharing");
    }
    let changed = scene != g.scene;
    g.scene = scene;
    changed
}

/// What of `svc.workspaces` the count reads: the focused app and sharing. Its other churn does not wake the job.
fn ws_key(ws: &Value) -> (Option<Option<String>>, Option<bool>) {
    (focused(ws), ws.get("sharing").and_then(Value::as_bool))
}

fn idle_key(config: &Value) -> u64 {
    idle_back_ms(config)
}

async fn say(s: &Shared, due: &limits::Due) {
    let notice = limits::notice(&s.texts, due);
    {
        let mut g = s.lock();
        let today = s.today();
        let date = today.format("%Y-%m-%d").to_string();
        g.history.update(
            today,
            || crate::model::Day::new(&date),
            |d| {
                d.said.insert(due.key.clone());
            },
        );
        g.more.remove(&due.key);
    }
    if let Some(id) = s.notifier.show(notice).await {
        s.lock().notices.insert(id, due.key.clone());
    }
}

fn on_signal(s: &Shared, sig: Signal) {
    let mut g = s.lock();
    match sig {
        Signal::Invoked { id, key } => {
            let Some(limit) = g.notices.remove(&id) else {
                return;
            };
            if key == "more" {
                let today = s.day_now(&g, s.today());
                let used = if limit == crate::shared::DAY_KEY {
                    today.total_ms
                } else {
                    today.apps.get(&limit).copied().unwrap_or(0)
                };
                g.more.insert(limit, used + MORE_MS);
            }
        }
        Signal::Closed { id } => {
            g.notices.remove(&id);
        }
    }
}

/// Keeps what was counted when the job ends (the mod switched off, the daemon stopping).
struct Keep(Arc<Shared>, kurashi_mod_api::Settings);

impl Drop for Keep {
    fn drop(&mut self) {
        finish(&self.0, &Cfg::read(&self.1));
    }
}

pub async fn count(s: Arc<Shared>, job: JobCtx, uses: Uses) {
    let mut settings = job.settings().clone();
    let _keep = Keep(s.clone(), settings.clone());
    let mut idle = uses.idle.watch();
    let mut lock = uses.lock.watch();
    let mut ws = uses.workspaces.watch();
    let mut config = uses.config.watch();
    let mut signals = s.notifier.signals();
    loop {
        let cfg = Cfg::read(&settings);
        let (ws_now, config_now) = (ws.borrow().clone(), config.borrow().clone());
        let due = {
            let mut g = s.lock();
            let was_counting = g.scene.counting();
            let changed = read_scene(
                &mut g,
                &cfg,
                &idle.borrow(),
                &lock.borrow(),
                &ws_now,
                &config_now,
            );
            // A changed scene closes a stretch; an unchanged one is a checkpoint of the stretch.
            s.step(&mut g);
            let now = s.clock.now_ms();
            let ended = was_counting && !g.scene.counting();
            if (changed && ended)
                || now - g.last_save_ms >= SAVE_EVERY_MS
                || s.today() != s.clock.date_of(g.last_save_ms)
            {
                s.save(&mut g, &cfg);
            }
            limits::next(&s, &g, &cfg)
        };
        s.changed();
        let mut wait: Option<i64> = None;
        if let Some(due) = &due {
            if due.at_ms <= s.clock.now_ms() {
                say(&s, due).await;
                s.changed();
                continue;
            }
            wait = Some(due.at_ms - s.clock.now_ms());
        }
        if s.lock().scene.counting() {
            let save = SAVE_EVERY_MS - (s.clock.now_ms() - s.lock().last_save_ms).max(0);
            wait = Some(wait.map_or(save, |w| w.min(save)));
        }
        job.set_active(s.lock().scene.counting());
        let deadline =
            wait.map(|ms| tokio::time::Instant::now() + Duration::from_millis(ms.max(250) as u64));
        let keys = (ws_key(&ws_now), idle_key(&config_now));
        loop {
            tokio::select! {
                () = async { match deadline { Some(d) => tokio::time::sleep_until(d).await, None => std::future::pending().await } } => break,
                r = idle.changed() => if r.is_err() { return } else { break },
                r = lock.changed() => if r.is_err() { return } else { break },
                r = ws.changed() => {
                    if r.is_err() { return }
                    if ws_key(&ws.borrow()) != keys.0 { break }
                }
                r = config.changed() => {
                    if r.is_err() { return }
                    if idle_key(&config.borrow()) != keys.1 { break }
                }
                changed = settings.changed() => if !changed { return } else { break },
                Some(sig) = signals.recv() => { on_signal(&s, sig); break }
                () = s.nudge.notified() => break,
            }
        }
    }
}

/// The mod is switched off: the stretch counted so far is kept.
pub fn finish(s: &Shared, cfg: &Cfg) {
    let mut g = s.lock();
    let was = g.scene.paused;
    g.scene.paused = true;
    s.step(&mut g);
    g.scene.paused = was;
    s.save(&mut g, cfg);
}
