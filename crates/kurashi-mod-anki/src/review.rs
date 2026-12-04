//! A review session (docs/ux/anki.md "The data route"): AnkiConnect has no action that hands out the scheduler's next
//! card outside Anki's own reviewer window, so the queue is built as Anki's v3 scheduler orders it — learning cards due
//! now, then the reviews with the new cards mixed in, within the deck's daily limits (`getDeckStats` applies them) — and
//! the learning cards come back when they are due, or up to the learn-ahead limit early when nothing else is left. Each
//! answer goes to Anki's scheduler (`answerCards`); the intervals on the buttons are Anki's (`nextReviews`).

use std::collections::{BTreeMap, VecDeque};
use std::path::Path;

use serde_json::{Value, json};

use crate::connect::{Conn, ConnError};
use crate::render::{self, Block, Ctx};

/// A note type as the mod needs it: its fields, its templates' two sides, its CSS, and whether it is a cloze type.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub name: String,
    pub fields: Vec<String>,
    pub templates: Vec<(String, String)>,
    pub css: String,
    pub cloze: bool,
}

impl Model {
    /// From `findModelsByName`'s model: `flds`, `tmpls` (in order), `css`, `type` (1 = cloze).
    pub fn from_anki(v: &Value) -> Option<Self> {
        let name = v.get("name")?.as_str()?.to_string();
        let mut fields: Vec<(i64, String)> = v
            .get("flds")?
            .as_array()?
            .iter()
            .filter_map(|f| {
                Some((
                    f.get("ord")?.as_i64()?,
                    f.get("name")?.as_str()?.to_string(),
                ))
            })
            .collect();
        fields.sort();
        let mut templates: Vec<(i64, String, String)> = v
            .get("tmpls")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|t| {
                Some((
                    t.get("ord")?.as_i64()?,
                    t.get("qfmt")?.as_str()?.to_string(),
                    t.get("afmt")?.as_str()?.to_string(),
                ))
            })
            .collect();
        templates.sort_by_key(|t| t.0);
        Some(Self {
            name,
            fields: fields.into_iter().map(|f| f.1).collect(),
            templates: templates.into_iter().map(|t| (t.1, t.2)).collect(),
            css: v
                .get("css")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            cloze: v.get("type").and_then(Value::as_i64) == Some(1),
        })
    }
}

/// AnkiConnect's list of ids (`findCards`, `findNotes`); anything else is none.
pub fn ids(v: &Value) -> Vec<i64> {
    v.as_array()
        .map(|a| a.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default()
}

/// AnkiConnect's list of names (`deckNames`, `modelNames`); anything else is none.
pub fn names(v: &Value) -> Vec<String> {
    let list = v.as_array().map(Vec::as_slice).unwrap_or_default();
    list.iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// The three counts Anki shows, in its colours (new blue, learning red, review green).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub new: u32,
    pub learn: u32,
    pub review: u32,
}

impl Counts {
    pub fn total(&self) -> u32 {
        self.new + self.learn + self.review
    }

    pub fn to_json(&self) -> Value {
        json!({"new": self.new, "learn": self.learn, "review": self.review, "total": self.total()})
    }
}

/// A deck and its counts today (sub-decks included, as Anki counts them).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deck {
    pub name: String,
    pub id: i64,
    pub due: Counts,
    pub cards: u32,
}

impl Deck {
    pub fn depth(&self) -> usize {
        self.name.matches("::").count()
    }

    pub fn short(&self) -> &str {
        self.name.rsplit("::").next().unwrap_or(&self.name)
    }
}

/// The counts of `deck` ("" = every top-level deck added up).
pub fn counts_of(decks: &[Deck], deck: &str) -> Counts {
    if deck.is_empty() {
        decks
            .iter()
            .filter(|d| d.depth() == 0)
            .fold(Counts::default(), |a, d| Counts {
                new: a.new + d.due.new,
                learn: a.learn + d.due.learn,
                review: a.review + d.due.review,
            })
    } else {
        decks
            .iter()
            .find(|d| d.name == deck)
            .map(|d| d.due)
            .unwrap_or_default()
    }
}

/// `deckNamesAndIds`' answer (`{name: id}`) as the full name of each id.
pub fn deck_ids(v: &Value) -> BTreeMap<i64, String> {
    v.as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, id)| Some((id.as_i64()?, name.clone())))
        .collect()
}

/// `getDeckStats`'s answer as decks, in name order (Anki's deck list order). Anki names each deck there by its last
/// part only (`文法` for `日本語::文法`, the deck tree's node name): the full name comes from `full` by the deck's id, and
/// a deck `full` does not know keeps the name it came with (the mod's own cache stores full names).
pub fn decks_from(stats: &Value, full: &BTreeMap<i64, String>) -> Vec<Deck> {
    let mut out: Vec<Deck> = stats
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(id, d)| {
            let n = |k: &str| d.get(k).and_then(Value::as_u64).unwrap_or(0) as u32;
            let id = id
                .parse()
                .ok()
                .or_else(|| d.get("deck_id").and_then(Value::as_i64))?;
            Some(Deck {
                name: full
                    .get(&id)
                    .cloned()
                    .or_else(|| Some(d.get("name")?.as_str()?.to_string()))?,
                id,
                due: Counts {
                    new: n("new_count"),
                    learn: n("learn_count"),
                    review: n("review_count"),
                },
                cards: n("total_in_deck"),
            })
        })
        .collect();
    out.sort_by_key(|d| d.name.to_lowercase());
    out
}

/// A deck as Anki's search names it: `deck:"日本語::Core"` (its own `*` and `_` taken literally); "" for every deck.
pub fn deck_query(deck: &str) -> String {
    if deck.is_empty() {
        return String::new();
    }
    let esc: String = deck
        .chars()
        .flat_map(|c| match c {
            '"' | '*' | '_' | '\\' => vec!['\\', c],
            c => vec![c],
        })
        .collect();
    format!("deck:\"{esc}\" ")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    New,
    Learn,
    Review,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Learn => "learn",
            Self::Review => "review",
        }
    }

    /// From a card's `queue`: 0 new, 1 and 3 learning, 2 review.
    pub fn of_queue(q: i64) -> Option<Self> {
        match q {
            0 => Some(Self::New),
            1 | 3 => Some(Self::Learn),
            2 => Some(Self::Review),
            _ => None,
        }
    }
}

/// The card shown now, read and rendered.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub id: i64,
    pub note: i64,
    pub deck: String,
    pub model: String,
    pub kind: Kind,
    pub reps: i64,
    pub q: Vec<Block>,
    pub a: Vec<Block>,
    pub q_sounds: Vec<String>,
    pub a_sounds: Vec<String>,
    pub intervals: Vec<String>,
    /// The field names in order, with their raw values (for editing in place).
    pub fields: Vec<(String, String)>,
    /// `[[type:Field]]`: what the answer is.
    pub expected: Option<String>,
}

/// Reads card `id` (`cardsInfo`) and renders both sides. `None`: the card is gone.
pub fn card_from(info: &Value, model: Option<&Model>, media: Option<&Path>) -> Option<Card> {
    let id = info.get("cardId")?.as_i64()?;
    let mut fields: Vec<(i64, String, String)> = info
        .get("fields")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(name, f)| {
            (
                f.get("order").and_then(Value::as_i64).unwrap_or(0),
                name.clone(),
                f.get("value")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            )
        })
        .collect();
    fields.sort_by_key(|f| f.0);
    let by_name: BTreeMap<String, String> =
        fields.iter().map(|f| (f.1.clone(), f.2.clone())).collect();
    let ord = info.get("ord").and_then(Value::as_i64).unwrap_or(0) as usize;
    let (qfmt, afmt) = model
        .and_then(|m| m.templates.get(if m.cloze { 0 } else { ord }))
        .cloned()
        .unwrap_or_default();
    let q_sounds = render::template_sounds(&qfmt, &by_name, &[]);
    let a_sounds = render::template_sounds(&afmt, &by_name, &q_sounds);
    let css = info.get("css").and_then(Value::as_str).unwrap_or("");
    let question = info.get("question").and_then(Value::as_str).unwrap_or("");
    let answer = info.get("answer").and_then(Value::as_str).unwrap_or("");
    let side = |html: &str, sounds: &[String]| {
        render::blocks(
            html,
            &Ctx {
                media,
                css,
                sounds,
                brackets: false,
            },
        )
    };
    let q = side(question, &q_sounds);
    let a = side(answer, &a_sounds);
    let expected = type_field(question).map(|f| expected_answer(&f, &by_name, ord));
    Some(Card {
        id,
        note: info.get("note").and_then(Value::as_i64).unwrap_or(0),
        deck: info
            .get("deckName")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        model: info
            .get("modelName")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        kind: Kind::of_queue(info.get("queue").and_then(Value::as_i64).unwrap_or(2))
            .unwrap_or(Kind::Review),
        reps: info.get("reps").and_then(Value::as_i64).unwrap_or(0),
        q,
        a,
        q_sounds,
        a_sounds,
        intervals: info
            .get("nextReviews")
            .map(names)
            .unwrap_or_default()
            .iter()
            .map(|s| crate::connect::plain_words(s))
            .collect(),
        fields: fields.into_iter().map(|f| (f.1, f.2)).collect(),
        expected,
    })
}

/// The field a `[[type:…]]` names (`cloze:` and `nc:` kept as a prefix).
fn type_field(html: &str) -> Option<String> {
    let start = html.find("[[type:")? + 7;
    let end = html[start..].find("]]")? + start;
    Some(html[start..end].trim().to_string())
}

/// What a typed answer is compared with: the field's text, or for `cloze:Text` the card's own cloze answers.
fn expected_answer(spec: &str, fields: &BTreeMap<String, String>, ord: usize) -> String {
    let (cloze, name) = match spec.split_once(':') {
        Some(("cloze", n)) => (true, n),
        Some((_, n)) => (false, n),
        None => (false, spec),
    };
    let raw = fields.get(name).cloned().unwrap_or_default();
    if !cloze {
        return render::plain(&raw);
    }
    let tag = format!("{{{{c{}::", ord + 1);
    let mut out = Vec::new();
    let mut rest = raw.as_str();
    while let Some(i) = rest.find(&tag) {
        let body = &rest[i + tag.len()..];
        let Some(end) = body.find("}}") else { break };
        let answer = body[..end].split("::").next().unwrap_or("");
        out.push(render::plain(answer));
        rest = &body[end + 2..];
    }
    out.join(", ")
}

/// A typed answer against the expected one: equal after trimming and folding case and width-insensitive spaces.
pub fn typed_matches(typed: &str, expected: &str) -> bool {
    let fold = |s: &str| {
        s.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    fold(typed) == fold(expected)
}

/// The queue for a session: learning due now, then the reviews with the new cards spread among them, within `limits`.
pub async fn build_queue(
    conn: &Conn,
    deck: &str,
    limits: Counts,
) -> Result<VecDeque<i64>, ConnError> {
    let dq = deck_query(deck);
    let found = conn
        .multi(vec![
            (
                "findCards",
                json!({"query": format!("{dq}is:due is:learn")}),
            ),
            (
                "findCards",
                json!({"query": format!("{dq}is:due -is:learn")}),
            ),
            (
                "findCards",
                json!({"query": format!("{dq}is:new -is:suspended -is:buried")}),
            ),
        ])
        .await?;
    let ids = |i: usize| {
        found
            .get(i)
            .and_then(|r| r.as_ref().ok())
            .map(ids)
            .unwrap_or_default()
    };
    let learn = ids(0);
    let review: Vec<i64> = ids(1).into_iter().take(limits.review as usize).collect();
    // New cards in the order they were added (their ids are their creation times, which is Anki's default order).
    let mut new = ids(2);
    new.sort_unstable();
    new.truncate(limits.new as usize);
    Ok(mix(learn, review, new))
}

/// Learning first, then one new card after every `reviews / (new + 1)` reviews (Anki's "mix with reviews").
pub fn mix(learn: Vec<i64>, review: Vec<i64>, new: Vec<i64>) -> VecDeque<i64> {
    let mut out: VecDeque<i64> = learn.into_iter().collect();
    let every = (review.len() / (new.len() + 1)).max(1);
    let mut new = new.into_iter();
    for (i, id) in review.into_iter().enumerate() {
        out.push_back(id);
        if (i + 1) % every == 0
            && let Some(n) = new.next()
        {
            out.push_back(n);
        }
    }
    out.extend(new);
    out
}

/// When nothing is left: the learning cards of the deck, the soonest first, as `(id, due in epoch seconds)`.
pub async fn learning_later(conn: &Conn, deck: &str) -> Result<Vec<(i64, i64)>, ConnError> {
    let dq = deck_query(deck);
    let ids = conn
        .call(
            "findCards",
            json!({"query": format!("{dq}is:learn -is:suspended -is:buried")}),
        )
        .await?;
    let ids = self::ids(&ids);
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let infos = conn.call("cardsInfo", json!({"cards": ids})).await?;
    let mut out: Vec<(i64, i64)> = infos
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c.get("queue").and_then(Value::as_i64) == Some(1))
        .filter_map(|c| Some((c.get("cardId")?.as_i64()?, c.get("due")?.as_i64()?)))
        .collect();
    out.sort_by_key(|c| c.1);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_cards_are_spread_among_the_reviews_after_the_learning_ones() {
        let q: Vec<i64> = mix(vec![1, 2], vec![10, 11, 12, 13, 14, 15], vec![100, 101]).into();
        assert_eq!(q, vec![1, 2, 10, 11, 100, 12, 13, 101, 14, 15]);
        let only_new: Vec<i64> = mix(vec![], vec![], vec![5, 6]).into();
        assert_eq!(only_new, vec![5, 6]);
    }

    #[test]
    fn a_deck_name_is_quoted_for_anki_search() {
        assert_eq!(deck_query(""), "");
        assert_eq!(deck_query("日本語::Core 2k"), "deck:\"日本語::Core 2k\" ");
        assert_eq!(deck_query("a_b*\"c"), "deck:\"a\\_b\\*\\\"c\" ");
    }

    #[test]
    fn counts_add_up_the_top_level_decks_or_name_one() {
        // As Anki 26.09 answers: a sub-deck by its last part only; its full name from `deckNamesAndIds`.
        let full = deck_ids(&json!({"日本語": 1, "日本語::Kanji": 2, "Deutsch": 3}));
        let decks = decks_from(
            &json!({
                "1": {"deck_id": 1, "name": "日本語", "new_count": 5, "learn_count": 2, "review_count": 20, "total_in_deck": 900},
                "2": {"deck_id": 2, "name": "Kanji", "new_count": 3, "learn_count": 1, "review_count": 8, "total_in_deck": 300},
                "3": {"deck_id": 3, "name": "Deutsch", "new_count": 1, "learn_count": 0, "review_count": 4, "total_in_deck": 50}
            }),
            &full,
        );
        assert_eq!(decks[0].name, "Deutsch");
        assert_eq!(counts_of(&decks, "").total(), 32);
        assert_eq!(counts_of(&decks, "日本語::Kanji").review, 8);
        assert_eq!(decks[2].short(), "Kanji");
        assert_eq!(decks[2].depth(), 1);
    }

    #[test]
    fn the_type_in_answer_comes_from_its_field_or_the_cards_cloze() {
        let fields: BTreeMap<String, String> = [
            ("Reading".to_string(), "<b>ねこ</b>".to_string()),
            (
                "Text".to_string(),
                "{{c1::猫::animal}} and {{c2::犬}}".to_string(),
            ),
        ]
        .into();
        assert_eq!(expected_answer("Reading", &fields, 0), "ねこ");
        assert_eq!(expected_answer("cloze:Text", &fields, 1), "犬");
        assert!(typed_matches(" Neko  ", "neko"));
        assert!(!typed_matches("inu", "neko"));
    }
}
