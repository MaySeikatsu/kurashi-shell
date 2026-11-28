//! AnkiConnect (add-on 2055492159, API version 6; docs/ux/anki.md "The data route"): one POST of `{action, version,
//! params, key?}` to `127.0.0.1:8765` per call, `{result, error}` back. The daemon sends no `Origin` header, so
//! AnkiConnect lets it in without its permission dialog; an `apiKey` set in the add-on's config is sent as `key`. Over
//! the mod kit's `Http` (a blocking thread), so the tests run against an AnkiConnect of their own.

use std::sync::{Arc, Mutex};

use kurashi_mod_kit::http::{Http, HttpError, Request};
use serde_json::{Value, json};

/// The API version this mod speaks.
pub const VERSION: u64 = 6;
/// Where AnkiConnect listens by default.
pub const DEFAULT_URL: &str = "http://127.0.0.1:8765";

/// Why a call did not answer. Each is said in words by the views (an i18n key in `reason`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnError {
    /// Nothing listens: Anki is closed, or AnkiConnect is not installed.
    Closed,
    /// AnkiConnect wants its key (`apiKey` in its config) and has none or another.
    Key,
    /// Anki answered with an error: its words.
    Anki(String),
    /// The answer was not AnkiConnect's (another program on the port, a proxy).
    Garbled(String),
}

impl ConnError {
    pub fn reason(&self) -> &'static str {
        match self {
            Self::Closed => "mod-anki.state.closed",
            Self::Key => "mod-anki.state.key",
            Self::Anki(_) => "mod-anki.error.anki",
            Self::Garbled(_) => "mod-anki.error.garbled",
        }
    }

    pub fn detail(&self) -> Option<&str> {
        match self {
            Self::Anki(s) | Self::Garbled(s) => Some(s),
            _ => None,
        }
    }
}

/// A connection to AnkiConnect: its address, the key if there is one, and the transport.
#[derive(Clone)]
pub struct Conn {
    http: Arc<dyn Http>,
    url: Arc<Mutex<String>>,
    key: Arc<Mutex<Option<String>>>,
}

impl Conn {
    pub fn new(http: Arc<dyn Http>, url: &str) -> Self {
        Self {
            http,
            url: Arc::new(Mutex::new(url.to_string())),
            key: Arc::new(Mutex::new(None)),
        }
    }

    pub fn set_url(&self, url: &str) {
        *self.url.lock().unwrap() = url.to_string();
    }

    pub fn set_key(&self, key: Option<String>) {
        *self.key.lock().unwrap() = key.filter(|k| !k.is_empty());
    }

    pub fn has_key(&self) -> bool {
        self.key.lock().unwrap().is_some()
    }

    /// One action; its `result`.
    pub async fn call(&self, action: &str, params: Value) -> Result<Value, ConnError> {
        let mut body = json!({ "action": action, "version": VERSION, "params": params });
        if let Some(k) = self.key.lock().unwrap().clone() {
            body["key"] = json!(k);
        }
        let url = self.url.lock().unwrap().clone();
        let req = Request {
            url,
            headers: Vec::new(),
            body: Some(body.to_string()),
        };
        let text = match self.http.fetch(req).await {
            Ok(t) => t,
            Err(HttpError::Offline(_)) => return Err(ConnError::Closed),
            Err(HttpError::Status { code, body, .. }) => {
                return Err(ConnError::Garbled(format!("HTTP {code}: {}", head(&body))));
            }
            Err(HttpError::Body(e)) => return Err(ConnError::Garbled(e)),
        };
        let v: Value = serde_json::from_str(&text).map_err(|_| ConnError::Garbled(head(&text)))?;
        match v.get("error") {
            Some(Value::String(e)) if e.contains("api key") => Err(ConnError::Key),
            Some(Value::String(e)) => Err(ConnError::Anki(plain_words(e))),
            Some(Value::Null) | None if v.get("result").is_some() => Ok(v["result"].clone()),
            _ => Err(ConnError::Garbled(head(&text))),
        }
    }

    /// Several actions in one request (`multi`): each one's result or its error.
    pub async fn multi(
        &self,
        actions: Vec<(&str, Value)>,
    ) -> Result<Vec<Result<Value, ConnError>>, ConnError> {
        // AnkiConnect checks the key of each action inside `multi` too.
        let key = self.key.lock().unwrap().clone();
        let list: Vec<Value> = actions
            .into_iter()
            .map(|(a, p)| {
                let mut v = json!({ "action": a, "version": VERSION, "params": p });
                if let Some(k) = &key {
                    v["key"] = json!(k);
                }
                v
            })
            .collect();
        let out = self.call("multi", json!({ "actions": list })).await?;
        Ok(out
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|r| match r.get("error") {
                Some(Value::String(e)) => Err(ConnError::Anki(plain_words(e))),
                _ => Ok(r.get("result").cloned().unwrap_or(r)),
            })
            .collect())
    }
}

/// Anki's own words without the Unicode isolates its translations wrap every value in (Fluent's U+2068 … U+2069:
/// `"<\u{2068}1\u{2069}m"` on a button, around the details of an error). The shell's text draws them as nothing at best.
pub fn plain_words(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\u{2066}'..='\u{2069}'))
        .collect()
}

fn head(s: &str) -> String {
    s.chars().take(200).collect()
}
