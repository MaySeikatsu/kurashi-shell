# Voice (mod) — UX brief and plan
Status: built (session 37, card W109); `preview = true` until it has run on the user's desk for a while. "Built" at the
end says what differs from this plan.

Asked by the user (session 37): "Start the voice mod. Make sure it has pretty animations while talking and is able to
integrate with LLMs, voice input into the terminal and everywhere if needed (add an option to install with dependencies
to nix) — similar to how Wispr Flow works. While on it, also add a simple voice recorder function (with an overview of the
saved / previously recorded recordings) — make it aesthetically pleasing, well animated, and again think how it could be
integrated into other components of the shell; think out of the box, be creative." Earlier: "set a timer by voice or make
a calendar entry" (BACKLOG I655).

## Job
Let the user talk to the desk instead of typing at it, wherever the keyboard would go: **dictate** into any window or
field; **say what to do** ("timer five minutes", "do not disturb on", "open Firefox") and have the shell do it through the
same actions a key, the launcher's `>` and a menu reach (rule 12); **talk to the AI** with a spoken turn and, if wanted, a
spoken answer; and **keep voice memos** — record, listen, trim, transcribe, hand to the AI. It must be **private** (local
first; the microphone is open only while the user asked it to listen, and the shell says so on every screen for as long as
it is), **honest** (what was heard, what was done with it, and why not, in words — Shōjiki) and **quiet** (no process, no
microphone, no timer while nobody talks — Ma).

## References (what others do, cited)
- **Wispr Flow** ([what it is](https://docs.wisprflow.ai/articles/2772472373-what-is-flow),
  [styles](https://docs.wisprflow.ai/articles/2368263928-how-to-setup-flow-styles),
  [dictionary](https://docs.wisprflow.ai/articles/4052411709-teach-flow-your-words-with-the-dictionary),
  [snippets](https://docs.wisprflow.ai/articles/5784437944-create-and-use-snippets),
  [command mode](https://docs.wisprflow.ai/articles/4816967992-how-to-use-command-mode),
  [context awareness](https://docs.wisprflow.ai/articles/4678293671-feature-context-awareness)): the bar this brief
  measures against. Hold Fn (Ctrl+Win on Windows), speak, release: the text lands in the focused app, cleaned of
  "um"/"uh", false starts and self-corrections. A hands-free toggle for long dictation. A small **Flow bar** at the
  bottom of the screen shows a live waveform while listening and a shimmer while it writes. **Styles per app category**
  (Personal · Work · Email · Other; Formal, Casual, Very casual) — the app in front decides the register. A **personal
  dictionary** (names and jargon spelled right) and **snippets** (a spoken trigger expands to saved text). **Command Mode**
  (hold a second key, say "make this more formal") rewrites the selection. What is weak for us: cloud processing only;
  no command over the desktop itself.
- **macOS Dictation and Voice Control** ([Dictation](https://support.apple.com/guide/mac-help/use-dictation-mh40584/mac),
  [Voice Control](https://support.apple.com/guide/mac-help/mh40719)): press the dictation key
  (or Fn twice), the mic glyph floats at the cursor and pulses with the voice; on-device for most languages; the orange
  **privacy dot** in the menu bar while any app holds the mic. Voice Control adds commands ("open Safari", "show
  numbers") with a vocabulary of its own and a list of commands to look up. The lesson: one key, feedback where the text
  goes, and the dot no app can hide.
- **Windows voice typing and Voice access** ([voice typing, Win+H](https://support.microsoft.com/windows/use-voice-typing-to-talk-instead-of-type-on-your-pc-fec94565-c4bd-329d-e59a-af033fa5689f),
  [Voice access](https://support.microsoft.com/topic/get-started-with-voice-access-bd2aa2dc-46c2-486c-93ae-3d75f7d053a4)):
  Win+H opens a small launcher with a mic button and settings (auto punctuation, the "voice typing launcher"); it stops
  after silence. Voice access is on-device, listens for commands and dictation in one stream, and asks "did you mean…?"
  when unsure.
- **GNOME / KDE**: no built-in dictation. On Linux it is apps and scripts: [Speech Note](https://github.com/mkiol/dsnote)
  (offline STT and TTS: whisper.cpp, Vosk, Piper), [nerd-dictation](https://github.com/ideasman42/nerd-dictation) (Vosk;
  begin/end from a key; types with xdotool/ydotool/wtype; a Python hook rewrites the text),
  [hyprwhspr](https://github.com/goodroot/hyprwhspr) (whisper/Parakeet; toggle, push-to-talk and an auto mode; wtype is
  blocked on GNOME's Mutter, so it falls back to the clipboard), [Voxtype](https://github.com/peteonrails/voxtype)
  (push-to-talk through the compositor's own binds, Hyprland's submap for the release). The lesson for niri: its binds
  have **no release event**, so hold-to-talk from a key is not possible there; a toggle that also **stops on silence** is
  the honest default, and the shell's own button (mouse or Space held) is real push-to-talk.
- **Talon** ([talonvoice.com](https://talonvoice.com/docs/)): commands and dictation as two modes, a grammar the user
  writes, a "command history" overlay. The lesson: say which mode is listening, and show what was understood.
- **Apple Voice Memos** ([guide](https://support.apple.com/guide/voice-memos/welcome/mac)) and **Pixel Recorder** (Google's Recorder app):
  a list of recordings with a date title and a duration, a
  big round record button, the waveform drawn while recording and scrubbed while playing, trim, rename, transcripts with
  search (Pixel: live; iOS 18: after), share. Voice Memos' "Recently Deleted" keeps 30 days.
- **Assistants** (Siri, Google Assistant): "set a timer for ten minutes" answered at once in a small card; anything that
  sends, deletes or calls is confirmed by voice or tap.
- **Quickshell shells** (Caelestia, end-4, DankMaterialShell, Noctalia) and HyprPanel: none ships dictation or voice
  commands in the shell (their repositories, as last read in 2026; end-4's AI sidebar types, it does not listen). This would
  be the first shell where voice is a peer of the keyboard.

## The model (decided)
One **turn**: the user starts listening (a key, the tile, the glance, the panel's button, the launcher), speaks, and the
turn ends — by the same key again, by releasing the button, by silence (`auto_stop` seconds after speech), or at
`max_seconds`. The audio becomes text locally; the text goes where the turn's **mode** says:

| Mode | What happens to the words | Where it shows |
|---|---|---|
| **Dictate** | cleaned (filler words, spoken punctuation, the app's style), then **delivered**: typed into the focused window (`wtype`, the virtual-keyboard protocol niri speaks — the terminal, a browser, the shell's own fields alike), pasted, or put on the clipboard; or to a named target — the launcher's field, the terminal's input, the AI's prompt | the Island: the words as they are typed, "Typed into Firefox" |
| **Command** | understood as an **intent** and run as one of the shell's actions (below) | the Island: "Timer · 5 min ✓", or the question for a risky one |
| **Ask** | a turn in the AI mod's chat (`ai.ask`), the chat opened; with `speak_replies` the answer is read aloud (Piper) | the AI panel; the Island speaks with the answer's level |

The **recorder** is the same microphone with another end: the audio is kept as a recording instead of becoming text.

### Understanding a command
1. **The grammar** (`intent.rs`, en and ja, numbers in words or digits): timers ("timer 5 minutes", "set a timer for ten
   minutes called tea", "五分のタイマー"), focus and pomodoro, stop timers, do not disturb on/off, lock, volume up/down/
   mute/a percentage, brightness, play/pause/next/previous, open an app (the launcher's index), add a task, a note, search
   (the launcher), next wallpaper, ask the AI ("ask …"), a calendar entry, "type …" (dictation by command). Each names one
   action and its arguments.
2. **The catalogue**: words that match a registered action's label in the session language (and its id) run that action
   without arguments when the match is clear.
3. **The AI** (opt-in `commands_ai`, the AI mod on): the action list in a prompt, the answer one JSON `{action, args}`,
   checked against the catalogue and the action's declared arguments before anything runs; a guess is always confirmed.

Every call goes through the mod's **reach** (K175: the capability `automate`, which Settings asks for before the first
enable): `never` actions are refused by the daemon, **`ask` actions (log out, power off, close a window …) are confirmed
every time** — "Lock the screen?" with Yes/No on the Island, Enter/Esc, or saying "yes"/"no" in the next turn. A command
that is understood but cannot run says why ("The calendar cannot add events yet"; "needs the Timer mod").

### Dictation's text
- **Local cleanup** (default, instant, offline): filler words (um, uh, er, あの, えー, えっと), doubled words, spoken
  punctuation ("new line", "new paragraph", "comma", "period", "question mark", 改行, 句点), a capital at the start and
  a full stop at the end unless the app is a terminal (a command line gets no full stop).
- **AI cleanup** (`cleanup = ai`, through the AI mod's one-shot `ai.complete`, the user's provider — Ollama by default):
  Wispr's rewrite — false starts and self-corrections settled, the style applied. Falls back to the local text when the AI
  is off, slow (`ai_timeout`) or fails, and says so.
- **Styles** `plain · formal · casual · message · code`, by default `style` and per app (`apps` records: app id → style,
  delivery). A terminal or editor is `code` (no cleanup but fillers; words like "dash dash" stay words).
- **Dictionary** (`vocabulary`): names and jargon handed to whisper as its initial prompt, so they come out spelled right.
- **Snippets** (`snippets` records: a spoken trigger → text): "my address" types the saved address.

### Recognizer
- **Local (default): whisper.cpp** (`whisper-cli`, one run per turn on the turn's WAV, never resident: Ma). Models
  `tiny · base · small · medium · large-v3-turbo · large-v3-turbo-q5_0` (and the `.en` ones), downloaded **only after
  the user says yes** (the size in MB, from Hugging Face's `ggerganov/whisper.cpp`), into `$XDG_DATA_HOME/kurashi/voice/
  models` (0700); a partial file is resumed. Nix can ship a model instead (`programs.kurashi.voice.model.file`). GPU:
  the whisper package's Vulkan/CUDA/ROCm builds (`programs.kurashi.voice.acceleration`).
- **Cloud (opt-in)**: an OpenAI-compatible `/audio/transcriptions` (OpenAI, Groq, a local speaches/LocalAI server): the
  key from an environment variable or libsecret, never a setting (I134). While it is chosen the Island and the panel say
  "sent to <host>".

### Speech (TTS)
**Piper** (`piper --output-raw` into `pw-cat`): the AI's answer in a voice turn, `voice.speak {text}` for anyone (the
health brief, a timer's end — their mods' choice, a `uses`). Voices by name in `$XDG_DATA_HOME/kurashi/voice/voices`,
fetched with consent like a model. Speaking stops on `voice.hush`, Esc on the face, or a new turn.

### The recorder
Record (one button; Pause closes the microphone and Resume opens it again), stop → a recording: a WAV (16 kHz mono, the
recognizer's rate: ~1.9 MB a minute) and its sidecar (title, date, duration, 64 peaks for the waveform, the transcript)
in `$XDG_DATA_HOME/kurashi/voice/recordings` — the folder 0700, every file 0600. The library: newest first, each row its
title (the date and time until renamed), duration, a waveform; play (a playhead that runs from the document's start time,
no ticks over IPC), pause, seek by clicking the waveform, rename, trim (two handles on the waveform), transcribe (the same
whisper), copy the text, **share to the AI** (the transcript as a question: "Summarize this voice memo" — the user edits
it in the AI's prompt), delete (asks). Retention: `keep_days` (0 = keep for ever); `auto_transcribe`.

## The microphone and privacy (Shōjiki, Ma)
- The microphone is opened by `pw-record` for the length of a turn or a recording and closed by ending it: there is no
  "always listening", no wake word in this version (a later row, and only with on-device detection).
- While it is open, **every output shows the mic dot** (a small pill in the top corner, the error colour, "Microphone
  on" for screen readers): it is drawn by the mod's own surface and no setting turns it off. The Island face, the glance and
  the tile say it too, and the `mods` page says "Running now: listening".
- The words stay on the machine with the local recognizer. Dictation history (`history`) is memory only; recordings are
  the only audio kept, in the private folder. Nothing is logged with the words in it.
- A muted or missing microphone (the core's `svc.audio`) is said before the user speaks into nothing.

## Surfaces and variants (K72)
| Variant | What it is |
|---|---|
| `island-face:voice` | **The heart of the mod.** Compact: the **voice orb** — a soft disc whose outline is a ring of petals that swell with the voice's level (spring-smoothed), plus the mode's word; transcribing: the ring turns into a travelling shimmer; asking: the question; done: "Typed ✓ · 5 words" for a few seconds; speaking: the orb breathes with Piper's level. Expanded (`FaceExpanded`): the orb large, the live text, Stop · Cancel · the mode switch, Yes/No for a question, the recorder's controls while recording. |
| `widget:voice` | The glance: a mic glyph; live, five bars dancing with the level and the error colour; transcribing, the bars ripple; a click toggles dictation (Shift-click a command); right-click the module menu. |
| `peek:voice` | The state in words, the last thing heard and what was done, the model, the key to talk. |
| `panel:voice` | **Talk** (the orb at its largest, the mode as three pills, a big push-to-talk button — hold the mouse or Space to talk, click to toggle —, the last turns with Copy/Type again, "Try saying" hints); **Recordings** (the library, the record button); **Setup** (the recognizer and its models with Download/Remove and the size, the speech voice, typing, the microphone in use). |
| `slot:quick.tiles` | "Voice": on while listening; the main zone starts or ends dictation, the arrow opens the panel. |
| `surface:mic` | The privacy dot (above), one per output, 0 frames and no window while the mic is closed. |
| `launcher:voice` | Recordings by title and transcript (play one); `>` commands `dictate`, `voice command`, `say <words>` (a command from typed words — the grammar without the mic), `speak <words>`, `record`. |
| menus | The module menu: Dictate, Command, Record, Stop speaking. |
| `desk` | skipped: the desk shows state; a recorder on the wallpaper would be a control hidden under windows. |

## Integration with the rest of the shell
- **Timer, tasks, notes, DND, media, volume, brightness, lock, wallpaper, the launcher, apps**: by the grammar, through
  their own actions (rule 12; nothing of theirs is copied).
- **The AI mod**: a voice turn (`ai.ask`, the panel opened through `mod.panel.open`), spoken answers, the cleanup pass and
  the command fallback through `ai.complete` (one-shot, no history: a minimal addition to the AI mod, named in the card's
  report), a recording's transcript shared as a question.
- **The terminal**: dictation types into it like any window; the target `terminal` runs a spoken line through
  `terminal.run` **after the user confirms the line** (a shell line is never run unread). Asked for: `terminal.insert`
  (put text on the line without running it).
- **The calendar**: "calendar entry dentist tomorrow at 3" is understood (title, day, time) and needs `calendar.add`,
  asked for as a contract row; until then the Island says so.
- **Anyone's voice**: `voice.speak {text}` for other mods (the health brief read aloud is the health mod's choice).

## States
- **Mod off:** nothing; the binds answer "Voice is switched off" (the launcher's switched-off row).
- **No recognizer:** `whisper-cli` not on the daemon's PATH → "Install whisper.cpp (programs.kurashi.voice.enable)";
  **no model:** the model's name and size with Download (asks first); **downloading:** progress and Cancel; a failed
  download says why (offline, disk) and keeps the part for a retry.
- **No microphone / muted:** said on the face and the tile; Listen is inert with the reason.
- **Listening · transcribing · cleaning · thinking (AI) · speaking · asking · done · failed**: each drawn on the face,
  the glance, the tile and the panel. **Nothing heard:** "Didn't catch that". **Offline** (cloud recognizer, AI cleanup):
  said, with the local fallback where there is one.
- **No typing program** (`wtype` missing, or the compositor refuses the virtual keyboard): the text goes to the
  clipboard and the face says "Copied — paste with Ctrl+V".
- **Recorder:** empty library ("No recordings yet" and the record button), recording, paused, playing, transcribing, a
  recording whose file is gone (shown, with Delete).
- Light and dark, every look: kit components and tokens only. **ja**: every string in `i18n/{en,ja}/mod-voice.toml`; the
  grammar understands Japanese; whisper handles both (`language = auto`).

## Keyboard and a11y
Binds from Home-Manager (`programs.kurashi.voice.keybinds`): dictate **Mod+Alt+Space**, command **Mod+Alt+C**, ask
**Mod+Alt+A**, record **Mod+Alt+R** (each a toggle; niri has no key release). In the panel: Space held = push to talk,
Tab through the pills, the button, the turns; the recordings list by arrows (Enter plays, F2 renames, Delete asks). On the
face: Esc cancels (or says No), Enter says Yes. Every control has an `Accessible.name`; the orb and the bars are
decoration with the state as their accessible text; the mic dot is announced.

## Motion (DESIGN-SYSTEM §9, Ma)
The orb and the bars move only while the mic is live or Piper speaks, and only while they are visible: the level comes
from the daemon at ~15 Hz while live (none otherwise) and the QML eases between values with the motion profile's spring;
motion off or reduced draws a still ring whose thickness is the level, and the shimmer becomes three dots in turn. No
timer runs while nothing is live.

## Budget (Ma, rule 5)
Idle: no process, no microphone, no timer; the documents' services publish only on a change; the mic surface has no
window. Listening: one `pw-record`, the level at 15 Hz. A turn's end: one `whisper-cli` (seconds on CPU with `base`).
Recording: one `pw-record` and the file written as it comes. Playing: one `pw-cat`. Speaking: one `piper` and one
`pw-cat`.

## Contract question — K-draft for docs/DECISIONS.md (the lead assigns the id)
**K-voice: the voice mod's audio runs as child programs per turn, not as a host or a library.** Capture is `pw-record`
(raw PCM on its stdout, `audio`, `exec:pw-record`), the recognizer `whisper-cli` on the turn's WAV, speech `piper` into
`pw-cat`, typing `wtype`, all started for one turn and ended with it. Why: (1) Ma — nothing is resident, the microphone's
life is the child's, and killing it closes the mic for certain; (2) whisper.cpp linked into the daemon (`whisper-rs`)
would bring a C++/CUDA/Vulkan build into every kurashid build for one mod, and a model loaded in the daemon is hundreds of
MB held while idle; (3) a K155 host program would have to speak the protocol for no gain — these programs have one input
and one output; (4) the user's Nix chooses the GPU build of whisper without the shell knowing. Cost: a model loads per
turn (~0.2 s for `base`, ~1 s for `large-v3-turbo` from the page cache); a resident `whisper-server` is the later row for
the big models. The microphone through the shell's `svc.audio` (PulseAudio protocol) was weighed: it carries the
devices, not streams, and a capture stream through it would be the same child in another form.

## Definition of done
1. This brief; the K-draft; contract rows for what other mods own (`ai.complete` built as a minimal change and named,
   `terminal.insert`, `calendar.add`, the reach's command words).
2. `crates/kurashi-mod-voice`: WAV and levels, silence stop, the grammar (en, ja) with tests, local cleanup with tests,
   the turn's state machine over fake capture, recognizer, typist and speaker (dictate, command, ask, confirm, cancel,
   nothing heard, no model, no program), the model fetch with consent and resume, the library (private files, rename,
   trim, delete, retention, transcripts) — each with a test.
3. `mods/voice/`: manifest (`preview = true`, `automate`, actions declared with arguments, menus, skips), the face and its
   expanded view, glance, peek, panel (Talk · Recordings · Setup), tile, mic surface, launcher provider; every state above,
   keyboard and a11y, motion gated; `i18n/{en,ja}/mod-voice.toml`.
4. Home-Manager: `programs.kurashi.voice.enable` (whisper.cpp, piper, wtype, wl-clipboard, pipewire's tools on the
   daemon's PATH, the mod on), `acceleration`, `model.name`/`model.file`, `tts.voice`, `keybinds`; `nix/tests/voice-eval.nix`.
5. A suite `mods/voice/test/test-voice.sh` (sway sandbox): a WAV through a fake `pw-record` and a fake recognizer —
   dictation types the words (a fake `wtype` records them), "timer five minutes" starts a timer, a risky command waits for
   Yes, a recording lands in the library with 0600; the mic dot shows only while live. Never the real microphone.
6. Shots on nested niri: the face listening and transcribing, the panel's three tabs, dark/light/ja.
7. `just check` green for the crate; the clone ratchet does not rise.
