//! A small AnkiConnect of the tests' own, in memory, behind the mod kit's `Http`: a collection of two decks, a few notes
//! with Japanese and a cloze, AnkiConnect's answers in its own shapes (read from its 25.11.9.0 source), and a scheduler
//! that is just enough — Again keeps a card in learning a minute, the rest send it away — so a session can be followed.
//! It can be closed (nothing listens), want a key, or fail a sync with Anki's words.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use kurashi_mod_anki::launch::Launch;
use kurashi_mod_kit::http::{Http, HttpError, Lines, Request};
use kurashi_mod_kit::notify::BoxFut;
use serde_json::{Value, json};

#[derive(Clone, Debug)]
pub struct Card {
    pub id: i64,
    pub nid: i64,
    pub deck: String,
    pub ord: i64,
    /// 0 new, 1 learning, 2 review, -1 suspended.
    pub queue: i64,
    /// Learning: epoch seconds; review: due today or not.
    pub due: i64,
    pub due_now: bool,
    pub reps: i64,
}

#[derive(Clone, Debug)]
pub struct Note {
    pub id: i64,
    pub model: String,
    pub fields: Vec<(String, String)>,
    pub tags: Vec<String>,
}

#[derive(Default)]
pub struct State {
    pub closed: bool,
    pub key: Option<String>,
    pub sync_error: Option<String>,
    pub syncs: u32,
    pub exits: u32,
    pub cards: Vec<Card>,
    pub notes: BTreeMap<i64, Note>,
    pub answered: Vec<(i64, u64)>,
    pub undo: Vec<Card>,
    pub reviewed_before: Vec<(String, u64)>,
    pub today: String,
    pub media: PathBuf,
    pub now_s: i64,
    pub calls: Vec<String>,
    next_id: i64,
}

#[derive(Clone)]
pub struct Fake(pub Arc<Mutex<State>>);

pub const CSS: &str = ".card { font-family: arial; font-size: 20px; text-align: center; color: black; background-color: white; } .jp { font-size: 40px; }";

impl Fake {
    pub fn new(media: PathBuf, today: &str, now_s: i64) -> Self {
        let mut s = State {
            media,
            today: today.into(),
            now_s,
            next_id: 1_700_000_000_000,
            ..State::default()
        };
        let mut add = |id: i64,
                       model: &str,
                       deck: &str,
                       fields: &[(&str, &str)],
                       queue: i64,
                       due_now: bool| {
            s.notes.insert(
                id,
                Note {
                    id,
                    model: model.into(),
                    fields: fields
                        .iter()
                        .map(|(k, v)| (k.to_string(), v.to_string()))
                        .collect(),
                    tags: vec![],
                },
            );
            s.cards.push(Card {
                id: id + 1,
                nid: id,
                deck: deck.into(),
                ord: 0,
                queue,
                due: if queue == 1 { now_s - 30 } else { 0 },
                due_now,
                reps: if queue == 0 { 0 } else { 3 },
            });
        };
        add(
            100,
            "Japanese",
            "日本語",
            &[
                ("Expression", "猫"),
                ("Reading", "猫[ねこ]"),
                ("Meaning", "cat"),
            ],
            2,
            true,
        );
        add(
            200,
            "Japanese",
            "日本語",
            &[
                ("Expression", "犬"),
                ("Reading", "犬[いぬ]"),
                ("Meaning", "dog"),
            ],
            1,
            true,
        );
        add(
            300,
            "Japanese",
            "日本語",
            &[
                ("Expression", "鳥"),
                ("Reading", "鳥[とり]"),
                ("Meaning", "bird [sound:tori.mp3]"),
            ],
            0,
            false,
        );
        add(
            400,
            "Cloze",
            "日本語::文法",
            &[("Text", "{{c1::食べる::verb}} to eat"), ("Extra", "")],
            2,
            true,
        );
        add(
            500,
            "Basic",
            "Deutsch",
            &[("Front", "Haus"), ("Back", "house")],
            2,
            false,
        );
        s.reviewed_before = vec![("2026-11-27".into(), 30), ("2026-11-26".into(), 12)];
        Fake(Arc::new(Mutex::new(s)))
    }

    pub fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap()
    }

    fn handle(&self, req: &Value) -> Value {
        let action = req["action"].as_str().unwrap_or("");
        let p = &req["params"];
        let mut s = self.state();
        s.calls.push(action.to_string());
        if s.key.is_some() && req.get("key").and_then(Value::as_str) != s.key.as_deref() {
            return json!({"result": null, "error": "valid api key must be provided"});
        }
        let r: Result<Value, String> = match action {
            "multi" => {
                drop(s);
                let out: Vec<Value> = p["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|a| self.handle(a))
                    .collect();
                return json!({"result": out, "error": null});
            }
            "version" => Ok(json!(6)),
            "deckNames" => Ok(json!(deck_names(&s))),
            "deckNamesAndIds" => Ok(Value::Object(
                deck_names(&s)
                    .into_iter()
                    .enumerate()
                    .map(|(i, d)| (d, json!(i + 1)))
                    .collect(),
            )),
            // As Anki 26.09: keyed by the deck's id, the deck named by its last part only.
            "getDeckStats" => {
                let all = deck_names(&s);
                let mut out = serde_json::Map::new();
                for name in p["decks"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(Value::as_str)
                {
                    let Some(i) = all.iter().position(|d| d == name) else {
                        continue;
                    };
                    let inside =
                        |c: &&Card| c.deck == name || c.deck.starts_with(&format!("{name}::"));
                    let now = s.now_s;
                    let n = s
                        .cards
                        .iter()
                        .filter(inside)
                        .filter(|c| c.queue == 0)
                        .count();
                    let l = s
                        .cards
                        .iter()
                        .filter(inside)
                        .filter(|c| c.queue == 1 && c.due <= now)
                        .count();
                    let r = s
                        .cards
                        .iter()
                        .filter(inside)
                        .filter(|c| c.queue == 2 && c.due_now)
                        .count();
                    let t = s.cards.iter().filter(inside).count();
                    out.insert(
                        (i + 1).to_string(),
                        json!({"deck_id": i + 1, "name": name.rsplit("::").next().unwrap_or(name), "new_count": n, "learn_count": l, "review_count": r, "total_in_deck": t}),
                    );
                }
                Ok(Value::Object(out))
            }
            "getNumCardsReviewedByDay" => {
                let mut rows: Vec<Value> = Vec::new();
                let today = s.answered.len() as u64;
                if today > 0 {
                    rows.push(json!([s.today, today]));
                }
                rows.extend(s.reviewed_before.iter().map(|(d, n)| json!([d, n])));
                Ok(json!(rows))
            }
            "getNumCardsReviewedToday" => Ok(json!(s.answered.len())),
            "getMediaDirPath" => Ok(json!(s.media.to_string_lossy())),
            "modelNames" => Ok(json!(["Basic", "Cloze", "Japanese"])),
            "findModelsByName" => Ok(json!(
                p["modelNames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|n| model(n.as_str()?))
                    .collect::<Vec<_>>()
            )),
            "findCards" => {
                let q = p["query"].as_str().unwrap_or("");
                let deck = q
                    .strip_prefix("deck:\"")
                    .and_then(|r| r.split('"').next())
                    .map(|d| d.replace('\\', ""));
                let now = s.now_s;
                let ids: Vec<i64> = s
                    .cards
                    .iter()
                    .filter(|c| {
                        deck.as_ref()
                            .is_none_or(|d| c.deck == *d || c.deck.starts_with(&format!("{d}::")))
                    })
                    .filter(|c| {
                        if q.contains("is:new") {
                            c.queue == 0
                        } else if q.contains("is:due is:learn") {
                            c.queue == 1 && c.due <= now
                        } else if q.contains("is:due -is:learn") {
                            c.queue == 2 && c.due_now
                        } else if q.contains("is:learn") {
                            c.queue == 1
                        } else {
                            true
                        }
                    })
                    .map(|c| c.id)
                    .collect();
                Ok(json!(ids))
            }
            "cardsInfo" => {
                let out: Vec<Value> = p["cards"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|id| {
                        s.cards
                            .iter()
                            .find(|c| Some(c.id) == id.as_i64())
                            .map(|c| card_info(c, &s.notes[&c.nid]))
                            .unwrap_or(json!({}))
                    })
                    .collect();
                Ok(json!(out))
            }
            "answerCards" => {
                let mut ok = Vec::new();
                for a in p["answers"].as_array().unwrap() {
                    let id = a["cardId"].as_i64().unwrap();
                    let ease = a["ease"].as_u64().unwrap();
                    let now = s.now_s;
                    let today = s.today.clone();
                    let snapshot = s.cards.iter().find(|c| c.id == id).cloned();
                    match s.cards.iter_mut().find(|c| c.id == id) {
                        Some(c) if c.queue >= 0 => {
                            c.reps += 1;
                            if ease == 1 {
                                c.queue = 1;
                                c.due = now + 60;
                            } else {
                                c.queue = 2;
                                c.due_now = false;
                            }
                            let _ = today;
                            ok.push(json!(true));
                        }
                        _ => {
                            ok.push(json!(false));
                            continue;
                        }
                    }
                    s.undo.push(snapshot.unwrap());
                    s.answered.push((id, ease));
                }
                Ok(json!(ok))
            }
            "guiUndo" => {
                if let Some(prev) = s.undo.pop() {
                    if let Some(c) = s.cards.iter_mut().find(|c| c.id == prev.id) {
                        *c = prev;
                    }
                    s.answered.pop();
                }
                Ok(json!(true))
            }
            "suspend" => {
                for id in p["cards"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(Value::as_i64)
                {
                    if let Some(c) = s.cards.iter_mut().find(|c| c.id == id) {
                        c.queue = -1;
                    }
                }
                Ok(json!(true))
            }
            "sync" => match s.sync_error.clone() {
                Some(e) => Err(e),
                None => {
                    s.syncs += 1;
                    Ok(Value::Null)
                }
            },
            // As Anki 26.09: answered, and nothing happens (AnkiConnect's QTimer is collected before it fires).
            "guiExitAnki" => {
                s.exits += 1;
                Ok(Value::Null)
            }
            "guiDeckBrowser" => Ok(Value::Null),
            "findNotes" => {
                let q = p["query"].as_str().unwrap_or("");
                let ids: Vec<i64> = s
                    .notes
                    .values()
                    .filter(|n| {
                        if let Some(id) = q.strip_prefix("nid:") {
                            id.parse() == Ok(n.id)
                        } else {
                            q == "deck:*" || n.fields.iter().any(|f| f.1.contains(q))
                        }
                    })
                    .map(|n| n.id)
                    .collect();
                Ok(json!(ids))
            }
            "notesInfo" => Ok(json!(
                p["notes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|id| {
                        s.notes
                            .get(&id.as_i64().unwrap())
                            .map(note_info)
                            .unwrap_or(json!({}))
                    })
                    .collect::<Vec<_>>()
            )),
            "updateNote" => {
                let n = &p["note"];
                let id = n["id"].as_i64().unwrap();
                match s.notes.get_mut(&id) {
                    Some(note) => {
                        for (k, v) in n["fields"].as_object().unwrap() {
                            if let Some(f) = note.fields.iter_mut().find(|f| f.0 == *k) {
                                f.1 = v.as_str().unwrap().to_string();
                            }
                        }
                        if let Some(t) = n["tags"].as_array() {
                            note.tags = t
                                .iter()
                                .filter_map(|t| t.as_str().map(String::from))
                                .collect();
                        }
                        Ok(Value::Null)
                    }
                    None => Err("Note was not found".into()),
                }
            }
            "canAddNotesWithErrorDetail" => {
                let n = &p["notes"][0];
                Ok(json!([match dupe(&s, n) {
                    Some(e) => json!({"canAdd": false, "error": e}),
                    None => json!({"canAdd": true}),
                }]))
            }
            "addNote" => {
                let n = &p["note"];
                match dupe(&s, n) {
                    Some(e) => Err(e),
                    None => {
                        s.next_id += 10;
                        let id = s.next_id;
                        let m = n["modelName"].as_str().unwrap().to_string();
                        let fields = model(&m).unwrap()["flds"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|f| {
                                let k = f["name"].as_str().unwrap().to_string();
                                let v = n["fields"][&k].as_str().unwrap_or("").to_string();
                                (k, v)
                            })
                            .collect();
                        s.notes.insert(
                            id,
                            Note {
                                id,
                                model: m,
                                fields,
                                tags: vec![],
                            },
                        );
                        s.cards.push(Card {
                            id: id + 1,
                            nid: id,
                            deck: n["deckName"].as_str().unwrap().into(),
                            ord: 0,
                            queue: 0,
                            due: 0,
                            due_now: false,
                            reps: 0,
                        });
                        Ok(json!(id))
                    }
                }
            }
            other => Err(format!("unsupported action: {other}")),
        };
        match r {
            Ok(v) => json!({"result": v, "error": null}),
            Err(e) => json!({"result": null, "error": e}),
        }
    }
}

fn dupe(s: &State, n: &Value) -> Option<String> {
    let first = n["fields"]
        .as_object()?
        .values()
        .next()?
        .as_str()?
        .to_string();
    if first.trim().is_empty() {
        return Some("cannot create note because it is empty".into());
    }
    let deck = n["deckName"].as_str()?;
    s.notes
        .values()
        .any(|x| {
            x.fields.first().map(|f| f.1.as_str()) == Some(first.as_str())
                && s.cards.iter().any(|c| c.nid == x.id && c.deck == deck)
        })
        .then(|| "cannot create note because it is a duplicate".into())
}

pub fn model(name: &str) -> Option<Value> {
    let (fields, q, a, kind): (&[&str], &str, &str, i64) = match name {
        "Basic" => (
            &["Front", "Back"],
            "{{Front}}",
            "{{FrontSide}}<hr id=answer>{{Back}}",
            0,
        ),
        "Cloze" => (
            &["Text", "Extra"],
            "{{cloze:Text}}",
            "{{cloze:Text}}<br>{{Extra}}",
            1,
        ),
        "Japanese" => (
            &["Expression", "Reading", "Meaning"],
            "<span class=jp>{{Expression}}</span>",
            "{{FrontSide}}<hr id=answer><span class=jp>{{furigana:Reading}}</span><br>{{Meaning}}",
            0,
        ),
        _ => return None,
    };
    Some(json!({
        "name": name, "type": kind, "css": CSS,
        "flds": fields.iter().enumerate().map(|(i, f)| json!({"name": f, "ord": i})).collect::<Vec<_>>(),
        "tmpls": [{"name": "Card 1", "ord": 0, "qfmt": q, "afmt": a}],
    }))
}

/// Anki's `furigana:` filter: ` 漢字[かな]` → `<ruby><rb>漢字</rb><rt>かな</rt></ruby>`.
fn furigana(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(o) = rest.find('[') {
        let Some(c) = rest[o..].find(']') else { break };
        let before = &rest[..o];
        let start = before.rfind(' ').map(|i| i + 1).unwrap_or(0);
        out.push_str(&before[..start]);
        out.push_str(&format!(
            "<ruby><rb>{}</rb><rt>{}</rt></ruby>",
            &before[start..],
            &rest[o + 1..o + c]
        ));
        rest = &rest[o + c + 1..];
    }
    out.push_str(rest);
    out
}

fn card_info(c: &Card, n: &Note) -> Value {
    let f = |k: &str| {
        n.fields
            .iter()
            .find(|f| f.0 == k)
            .map(|f| f.1.clone())
            .unwrap_or_default()
    };
    let sound = |s: String| -> String {
        // Anki replaces `[sound:…]` by its play marks in the rendered side.
        let mut i = 0;
        let mut out = String::new();
        let mut rest = s.as_str();
        while let Some(p) = rest.find("[sound:") {
            out.push_str(&rest[..p]);
            out.push_str(&format!("[anki:play:a:{i}]"));
            i += 1;
            rest = rest[p..].split_once(']').map(|x| x.1).unwrap_or("");
        }
        out.push_str(rest);
        out
    };
    let (q, a) = match n.model.as_str() {
        "Japanese" => {
            let q = format!("<span class=jp>{}</span>", f("Expression"));
            (
                q.clone(),
                format!(
                    "{q}<hr id=answer><span class=jp>{}</span><br>{}",
                    furigana(&f("Reading")),
                    sound(f("Meaning"))
                ),
            )
        }
        "Cloze" => (
            "<span class=\"cloze\" data-cloze=\"食べる\" data-ordinal=\"1\">[verb]</span> to eat"
                .to_string(),
            "<span class=\"cloze\" data-ordinal=\"1\">食べる</span> to eat<br>\n".to_string(),
        ),
        _ => (
            f("Front"),
            format!("{}<hr id=answer>{}", f("Front"), f("Back")),
        ),
    };
    let fields: serde_json::Map<String, Value> = n
        .fields
        .iter()
        .enumerate()
        .map(|(i, (k, v))| (k.clone(), json!({"value": v, "order": i})))
        .collect();
    json!({
        "cardId": c.id, "note": c.nid, "deckName": c.deck, "modelName": n.model, "ord": c.ord,
        "question": format!("<style>{CSS}</style>{q}"), "answer": format!("<style>{CSS}</style>{a}"),
        "css": CSS, "fields": fields, "fieldOrder": c.ord, "queue": c.queue, "type": c.queue.max(0),
        "due": c.due, "reps": c.reps, "interval": 3, "factor": 2500, "lapses": 0, "left": 0, "mod": 0, "flags": 0,
        // As Anki 26.09 words them: each number in Fluent's isolates.
        "nextReviews": ["<\u{2068}1\u{2069}m", "<\u{2068}6\u{2069}m", "<\u{2068}10\u{2069}m", "\u{2068}4\u{2069}d"],
    })
}

fn deck_names(s: &State) -> Vec<String> {
    let mut d: Vec<String> = s.cards.iter().map(|c| c.deck.clone()).collect();
    d.push("日本語".into());
    d.sort();
    d.dedup();
    d
}

fn note_info(n: &Note) -> Value {
    let fields: serde_json::Map<String, Value> = n
        .fields
        .iter()
        .enumerate()
        .map(|(i, (k, v))| (k.clone(), json!({"value": v, "order": i})))
        .collect();
    json!({"noteId": n.id, "modelName": n.model, "tags": n.tags, "fields": fields, "cards": [n.id + 1], "mod": 0, "profile": "User 1"})
}

impl Http for Fake {
    fn fetch(&self, req: Request) -> BoxFut<Result<String, HttpError>> {
        let me = self.clone();
        Box::pin(async move {
            if me.state().closed {
                return Err(HttpError::Offline("connection refused".into()));
            }
            let body: Value = serde_json::from_str(req.body.as_deref().unwrap_or("{}")).unwrap();
            Ok(me.handle(&body).to_string())
        })
    }

    fn stream(&self, _req: Request) -> BoxFut<Result<Lines, HttpError>> {
        Box::pin(async { Err(HttpError::Offline("no streams here".into())) })
    }
}

#[derive(Default)]
/// The launcher of the tests: it "starts" Anki by opening the fake, remembers how it was asked, and closes it again.
pub struct Launcher {
    pub fake: Mutex<Option<Fake>>,
    pub started: Mutex<Vec<bool>>,
    pub played: Mutex<Vec<Vec<PathBuf>>>,
    /// The Anki started here runs; how it was ended (`true`: SIGKILL).
    pub running: Mutex<bool>,
    pub closes: Mutex<Vec<bool>>,
    pub adopted: Mutex<Option<u32>>,
    pub installed: bool,
    /// Anki has never run (no `prefs21.db`).
    pub first: bool,
    /// The started Anki never answers (a dialog on no screen).
    pub silent: bool,
}

impl Launch for Launcher {
    fn on_path(&self, program: &str) -> bool {
        self.installed || program == "mpv"
    }
    fn first_run(&self) -> bool {
        self.first
    }
    fn anki(&self, hidden: bool) -> std::io::Result<()> {
        self.started.lock().unwrap().push(hidden);
        *self.running.lock().unwrap() = true;
        if let Some(f) = self.fake.lock().unwrap().as_ref()
            && !self.silent
        {
            f.state().closed = false;
        }
        Ok(())
    }
    fn running(&self) -> bool {
        *self.running.lock().unwrap()
    }
    fn pid(&self) -> Option<u32> {
        self.running().then_some(4242)
    }
    fn adopt(&self, pid: u32) -> bool {
        *self.adopted.lock().unwrap() = Some(pid);
        *self.running.lock().unwrap() = true;
        true
    }
    fn close(&self, force: bool) -> bool {
        let mut r = self.running.lock().unwrap();
        if !*r {
            return false;
        }
        *r = false;
        self.closes.lock().unwrap().push(force);
        if let Some(f) = self.fake.lock().unwrap().as_ref() {
            f.state().closed = true;
        }
        true
    }
    fn play(&self, files: Vec<PathBuf>) -> std::io::Result<()> {
        self.played.lock().unwrap().push(files);
        Ok(())
    }
}

/// The mod's state over `fake` at the tests' moment (`now_s`), with a launcher and a state file of the test's own.
pub fn shared(
    fake: &Fake,
    launch: Arc<dyn Launch>,
    now_s: i64,
    cache: Option<PathBuf>,
) -> kurashi_mod_anki::Shared {
    kurashi_mod_anki::Shared::new(
        kurashi_mod_anki::connect::Conn::new(Arc::new(fake.clone()), "http://127.0.0.1:8765"),
        launch,
        Arc::new(kurashi_mod_kit::secret::MemoryKeyring::default()),
        kurashi_mod_kit::texts::Texts::default(),
        Arc::new(move || now_s * 1000),
        None,
        cache,
    )
}
