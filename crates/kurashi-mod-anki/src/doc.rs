//! The two documents (fixtures `fixtures/ipc/server/snap_mod_anki.json`, `snap_mod_anki_review.json`; docs/ux/anki.md).
//! `mod.anki`: where Anki is, the sync, the decks and their counts, today, the streak, the days with reviews, the note
//! types, Browse's results, Add's check and what the panel is asked to show. `mod.anki.review`: the session — the card's
//! two sides as blocks, the intervals, the counts left — so an answer never resends the decks. Absent keys, no `null`.

use serde_json::{Value, json};

use crate::render;
use crate::review;
use crate::settings::Cfg;
use crate::shared::{By, Shared};
use crate::streak;

impl Shared {
    pub fn document(&self, cfg: &Cfg) -> Value {
        let today = self.today(cfg);
        let st = self.lock();
        let mut anki = json!({
            "state": st.anki.state,
            "window": if st.anki.hidden { "hidden" } else { "shown" },
            "start": match cfg.start { crate::settings::Start::Auto => "auto", crate::settings::Start::Ask => "ask",
                crate::settings::Start::Service => "service" },
        });
        if let Some(r) = st.anki.reason {
            anki["reason"] = json!(r);
        }
        if let Some(d) = &st.anki.detail {
            anki["detail"] = json!(d);
        }
        if let Some(v) = st.anki.version {
            anki["version"] = json!(v);
        }
        if st.anki.checked_ms > 0 {
            anki["checked_ms"] = json!(st.anki.checked_ms);
        }
        if let Some(by) = st.anki.by {
            anki["by"] = json!(match by {
                By::User => "user",
                By::Shell => "shell",
                By::Service => "service",
            });
            if by == By::Shell && cfg.close_after_min > 0 && st.anki.state == "ready" {
                anki["closes_ms"] = json!(st.last_use_ms + cfg.close_after_min as i64 * 60_000);
            }
        }
        anki["key"] = json!(self.conn.has_key());
        let mut sync =
            json!({"state": if st.sync.state.is_empty() { "idle" } else { st.sync.state }});
        if let Some(at) = st.sync.at_ms {
            sync["at_ms"] = json!(at);
        }
        if let Some(r) = st.sync.reason {
            sync["reason"] = json!(r);
        }
        if let Some(d) = &st.sync.detail {
            sync["detail"] = json!(d);
        }
        let due = review::counts_of(&st.decks, &cfg.deck);
        let mut due_v = due.to_json();
        due_v["at_ms"] = json!(st.due_at_ms);
        let decks: Vec<Value> = st
            .decks
            .iter()
            .map(|d| {
                json!({"name": d.name, "short": d.short(), "depth": d.depth(), "id": d.id,
                    "new": d.due.new, "learn": d.due.learn, "review": d.due.review, "cards": d.cards})
            })
            .collect();
        let s = streak::streak(&st.days, today);
        let models: Vec<Value> = st
            .models
            .values()
            .map(|m| json!({"name": m.name, "fields": m.fields, "cloze": m.cloze}))
            .collect();
        // A new note goes where the last one went, else into the deck under review, else the user's largest.
        let add_deck = if cfg.add_deck.is_empty() && !cfg.deck.is_empty() {
            cfg.deck.clone()
        } else if cfg.add_deck.is_empty() {
            st.decks
                .iter()
                .filter(|d| d.depth() == 0 && d.name != "Default")
                .rev()
                .max_by_key(|d| d.cards)
                .or(st.decks.first())
                .map(|d| d.name.clone())
                .unwrap_or_default()
        } else {
            cfg.add_deck.clone()
        };
        let add_model = if cfg.add_model.is_empty() {
            st.models
                .keys()
                .find(|k| k.as_str() == "Basic")
                .or(st.models.keys().next())
                .cloned()
                .unwrap_or_default()
        } else {
            cfg.add_model.clone()
        };
        let session = st.session.as_ref().is_some_and(|s| !s.finished);
        json!({
            "available": true,
            "anki": anki,
            "sync": sync,
            "deck": cfg.deck,
            "due": due_v,
            "decks": decks,
            "today": {"date": today.format("%Y-%m-%d").to_string(), "reviewed": st.today},
            "streak": s.to_json(),
            "days": streak::recent(&st.days, today, 371),
            "models": models,
            "add": {"deck": add_deck, "model": add_model, "tags": cfg.add_tags, "check": st.check},
            "preview": if st.preview.is_null() { json!({"text": "", "blocks": []}) } else { st.preview.clone() },
            "browse": if st.browse.is_null() { json!({"query": "", "state": "idle", "total": 0, "notes": []}) } else { st.browse.clone() },
            "view": if st.view.is_null() { json!({"tab": "review", "seq": 0, "large": cfg.large}) } else {
                let mut v = st.view.clone(); v["large"] = json!(cfg.large); v },
            "glance": {"streak": cfg.glance_streak},
            "reviewing": session,
        })
    }

    pub fn review_document(&self, cfg: &Cfg) -> Value {
        let st = self.lock();
        let Some(s) = st.session.as_ref() else {
            let due = review::counts_of(&st.decks, &cfg.deck);
            return json!({"available": true, "state": "idle", "deck": cfg.deck, "left": due.to_json(),
                "done": 0, "again": 0, "undo": false});
        };
        let state = if s.reason.is_some() && s.card.is_none() {
            "error"
        } else if s.loading && s.card.is_none() {
            "loading"
        } else if s.finished {
            "done"
        } else if s.revealed {
            "answer"
        } else {
            "question"
        };
        let mut v = json!({
            "available": true,
            "state": state,
            "deck": s.deck,
            "left": s.left.to_json(),
            "done": s.done,
            "again": s.again,
            "started_ms": s.started_ms,
            "undo": !s.undo.is_empty(),
        });
        if let Some(r) = s.reason {
            v["reason"] = json!(r);
        }
        if let Some(d) = &s.detail {
            v["detail"] = json!(d);
        }
        if let Some(n) = s.next_learn_ms {
            v["next_learn_ms"] = json!(n);
        }
        if let Some(c) = &s.card {
            let mut card = json!({
                "id": c.id,
                "note": c.note,
                "deck": c.deck,
                "model": c.model,
                "kind": c.kind.name(),
                "q": render::to_json(&c.q),
                "a": render::to_json(&c.a),
                "intervals": c.intervals,
                "fields": c.fields.iter().map(|(n, v)| json!({"name": n, "value": v})).collect::<Vec<_>>(),
                "sounds": {"q": c.q_sounds.len(), "a": c.a_sounds.len()},
            });
            if let Some(exp) = &c.expected {
                let mut t = json!({"expected": exp});
                if let Some(typed) = &s.typed {
                    t["typed"] = json!(typed);
                    t["ok"] = json!(review::typed_matches(typed, exp));
                }
                card["typein"] = t;
            }
            v["card"] = card;
        }
        v
    }
}
