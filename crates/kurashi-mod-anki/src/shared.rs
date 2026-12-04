//! The mod's state, owned by the daemon (rule 1): where Anki is, the decks and their counts, the days with reviews, the
//! note types, a review session, Browse's results, Add's check, and the index the launcher matches words against. The
//! two documents (`mod.anki`, `mod.anki.review`) are built from it; every operation is a method here, called by an action.
//! Nothing here runs on its own: the services call `refresh` while a view watches, the actions call the rest.

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{Local, NaiveDate, TimeZone};
use kurashi_mod_api::{ChoicesHandle, FaceHandle, LauncherRow};
use kurashi_mod_kit::secret::{ApiKey, Secrets};
use kurashi_mod_kit::texts::Texts;
use serde_json::{Map, Value, json};
use tokio::sync::watch;

use crate::connect::{Conn, ConnError, VERSION};
use crate::launch::{ANKI, Launch, PLAYER};
use crate::render::{self, Block};
use crate::review::{self, Card, Counts, Deck, Model};
use crate::settings::{Cfg, Start};
use crate::streak;

/// Milliseconds since the epoch, behind a function for the tests.
pub type Now = Arc<dyn Fn() -> i64 + Send + Sync>;

pub fn system_now() -> Now {
    Arc::new(|| chrono::Utc::now().timestamp_millis())
}

/// The keyring item that holds AnkiConnect's key, when the user set one.
pub const KEY_ATTRS: [&str; 4] = ["service", "kurashi-anki", "account", "ankiconnect"];

/// How long a start of Anki may take before the mod says it did not answer.
pub const START_WAIT: Duration = Duration::from_secs(60);

/// How long Anki's own close (it syncs on its way out) may take before the Anki the mod started is ended.
pub const CLOSE_WAIT: Duration = Duration::from_secs(60);

/// The same when the user asked to see Anki (Show Anki): they wait for it, and a hidden Anki with a full sync to choose
/// never ends on its own.
pub const SHOW_WAIT: Duration = Duration::from_secs(10);

/// Who runs the Anki the mod talks to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// The user opened it (or something the mod does not know).
    User,
    /// The mod started it, and closes it.
    Shell,
    /// A service runs it (`start = service`).
    Service,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AnkiState {
    /// `ready`, `closed`, `starting`, `missing`, `key`, `old` or `error`.
    pub state: &'static str,
    pub reason: Option<&'static str>,
    pub detail: Option<String>,
    pub version: Option<u64>,
    pub by: Option<By>,
    pub hidden: bool,
    pub checked_ms: i64,
}

impl Default for AnkiState {
    fn default() -> Self {
        Self {
            state: "closed",
            reason: None,
            detail: None,
            version: None,
            by: None,
            hidden: true,
            checked_ms: 0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SyncState {
    /// `idle`, `syncing` or `failed`.
    pub state: &'static str,
    pub at_ms: Option<i64>,
    pub reason: Option<&'static str>,
    pub detail: Option<String>,
}

/// A review in progress.
#[derive(Clone, Debug, Default)]
pub struct Session {
    pub deck: String,
    pub queue: VecDeque<i64>,
    pub card: Option<Card>,
    pub revealed: bool,
    pub typed: Option<String>,
    pub done: u32,
    pub again: u32,
    /// Answered cards and their `reps` before the answer, the latest last: what Undo puts back.
    pub undo: Vec<(i64, i64)>,
    pub started_ms: i64,
    pub left: Counts,
    /// Nothing is left now; the next learning card comes back then.
    pub next_learn_ms: Option<i64>,
    pub finished: bool,
    pub loading: bool,
    pub reason: Option<&'static str>,
    pub detail: Option<String>,
}

/// One note in the launcher's index: its first field as text and as kana, its second field.
#[derive(Clone, Debug, PartialEq)]
pub struct IndexRow {
    pub id: i64,
    pub first: String,
    pub reading: String,
    pub second: String,
}

impl IndexRow {
    /// From a note's fields in order: the first as the word; its reading from its own brackets or from a field that is
    /// the same word with brackets (a "Reading" field); the meaning from the next field that says something else.
    pub fn of(id: i64, fields: &[String]) -> Self {
        let first = fields.first().map(|f| render::plain(f)).unwrap_or_default();
        let own = fields
            .first()
            .map(|f| render::reading(f))
            .unwrap_or_default();
        let reading = if own != first {
            own
        } else {
            fields
                .iter()
                .skip(1)
                .find(|f| render::plain(f) == first && render::reading(f) != first)
                .map(|f| render::reading(f))
                .unwrap_or_default()
        };
        let second = fields
            .iter()
            .skip(1)
            .map(|f| render::plain(f))
            .find(|t| !t.is_empty() && *t != first)
            .unwrap_or_default();
        Self {
            id,
            first,
            reading,
            second,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct State {
    pub anki: AnkiState,
    pub sync: SyncState,
    pub decks: Vec<Deck>,
    pub due_at_ms: i64,
    pub days: Vec<(NaiveDate, u32)>,
    pub today: u32,
    pub media: Option<PathBuf>,
    pub models: BTreeMap<String, Model>,
    pub browse: Value,
    pub check: Value,
    /// A field as it is being typed, drawn (Edit's and Add's ruby preview): `{text, blocks}`.
    pub preview: Value,
    pub view: Value,
    view_seq: u64,
    pub session: Option<Session>,
    pub last_use_ms: i64,
    pub index: Option<Vec<IndexRow>>,
    index_loading: bool,
    /// The day the Island's "N due" was raised (once a day).
    pub reminded: Option<NaiveDate>,
    pub error: Option<&'static str>,
}

pub struct Shared {
    pub conn: Conn,
    pub launch: Arc<dyn Launch>,
    pub secrets: Arc<dyn Secrets>,
    pub texts: Texts,
    pub now: Now,
    pub face: Option<FaceHandle>,
    /// The deck choices of the `deck` setting: told when the decks change.
    pub choices: std::sync::OnceLock<ChoicesHandle>,
    cache_file: Option<PathBuf>,
    state: Mutex<State>,
    doc_tx: watch::Sender<u64>,
    review_tx: watch::Sender<u64>,
    /// One session operation at a time (two quick 3s answer one card).
    ops: tokio::sync::Mutex<()>,
}

fn reason_of(e: &ConnError) -> &'static str {
    e.reason()
}

impl Shared {
    pub fn new(
        conn: Conn,
        launch: Arc<dyn Launch>,
        secrets: Arc<dyn Secrets>,
        texts: Texts,
        now: Now,
        face: Option<FaceHandle>,
        cache_file: Option<PathBuf>,
    ) -> Self {
        let mut state = State::default();
        if let Some(cached) = cache_file
            .as_ref()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        {
            state.decks = review::decks_from(&cached["decks"], &BTreeMap::new());
            state.due_at_ms = cached["due_at_ms"].as_i64().unwrap_or(0);
            state.days = streak::parse(&cached["days"]);
            // The Anki this mod started before the daemon restarted is still the mod's to close (W101b): a hidden one
            // nobody closes would stay for the session and take over every Anki the user starts.
            if let Some(pid) = cached["anki_pid"]
                .as_u64()
                .and_then(|p| u32::try_from(p).ok())
                && launch.adopt(pid)
            {
                state.anki.by = Some(By::Shell);
                state.anki.hidden = cached["anki_hidden"].as_bool().unwrap_or(true);
                // Its `close_after` counts from now, not from the epoch: the keeper would close it at once.
                state.last_use_ms = (*now)();
            }
        }
        Self {
            conn,
            launch,
            secrets,
            texts,
            now,
            face,
            choices: std::sync::OnceLock::new(),
            cache_file,
            state: Mutex::new(state),
            doc_tx: watch::channel(0).0,
            review_tx: watch::channel(0).0,
            ops: tokio::sync::Mutex::new(()),
        }
    }

    pub fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.doc_tx.subscribe()
    }

    pub fn subscribe_review(&self) -> watch::Receiver<u64> {
        self.review_tx.subscribe()
    }

    pub fn changed(&self) {
        self.doc_tx.send_modify(|v| *v += 1);
    }

    pub fn review_changed(&self) {
        self.review_tx.send_modify(|v| *v += 1);
        self.update_face();
    }

    /// Anki's date now: the local date with the day starting at `rollover`.
    pub fn today(&self, cfg: &Cfg) -> NaiveDate {
        let ms = (self.now)() - cfg.rollover as i64 * 3_600_000;
        Local
            .timestamp_millis_opt(ms)
            .single()
            .map(|t| t.date_naive())
            .unwrap_or_default()
    }

    fn used(&self) {
        self.lock().last_use_ms = (self.now)();
    }

    /// The key from the keyring into the connection (once, when the mod is enabled).
    pub async fn load_key(&self) {
        let attrs = KEY_ATTRS.iter().map(|s| s.to_string()).collect();
        if let Ok(Some(k)) = self.secrets.lookup(attrs).await {
            self.conn.set_key(Some(k.expose().to_string()));
        }
    }

    pub async fn store_key(&self, key: &str) -> Result<(), &'static str> {
        let attrs = KEY_ATTRS.iter().map(|s| s.to_string()).collect();
        self.secrets
            .store(
                attrs,
                "Kurashi: AnkiConnect key".into(),
                ApiKey::new(key.to_string()),
            )
            .await
            .map_err(|_| "mod-anki.error.keyring")?;
        self.conn.set_key(Some(key.to_string()));
        Ok(())
    }

    pub async fn forget_key(&self) {
        let attrs = KEY_ATTRS.iter().map(|s| s.to_string()).collect();
        let _ = self.secrets.clear(attrs).await;
        self.conn.set_key(None);
    }

    fn set_anki_error(&self, e: &ConnError) {
        let mut st = self.lock();
        st.anki.state = match e {
            ConnError::Closed => {
                if self.launch.on_path(ANKI) {
                    "closed"
                } else {
                    "missing"
                }
            }
            ConnError::Key => "key",
            _ => "error",
        };
        st.anki.reason = Some(match st.anki.state {
            "missing" => "mod-anki.state.missing",
            _ => reason_of(e),
        });
        st.anki.detail = e.detail().map(String::from);
        st.anki.checked_ms = (self.now)();
        if matches!(e, ConnError::Closed) && st.anki.by == Some(By::Shell) {
            st.anki.by = None;
        }
    }

    /// Reads everything the views show: the version, the decks and their counts, the days with reviews, the media
    /// folder and the note types (those two once per connection). One or two requests to localhost.
    pub async fn refresh(&self, cfg: &Cfg) {
        self.conn.set_url(&cfg.url);
        let first = self
            .conn
            .multi(vec![
                ("version", json!({})),
                ("deckNamesAndIds", json!({})),
                ("getNumCardsReviewedByDay", json!({})),
                ("getNumCardsReviewedToday", json!({})),
            ])
            .await;
        let parts = match first {
            Ok(p) => p,
            Err(e) => {
                // An AnkiConnect older than `multi` answers the plain call; anything else is the state.
                self.set_anki_error(&e);
                self.changed();
                return;
            }
        };
        let version = parts
            .first()
            .and_then(|r| r.as_ref().ok())
            .and_then(Value::as_u64);
        if version.is_none_or(|v| v < VERSION) {
            let mut st = self.lock();
            st.anki.state = "old";
            st.anki.reason = Some("mod-anki.state.old");
            st.anki.version = version;
            drop(st);
            self.changed();
            return;
        }
        let full = parts
            .get(1)
            .and_then(|r| r.as_ref().ok())
            .map(review::deck_ids)
            .unwrap_or_default();
        let names: Vec<&String> = full.values().collect();
        let days = parts
            .get(2)
            .and_then(|r| r.as_ref().ok())
            .map(streak::parse)
            .unwrap_or_default();
        let today = parts
            .get(3)
            .and_then(|r| r.as_ref().ok())
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32;
        let need_media = self.lock().media.is_none();
        let need_models = self.lock().models.is_empty();
        let mut second = vec![("getDeckStats", json!({"decks": names}))];
        if need_media {
            second.push(("getMediaDirPath", json!({})));
        }
        if need_models {
            second.push(("modelNames", json!({})));
        }
        let rest = self.conn.multi(second).await.unwrap_or_default();
        let decks = rest
            .first()
            .and_then(|r| r.as_ref().ok())
            .map(|v| review::decks_from(v, &full))
            .unwrap_or_default();
        let mut at = 1;
        let media = if need_media {
            at += 1;
            rest.get(1)
                .and_then(|r| r.as_ref().ok())
                .and_then(Value::as_str)
                .map(PathBuf::from)
        } else {
            None
        };
        let model_names: Vec<String> = if need_models {
            rest.get(at)
                .and_then(|r| r.as_ref().ok())
                .map(review::names)
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let models = if model_names.is_empty() {
            Vec::new()
        } else {
            self.conn
                .call("findModelsByName", json!({"modelNames": model_names}))
                .await
                .ok()
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
                .iter()
                .filter_map(Model::from_anki)
                .collect()
        };
        let now = (self.now)();
        let renamed = {
            let st = self.lock();
            st.decks.len() != decks.len()
                || st.decks.iter().zip(&decks).any(|(a, b)| a.name != b.name)
        };
        {
            let mut st = self.lock();
            st.anki.state = "ready";
            st.anki.reason = None;
            st.anki.detail = None;
            st.anki.version = version;
            st.anki.checked_ms = now;
            if st.anki.by.is_none() {
                // The Anki this mod started is still its own after the mod was turned off and on again.
                st.anki.by = Some(if self.launch.running() {
                    By::Shell
                } else if cfg.start == Start::Service {
                    By::Service
                } else {
                    By::User
                });
            }
            st.decks = decks;
            st.due_at_ms = now;
            st.days = days;
            st.today = today;
            if let Some(m) = media {
                st.media = Some(m);
            }
            for m in models {
                st.models.insert(m.name.clone(), m);
            }
        }
        self.save_cache();
        if renamed && let Some(c) = self.choices.get() {
            c.choices_changed();
        }
        self.remind(cfg);
        self.changed();
    }

    /// The `deck` setting's choices: every deck, and "" for all of them.
    pub fn deck_choices(&self) -> Vec<kurashi_mod_api::Choice> {
        let mut out = vec![kurashi_mod_api::Choice::new("", "mod-anki.deck.all")];
        out.extend(
            self.lock()
                .decks
                .iter()
                .map(|d| kurashi_mod_api::Choice::new(&d.name, &d.name)),
        );
        out
    }

    fn save_cache(&self) {
        let Some(file) = &self.cache_file else { return };
        let st = self.lock();
        let decks: Map<String, Value> = st
            .decks
            .iter()
            .map(|d| {
                (
                    d.id.to_string(),
                    json!({"name": d.name, "new_count": d.due.new, "learn_count": d.due.learn,
                        "review_count": d.due.review, "total_in_deck": d.cards}),
                )
            })
            .collect();
        let days: Vec<Value> = st
            .days
            .iter()
            .take(800)
            .map(|(d, n)| json!([d.format("%Y-%m-%d").to_string(), n]))
            .collect();
        let mut v = json!({"decks": decks, "due_at_ms": st.due_at_ms, "days": days});
        if st.anki.by == Some(By::Shell)
            && let Some(pid) = self.launch.pid()
        {
            v["anki_pid"] = json!(pid);
            v["anki_hidden"] = json!(st.anki.hidden);
        }
        drop(st);
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(file, v.to_string());
    }

    /// Makes sure Anki answers: starts it when the settings allow (`start = auto`) and waits for AnkiConnect. The
    /// error is the state's reason.
    pub async fn ensure(&self, cfg: &Cfg) -> Result<(), &'static str> {
        self.used();
        if self.lock().anki.state == "ready" && self.conn.call("version", json!({})).await.is_ok() {
            return Ok(());
        }
        match self.conn.call("version", json!({})).await {
            Ok(_) => {
                self.refresh(cfg).await;
                return self.ready_or_reason();
            }
            Err(ConnError::Closed) => {}
            Err(e) => {
                self.set_anki_error(&e);
                self.changed();
                return Err(reason_of(&e));
            }
        }
        if cfg.start != Start::Auto {
            self.set_anki_error(&ConnError::Closed);
            self.changed();
            return Err(self.lock().anki.reason.unwrap_or("mod-anki.state.closed"));
        }
        self.start_anki(cfg, cfg.hidden).await
    }

    fn ready_or_reason(&self) -> Result<(), &'static str> {
        let st = self.lock();
        if st.anki.state == "ready" {
            Ok(())
        } else {
            Err(st.anki.reason.unwrap_or("mod-anki.state.closed"))
        }
    }
    /// Starts Anki (hidden or shown) and waits until AnkiConnect answers, at most [`START_WAIT`]. Anki's very first
    /// start asks for its language in a dialog before it opens a profile: then it is started on a screen whatever the
    /// setting says, and the state says why. A hidden Anki that stays silent while it runs is waiting on a dialog no
    /// one can see (a profile to choose, a question): it is ended and the state offers Show Anki.
    pub async fn start_anki(&self, cfg: &Cfg, hidden: bool) -> Result<(), &'static str> {
        if !self.launch.on_path(ANKI) {
            self.set_anki_error(&ConnError::Closed);
            self.changed();
            return Err("mod-anki.state.missing");
        }
        let first = hidden && self.launch.first_run();
        let hidden = hidden && !first;
        {
            let mut st = self.lock();
            st.anki.state = "starting";
            st.anki.reason = first.then_some("mod-anki.state.first_run");
            st.anki.detail = None;
            st.anki.hidden = hidden;
        }
        self.changed();
        if let Err(e) = self.launch.anki(hidden) {
            let mut st = self.lock();
            st.anki.state = "error";
            st.anki.reason = Some("mod-anki.error.start");
            st.anki.detail = Some(e.to_string());
            drop(st);
            self.changed();
            return Err("mod-anki.error.start");
        }
        // The first start waits for the user's answer on screen: as long as that Anki runs.
        let deadline = tokio::time::Instant::now() + START_WAIT;
        loop {
            tokio::time::sleep(Duration::from_millis(700)).await;
            let running = self.launch.running();
            if self.conn.call("version", json!({})).await.is_ok() {
                // Ours only while the started one runs: an `anki` that found another Anki open hands over and exits.
                self.lock().anki.by = Some(if running { By::Shell } else { By::User });
                self.refresh(cfg).await;
                return self.ready_or_reason();
            }
            if first {
                if running {
                    continue;
                }
                // The user closed it before choosing: nothing else can answer (no other Anki has run here).
                self.set_anki_error(&ConnError::Closed);
                self.changed();
                return Err("mod-anki.state.closed");
            }
            if tokio::time::Instant::now() >= deadline {
                let reason = if hidden && running {
                    // Silent but running: a dialog on no screen. Ended (no collection is open before a profile is).
                    self.end_own(Duration::ZERO).await;
                    "mod-anki.error.hidden_wait"
                } else {
                    "mod-anki.error.no_answer"
                };
                let mut st = self.lock();
                st.anki.state = "error";
                st.anki.reason = Some(reason);
                drop(st);
                self.changed();
                return Err(reason);
            }
        }
    }

    /// Ends the Anki the mod started and waits until it is gone: SIGTERM (Anki's own close, which syncs on its way out
    /// and may take a while), then after `wait` SIGKILL — for a hidden Anki whose close asks a question on no screen.
    /// Anki commits every change as it is made: a collection ended so is whole (checked with Anki 26.09, W101b).
    /// `Duration::ZERO`: SIGKILL at once, for a hidden Anki that never answered (no collection open yet).
    async fn end_own(&self, wait: Duration) {
        if !self.launch.close(wait.is_zero()) {
            return;
        }
        let deadline = tokio::time::Instant::now() + wait;
        while self.launch.running() {
            if tokio::time::Instant::now() >= deadline {
                self.launch.close(true);
                break;
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }

    /// Closes the Anki the mod started (synced first, then Anki's own close). An Anki the user opened is left alone.
    pub async fn close_own(&self, cfg: &Cfg) -> Result<(), &'static str> {
        if self.lock().anki.by != Some(By::Shell) {
            return Err("mod-anki.error.not_ours");
        }
        // A sync needs an Anki that answers: one still starting (its first start, waiting on the user) is only closed.
        // A full sync to choose stays open: Anki's own close would ask the same question on no screen and never end
        // (Anki 26.09); the sync's state says so with Show Anki, and the keeper tries again a `close_after` later.
        if self.lock().anki.state == "ready"
            && let Err(reason @ "mod-anki.sync.full") = self.sync(cfg).await
        {
            self.used();
            self.changed();
            return Err(reason);
        }
        self.end_own(CLOSE_WAIT).await;
        {
            let mut st = self.lock();
            st.anki = AnkiState {
                checked_ms: (self.now)(),
                reason: Some("mod-anki.state.closed"),
                ..AnkiState::default()
            };
            st.session = None;
        }
        self.changed();
        self.review_changed();
        Ok(())
    }

    /// Shows Anki on a screen: a hidden one the mod started is closed (Anki's own close) and started again shown;
    /// one the mod started that never answered is ended first.
    pub async fn show_anki(&self, cfg: &Cfg) -> Result<(), &'static str> {
        let (state, by, hidden) = {
            let st = self.lock();
            (st.anki.state, st.anki.by, st.anki.hidden)
        };
        if state == "ready" && by == Some(By::Shell) && hidden {
            self.end_own(SHOW_WAIT).await;
            return self.start_anki(cfg, false).await;
        }
        if state == "ready" {
            // Shown already (by the user, a service or the mod): bring the deck list up.
            let _ = self.conn.call("guiDeckBrowser", json!({})).await;
            return Ok(());
        }
        if self.launch.running() {
            self.end_own(SHOW_WAIT).await;
        }
        self.start_anki(cfg, false).await
    }

    /// One AnkiWeb sync. Anki's own words when it fails (no login, a full sync to choose, offline).
    pub async fn sync(&self, cfg: &Cfg) -> Result<(), &'static str> {
        self.ensure(cfg).await?;
        {
            let mut st = self.lock();
            st.sync.state = "syncing";
            st.sync.reason = None;
            st.sync.detail = None;
        }
        self.changed();
        let r = self.conn.call("sync", json!({})).await;
        let out = {
            let mut st = self.lock();
            match &r {
                Ok(_) => {
                    st.sync = SyncState {
                        state: "idle",
                        at_ms: Some((self.now)()),
                        reason: None,
                        detail: None,
                    };
                    Ok(())
                }
                Err(e) => {
                    let detail = e.detail().unwrap_or("").to_string();
                    let reason = if detail.contains("auth not configured") {
                        "mod-anki.sync.login"
                    } else if detail.contains("Sync status") || detail.contains("full") {
                        "mod-anki.sync.full"
                    } else if detail.to_lowercase().contains("network")
                        || detail.contains("connect")
                    {
                        "mod-anki.sync.offline"
                    } else {
                        "mod-anki.sync.failed"
                    };
                    st.sync.state = "failed";
                    st.sync.reason = Some(reason);
                    st.sync.detail = Some(detail);
                    Err(reason)
                }
            }
        };
        self.changed();
        if out.is_ok() {
            self.refresh(cfg).await;
        }
        out
    }

    // ---- The review session.

    /// Starts a session on `deck` ("" = all decks; `None`: the deck of the settings).
    pub async fn review_start(&self, cfg: &Cfg, deck: Option<String>) -> Result<(), &'static str> {
        let _op = self.ops.lock().await;
        let deck = deck.unwrap_or_else(|| cfg.deck.clone());
        {
            let mut st = self.lock();
            if st
                .session
                .as_ref()
                .is_some_and(|s| s.deck == deck && !s.finished && s.card.is_some())
            {
                return Ok(());
            }
            st.session = Some(Session {
                deck: deck.clone(),
                started_ms: (self.now)(),
                loading: true,
                ..Session::default()
            });
        }
        self.review_changed();
        if let Err(reason) = self.ensure(cfg).await {
            if let Some(s) = self.lock().session.as_mut() {
                s.loading = false;
                s.reason = Some(reason);
            }
            self.review_changed();
            return Err(reason);
        }
        let limits = review::counts_of(&self.lock().decks, &deck);
        let queue = review::build_queue(&self.conn, &deck, limits).await;
        match queue {
            Ok(q) => {
                if let Some(s) = self.lock().session.as_mut() {
                    s.queue = q;
                    s.left = limits;
                }
                self.next(cfg).await;
                Ok(())
            }
            Err(e) => self.session_error(&e),
        }
    }

    fn session_error(&self, e: &ConnError) -> Result<(), &'static str> {
        let reason = reason_of(e);
        if let Some(s) = self.lock().session.as_mut() {
            s.loading = false;
            s.reason = Some(reason);
            s.detail = e.detail().map(String::from);
        }
        if matches!(e, ConnError::Closed | ConnError::Key) {
            self.set_anki_error(e);
            self.changed();
        }
        self.review_changed();
        Err(reason)
    }

    /// The next card of the queue, read and rendered; at the end, the learning cards due within the learn-ahead
    /// limit; else the session is finished (and says when the next learning card comes).
    async fn next(&self, cfg: &Cfg) {
        loop {
            let (deck, id) = {
                let mut st = self.lock();
                let Some(s) = st.session.as_mut() else { return };
                (s.deck.clone(), s.queue.pop_front())
            };
            let id = match id {
                Some(id) => id,
                None => {
                    let later = review::learning_later(&self.conn, &deck)
                        .await
                        .unwrap_or_default();
                    let limit = (self.now)() / 1000 + cfg.learn_ahead_min as i64 * 60;
                    match later.first() {
                        Some((id, due)) if *due <= limit => *id,
                        other => {
                            let mut st = self.lock();
                            if let Some(s) = st.session.as_mut() {
                                s.card = None;
                                s.finished = true;
                                s.loading = false;
                                s.next_learn_ms = other.map(|(_, due)| due * 1000);
                            }
                            drop(st);
                            self.review_changed();
                            return;
                        }
                    }
                }
            };
            match self.read_card(id).await {
                Ok(Some(card)) => {
                    let sounds = card.q_sounds.clone();
                    {
                        let mut st = self.lock();
                        if let Some(s) = st.session.as_mut() {
                            s.card = Some(card);
                            s.revealed = false;
                            s.typed = None;
                            s.loading = false;
                            s.reason = None;
                            s.detail = None;
                        }
                    }
                    if cfg.autoplay {
                        self.play_files(&sounds);
                    }
                    self.review_changed();
                    return;
                }
                // Gone, suspended or answered elsewhere since the queue was built: the next one.
                Ok(None) => continue,
                Err(e) => {
                    let _ = self.session_error(&e);
                    return;
                }
            }
        }
    }

    async fn read_card(&self, id: i64) -> Result<Option<Card>, ConnError> {
        let infos = self.conn.call("cardsInfo", json!({"cards": [id]})).await?;
        let Some(info) = infos.as_array().and_then(|a| a.first()).cloned() else {
            return Ok(None);
        };
        let queue = info.get("queue").and_then(Value::as_i64).unwrap_or(-1);
        if review::Kind::of_queue(queue).is_none() {
            return Ok(None);
        }
        let model_name = info
            .get("modelName")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if !self.lock().models.contains_key(&model_name) {
            if let Ok(v) = self
                .conn
                .call("findModelsByName", json!({"modelNames": [model_name]}))
                .await
            {
                for m in v
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Model::from_anki)
                {
                    self.lock().models.insert(m.name.clone(), m);
                }
            }
        }
        let (model, media) = {
            let st = self.lock();
            (st.models.get(&model_name).cloned(), st.media.clone())
        };
        Ok(review::card_from(&info, model.as_ref(), media.as_deref()))
    }

    /// Space: the answer side (and the typed answer, compared).
    pub async fn reveal(&self, cfg: &Cfg, typed: Option<String>) -> Result<(), &'static str> {
        self.used();
        let sounds = {
            let mut st = self.lock();
            let Some(s) = st.session.as_mut() else {
                return Err("mod-anki.review.none");
            };
            let Some(card) = s.card.as_ref() else {
                return Err("mod-anki.review.none");
            };
            let back: Vec<String> = card
                .a_sounds
                .iter()
                .skip(card.q_sounds.len())
                .cloned()
                .collect();
            s.revealed = true;
            s.typed = typed;
            back
        };
        if cfg.autoplay {
            self.play_files(&sounds);
        }
        self.review_changed();
        Ok(())
    }

    /// 1–4: Again, Hard, Good, Easy — to Anki's scheduler; then the counts and the next card.
    pub async fn answer(&self, cfg: &Cfg, ease: u8) -> Result<(), &'static str> {
        self.used();
        let _op = self.ops.lock().await;
        let (id, reps) = {
            let st = self.lock();
            let Some(card) = st.session.as_ref().and_then(|s| s.card.as_ref()) else {
                return Err("mod-anki.review.none");
            };
            (card.id, card.reps)
        };
        let r = self
            .conn
            .call(
                "answerCards",
                json!({"answers": [{"cardId": id, "ease": ease}]}),
            )
            .await;
        match r {
            Ok(v)
                if v.as_array()
                    .and_then(|a| a.first())
                    .and_then(Value::as_bool)
                    == Some(true) => {}
            Ok(_) => {
                if let Some(s) = self.lock().session.as_mut() {
                    s.reason = Some("mod-anki.review.busy");
                }
                self.review_changed();
                return Err("mod-anki.review.busy");
            }
            Err(e) => return self.session_error(&e),
        }
        {
            let mut st = self.lock();
            if let Some(s) = st.session.as_mut() {
                s.done += 1;
                if ease == 1 {
                    s.again += 1;
                }
                s.undo.push((id, reps));
                s.card = None;
                s.loading = true;
            }
        }
        self.recount().await;
        self.next(cfg).await;
        Ok(())
    }

    /// The counts again after an answer (Anki keeps the limits; the shell shows Anki's).
    async fn recount(&self) {
        let full: BTreeMap<i64, String> = self
            .lock()
            .decks
            .iter()
            .map(|d| (d.id, d.name.clone()))
            .collect();
        let names: Vec<&String> = full.values().collect();
        let r = self
            .conn
            .multi(vec![
                ("getDeckStats", json!({"decks": names})),
                ("getNumCardsReviewedByDay", json!({})),
                ("getNumCardsReviewedToday", json!({})),
            ])
            .await;
        if let Ok(parts) = r {
            let mut st = self.lock();
            if let Some(Ok(stats)) = parts.first() {
                let decks = review::decks_from(stats, &full);
                if !decks.is_empty() {
                    st.decks = decks;
                }
            }
            if let Some(Ok(days)) = parts.get(1) {
                st.days = streak::parse(days);
            }
            if let Some(Ok(n)) = parts.get(2) {
                st.today = n.as_u64().unwrap_or(0) as u32;
            }
            st.due_at_ms = (self.now)();
            let deck = st
                .session
                .as_ref()
                .map(|s| s.deck.clone())
                .unwrap_or_default();
            let left = review::counts_of(&st.decks, &deck);
            if let Some(s) = st.session.as_mut() {
                s.left = left;
            }
        }
        self.save_cache();
        self.changed();
    }

    /// U: Anki's own undo of the last answer; checked against the card's `reps`.
    pub async fn undo(&self, cfg: &Cfg) -> Result<(), &'static str> {
        self.used();
        let _op = self.ops.lock().await;
        let Some((id, reps)) = self.lock().session.as_mut().and_then(|s| s.undo.pop()) else {
            return Err("mod-anki.review.nothing_to_undo");
        };
        if let Err(e) = self.conn.call("guiUndo", json!({})).await {
            return self.session_error(&e);
        }
        // Anki's undo is queued on its main loop: give it a moment, then look.
        let mut back = None;
        for _ in 0..10 {
            if let Ok(Some(card)) = self.read_card(id).await
                && card.reps <= reps
            {
                back = Some(card);
                break;
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        let Some(card) = back else {
            if let Some(s) = self.lock().session.as_mut() {
                s.reason = Some("mod-anki.review.undo_failed");
            }
            self.review_changed();
            return Err("mod-anki.review.undo_failed");
        };
        {
            let mut st = self.lock();
            if let Some(s) = st.session.as_mut() {
                if let Some(cur) = s.card.take() {
                    s.queue.push_front(cur.id);
                }
                s.card = Some(card);
                s.revealed = false;
                s.typed = None;
                s.finished = false;
                s.done = s.done.saturating_sub(1);
                s.reason = None;
            }
        }
        self.recount().await;
        let _ = cfg;
        self.review_changed();
        Ok(())
    }

    /// @: the card is suspended (Anki's `suspend`), the next one comes.
    pub async fn suspend(&self, cfg: &Cfg) -> Result<(), &'static str> {
        self.used();
        let id = self
            .lock()
            .session
            .as_ref()
            .and_then(|s| s.card.as_ref())
            .map(|c| c.id)
            .ok_or("mod-anki.review.none")?;
        if let Err(e) = self.conn.call("suspend", json!({"cards": [id]})).await {
            return self.session_error(&e);
        }
        self.recount().await;
        self.next(cfg).await;
        Ok(())
    }

    /// Esc: the session ends; with `sync_after` and something answered, Anki syncs.
    pub async fn end(&self, cfg: &Cfg) -> Result<(), &'static str> {
        self.used();
        let done = self.lock().session.take().map(|s| s.done).unwrap_or(0);
        self.play_files(&[]);
        self.review_changed();
        if cfg.sync_after && done > 0 {
            let _ = self.sync(cfg).await;
        }
        Ok(())
    }

    /// R: a side's sounds again (or the `n`-th alone).
    pub fn replay(&self, n: Option<usize>) -> Result<(), &'static str> {
        let files = {
            let st = self.lock();
            let s = st.session.as_ref().ok_or("mod-anki.review.none")?;
            let card = s.card.as_ref().ok_or("mod-anki.review.none")?;
            let side: Vec<String> = if s.revealed {
                card.a_sounds.clone()
            } else {
                card.q_sounds.clone()
            };
            match n {
                Some(i) => side.get(i).cloned().into_iter().collect(),
                None if s.revealed => card
                    .a_sounds
                    .iter()
                    .skip(card.q_sounds.len())
                    .cloned()
                    .collect(),
                None => side,
            }
        };
        if files.is_empty() {
            return Err("mod-anki.review.no_sound");
        }
        if !self.launch.on_path(PLAYER) {
            return Err("mod-anki.review.no_player");
        }
        self.play_files(&files);
        Ok(())
    }

    fn play_files(&self, files: &[String]) {
        let media = self.lock().media.clone();
        let paths: Vec<PathBuf> = match media {
            Some(m) => files
                .iter()
                .filter(|f| !f.contains('/') && !f.starts_with('.'))
                .map(|f| m.join(f))
                .filter(|p| p.is_file())
                .collect(),
            None => Vec::new(),
        };
        if (paths.is_empty() && !files.is_empty()) || !self.launch.on_path(PLAYER) {
            return;
        }
        let _ = self.launch.play(paths);
    }

    // ---- Notes: browse, edit, add.

    /// Browse: Anki's search (`猫`, `deck:日本語 tag:n5`, `nid:123`), the first 50 notes.
    pub async fn search(&self, cfg: &Cfg, query: &str) -> Result<(), &'static str> {
        {
            let mut st = self.lock();
            st.browse = json!({"query": query, "state": "loading", "total": 0, "notes": []});
        }
        self.changed();
        self.ensure(cfg).await?;
        let q = if query.trim().is_empty() {
            "deck:*".to_string()
        } else {
            query.to_string()
        };
        let r = async {
            let ids = self.conn.call("findNotes", json!({"query": q})).await?;
            let ids = review::ids(&ids);
            let total = ids.len();
            // The newest first, as Anki's browser sorts by default when nothing else is asked.
            let mut shown = ids;
            shown.sort_unstable_by(|a, b| b.cmp(a));
            shown.truncate(50);
            let infos = if shown.is_empty() {
                json!([])
            } else {
                self.conn.call("notesInfo", json!({"notes": shown})).await?
            };
            Ok::<_, ConnError>((total, infos))
        }
        .await;
        let mut st = self.lock();
        match r {
            Ok((total, infos)) => {
                let notes: Vec<Value> = infos
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|n| note_json(n, &st.models))
                    .collect();
                st.browse = json!({"query": query, "state": "ok", "total": total, "notes": notes});
            }
            Err(e) => {
                st.browse = json!({"query": query, "state": "error", "reason": reason_of(&e),
                    "detail": e.detail().unwrap_or(""), "total": 0, "notes": []});
            }
        }
        drop(st);
        self.changed();
        Ok(())
    }

    /// Writes a note's fields (and tags), then shows it again where it is shown: the card under review, Browse's row.
    pub async fn note_save(
        &self,
        cfg: &Cfg,
        id: i64,
        fields: &Map<String, Value>,
        tags: Option<Vec<String>>,
    ) -> Result<(), &'static str> {
        self.ensure(cfg).await?;
        let mut note = json!({"id": id, "fields": fields});
        if let Some(t) = tags {
            note["tags"] = json!(t);
        }
        if let Err(e) = self.conn.call("updateNote", json!({"note": note})).await {
            self.lock().error = Some(reason_of(&e));
            return Err("mod-anki.error.save");
        }
        let current = self
            .lock()
            .session
            .as_ref()
            .and_then(|s| s.card.as_ref())
            .filter(|c| c.note == id)
            .map(|c| c.id);
        if let Some(cid) = current
            && let Ok(Some(card)) = self.read_card(cid).await
        {
            if let Some(s) = self.lock().session.as_mut() {
                s.card = Some(card);
            }
            self.review_changed();
        }
        if let Ok(info) = self.conn.call("notesInfo", json!({"notes": [id]})).await
            && let Some(n) = info.as_array().and_then(|a| a.first())
        {
            let mut st = self.lock();
            let row = note_json(n, &st.models);
            if let (Some(row), Some(list)) = (
                row,
                st.browse.get_mut("notes").and_then(Value::as_array_mut),
            ) {
                for r in list.iter_mut() {
                    if r["id"] == json!(id) {
                        *r = row.clone();
                    }
                }
            }
            st.index = None;
        }
        self.changed();
        Ok(())
    }

    /// Add's live check: would this note be a duplicate (or empty)? Anki's own check.
    pub async fn check(&self, cfg: &Cfg, deck: &str, model: &str, fields: &Map<String, Value>) {
        if self.lock().anki.state != "ready" {
            return;
        }
        let first = fields
            .values()
            .next()
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let note = json!({"deckName": deck, "modelName": model, "fields": fields,
            "options": {"duplicateScope": "deck"}});
        let r = self
            .conn
            .call("canAddNotesWithErrorDetail", json!({"notes": [note]}))
            .await;
        let v = match r {
            Ok(v) => v
                .as_array()
                .and_then(|a| a.first())
                .cloned()
                .unwrap_or(json!({})),
            Err(_) => return,
        };
        let ok = v.get("canAdd").and_then(Value::as_bool).unwrap_or(false);
        let err = v.get("error").and_then(Value::as_str).unwrap_or("");
        let reason = if ok {
            None
        } else if err.contains("duplicate") {
            Some("mod-anki.add.duplicate")
        } else if err.contains("empty") {
            Some("mod-anki.add.empty")
        } else {
            Some("mod-anki.add.refused")
        };
        let _ = cfg;
        self.lock().check = match reason {
            None => json!({"text": first, "ok": true}),
            Some(r) => json!({"text": first, "ok": false, "reason": r}),
        };
        self.changed();
    }

    /// Adds a note; its id. A duplicate in the deck is refused (Anki's check).
    pub async fn add(
        &self,
        cfg: &Cfg,
        deck: &str,
        model: &str,
        fields: &Map<String, Value>,
        tags: &[String],
    ) -> Result<i64, &'static str> {
        self.ensure(cfg).await?;
        let note = json!({"deckName": deck, "modelName": model, "fields": fields, "tags": tags,
            "options": {"allowDuplicate": false, "duplicateScope": "deck"}});
        match self.conn.call("addNote", json!({"note": note})).await {
            Ok(id) => {
                let id = id.as_i64().unwrap_or(0);
                {
                    let mut st = self.lock();
                    st.check = json!({});
                    let values: Vec<String> = fields
                        .values()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect();
                    if let Some(index) = st.index.as_mut() {
                        index.push(IndexRow::of(id, &values));
                    }
                }
                self.recount().await;
                Ok(id)
            }
            Err(ConnError::Anki(e)) if e.contains("duplicate") => Err("mod-anki.add.duplicate"),
            Err(ConnError::Anki(e)) if e.contains("empty") => Err("mod-anki.add.empty"),
            Err(ConnError::Anki(e)) if e.contains("deck was not found") => {
                Err("mod-anki.add.no_deck")
            }
            Err(ConnError::Anki(e)) if e.contains("model was not found") => {
                Err("mod-anki.add.no_model")
            }
            Err(e) => Err(reason_of(&e)),
        }
    }

    // ---- What the views are asked to show.

    /// A field being typed, drawn as Browse draws a field (`猫[ねこ]` as ruby, the note type's CSS left out): the live
    /// preview under the field in Edit and Add. Asked after a pause in typing; nothing reaches Anki.
    pub fn preview(&self, text: &str) {
        let blocks: Vec<Block> = render::blocks(
            text,
            &render::Ctx {
                brackets: true,
                ..render::Ctx::default()
            },
        )
        .into_iter()
        .filter(|b| matches!(b, Block::P { .. }))
        .collect();
        self.lock().preview = json!({"text": text, "blocks": render::to_json(&blocks)});
        self.changed();
    }

    /// The panel opens on `tab` (and Browse on `query`, Add with `text`): the view follows `view.seq`.
    pub fn ask_view(&self, tab: &str, query: Option<String>, text: Option<String>) {
        let mut st = self.lock();
        st.view_seq += 1;
        let mut v = json!({"tab": tab, "seq": st.view_seq});
        if let Some(q) = query {
            v["query"] = json!(q);
        }
        if let Some(t) = text {
            v["text"] = json!(t);
        }
        st.view = v;
        drop(st);
        self.changed();
    }

    // ---- The Island.

    fn update_face(&self) {
        let Some(face) = &self.face else { return };
        let active = self
            .lock()
            .session
            .as_ref()
            .is_some_and(|s| !s.finished && (s.card.is_some() || s.loading));
        if active {
            face.raise(60);
        } else {
            face.clear();
        }
    }

    /// The opt-in "N due" on the Island: once a day, while nothing is under review, for a minute and a half.
    fn remind(&self, cfg: &Cfg) {
        if !cfg.island_due {
            return;
        }
        let today = self.today(cfg);
        let mut st = self.lock();
        let due = review::counts_of(&st.decks, &cfg.deck).total();
        if due == 0 || st.reminded == Some(today) || st.session.is_some() {
            return;
        }
        st.reminded = Some(today);
        drop(st);
        if let Some(face) = self.face.clone() {
            face.raise(15);
            if let Ok(rt) = tokio::runtime::Handle::try_current() {
                rt.spawn(async move {
                    tokio::time::sleep(Duration::from_secs(90)).await;
                    face.clear();
                });
            }
        }
    }

    // ---- The launcher's index.

    /// The index of the first fields, read once when the launcher first needs it (in the background).
    pub fn ensure_index(self: &Arc<Self>) {
        {
            let mut st = self.lock();
            if st.index.is_some() || st.index_loading || st.anki.state != "ready" {
                return;
            }
            st.index_loading = true;
        }
        let Ok(rt) = tokio::runtime::Handle::try_current() else {
            self.lock().index_loading = false;
            return;
        };
        let s = self.clone();
        rt.spawn(async move {
            let rows = s.read_index().await;
            let mut st = s.lock();
            st.index_loading = false;
            st.index = rows.ok();
        });
    }

    async fn read_index(&self) -> Result<Vec<IndexRow>, ConnError> {
        let ids = self
            .conn
            .call("findNotes", json!({"query": "deck:*"}))
            .await?;
        let mut ids = review::ids(&ids);
        ids.truncate(20_000);
        let mut out = Vec::with_capacity(ids.len());
        for chunk in ids.chunks(500) {
            let infos = self.conn.call("notesInfo", json!({"notes": chunk})).await?;
            for n in infos.as_array().into_iter().flatten() {
                let values: Vec<String> = ordered_fields(n).into_iter().map(|f| f.1).collect();
                out.push(IndexRow::of(
                    n.get("noteId").and_then(Value::as_i64).unwrap_or(0),
                    &values,
                ));
            }
        }
        Ok(out)
    }

    /// The launcher's rows for `q`: notes whose first field (or its reading) starts with it, then those that contain
    /// it; with a prefix in effect also "Add “q” to Anki".
    pub fn launcher_rows(self: &Arc<Self>, q: &str, with_prefix: bool) -> Vec<LauncherRow> {
        let q = q.trim();
        let mut rows = Vec::new();
        let cjk = q.chars().any(|c| c as u32 >= 0x3000);
        if q.is_empty() || (!with_prefix && q.chars().count() < if cjk { 1 } else { 3 }) {
            return rows;
        }
        self.ensure_index();
        let lq = q.to_lowercase();
        let st = self.lock();
        if let Some(index) = &st.index {
            let mut hits: Vec<(u8, &IndexRow)> = index
                .iter()
                .filter_map(|r| {
                    let first = r.first.to_lowercase();
                    let rank = if first == lq || r.reading == q {
                        0
                    } else if first.starts_with(&lq) || r.reading.starts_with(q) {
                        1
                    } else if with_prefix
                        && (first.contains(&lq) || r.second.to_lowercase().contains(&lq))
                    {
                        2
                    } else {
                        return None;
                    };
                    Some((rank, r))
                })
                .collect();
            hits.sort_by_key(|h| (h.0, h.1.first.chars().count()));
            for (_, r) in hits.into_iter().take(if with_prefix { 8 } else { 3 }) {
                let sub = if r.reading != r.first && !r.reading.is_empty() {
                    format!("{} · {}", r.reading, r.second)
                } else {
                    r.second.clone()
                };
                rows.push(LauncherRow {
                    key: format!("note-{}", r.id),
                    name: r.first.clone(),
                    sub,
                    icon: "style".into(),
                    action: "anki.find".into(),
                    args: json!({"text": format!("nid:{}", r.id)}),
                });
            }
        }
        if with_prefix {
            rows.push(LauncherRow {
                key: "add".into(),
                name: self.texts.t("mod-anki.launcher.add", &[("text", q)]),
                sub: self.texts.t("mod-anki.launcher.add.sub", &[]),
                icon: "add_card".into(),
                action: "anki.compose".into(),
                args: json!({"text": q}),
            });
        }
        rows
    }
}

/// A note's fields in their order: `(name, raw value)`.
fn ordered_fields(n: &Value) -> Vec<(String, String)> {
    let mut f: Vec<(i64, String, String)> = n
        .get("fields")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(k, v)| {
            (
                v.get("order").and_then(Value::as_i64).unwrap_or(0),
                k.clone(),
                v.get("value")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            )
        })
        .collect();
    f.sort_by_key(|x| x.0);
    f.into_iter().map(|x| (x.1, x.2)).collect()
}

/// A note as Browse shows it: each field raw (for editing) and drawn (its blocks, furigana read).
fn note_json(n: &Value, models: &BTreeMap<String, Model>) -> Option<Value> {
    let id = n.get("noteId")?.as_i64()?;
    let model = n.get("modelName").and_then(Value::as_str).unwrap_or("");
    let css = models.get(model).map(|m| m.css.as_str()).unwrap_or("");
    let fields: Vec<Value> = ordered_fields(n)
        .into_iter()
        .map(|(name, value)| {
            let blocks: Vec<Block> = render::blocks(
                &value,
                &render::Ctx {
                    brackets: true,
                    css,
                    ..render::Ctx::default()
                },
            )
            .into_iter()
            .filter(|b| matches!(b, Block::P { .. }))
            .collect();
            json!({"name": name, "value": value, "text": render::plain(&value), "blocks": render::to_json(&blocks)})
        })
        .collect();
    Some(json!({
        "id": id,
        "model": model,
        "tags": n.get("tags").cloned().unwrap_or(json!([])),
        "cards": n.get("cards").and_then(Value::as_array).map(|c| c.len()).unwrap_or(0),
        "fields": fields,
    }))
}
