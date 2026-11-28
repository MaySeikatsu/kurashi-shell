//! The mod's readers against what a real Anki answered (W101b): `tests/golden/anki-26.09.json` was captured from Anki
//! 26.09.3 with AnkiConnect 25.11.9.0 over the test collection of `mods/anki/test/anki_real.py fill` (`capture`).
//! Each place where a real answer differed from the stand-ins is pinned here: a sub-deck named by its last part in
//! `getDeckStats`, Fluent's isolates around every number on the buttons and in errors, the cloze's quoted class and its
//! `data-cloze`, the type-in left as `[[type:Back]]` with the note type's newlines, a field's own colour.

use std::path::Path;

use kurashi_mod_anki::connect::plain_words;
use kurashi_mod_anki::render::{self, Block};
use kurashi_mod_anki::review::{self, Card, Model};
use serde_json::Value;

fn real() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/anki-26.09.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn models(v: &Value) -> Vec<Model> {
    v["findModelsByName"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Model::from_anki)
        .collect()
}

fn cards(v: &Value) -> Vec<Card> {
    let ms = models(v);
    // The media folder as `fill` left it: images are drawn only when the file is there.
    let dir = tempfile::tempdir().unwrap();
    let media = dir.path();
    std::fs::write(media.join("tori.png"), b"PNG").unwrap();
    std::fs::write(media.join("tori.wav"), b"RIFF").unwrap();
    v["cardsInfo"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let m = ms
                .iter()
                .find(|m| m.name == c["modelName"].as_str().unwrap());
            review::card_from(c, m, Some(media)).unwrap()
        })
        .collect()
}

fn text(blocks: &[Block]) -> String {
    blocks
        .iter()
        .map(|b| match b {
            Block::P { runs, .. } => runs.iter().map(|r| r.t.as_str()).collect::<String>(),
            _ => String::new(),
        })
        .collect::<Vec<_>>()
        .join("|")
}

#[test]
fn sub_decks_keep_their_full_names() {
    let v = real();
    let full = review::deck_ids(&v["deckNamesAndIds"]);
    let decks = review::decks_from(&v["getDeckStats"], &full);
    let names: Vec<&str> = decks.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["Deutsch", "日本語", "日本語::文法"]);
    // A parent's counts hold its sub-decks', as Anki shows them; the sum over top-level decks is the total due.
    assert_eq!(review::counts_of(&decks, "日本語").new, 5);
    assert_eq!(review::counts_of(&decks, "").new, 7);
}

#[test]
fn the_buttons_show_anki_intervals_without_isolates() {
    for c in cards(&real()) {
        assert_eq!(c.intervals.len(), 4, "{}", c.model);
        assert!(
            c.intervals
                .iter()
                .all(|i| i.chars().all(|ch| !('\u{2066}'..='\u{2069}').contains(&ch)))
        );
        assert_eq!(c.intervals[0], "<1m");
    }
    assert_eq!(
        plain_words(
            "A network error occurred.\n\nError details: \u{2068}error sending request for url ()\u{2069}"
        ),
        "A network error occurred.\n\nError details: error sending request for url ()"
    );
}

#[test]
fn real_cards_render_as_blocks() {
    let all = cards(&real());
    let by = |m: &str, word: &str| {
        all.iter()
            .find(|c| c.model == m && c.fields.first().is_some_and(|f| f.1.contains(word)))
            .unwrap()
    };
    // Japanese: ruby over its base on the answer; a field's own colour kept as a data colour.
    let neko = by("Japanese", "猫");
    assert_eq!(text(&neko.q), "猫");
    let ruby: Vec<_> = neko
        .a
        .iter()
        .filter_map(|b| match b {
            Block::P { runs, .. } => Some(
                runs.iter()
                    .filter(|r| !r.r.is_empty())
                    .map(|r| (r.t.clone(), r.r.clone())),
            ),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(ruby, [("猫".to_string(), "ねこ".to_string())]);
    assert!(
        neko.a.iter().any(|b| matches!(b, Block::P { runs, .. } if runs.iter().any(|r| r.t == "ね" && r.st.color > 0))),
        "the pitch colour inside the field is kept: {:?}",
        neko.a
    );
    // Two words with readings in one field, the space between them Anki's word break.
    let nihongo = by("Japanese", "日本語");
    let readings = |blocks: &[Block]| {
        blocks
            .iter()
            .map(|b| match b {
                Block::P { runs, .. } => runs.iter().filter(|r| !r.r.is_empty()).count(),
                _ => 0,
            })
            .sum::<usize>()
    };
    assert_eq!(readings(&nihongo.a), 2, "{:?}", nihongo.a);
    // Sound and image from the media folder; the remote image said in words, not loaded.
    let tori = by("Japanese", "鳥");
    assert!(
        tori.a
            .iter()
            .any(|b| matches!(b, Block::Sound { file, .. } if file == "tori.wav")),
        "{:?}",
        tori.a
    );
    assert!(
        tori.a
            .iter()
            .any(|b| matches!(b, Block::Img(src) if src.ends_with("/tori.png"))),
        "{:?}",
        tori.a
    );
    assert!(
        tori.a
            .iter()
            .any(|b| matches!(b, Block::Note(k) if *k == render::REMOTE_IMAGE))
    );
    // Cloze: the gap on the question, the answer marked, both in the cloze style.
    let cloze = by("Cloze", "食べる");
    assert!(text(&cloze.q).contains("[verb]"), "{:?}", cloze.q);
    assert!(
        cloze
            .q
            .iter()
            .any(|b| matches!(b, Block::P { runs, .. } if runs.iter().any(|r| r.st.cloze)))
    );
    assert!(cloze.a.iter().any(|b| matches!(b, Block::P { runs, .. } if runs.iter().any(|r| r.st.cloze && r.t.contains("食べる")))));
    assert!(text(&cloze.a).contains("ichidan"));
    // Type-in: the box on both sides, the answer is the field.
    let haus = by("Basic (type in the answer)", "Haus");
    assert!(haus.q.contains(&Block::Type), "{:?}", haus.q);
    assert_eq!(haus.expected.as_deref(), Some("house"));
    assert!(haus.a.contains(&Block::Hr));
    // Nothing of the note type's <style> reaches a block.
    for c in &all {
        assert!(
            !text(&c.q).contains("font-family") && !text(&c.a).contains("font-family"),
            "{}",
            c.model
        );
    }
}

#[test]
fn the_duplicate_check_answers_in_ankis_words() {
    let v = real();
    let r = v["canAddNotesWithErrorDetail"].as_array().unwrap();
    assert_eq!(
        r[0]["error"],
        "cannot create note because it is a duplicate"
    );
    assert_eq!(r[1]["error"], "cannot create note because it is empty");
    assert_eq!(r[2]["canAdd"], true);
}
