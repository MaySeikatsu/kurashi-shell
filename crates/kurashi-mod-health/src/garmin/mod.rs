//! Garmin Connect's Personal API as a source (K168, I618; docs/ux/health.md "Feasibility"). The user makes a key on
//! Garmin Connect's website and gives it to the mod once (`health.garmin.key`); it is kept in the keyring (libsecret),
//! never in the config. The mod trades it for a day's access token ([`auth`]), asks the day's parts one by one and maps
//! the answers into the history's [`Day`] ([`map`]). Built against Garmin's published paths and its Python client;
//! the answers' shapes are still to be checked against a real account (I618): `health.garmin.sample` keeps a day's
//! raw answers for that.
//!
//! Errors are the source's word for the panel (an i18n key): no key, the key refused, Garmin refusing the data, a rate
//! limit (with a pause the source keeps itself, so a backfill or a refresh does not hammer it), offline, a server error,
//! an answer it cannot read.

pub mod auth;
pub mod map;

use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::NaiveDate;
use kurashi_mod_api::BoxFuture;
use kurashi_mod_kit::http::{Header, Http, HttpError, Request};
use kurashi_mod_kit::secret::{ApiKey, KeyError, Secrets};
use serde_json::Value;

use crate::model::Day;
use crate::source::Source;
use crate::time::Clock;
use auth::{TOKEN_PATH, Token};
use map::Answers;

/// The API's address (Garmin's client: `DEFAULT_BASE_URL`).
pub const BASE_URL: &str = "https://personal.connectapi.garmin.com";

/// Where the key lives in the keyring: `secret-tool lookup service kurashi-health account garmin-personal-api`.
pub const KEY_ATTRS: [&str; 4] = [
    "service",
    "kurashi-health",
    "account",
    "garmin-personal-api",
];
pub const KEY_LABEL: &str = "Kurashi Health: Garmin Personal API key";

/// The pause between two days of a backfill: one day is nine requests, and Garmin publishes no rate limit.
pub const PACE_MS: u64 = 20_000;
/// The first pause after a 429 without a `Retry-After`; it doubles each time, up to [`HOLD_MAX_MS`].
const HOLD_FIRST_MS: i64 = 60_000;
const HOLD_MAX_MS: i64 = 60 * 60_000;

/// The parts of one day and their paths (Garmin's client `client.py`). `{d}` is the day, `YYYY-MM-DD`.
pub const PARTS: [(&str, &str); 9] = [
    (
        "summary",
        "/usersummary-service/v2/dailysummaries?startDate={d}&endDate={d}",
    ),
    ("sleep", "/sleep-service/sleep/dailySleep?date={d}"),
    ("hrv", "/hrv-service/hrv/{d}"),
    (
        "heart_rate",
        "/wellness-service/wellness/dailyHeartRate?date={d}",
    ),
    (
        "body_battery",
        "/wellness-service/wellness/bodyBattery/reports/daily?startDate={d}&endDate={d}",
    ),
    ("stress", "/usersummary-service/stats/stress/daily/{d}/{d}"),
    (
        "spo2",
        "/wellness-service/wellness/daily/spo2acclimation/{d}",
    ),
    ("vo2max", "/metrics-service/metrics/maxmet/daily/{d}/{d}"),
    (
        "activities",
        "/activitylist-service/activities/search/activities?start=0&limit=20&startDate={d}&endDate={d}",
    ),
];

/// The refusal when no key is in the keyring.
pub const NO_KEY: &str = "mod-health.garmin.no_key";
/// Where the user makes a key (web only; Garmin's FAQ).
pub const KEY_PAGE: &str = "https://connect.garmin.com/app/settings/personalApiToken";

/// Why the source cannot answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    NoKey,
    Keyring(KeyError),
    /// The key was refused (expired, deleted on Garmin Connect, mistyped).
    KeyRejected,
    /// Garmin refused the data (403).
    Forbidden,
    /// Too many requests: the source waits until then (epoch ms).
    RateLimited {
        until_ms: i64,
    },
    Offline,
    Server(u16),
    /// An answer that is not what the source reads (the API changed).
    Shape,
}

impl Fault {
    /// The i18n key the panel shows.
    pub fn reason(&self) -> &'static str {
        match self {
            Self::NoKey => NO_KEY,
            Self::Keyring(KeyError::NoSecretTool) => "mod-health.garmin.no_secret_tool",
            Self::Keyring(_) => "mod-health.garmin.keyring",
            Self::KeyRejected => "mod-health.garmin.key_rejected",
            Self::Forbidden => "mod-health.garmin.forbidden",
            Self::RateLimited { .. } => "mod-health.garmin.rate_limited",
            Self::Offline => "mod-health.garmin.offline",
            Self::Server(_) => "mod-health.garmin.server",
            Self::Shape => "mod-health.garmin.shape",
        }
    }
}

struct Inner {
    base: String,
    http: Arc<dyn Http>,
    secrets: Arc<dyn Secrets>,
    clock: Clock,
    token: Mutex<Option<Token>>,
    /// A rate limit's pause: no request before this (epoch ms), and how many 429s in a row.
    hold: Mutex<(i64, u32)>,
}

/// The Garmin source. Cheap to clone; the token and the pause are shared by every clone.
#[derive(Clone)]
pub struct Garmin(Arc<Inner>);

fn attrs() -> Vec<String> {
    KEY_ATTRS.iter().map(|s| s.to_string()).collect()
}

impl Garmin {
    pub fn new(base: &str, http: Arc<dyn Http>, secrets: Arc<dyn Secrets>, clock: Clock) -> Self {
        Self(Arc::new(Inner {
            base: base.trim_end_matches('/').to_string(),
            http,
            secrets,
            clock,
            token: Mutex::new(None),
            hold: Mutex::new((0, 0)),
        }))
    }

    /// Keeps `key` in the keyring (it replaces the one there) and forgets the token of the old key.
    pub async fn set_key(&self, key: &str) -> Result<(), Fault> {
        let key = key.trim();
        if key.is_empty() {
            return Err(Fault::NoKey);
        }
        self.0
            .secrets
            .store(attrs(), KEY_LABEL.into(), ApiKey::new(key.to_string()))
            .await
            .map_err(Fault::Keyring)?;
        self.forget_token();
        Ok(())
    }

    /// Takes the key out of the keyring.
    pub async fn clear_key(&self) -> Result<(), Fault> {
        self.forget_token();
        self.0.secrets.clear(attrs()).await.map_err(Fault::Keyring)
    }

    /// Whether a key is in the keyring (`Err` when the keyring cannot say).
    pub async fn has_key(&self) -> Result<bool, Fault> {
        match self.0.secrets.lookup(attrs()).await {
            Ok(k) => Ok(k.is_some()),
            Err(e) => Err(Fault::Keyring(e)),
        }
    }

    /// Trades the key for a token now (the panel's "Test the connection").
    pub async fn check(&self) -> Result<(), Fault> {
        self.0.bearer(true).await.map(|_| ())
    }

    fn forget_token(&self) {
        *self.0.token.lock().expect("token") = None;
    }

    /// The raw answers of day `d`, one file a part in `dir` (0600): what the mapping is checked against (I618).
    /// Returns how many parts answered.
    pub async fn sample(&self, d: NaiveDate, dir: &Path) -> Result<usize, String> {
        let answers = self
            .0
            .answers(d)
            .await
            .map_err(|f| f.reason().to_string())?;
        crate::history::make_private_dir(dir).map_err(|e| e.to_string())?;
        for (part, v) in &answers.parts {
            let body = serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?;
            crate::history::write_private(&dir.join(format!("{part}.json")), &body)
                .map_err(|e| e.to_string())?;
        }
        Ok(answers.parts.len())
    }
}

impl Inner {
    /// The access token: the one held while it is fresh, else a new one from the key. `force` asks for a new one.
    async fn bearer(&self, force: bool) -> Result<ApiKey, Fault> {
        let now = self.clock.now_ms();
        if !force
            && let Some(t) = self
                .token
                .lock()
                .expect("token")
                .as_ref()
                .filter(|t| t.fresh(now))
        {
            return Ok(t.bearer.clone());
        }
        self.held()?;
        let key = match self.secrets.lookup(attrs()).await {
            Ok(Some(k)) => k,
            Ok(None) => return Err(Fault::NoKey),
            Err(e) => return Err(Fault::Keyring(e)),
        };
        let req = Request::post_empty(format!("{}{TOKEN_PATH}", self.base))
            .header("accept", Header::Plain("*/*".into()))
            .header(
                "authorization",
                Header::Secret {
                    prefix: "ApiKey ",
                    key,
                },
            );
        let body = match self.http.fetch(req).await {
            Ok(b) => b,
            Err(HttpError::Status {
                code: 400 | 401 | 403,
                ..
            }) => return Err(Fault::KeyRejected),
            Err(e) => return Err(self.fault(e)),
        };
        let token = Token::parse(&body).ok_or(Fault::Shape)?;
        let bearer = token.bearer.clone();
        *self.token.lock().expect("token") = Some(token);
        Ok(bearer)
    }

    /// No request while a rate limit's pause runs.
    fn held(&self) -> Result<(), Fault> {
        let (until_ms, _) = *self.hold.lock().expect("hold");
        if self.clock.now_ms() < until_ms {
            return Err(Fault::RateLimited { until_ms });
        }
        Ok(())
    }

    fn fault(&self, e: HttpError) -> Fault {
        match e {
            HttpError::Status { code: 401, .. } => Fault::KeyRejected,
            HttpError::Status { code: 403, .. } => Fault::Forbidden,
            HttpError::Status {
                code: 429,
                retry_after,
                ..
            } => {
                let mut h = self.hold.lock().expect("hold");
                let wait = retry_after.map_or_else(
                    || (HOLD_FIRST_MS << h.1.min(6)).min(HOLD_MAX_MS),
                    |s| (s as i64 * 1000).min(HOLD_MAX_MS * 6),
                );
                *h = (self.clock.now_ms() + wait, h.1 + 1);
                Fault::RateLimited { until_ms: h.0 }
            }
            HttpError::Status { code, .. } if code >= 500 => Fault::Server(code),
            HttpError::Status { .. } => Fault::Shape,
            HttpError::Offline(_) | HttpError::Body(_) => Fault::Offline,
        }
    }

    /// One part: `None` when Garmin has nothing for it (404, an empty answer). A 401 on a held token asks for a new
    /// token once.
    async fn get(&self, path: &str) -> Result<Option<Value>, Fault> {
        for attempt in 0..2 {
            self.held()?;
            let bearer = self.bearer(attempt == 1).await?;
            let req = Request::get(format!("{}{path}", self.base))
                .header("accept", Header::Plain("application/json".into()))
                .header(
                    "authorization",
                    Header::Secret {
                        prefix: "Bearer ",
                        key: bearer,
                    },
                );
            match self.http.fetch(req).await {
                Ok(body) if body.trim().is_empty() => return Ok(None),
                Ok(body) => {
                    *self.hold.lock().expect("hold") = (0, 0);
                    return serde_json::from_str(&body)
                        .map(Some)
                        .map_err(|_| Fault::Shape);
                }
                Err(HttpError::Status {
                    code: 404 | 204, ..
                }) => return Ok(None),
                Err(HttpError::Status { code: 401, .. }) if attempt == 0 => {
                    *self.token.lock().expect("token") = None;
                }
                Err(e) => return Err(self.fault(e)),
            }
        }
        Err(Fault::KeyRejected)
    }

    async fn answers(&self, d: NaiveDate) -> Result<Answers, Fault> {
        let day = d.format("%Y-%m-%d").to_string();
        let mut out = Answers::default();
        for (part, path) in PARTS {
            if let Some(v) = self.get(&path.replace("{d}", &day)).await? {
                out.parts.push((part, v));
            }
        }
        Ok(out)
    }
}

impl Source for Garmin {
    fn id(&self) -> &'static str {
        "garmin"
    }
    fn demo(&self) -> bool {
        false
    }
    fn fetch(&self, d: NaiveDate) -> BoxFuture<Result<Option<Day>, String>> {
        let me = self.0.clone();
        Box::pin(async move {
            let answers = me.answers(d).await.map_err(|f| {
                tracing::debug!(fault = ?f, day = %d, "garmin: no answer");
                f.reason().to_string()
            })?;
            Ok(map::day(d, &answers, &me.clock, me.clock.now_ms()))
        })
    }
    fn pace_ms(&self) -> u64 {
        PACE_MS
    }
}

/// A transport that reaches nothing (the tests' default: no test talks to Garmin by accident).
pub struct Unreachable;

impl Http for Unreachable {
    fn fetch(&self, _req: Request) -> BoxFuture<Result<String, HttpError>> {
        Box::pin(async { Err(HttpError::Offline("unreachable".into())) })
    }
    fn stream(&self, _req: Request) -> BoxFuture<Result<kurashi_mod_kit::http::Lines, HttpError>> {
        Box::pin(async { Err(HttpError::Offline("unreachable".into())) })
    }
}

/// A keyring with nothing in it that keeps nothing (the tests' default: no test writes the user's keyring).
pub struct EmptyKeyring;

impl Secrets for EmptyKeyring {
    fn lookup(&self, _attrs: Vec<String>) -> BoxFuture<Result<Option<ApiKey>, KeyError>> {
        Box::pin(async { Ok(None) })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use kurashi_mod_kit::secret::MemoryKeyring;

    use super::*;

    /// A scripted Garmin: answers in order, and the requests seen.
    #[derive(Default)]
    struct Script {
        answers: Mutex<VecDeque<Result<String, HttpError>>>,
        seen: Mutex<Vec<(String, String)>>,
    }

    impl Http for Script {
        fn fetch(&self, req: Request) -> BoxFuture<Result<String, HttpError>> {
            let auth = req
                .find("authorization")
                .map(|h| format!("{h:?}"))
                .unwrap_or_default();
            self.seen.lock().unwrap().push((req.url.clone(), auth));
            let a = self
                .answers
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Err(HttpError::Status {
                    code: 404,
                    body: String::new(),
                    retry_after: None,
                }));
            Box::pin(async move { a })
        }
        fn stream(
            &self,
            _req: Request,
        ) -> BoxFuture<Result<kurashi_mod_kit::http::Lines, HttpError>> {
            Box::pin(async { Err(HttpError::Offline("no stream".into())) })
        }
    }

    fn status(code: u16, retry_after: Option<u64>) -> Result<String, HttpError> {
        Err(HttpError::Status {
            code,
            body: String::new(),
            retry_after,
        })
    }

    fn setup(key: Option<&str>) -> (Garmin, Arc<Script>, Clock) {
        let clock = Clock::fixed("2026-11-26T15:00:00+01:00");
        let http = Arc::new(Script::default());
        let g = Garmin::new(
            "https://garmin.test/",
            http.clone(),
            Arc::new(key.map_or_else(MemoryKeyring::default, MemoryKeyring::holding)),
            clock.clone(),
        );
        (g, http, clock)
    }

    fn jwt_for(clock: &Clock, hours: i64) -> String {
        auth::test_jwt(clock.now_ms() / 1000 + hours * 3600)
    }

    #[tokio::test]
    async fn a_day_is_nine_parts_with_one_token_and_the_key_never_shows() {
        let (g, http, clock) = setup(Some("key-123456"));
        let d = clock.today();
        {
            let mut a = http.answers.lock().unwrap();
            a.push_back(Ok(jwt_for(&clock, 24)));
            a.push_back(Ok(
                r#"{"data":[{"totalSteps":4200,"restingHeartRate":55}]}"#.into(),
            ));
            // The other parts: 404 (nothing for that day).
        }
        let day = g.fetch(d).await.unwrap().unwrap();
        assert_eq!((day.steps, day.resting_hr), (Some(4200), Some(55)));
        let seen = http.seen.lock().unwrap().clone();
        assert_eq!(seen.len(), 1 + PARTS.len());
        assert_eq!(seen[0].0, format!("https://garmin.test{TOKEN_PATH}"));
        assert_eq!(seen[0].1, "\"ApiKey ***\"");
        assert!(seen[1].0.ends_with(
            "/usersummary-service/v2/dailysummaries?startDate=2026-11-26&endDate=2026-11-26"
        ));
        assert!(seen[1..].iter().all(|(_, a)| a == "\"Bearer ***\""));
        // The next day reuses the token.
        g.fetch(d).await.unwrap();
        assert_eq!(http.seen.lock().unwrap().len(), 2 * PARTS.len() + 1);
    }

    #[tokio::test]
    async fn no_key_a_refused_key_and_a_token_that_runs_out() {
        let (g, http, clock) = setup(None);
        assert_eq!(
            g.fetch(clock.today()).await,
            Err("mod-health.garmin.no_key".into())
        );
        assert!(http.seen.lock().unwrap().is_empty(), "no key, no request");

        g.set_key("  key-abcdef  ").await.unwrap();
        assert!(g.has_key().await.unwrap());
        http.answers.lock().unwrap().push_back(status(401, None));
        assert_eq!(g.check().await, Err(Fault::KeyRejected));

        // A token with less than an hour left is traded again.
        {
            let mut a = http.answers.lock().unwrap();
            a.push_back(Ok(jwt_for(&clock, 1) /* runs out within the window */));
            a.push_back(Ok(jwt_for(&clock, 24)));
        }
        g.check().await.unwrap();
        let before = http.seen.lock().unwrap().len();
        g.0.bearer(false).await.unwrap();
        assert_eq!(
            http.seen.lock().unwrap().len(),
            before + 1,
            "a stale token is exchanged again"
        );

        // A 401 on a held token: one new token, then the request again.
        {
            let mut a = http.answers.lock().unwrap();
            a.push_back(status(401, None));
            a.push_back(Ok(jwt_for(&clock, 24)));
            a.push_back(Ok(r#"{"totalSteps": 10}"#.into()));
        }
        assert_eq!(
            g.0.get("/x").await.unwrap(),
            Some(serde_json::json!({"totalSteps": 10}))
        );

        g.clear_key().await.unwrap();
        assert!(!g.has_key().await.unwrap());
        assert_eq!(g.check().await, Err(Fault::NoKey));
    }

    #[tokio::test]
    async fn a_rate_limit_pauses_the_source_and_errors_say_what_failed() {
        let (g, http, clock) = setup(Some("key-123456"));
        {
            let mut a = http.answers.lock().unwrap();
            a.push_back(Ok(jwt_for(&clock, 24)));
            a.push_back(status(429, Some(120)));
        }
        let d = clock.today();
        assert_eq!(
            g.fetch(d).await,
            Err("mod-health.garmin.rate_limited".into())
        );
        let n = http.seen.lock().unwrap().len();
        assert_eq!(
            g.fetch(d).await,
            Err("mod-health.garmin.rate_limited".into())
        );
        assert_eq!(
            http.seen.lock().unwrap().len(),
            n,
            "no request during the pause"
        );
        clock.advance(chrono::Duration::seconds(121));

        for (answer, reason) in [
            (status(503, None), "mod-health.garmin.server"),
            (status(403, None), "mod-health.garmin.forbidden"),
            (
                Err(HttpError::Offline("dns".into())),
                "mod-health.garmin.offline",
            ),
            (Ok("<html>".into()), "mod-health.garmin.shape"),
        ] {
            http.answers.lock().unwrap().push_back(answer);
            assert_eq!(g.fetch(d).await, Err(reason.into()));
        }
        // Without Retry-After the pause starts at a minute and doubles.
        http.answers.lock().unwrap().push_back(status(429, None));
        let Err(Fault::RateLimited { until_ms }) = g.0.get("/x").await else {
            panic!("a 429 is a rate limit")
        };
        assert_eq!(until_ms - clock.now_ms(), 60_000);
    }

    #[tokio::test]
    async fn a_sample_keeps_each_part_private() {
        let (g, http, clock) = setup(Some("key-123456"));
        {
            let mut a = http.answers.lock().unwrap();
            a.push_back(Ok(jwt_for(&clock, 24)));
            a.push_back(Ok(r#"{"data":[]}"#.into()));
            a.push_back(Ok(r#"{"dailySleepDTO":{}}"#.into()));
        }
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("garmin-sample").join("2026-11-26");
        assert_eq!(g.sample(clock.today(), &out).await.unwrap(), 2);
        let written = std::fs::read_to_string(out.join("sleep.json")).unwrap();
        assert!(written.contains("dailySleepDTO"));
        assert!(!written.contains("key-123456"));
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(out.join("summary.json"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
