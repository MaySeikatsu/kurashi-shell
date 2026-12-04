# Anki (mod) — UX brief and plan
Status: built (session 37, W101) and finished against a real Anki 26.09 with AnkiConnect (W101b); `preview = true` until
the user's own collection has been used. "Built" at the end says what differs from this plan and what a real Anki taught.

Asked by the user (session 37): "A proper Anki integration mod with correct card formatting … used in the sidebar but
also from the bar itself or as its own module window … vocab overviews, streaks, adding/editing vocab and MAINLY going
through vocabs and learning them … Anki needs to be open to do it and actually sync the status afterwards, so maybe add
an option to 1. ship with Anki (flake options) and 2. activate Anki as a system service or start it up in the
background."

## Job
Review the day's cards without leaving the desk: one key opens the next card, Space shows the answer, 1–4 grade it with
the interval Anki would give, and the result is in the user's **real** Anki collection and goes to AnkiWeb. Around it:
how much is due and the streak at a glance in the bar, the decks, finding and fixing a note, adding a word the moment it
is met (from the launcher, the clipboard, the panel). The user reads Japanese: ruby (furigana) must look right.
It lives in the bar (glance), its peek, the panel (Stage card, sidebar section, or a card of its own on the screen),
the desk, the Island (a review in progress), the launcher (`> anki …` and a provider), the clock's month (streak marks).

## References (what others do, cited)
- **Anki desktop** ([manual: studying](https://docs.ankiweb.net/studying.html), [keyboard shortcuts](https://docs.ankiweb.net/studying.html#keyboard-shortcuts)):
  the question alone, Space or Enter shows the answer, then Again · Hard · Good · Easy on 1–4 with the next interval
  over each button ("<10m", "1d", "4d"); Space/Enter on the answer is Good; Ctrl+Z undoes; R replays audio; E edits the
  note; `@` suspends; `*` marks. The counts at the bottom: new in blue, learning in red, review in green, the current
  card's kind underlined. Deck overview: today's three counts and Study Now. The day starts at "Next day starts at"
  (4 am by default, [preferences](https://docs.ankiweb.net/preferences.html)).
- **AnkiDroid** ([manual](https://docs.ankidroid.org/)): the same four buttons with their intervals, big targets,
  "Show answer" filling the bottom; a deck list with the three counts per deck; a heat-map streak in Statistics.
- **AnkiMobile** ([manual](https://docs.ankimobile.net/)): tap anywhere to reveal, a toolbar with undo and the
  interval-labelled buttons; a "study" widget on the home screen with due counts.
- **AnkiWeb** (the browser reviewer): question, "Show Answer", four buttons — no interval labels; proof that a reviewer
  with no add-ons is enough for daily work.
- **Yomitan** ([Anki integration](https://yomitan.wiki/anki/)) and **Migaku**: add a word where it was met in one click,
  fields filled from what is known (expression, reading, meaning), duplicate check before adding, the note opened in
  Anki's browser after. The pattern for "Add": prefill, check for a duplicate, one key to add.
- **Raycast's Anki extension** ([store page](https://www.raycast.com/anton-suprun/anki)) over AnkiConnect: decks with
  counts, "Study deck" in the launcher, add a card from a form, search notes. Proof that a launcher-driven Anki works,
  and of its weak point: it needs Anki open and says so with an error toast only.
- **Review Heatmap** add-on ([glutanimate/review-heatmap](https://github.com/glutanimate/review-heatmap)): the streak
  as "current streak · longest streak · days learned %", a GitHub-style year of days, shaded by count. The vocabulary
  learners already know for streaks.
- **Quickshell shells** (Caelestia, end-4, DankMaterialShell, Noctalia) and HyprPanel: no Anki widget found (searched
  their repositories and plugin lists, 2026-11-28). This would be the first.
- **Furigana** ([Anki: ruby characters](https://docs.ankiweb.net/templates/fields.html#ruby-characters)): fields hold
  `日本語[にほんご]` (a space before the word ends the previous one); the `furigana:` filter renders it as
  `<ruby><rb>日本語</rb><rt>にほんご</rt></ruby>`, `kana:` and `kanji:` keep one half.

## The data route (decided)
**AnkiConnect** (add-on 2055492159; nixpkgs `ankiAddons.anki-connect` 25.11.9.0, `anki.withAddons`; read from its
source, [plugin/\_\_init\_\_.py](https://git.sr.ht/~foosoft/anki-connect), and
[API_LEGACY.md](https://github.com/FooSoft/anki-connect/blob/master/API_LEGACY.md)). HTTP POST of
`{action, version: 6, params, key?}` to `127.0.0.1:8765`; the answer is `{result, error}`.
- **Due cards and the queue:** `getDeckStats {decks}` gives each deck's `new_count`, `learn_count`, `review_count` with
  the deck's daily limits applied (`deck_due_tree`). There is **no action that returns the scheduler's next card**
  outside Anki's own reviewer window (`guiCurrentCard` needs the GUI reviewer). So the mod builds the queue as Anki's
  v3 scheduler orders it, from searches: learning cards due now (`is:due is:learn`), then reviews (`is:due -is:learn`),
  then new cards up to the deck's `new_count` (`is:new`, by `due` = position), learning cards coming back when due, and
  up to 20 min early when nothing else is left (Anki's "learn ahead" default). After each answer it reads the counts
  again, so the limits Anki keeps are the ones shown.
- **Card HTML:** `cardsInfo {cards}` gives `question` and `answer` (the rendered template with the note type's
  `<style>` in front), `css`, `fields`, `modelName`, `deckName`, `type`, `queue`, `due`, `interval` and
  **`nextReviews`** — the labels of the four buttons (`describe_next_states`), exactly what Anki's reviewer shows.
- **Answering:** `answerCards {answers: [{cardId, ease}]}` → `[true]` (the scheduler's `answerCard`, FSRS or SM-2 as the
  collection is set). It answers `false` for a card Anki's own reviewer shows right now: the mod says so.
- **Undo:** `guiUndo` runs Anki's own undo (the collection's undo of the last operation, our answer). The mod checks it
  took (`cardsInfo` reps went back) and says so if it did not.
- **Notes:** `findNotes`, `notesInfo {notes}` (fields `{value, order}`, tags, model, cards), `updateNote {note: {id,
  fields, tags}}`, `addNote {note: {deckName, modelName, fields, tags, options: {duplicateScope: "deck"}}}`,
  `canAddNotesWithErrorDetail` (the duplicate check before Add), `modelNames` + `modelFieldNames`, `modelTemplates`
  (which fields each side shows, for the audio), `deckNames`.
- **Streaks:** `getNumCardsReviewedByDay` → `[[day, count], …]` newest first, already shifted by the day's start hour;
  `getNumCardsReviewedToday`.
- **Media:** `getMediaDirPath` → the collection's media folder; images are drawn from there (`file://`), never fetched
  from the network. Sounds (`[sound:x.mp3]`, rendered by Anki as `[anki:play:q:0]`) are played by `mpv` from that folder
  (Anki's own `guiPlayAudio` works only while its reviewer window shows the card).
- **Sync:** `sync` runs one AnkiWeb sync with the profile's login and returns when it is done; a full sync that needs a
  choice or a missing login is an error with Anki's words.
- **Permission and key.** A request without an `Origin` header (the daemon's) is not a browser: AnkiConnect lets it in
  without its permission dialog (`web.py` `allowOrigin`). If the user set an `apiKey`, every request needs it: the mod
  asks once, keeps it in the keyring (kurashi-mod-kit `secret`) and never in the config.
- **Version:** `version` must answer 6; an older add-on is named with what to update.
- **Rejected:** driving Anki's own reviewer window (`guiDeckReview`, `guiShowAnswer`, `guiAnswerCard`): it gives the
  exact queue for free but takes over the window the user may have open, needs that window in the reviewer state, and
  its errors are dialogs on a screen the user may not see. Reading `collection.anki2` directly (as some widgets do):
  writing behind Anki's back corrupts or loses reviews on the next sync. A headless AnkiConnect-compatible server
  ([anki-connect-server](https://pypi.org/project/anki-connect-server/)): a second implementation of the scheduler to
  trust; later, if Anki's own wins nothing.

## Running Anki (decided)
AnkiConnect lives inside Anki, so Anki must run. Setting `start`:
- **`auto` (default):** when the user starts a review, adds or syncs and AnkiConnect does not answer, the mod starts Anki
  itself — like the launcher starts an app (a `systemd-run --user --scope` of its own when systemd is there, its own
  process group), so it outlives a daemon restart and is not part of the shell. **Hidden by default**
  (`window = "hidden"`: `QT_QPA_PLATFORM=offscreen`, the way headless Anki containers run it,
  [headless-anki](https://github.com/ThisIsntTheWay/headless-anki), [headless Qt](https://dbarsam.github.io/blog/articles/headless-qt)),
  or on a screen (`window = "shown"`). An Anki the mod started is the mod's to close: `close_after` minutes (default 10)
  after the last view of the mod went, it syncs and asks Anki to quit (`guiExitAnki`, a graceful close; Anki syncs on
  close as it always does). **An Anki the user opened is never closed.** The panel says which it is ("Anki runs hidden,
  started by the shell · closes 10 min after you finish").
- **`ask`:** the mod never starts Anki; the states say "Anki is closed" with a Start button.
- **`service`:** Anki runs for the whole session from Home-Manager (`programs.kurashi.anki.service.enable`, a systemd
  user service, hidden or shown); the mod never starts or closes it.
- **Honest about hidden.** A hidden Anki cannot show a question. Two need one: the first login to AnkiWeb, and a full
  sync that needs a direction. AnkiConnect's `sync` answers those with an error; the mod says it in words and offers
  "Show Anki" (it closes the hidden Anki gracefully and starts it on a screen).
- **When to sync:** after a review session ends (Esc, or the last card; `sync_after = true`), from "Sync now", and when
  the mod closes an Anki it started. Not on a timer: Anki itself syncs on open and close, and a timer would poll (Ma).

## Card formatting (decided)
Qt's RichText has no `<ruby>`, and a card is HTML + CSS from the note type. The daemon turns the card's HTML into a
small, safe **block list** the shell draws itself (`render.rs`); the view never sees HTML.
- **Blocks:** paragraphs (`p`: alignment from the note type's `.card { text-align }` or the element's, a size step from
  `<h1>`–`<h3>`, `font-size` ≥ 1.4em or `<big>`), images (`img`, a file in the media folder), a rule (`hr`, Anki's
  `<hr id=answer>`), a sound (`sound`), the type-in box (`type`). A paragraph is **runs**: text with `b`, `i`, `u`,
  `sub`/`sup` as small, a colour, a cloze mark, and a reading `r` (ruby).
- **Ruby:** `<ruby>`/`<rb>`/`<rt>`/`<rp>` from Anki's `furigana:` filter and from hand-written HTML, and the bracket form
  `漢字[かんじ]` in raw fields (Browse, Add's preview). A paragraph with any ruby reserves the reading's height on every
  run, so the baselines stay one line; the reading is drawn centred over its base at ~55 % size, in the same ink.
  Japanese text breaks between characters, Latin between words.
- **Sanitising:** `<script>`, `<style>`, `<iframe>`, `<object>`, event attributes, `javascript:` and every remote URL
  are dropped (an image from the web is replaced by "remote image not loaded" in words). Entities are decoded.
- **Colour:** the note type's own `color` and `background` are dropped — the shell's theme draws the card in light and
  dark (night mode for free). Colours **inside** a field (pitch accent, gender, highlights) carry meaning: they are kept
  as one of the theme's four data colours by hue (red, warm, green, cool), so they stay distinct and readable in every
  look. A cloze is drawn in the accent, bold; `[...]` on the question.
- **Type-in** (`[[type:Field]]`): a field in the card; on reveal, "You typed … · Answer …" with a match mark.
- **Audio:** a play chip per sound; the first sound of a side plays on its own when it shows (`autoplay`, default on,
  as Anki), R replays.

## Beyond the basic job
- **Glance streak.** The bar shows the due count and, optionally, the streak with a flame ("42 · 🔥12"). The streak
  still counts today until the day ends: "Review today to keep 12 days" in the peek.
- **Add from anywhere.** `> anki add 猫` in the launcher, the clipboard's text (`anki.compose {clipboard: true}`), or the
  panel's Add tab: the first field filled, the cursor in the second, the duplicate check live, Ctrl+Enter adds and stays
  for the next word. The deck and note type remembered.
- **Find a word.** The launcher's provider shows notes whose first field matches what is typed (from an index of the
  first fields, read once when it is first needed, refreshed after an add): "猫 — ねこ · cat" opens it in Browse.
- **Edit while reviewing.** E on a card opens its fields in place (a typo fixed without leaving the session); Return
  saves, Esc goes back to the card.
- **The Island.** A session in progress puts a small face on the Island (the cards left, the session's progress); its
  expanded card *is* the reviewer, so a review can go on from the Island. Opt-in (`island_due`): a gentle "12 due"
  face once a day after `remind_at`, never again until the next day.
- **The clock's month.** A dot under each day with reviews, as deep as the day's count, so the streak is visible where
  the user looks at time.
- **Morning brief** (health mod's Island card, not ours to change): propose that it names "Anki: 42 due". A BACKLOG row.

## Design
| variant | what it shows |
|---|---|
| `widget:anki` (glance) | the Anki mark and the due count (new+learn+review of the review deck); the streak if `glance_streak`; dimmed with its age when Anki is closed (the last count known); a dot while a session runs. Click, Return or Space: the panel on Review |
| `peek:anki` | the due counts in Anki's three colours, reviewed today, the streak line, the decks with due cards (up to 4), where Anki is ("Anki runs hidden · synced 12 min ago") |
| `panel:anki` | the header (Anki's state, Sync now, Start/Show Anki) then tabs **Review · Decks · Browse · Add** |
| `desk:anki` | due count, streak, the last 12 weeks as a heat strip; a click opens the panel (the desk has no keyboard, K43) |
| `island-face:anki` | a session in progress (cards left, a thin progress); the opt-in daily reminder. Expanded: the reviewer |
| `slot:clock.expanded.daymark` | one dot per day with reviews |
| launcher, `>` commands | `> anki` (review), `> anki add <word>`, `> anki find <word>`, `> anki sync`; provider rows for matching notes |
| quick tile | skipped: quick settings holds toggles and levels; a review is not one, and the glance is one click |

**Review tab (the heart).** The deck picker (a chip: "All decks" or one deck; remembered), the counts (new · learning ·
review, the current card's kind underlined, as Anki), then the card: the question; on Space the answer under a rule
(Anki's `<hr id=answer>`), then four buttons **Again · Hard · Good · Easy**, each with its interval from `nextReviews`
and its key (1–4). Keys (panel, island card): **Space/Enter** show the answer, then Space/Enter = Good; **1–4** grade;
**U** or **Ctrl+Z** undo; **R** replay audio; **E** edit; **@** suspend (asks once); **Esc** ends the session (sync if
set). Nothing due: "All done for today · 54 reviewed · the next learning card in 8 min" with the streak.
**Decks tab:** each deck (sub-decks indented) with its three counts; Return reviews it; the heatmap (26 weeks) and
"current streak · longest · days with reviews".
**Browse tab:** a search field (Anki's search syntax passed through; plain words search the first field), the notes as
rows (first field with ruby, the second field's text, the deck); Return opens a note's fields to edit (each field a line,
the ruby preview under a field that has `[…]`), Save writes it (`updateNote`).
**Add tab:** deck and note type chips (from Anki), one field per field of the type, tags; a live preview of the first
field's ruby; the duplicate check under the first field; Ctrl+Enter (or Add) adds and clears, keeping deck, type and tags.

**A panel's place (K102)** and size: `panel_place` (opened · centre · …) stands the panel as a card of its own on the
screen; `large = true` asks the Stage for a large card (K164). Bound to a key (`anki.review`), the reviewer comes up with
the keyboard in it (`focusTarget`, K171).

**Motion:** the answer fades in under the rule (the motion profile's short fade; none with motion off); the buttons do
not move. No animation runs while nothing changes.

**Copy:** `i18n/{en,ja}/mod-anki.toml`. Anki's own words where users know them (Again/Hard/Good/Easy, New/Learning/
Review; ja: もう一度 · 難しい · 正解 · 簡単, 新規 · 学習中 · 復習 — Anki's own Japanese).

## States
| state | what the user sees |
|---|---|
| Anki not installed (`anki` not on PATH) | "Anki is not installed" + the Home-Manager option (`programs.kurashi.anki.enable`) |
| Anki not running (`start = ask`, or not started yet) | "Anki is closed" + Start Anki; the glance dims the last count with its time |
| starting | "Starting Anki…" (up to 60 s; then "Anki did not answer: is AnkiConnect installed?") |
| AnkiConnect missing (Anki runs, port silent) | after a start by the mod: the same "did not answer" with the add-on's name and number |
| AnkiConnect refusing: API key | "AnkiConnect asks for its key" + a hidden field, kept in the keyring |
| AnkiConnect too old | "AnkiConnect is too old (needs API 6)" |
| empty collection | "No decks yet" + Add |
| nothing due | "All done for today" + reviewed today, the streak, the next learning card's time |
| reviewing | the card, the counts, the buttons |
| a card Anki's own reviewer shows | "Anki's window shows this card: answer it there, or go to another screen in Anki" |
| syncing | the header says "Syncing…"; the actions stay usable |
| sync failed | Anki's words (no login: "Log in to AnkiWeb in Anki once" + Show Anki; full sync needed: "Anki needs you to choose a full sync" + Show Anki; offline: "Offline: your reviews are saved and go up at the next sync") |
| offline (no network) | reviewing works (Anki is local); only sync says it |
| forced (Nix) | settings forced by `programs.kurashi.anki` show their provenance on the mod's page (generated) |
| ja copy | the tab names and buttons fit at 2× length (checked in the shots) |

## Fit and constraints
- **Ma.** Nothing runs while no view watches `mod.anki` or `mod.anki.review`: no probe, no fetch. With a view up the
  mod reads Anki on subscribe, after every action, and every `refresh` minutes (default 5) — one HTTP POST to
  localhost, or a refused connection when Anki is closed. A review session polls nothing: each card is read when it is
  needed. The keeper job (closing an Anki the mod started) has work only while such an Anki runs.
- **Shōjiki.** Every count says when it was read; a closed Anki's count is dimmed with its time; the intervals are
  Anki's, never computed by the shell; "Synced" only after a sync that answered.
- **Rule 1.** The queue, the rendering, the streak and the duplicate check are the daemon's; the views draw blocks and
  send intents.
- **Privacy.** The cards stay on the machine: the only connection is to `127.0.0.1`; images from the media folder only.

## Definition of done
1. A review from the bar by keyboard alone: Space, 1–4, U, Esc; the answer recorded in the collection (`answerCards`),
   the counts follow, the session ends with a sync.
2. Cards render right: ruby over its base, cloze, bold/italic, a kept colour, an image from the media folder, a sound
   chip, type-in; no script, no remote load. In light and dark.
3. The same reviewer in the Stage card, the sidebar, a card of its own (`panel_place`), large; the Island's expanded card.
4. Decks with their counts; the streak (current, longest), the heatmap, the clock's day marks.
5. Browse: search, edit a note's fields, save. Add: deck/type, fields, duplicate check, Ctrl+Enter.
6. The launcher: `> anki`, `> anki add 猫`, the provider's note rows.
7. Every state above drawn; Anki not running in the suite; the mod starts Anki when allowed and closes only its own.
8. Home-Manager: `programs.kurashi.anki.enable` ships Anki with AnkiConnect on the daemon's PATH and turns the mod on;
   `service.enable` runs it hidden for the session; an eval test.
9. Ma: no wakeup with no view (no job active, no service running); en/ja; keyboard and a11y names; niri shots in two
   looks, light and dark, Japanese.

## Later (BACKLOG rows)
FSRS figures (retrievability, the card's stability) in the card's info; a "card info" sheet (the review log of the card);
image occlusion notes; AnkiConnect's v1 JSON-RPC API once it is released in nixpkgs; reviewing with the shell locked
(lock.aside slot) — no: reviews want a deliberate open; a pronunciation lookup when adding (Forvo, as
`yomichan-forvo-server`); the health mod's morning brief naming the due count.

## Proposed decision (for the lead to file as a K-entry)
**The Anki mod talks to AnkiConnect and draws cards itself.** (1) The data route is AnkiConnect's API 6 over
`127.0.0.1` (no `Origin` header, so no permission dialog; an `apiKey` goes to the keyring). AnkiConnect has no "next
card" outside Anki's own reviewer window, so the daemon builds the queue as Anki's v3 scheduler orders it (learning due
now, reviews with the new cards spread among them within `getDeckStats`' limits, learning cards back when due or up to
the learn-ahead limit early) and answers through `answerCards`; the intervals are Anki's `nextReviews`; Undo is Anki's
own (`guiUndo`), checked against the card's `reps`. Rejected: driving Anki's reviewer window (takes over a window the
user may use, errors are dialogs on a screen they may not see), reading `collection.anki2` (writes behind Anki's back),
a second scheduler (anki-connect-server). (2) Anki is the user's app: with `start = auto` (default) the mod starts it
like the launcher starts an app (`systemd-run --user --scope`, own process group), hidden (`QT_QPA_PLATFORM=offscreen`)
by default, and closes only the Anki it started — synced, through Anki's own close — `close_after` minutes after its last
use (the `keeper` job); `ask` never starts it; `service` leaves it to Home-Manager's user service. Not a K38 host: a
host is restarted when it exits unasked, and the user closing their Anki must not bring it back. (3) Cards are HTML +
CSS that Qt's RichText cannot draw (no `<ruby>`): the daemon turns them into blocks (paragraphs of styled runs with
readings, images from the media folder, rules, sounds, the type-in box), sanitised (no script, no frame, no remote
load); the note type's own colours give way to the theme, a field's colour is kept as a data colour by hue. (4) Two
documents, `mod.anki` (state, decks, streak, browse, add, view) and `mod.anki.review` (the session), so an answer never
resends the decks.

## Built (session 37, card W101; finished against a real Anki in W101b)
- **Everything in the Design table.** The answer fades in under Anki's rule (the motion profile's standard fade, none
  with motion off; only the blocks after `<hr id=answer>` fade, the question stays). The Island's daily "N due" face was
  seen on nested niri ("7 due").
- **Tabs are pills** (the `Pick` the deck and note-type choices use), not the health panel's underlined tabs: the same
  block in two mods is a shared component not yet written (K153; CONTRACT-CHANGE 825 asks for one).
- **A live ruby preview** under the field that holds the keys, in Edit and Add, when it has a reading in brackets: the
  daemon draws it (`anki.preview`, `mod.anki.preview {text, blocks}`) after a 250 ms pause in typing, the last one dimmed
  until the new one is there.
- **Sounds play through `mpv`** from the media folder (the HM option ships it); Anki's own `guiPlayAudio` only works
  while its reviewer window shows the card. Checked: the answer's `[sound:tori.wav]` reached mpv as the collection's file
  and played (to a null device in the sandbox).
- **Images at their own size** (never enlarged; at most 12 lines high): `PreserveAspectFit` made Qt scale the decoded
  image up to `sourceSize` — a 64 px picture was drawn 400 px wide.

### Checked with a real Anki (W101b)
Anki 26.09.3 with AnkiConnect 25.11.9.0 (nixpkgs, the Home-Manager default), in the sandbox, never the user's:
`mods/anki/test/test-anki-real.sh` (by hand, not in the merge set: it builds Anki and runs it; 41 checks) and
`mods/anki/test/niri-real.sh` (the same Anki under nested niri, for shots). The answers the mod reads are pinned in
`crates/kurashi-mod-anki/tests/golden/anki-26.09.json` (`tests/real.rs`). What a real Anki does that the stand-ins did not:
- **Hidden works:** `QT_QPA_PLATFORM=offscreen` starts Anki and AnkiConnect in ~4 s; no window, QtWebEngine fine.
- **Anki's first start** (no `prefs21.db` in its base folder) asks for the language in a modal dialog before it opens a
  profile; hidden, it waits for ever. The mod now starts that one on a screen whatever `window` says, and says why
  ("its first start asks for its language"); closed before choosing, it says Anki is closed.
- **A hidden Anki that never answers** while it runs (a dialog on no screen: a profile to choose) is ended after the
  start's minute (SIGKILL to its process group: no collection is open yet; Anki's idle mpv goes with it), and the state
  offers Show Anki ("hidden Anki did not answer…").
- **`guiExitAnki` does nothing** in Anki 26.09 (AnkiConnect's `QTimer` is collected before it fires). The mod closes the
  Anki it started by its PID: SIGTERM is Anki's own close (`onUnixSignal`: the profile unloaded, a backup, the sync on
  close). Seen: the process gone in ~3 s, the reviews in `collection.anki2`. After 60 s unanswered (Show Anki: 10 s)
  SIGKILL — a collection ended so was checked whole (Anki commits every change as it is made). The PID is kept in the
  mod's state file, so an Anki the mod started stays its own across a daemon restart (checked) and a mod off/on.
- **A full sync to choose** blocks Anki's close the same way (the direction asked on no screen). The mod syncs before it
  closes; when that sync answers "full sync", it leaves Anki open, says "Anki needs you to choose a full sync" with Show
  Anki, and tries again a `close_after` later.
- **`getDeckStats` names a sub-deck by its last part only** (`文法` for `日本語::文法`, keyed by deck id): the full name
  now comes from `deckNamesAndIds`. An empty Default deck is left out.
- **`nextReviews` and Anki's errors wrap every number in Fluent's isolates** (U+2068 … U+2069: `"<⁨1⁩m"`); stripped.
  The labels are Anki's own: `<1m · <6m · <10m · 3d` on a new card, `<1m · <10m · 1d · 3d` in learning.
- **`guiUndo` undoes an `answerCards` answer** (reps and queue back, the revlog row gone): checked.
- **Sync errors in Anki's words:** no login → `sync: auth not configured` ("Log in to AnkiWeb in Anki once");
  unreachable → `A network error occurred. …` (offline); a full sync → `Sync status 4 not one of [0, 1] …` (seen against
  Anki's own sync server, `anki --syncserver`, which also gave a real logged-in sync: `sync` answered in 0.3 s).
- **No permission prompt:** the daemon's requests carry no `Origin`; AnkiConnect never asked (no `apiKey` set).
- **Anki already running:** one the user opened is read as theirs and never closed (checked); `anki` started while an
  Anki runs hands over to it and exits ("Already running; reusing existing instance."), and the mod then reads that one
  as the user's.
- **Ma:** 0 requests to AnkiConnect in 20 s with the glance up and nothing changing (AnkiConnect's own request log).
- The real cloze (`<span class="cloze" data-cloze=…>`), the type-in left as `[[type:Back]]` with the note type's
  newlines, a field's own colour (`rgb(221, 51, 51)` kept as a data colour), two readings in one field, a remote image
  said in words: drawn right. The stand-ins (`tests/fake`, `fake_ankiconnect.py`) now answer in these shapes.

### Known limits (BACKLOG proposals)
- **While a hidden Anki runs, Anki started by hand shows no window:** it hands over to the hidden one (one Anki per
  user), which raises a window on no screen. The panel says Anki runs hidden and offers Show Anki; the mod's Anki closes
  `close_after` minutes after its last use. With `service.enable` + `hidden` it lasts the session (the HM option says
  so). Proposal: the launcher's Anki entry goes through `anki.start {window: "shown"}` while the mod's hidden Anki runs.
- **Still unverified:** a real AnkiWeb account (the protocol was checked with Anki's own sync server), the queue order
  against Anki's own reviewer on a large FSRS collection, `systemd-run --scope` on a real user systemd (a stand-in that
  execs in the sandbox; systemd-run's scope mode executes the command in its own process, so the PID is Anki's), the
  Home-Manager service running, sound on a real audio device. `preview = true` until the user's own collection has been
  used.
