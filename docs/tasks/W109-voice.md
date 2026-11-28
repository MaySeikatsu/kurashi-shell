# W109-voice — a voice mod: dictation everywhere, talking to the AI, and a voice recorder

**Model:** opus · **Base:** `feat/s37c` · **Brief:** `docs/ux/voice.md` (yours) · **Rows:** I655 · **Decision:** drafted in
your brief.

## The user's words (session 37)
"Start the voice mod. Make sure it has pretty animations while talking and is able to integrate with LLMs, voice input
into the terminal and everywhere if needed (add an option to install with dependencies to nix) — similar to how Wispr Flow
works. While on it, also add a simple voice recorder function (with an overview of the saved / previously recorded
recordings) — make it aesthetically pleasing, well animated, and again think how it could be integrated into other
components of the shell; think out of the box, be creative." Earlier: "set a timer by voice or make a calendar entry".

## Plan first
The brief: Wispr Flow (push-to-talk anywhere, cleanup of filler words, styles per app), macOS Dictation and Voice
Control, Windows Voice access and Win+H, GNOME/KDE options, nerd-dictation, Talon, Whisper-based Linux tools, Apple Voice
Memos and Android recorders — then the design: **dictation** — a key (hold to talk, or toggle) anywhere; local
speech-to-text (whisper.cpp from nixpkgs, models chosen in Settings, downloaded with consent; a cloud provider only
opt-in); text typed into the focused window (wtype / the virtual keyboard protocol on niri), the terminal mod's input,
the launcher, the AI mod's prompt, any `focusTarget` (K171); an optional LLM cleanup pass through the AI mod (local
model by default: the user's Ollama) with styles per app; **commands** — spoken intents mapped to the shell's actions
(timer, focus, calendar entry, open, DND …: the action catalogue, K154/K175's reach model, ask first for anything
destructive); **talking to the AI** — a voice turn in the AI mod's chat, optional spoken replies (piper TTS, local);
**the recorder** — record, pause, a list of recordings with waveforms, play, rename, trim, transcribe (whisper), copy
text, share to the AI, storage private (0700/0600), retention; **animations** — a live waveform or orb reacting to the
voice level on the Island while listening, transcribing shimmer, gated on motion and visibility (Ma: the microphone is
open only while listening, and it says so: a privacy indicator always on while the mic is live). Integrations: the Island
face, a bar glance (mic state), a quick tile, the launcher (`> say`, recordings), the health mod's morning brief read
aloud? the timer/calendar by voice, the terminal. Nix/HM: `programs.kurashi.voice.enable` pulling whisper-cpp (and
CUDA/Vulkan variants as options), piper, the model fetch, wtype. States: no mic, no model, model downloading, listening,
transcribing, typed, failed, offline. Keyboard, a11y, light/dark, ja (whisper handles Japanese; the UI too).

## Build
A native mod `crates/kurashi-mod-voice` + `mods/voice/` (manifest, `preview = true`, views on every surface that earns
it), audio capture through PipeWire (the shell's audio service or `pw-record` as a host program — decide, K155), the
whisper run as a host program or a library (decide), HM options with an eval test, i18n en/ja, a suite with a fake
recognizer (a WAV in, text out), review on nested niri. The health/anki/automations mods are the bar; `kurashi-mod-kit`
and `kurashi-mod-api` helpers, never copies. You may use the local speech tools on this machine for testing (whisper.cpp,
piper) inside sandboxes; never record from the user's real microphone in tests — use WAV files.

## Rules
Owned: `crates/kurashi-mod-voice/**`, `mods/voice/**`, `i18n/{en,ja}/mod-voice*.toml`, `docs/ux/voice.md`, its fixtures,
`nix/hm-module.nix` (the voice options only), `nix/tests/voice-eval.nix`, the two kurashid lines (Cargo.toml,
native.rs), `Cargo.lock`. Anything in another mod (the AI mod's voice turn, the terminal's input): a CONTRACT-CHANGE row
and a stand-in, or a minimal change you name in the report. Parallel agents: W106, W107, W108 — stay out of their paths.
`nix develop`; `git add` before nix; `CARGO_TARGET_DIR=$HOME/.cache/kurashi-agents-target/W109`; branch `feat/w109-voice`;
conventional commits, **no AI attribution / Co-Authored-By lines**; sandboxes only; `df -h ~` before suites (stop under
25 G). Report (terse): built per surface; definition of done item by item; proposed decision; contract changes; backlog
rows; suites/check numbers; shot paths; branch and last commit.
