# Health (mod) — UX brief and plan
Status: built on demo data (session 37, K168, K169; card W100 for the views) — the Garmin and sensor sources are the
integration still to come (BACKLOG I618, I619); "Built" at the end says what differs from this plan. Asked by the user: "sync and
show the garmin watch data … live heart rate, sleep data, vo2max, last runs, stress values (and possible reminders to
make a break if stress is high) … one should be able to setup what one wants to see on the widget."

## Job
See how the body is doing **today** at a glance while working, without opening the phone: the heart rate now, last
night's sleep, today's stress and energy, the last run, the fitness trend. Be told, gently and rarely, when a long
stretch of high strain at the desk calls for a break. The mod is **Health**, not "Garmin": Garmin is its first
source, and the same views take a chest strap's heart rate or another vendor's API later (one pattern, one place).

## Feasibility (research 2026-11-26, cited)
**Verdict: possible.** Two routes cover almost all of the request. Live data and daily summaries come by different
roads, and the brief keeps them apart honestly.

| Need | Route | Fresh as | Confidence |
|---|---|---|---|
| sleep, resting HR, HRV, SpO2, stress, body battery, steps, activities, FIT files | **Garmin Connect Personal API** (official, Oct 2026): key made on Garmin Connect web, pull only | the watch's last sync through the phone app (minutes to hours) | high: documented |
| VO2 max | Personal API: not in the published spec. Garmin's own client calls `/metrics-service/metrics/maxmet/daily/…` | daily | **open**: check in the spike |
| live heart rate | **Bluetooth "Broadcast Heart Rate"** on the watch → standard GATT Heart Rate Service (`0x180D`, measurement `0x2A37`) through BlueZ on the system bus | ~1 s | high: a standard profile, any HR strap speaks it |
| live stress | not available live: Garmin computes stress on the watch from HRV and only syncs it later | sync delay | — see "Break reminders" |
| RR intervals (live HRV) | in `0x2A37` only if the sender includes them; Garmin's wrist broadcast: unverified | ~1 s | **open**: check in the spike |

- **Personal API** ([FAQ](https://developer.garmin.com/gc-developer-program/personal/personal-faq/),
  [overview](https://developer.garmin.com/gc-developer-program/overview/),
  [the5krunner 2026-10-22](https://the5krunner.com/2026/10/22/garmin-personal-api/)). The key is made at
  `connect.garmin.com/app/settings/personalApiToken` (web only), shown once, expires after 30/90/180/365 days (Garmin
  mails a week before). `POST https://personal.connectapi.garmin.com/personalapitoken-service/personal-api/personal-api-key/token`
  with `Authorization: ApiKey <key>` gives an access token for 24 h. There is no refresh token: you repeat the POST.
  Categories are Activity (JSON + .FIT), Health (JSON) and Women's Health (JSON). It is "for personal use … not intended
  for commercial applications serving multiple end users". A shell where each user brings their own key fits that
  reading, but Garmin's text does not address it directly (to confirm in the Terms). Rate limits are not published.
  History caps found by a third party ([garmin-connect-mcp](https://github.com/Samiu1/garmin-connect-mcp)): stress and
  steps 28 days per request, HRV 365. Garmin ships an official Python client
  ([connect-personal-api-python](https://github.com/garmin/connect-personal-api-python)).
- **Live heart rate.** Garmin watches broadcast wrist HR over ANT+ and Bluetooth when the user turns on *Sensors &
  Accessories › Wrist Heart Rate › Broadcast Heart Rate* ([Garmin manual](https://www8.garmin.com/manuals/webhelp/GUID-676967A0-1B23-4384-9BC9-76F3D643F1C8/EN-GB/GUID-D8D363C2-0690-48D4-95E2-A3557E7D53C2.html),
  [DC Rainmaker](https://dcrainmaker.com/2020/04/garmin-wearable-broadcasting.html)). The costs: battery while it is
  on, and firmware that has broken BT broadcast before
  ([Notebookcheck 2026](https://www.notebookcheck.net/Garmin-s-latest-update-for-its-screenless-tracker-breaks-Bluetooth-heart-rate-broadcasting.1381996.0.html)).
- **Rejected routes.**
  - The unofficial Connect login (`garth`, deprecated 2026-03 with "new logins will not work";
    [python-garminconnect](https://github.com/cyberjunky/python-garminconnect), which impersonates the Android app with
    curl_cffi) breaks whenever Garmin changes its SSO, and with an official personal API there is no reason for it.
  - Pairing the watch to the PC over Garmin's own protocol (GFDI: [Gadgetbridge notes](https://gadgetbridge.org/internals/specifics/garmin-protocol/),
    [garmin-bridge](https://github.com/wh1le/garmin-bridge), [garmin-ble](https://pypi.org/project/garmin-ble/)) is
    experimental and AGPL. A Garmin holds one such connection, so it would take the watch away from the phone.
  - FIT files over USB/MTP are offline and need no account. MTP on Linux is fragile
    ([GarminDB #156](https://github.com/tcgoetz/GarminDB/discussions/156)), and the watch must be plugged in. This is a
    **later** source, not the first.

- **The user's watch: Venu 4** (2025). It has wrist HR, HRV status (seven-day overnight average), Body Battery, stress,
  sleep score and coach, Pulse Ox, skin temperature, a **Health Status** (beta: overnight readings against the usual
  range), **Lifestyle Logging** (caffeine, alcohol… against sleep/stress/HRV) and VO2 max from runs
  ([Venu 4 manual](https://www8.garmin.com/manuals/webhelp/GUID-2CF5620C-E585-4E0A-9CC3-9565533EEE4D/EN-US/Venu_4_OM_EN-US.pdf),
  [Wareable](https://www.wareable.com/garmin/garmin-venu-4-official-announcement-new-features-price-design)).
  **Open, and the spike's first check:** the manual has "Broadcasting Heart Rate Data" (start it from the controls
  menu or *Health & Wellness › Wrist Heart Rate*; [manual page](https://www8.garmin.com/manuals/webhelp/GUID-2CF5620C-E585-4E0A-9CC3-9565533EEE4D/EN-US/GUID-D8D363C2-0690-48D4-95E2-A3557E7D53C2.html)),
  but a retailer's spec sheet says "over ANT+ to paired devices"
  ([gpscentral](https://www.gpscentral.ca/product/00/gar-0301400/)). If the Venu 4 does not broadcast over Bluetooth,
  live HR needs an **ANT+ USB stick** (about 20 €, the open ANT+ heart-rate profile through libusb), or a chest strap
  over Bluetooth. The `ble_hr` source gets an `ant_hr` sibling behind the same trait. Whether Health Status and
  Lifestyle Logging come through the Personal API is open too.

## References to study (for the UX pass, before the cards)
Garmin Connect's "My Day" cards and glances (the vocabulary users know: Body Battery, Stress, Sleep Score, Training
Status); Apple Watch/Health (rings, the Breathe reminder, how it says data is old); Fitbit "Relax" and stress
management score; Samsung Health's stress alert; GNOME Health ([World/Health](https://gitlab.gnome.org/World/Health));
Windows' focus sessions as the model of a break that is not nagging. Pitfall to avoid: a figure shown as "now" that is
hours old. Every figure carries its age.

## Design
**Places (K72 variants), all optional, each loaded only where shown:**
| variant | what it shows |
|---|---|
| `widget:health` (glance) | the user's chosen 1–3 figures in order: `♥ 72` live (pulses with the beat when motion is on), `⚡ 64` body battery, `☾ 82` sleep score… A figure older than its freshness limit is drawn dimmed with its age on hover |
| `peek:health` | today in one card: live HR + resting, stress and body battery as small day curves, last night's sleep (score, duration, stages bar), the last activity, "synced 14 min ago" |
| `panel:health` (expanded) | tabs **Today · Sleep · Training · Trends**: day curves; sleep stages; last runs (distance, pace, HR, VO2 max, training effect) with the FIT file openable; 7/28-day trends (resting HR, HRV, VO2 max, sleep) |
| `island-face:health` | while a workout's live HR is fast or a break is due: the face takes the Island (relevance), otherwise silent |
| `desk:health` | a quiet card of the chosen figures |
| `slot:quick.tiles` | "Live heart rate" toggle (starts/stops the BLE listen) |

**Choosing what to see (the user's ask).** The settings are `list` settings with `choices` (MODS.md, an ordered pick):
`mods.health.glance = ["hr", "body_battery"]`, `mods.health.card = [...]`. The metric ids: `hr`, `resting_hr`,
`stress`, `body_battery`, `sleep_score`, `sleep_duration`, `hrv`, `vo2max`, `steps`, `spo2`, `respiration`,
`last_activity`, `training_status`. Settings shows them as reorderable chips, like the bar's modules. The module
menu (right click on the glance) offers "Show… ›" with the same list, so the choice is one click from the widget.

**Break reminders (honest version).** Garmin's stress is not live, so the reminder never claims "your stress is high"
from data that is an hour old. Two signals, said as what they are:
1. **Synced stress**: when the API holds stress samples younger than 20 min, and they are ≥ `break.stress_limit` (default
   60, Garmin's "high" band) for ≥ `break.minutes` (default 30) → "Stress has been high for 30 min. Time for a break?"
2. **Live heart rate at rest**: HR ≥ resting HR + `break.hr_margin` (default 20 bpm) for ≥ `break.minutes` while the
   session is active at the desk (input not idle, no workout, no fullscreen video) → "Your heart rate has been high
   for 30 min at the desk."

The reminder is a notification with **Pause 5 min** (starts the timer mod's preset when it is on: `uses
action:timer.start`, optional), **Snooze 1 h** and **Not today**. It is silent under Do Not Disturb and in a
fullscreen window, and comes at most once per `break.cooldown` (default 90 min). It is off by default (`break.enabled`).

**States:** no key ("Connect your Garmin account": the steps, a link to the key page, a field that stores the key in
the keyring) · key expires in < 7 days (the Settings row warns) · key expired or refused · offline (last values with
their age) · syncing · no data today yet (the watch has not synced) · live HR: off / searching ("Turn on Broadcast
Heart Rate on the watch") / connected (device name) / lost (it reconnects quietly, shows "—") · Bluetooth off or no
adapter (inert with the reason).

**Keyboard + a11y.** The card tabs are reachable with Tab/arrows. Every curve has a text summary ("Stress today:
average 34, high from 14:10 to 14:50"). The live figure is not announced on every beat: once on open and on a
threshold. Colour bands (stress, body battery) always come with a word.

## Architecture (rule 12, K154; native tier like weather)
- **Crate `kurashi-mod-health`**, manifest `mods/health/mod.toml`, **off by default** (new features are first-party
  mods). `provides = ["service:health", "action:health.*", "widget:health", "peek:health", "panel:health",
  "island-face:health", "desk:health", "slot:quick.tiles", "job:live-hr", "job:break-watch"]`.
  `capabilities = ["network", "secrets", "exec:secret-tool", "dbus:system", "dbus:session", "fs:scoped"]`.
  `uses = ["action:timer.start" (optional), "doc:runtime.ui" (fullscreen/DND)]`.
- **Sources behind one trait** (`Source::poll() -> Partial<HealthDoc>`): `garmin_api` (pull, cloud), `ble_hr` (live,
  BlueZ GATT notify on `0x2A37` through zbus; the core's bluetooth service only for the device list), later
  `fit_files` (USB) and other vendors with personal APIs. The document merges them; every figure keeps
  `{value, at, source}`.
- **The key.** It is never a setting. It goes in libsecret (`secret-tool store service kurashi-health account
  garmin`), as the AI mod does (`crates/kurashi-mod-ai/src/key.rs`). That module **moves to a shared place first**
  (K153: the second user), e.g. `kurashi-mod-api::secrets`. The access token lives only in memory and is re-exchanged
  before 24 h. The key's expiry date (from the token response or the user) is kept to warn.
- **Ma.** The API is polled only while a view of the mod is up, the break watch is on or the backfill runs, every `refresh` (default 15
  min, range 5–60), with backoff on errors and 429. BLE notify runs only while a live-HR view shows or the break watch
  needs it; it stops 10 s after the last viewer. Idle = no wakeups.
- **Document `mod.health`** (fixture first, `fixtures/ipc/server/mod.health.json`):
  `{sources: {garmin: {state, synced_at, key_expires}, hr: {state, device}}, live: {hr, rr?, at},
  today: {resting_hr, stress: {avg, max, series}, body_battery: {now, series}, steps, spo2, respiration, at},
  sleep: {score, duration_min, stages: [...], night_of}, hrv: {last_night, status}, vo2max: {value, at},
  activities: [{id, kind, start, distance_m, duration_s, avg_hr, vo2max?}], break: {due, signal, snoozed_until}}`.
- **Actions:** `health.refresh`, `health.connect {key}` (stores it, checks it), `health.disconnect`,
  `health.live {on}`, `health.break.snooze {minutes}`, `health.activity.open {id}` (the FIT file to the user's app).
- **Privacy.** This is health data. The cache lives in the mod's state dir with mode 0600, and no value goes to the
  log. The mod fills no `profile:` point, so profiles and exports never carry health data. Settings › Health has
  "Forget all data" and names the one server the mod talks to.

## Plan (in order; machine time)
0. **Spike (lead, ~30 min, needs the user).** The user makes a Personal API key and turns on Broadcast Heart Rate on
   the Venu 4 (does it advertise over Bluetooth at all?).
   A probe script (scratchpad, not shipped) does the token exchange, fetches one day of daily/sleep/HRV/stress/activities,
   tries the VO2 max path, and records the real JSON and the sync delay. `bluetoothctl` + a GATT read check `0x2A37`
   and whether RR intervals come. The answers go into this brief; the open rows above close.
1. **QML first:** the fixture from the spike's real shapes; glance, peek, card and Settings against `just mock`;
   niri shots light/dark in three looks; the shape is frozen (DECISIONS entry, PROTOCOL fixture).
2. **Card A, the crate:** manifest, the shared secrets module, the `garmin_api` source, the document, actions,
   settings, i18n en/ja, tests against a fake server (as `crates/kurashi-mod-weather/tests/mock_server.rs`; it moves to `kurashi-testkit` when this second user needs it, K153).
3. **Card B, live heart rate:** the `ble_hr` source, the quick tile, the Island face, a fake GATT peripheral for the
   suite (or a recorded stream).
   If the Venu 4 broadcasts only over ANT+, this card is the `ant_hr` source instead (a USB stick).
4. **Card C, the history:** the SQLite store, the backfill job, retention, CSV/JSON export, "Forget all data"; the
   Trends tab reads from it.
5. **Card D, break watch:** the job, notifications with actions, DND/fullscreen/idle gates, the timer link; Tier 1's
   privacy while sharing (with its core row).
6. **Tier 2 cards**, one per integration (morning brief, breaks that fit the day, guided breath, walk, wind-down, day
   marks, launcher), each with its own short section here before it is built.
7. **Tier 3 and later (BACKLOG rows):** your week, patterns, the full last run, ask about my week; FIT files over USB,
   other vendors, a workout mode on the Island.

## Definition of done
- A user with a key and the mod on sees today's figures in the bar within one refresh. A figure older than its
  freshness limit is dimmed with its age.
- Live HR shows within 5 s of the broadcast starting, and "—" with the reason when it stops.
- The chosen figures and their order come from Settings and from the module menu; both write the same key.
- The break reminder fires in a suite with a fake source. It is silent under DND, keeps its cooldown, and says which
  signal fired.
- Ma: 0 wakeups with no view and no break watch (bench); BLE and polling stop with the last viewer.
- No key in config, logs or exports; the cache is 0600; "Forget all data" empties it.
- en/ja copy; keyboard path through the card; niri shots light/dark reviewed against this brief.

## Decisions (the user, 2026-11-26)
1. **Watch: Venu 4.** The spike checks it first (Bluetooth broadcast, the Personal API's metrics for it).
2. **Live HR runs only when switched on** (the quick tile, `health.live {on}`). **Desk hours** are an option:
   `live.hours = "09:00-17:00"` with `live.auto = false` by default. Inside the window the mod listens on its own while
   the session is active (not idle, not locked). The watch's broadcast is still started on the watch, which the mod
   cannot do; the mod's tile says "Start Broadcast Heart Rate on the watch" until it hears it, and gives up after 2 min
   without a beat (Ma).
3. **Break reminders are opt-in** (`break.enabled = false`).
4. **A local history now.** SQLite (`rusqlite`, bundled) in the mod's data dir, mode 0600: one table per series
   (`daily`, `sleep`, `hrv`, `stress_samples`, `body_battery`, `activities`, `live_hr_minutes`), keyed by date and source.
   - **Backfill:** on the first connect, a background job walks back in the API's windows (28 days for stress, 365
     for HRV) at most one request every 10 s, newest first, while the session is active and on mains power. It resumes
     where it stopped and stops at `history.backfill_days` (default 365).
   - **Retention:** `history.keep_days` (default 0 = keep everything).
   - Live HR is kept only as per-minute averages, never as raw beats.
   - "Forget all data" drops the file. An export to CSV and JSON makes the data the user's.
   - **Ma:** the history is written only after a fetch, never on a timer of its own.

## Beyond the basic job: ideas for a really good experience
The shell knows things no watch app knows: the calendar, the timer, the weather, when the PC is in use, what the
screen shows. Combining those with the body's signals is what makes this better than a Garmin glance on the desktop.
Each idea names what it uses; none is core (rule 12): each is the health mod's own, using another mod through
`uses`, optional.

**Tier 1: the polish that makes the basic job feel native (with the first cards).**
- **A first-run flow on the mod's page.** Four steps: create the key (a link plus the three clicks to make, in words);
  paste it (stored in the keyring, checked at once: "Connected: data up to 14:32"); pick the figures with a **live
  preview** of the glance; optional live HR, with the watch-side step and a "Listening…" test that shows the first beat.
- **Every figure says its age** (Shōjiki). "Synced 14 min ago" in the peek. The glance dims a stale figure and its
  tooltip says "from 09:12". "Sync now" is honest: "Fetched. Your watch last synced at 13:05: sync it in the Garmin
  app for newer data."
- **A heartbeat that is the real one.** The live glance's heart pulses at the measured rate (motion profile gates
  it; reduced motion: a still glyph). The Island face's ring fills to the HR zone. Zones come from the user's
  profile (`garmin_get_heart_rate_zones`).
- **Words, not only numbers.** Garmin's own bands with their names ("Rest", "Low", "Medium", "High" stress; Body
  Battery "charged"/"drained"), the HRV status word ("Balanced"), and a short plain sentence on the card: "Slept 7 h
  12 min, deep sleep low. Body Battery recharged to 76."
- **Privacy while sharing the screen.** While a screencast is active, or the screen is locked, health figures show "•••".
  - Default: on for screencasts, off on the lock screen.
  - **Core need:** the shell has no "screen is being shared" signal yet. It is a `runtime.ui` field from the portal's
    ScreenCast sessions, a BACKLOG row and a CONTRACT-CHANGE request.
  - A per-figure "hide on lock screen" option.
- **No medical claims.** Copy says "Garmin estimates" and never diagnoses. A threshold the user sets is theirs.

**Tier 2: the integrations that make it the shell's own (a card each, after the basic job).**
- **Morning brief** (`uses doc:mod.weather, doc:mod.calendar`): at the first unlock of the day, the Island
  offers one card with the sleep score and the sentence, HRV status, Body Battery, today's weather and the first
  event. It comes once and goes with Esc. This is the one moment a dashboard is welcome.
- **Breaks that fit the day** (`uses doc:mod.calendar, action:timer.start`): when a break is due, the reminder names the
  next free gap ("Next free 10 min at 15:20, remind me then?") and waits during a meeting. **Pause 5 min** starts a
  breathing exercise (below) or the timer. Pomodoro breaks carry the HR drop of the break ("HR 88 → 71").
- **A guided breath on the Island** (biofeedback). It runs a box or 4-7-8 pattern for 1–3 min. The Island grows and
  shrinks with the breath (the motion engine's springs), with live HR beside it, and ends with "HR 84 → 72". Without
  live HR it is still a good breathing timer. Under reduced motion it is a counted text cue.
- **Walk suggestion** (`uses doc:mod.weather`): steps low by mid-afternoon, Body Battery fine, dry for the next hour →
  once a day, "Dry until 16:00 and 2,100 steps so far. A 15 min walk?" Off by default.
- **Wind-down** (core night light, `uses action:night.*` if it exists, else a CONTRACT-CHANGE): when the sleep score
  was poor or bedtime (from Garmin's sleep schedule or a setting) is near, it offers to start the warm light earlier and
  says "Bedtime in 30 min". It is a suggestion with one button, never an automatic change.
- **Calendar day marks** (`slot:clock.expanded.daymark`, as weather does): a small sleep-score dot on each past day
  of the clock's month. Trends live where the user already looks at time.
- **Launcher and actions** (rule 12): `> sleep`, `> hrv`, `> last run` answer in the launcher's pane; every view
  has an action (`kurashi act health.show {metric}`), so a key bind can open any of it.

**Tier 3: what only a desktop shell can show (with the history, after Tier 2).**
- **Your week**: a Sunday-evening card (or on demand) with sleep average and its trend, stress by weekday, runs and
  VO2 max, and resting HR. It compares with the week before in words.
- **Patterns, honestly counted.** From the local history and what the shell knows:
  - "On days with more than 4 h of meetings, average stress was 41 vs 29 (n = 9 vs 14)."
  - "On the 5 nights you used the PC after 23:30, sleep score averaged 64; on the others 78."
  - Shown only with enough days (n ≥ 5 each side), always with n, never as cause.
  - Screen-time-at-night needs the session's activity times, kept by the mod itself from `runtime.ui`'s idle state:
    local only, part of the history, forgotten with it.
- **Last run in full.** The FIT file's route is drawn as a line (no map tiles: keyless and private), with HR and pace
  along it, splits and laps, training effect and recovery time.
- **Ask about my week** (`uses action:ai.*`, only with a local provider): "Why was my stress high on Tuesday?" is answered
  from the history by the AI mod's Ollama provider. The health mod refuses to hand data to a cloud provider, and says so.

**Not doing:** auto-changing the theme or DND from stress (surprising, and the shell would act on old data); gamified
streaks and badges (Garmin's app does that; Kanso); writing to Garmin (the Personal API is pull-only).

## Built (session 37)
- **All three tiers on the demo source** (`crates/kurashi-mod-health`, `mods/health`): the user asked for everything
  with mock data while the watch is away. `source = "garmin"` says "pending"; live heart rate is the demo's.
- **History as JSON month files, not SQLite** (K168 §3): ~1 MB a year, daily aggregates for the patterns, no native
  dependency. Same guarantees: 0700/0600, export, forget, retention, a paced backfill.
- **Two documents** (`mod.health`, `mod.health.live`) so a beat never resends the year.
- **A break owed in a meeting comes when it ends** (within half an hour), though the window after it is calmer.
- **Privacy while sharing** needed the core signal: `svc.workspaces.sharing` from niri's casts (K169); on sway and
  Hyprland the mod says it cannot tell (I620).
- **The first-run flow** (K170, I618): the demo's "Use my Garmin…" (and the key button beside Sync now while Garmin is
  the source) opens the connect card above the tabs: two steps in words, "Open the key page" (Garmin makes keys on its
  website only), a hidden field, Connect. The key goes to the keyring and the source switches to Garmin (an undoable
  settings write); the card stays while there is no key or Garmin refused it, and says what Garmin answered. With a key:
  "Connected · checked …", Test, New key, Forget the key. A "Work in progress" chip and a line say the figures are read
  by a best guess until checked; the Mods page and the mod's page carry the same mark (`preview`).
- **`mod.health.source.garmin`** (only while Garmin is the source): `key` (`set`, `missing`, `unknown`), `key_page`,
  `unverified: true`, `test: {at_ms, ok, reason?}`.
- **Still open (I618):** the answers' shapes. `kurashi act health.garmin.sample '{"date":"YYYY-MM-DD"}'` writes each
  part's raw answer to `~/.local/share/kurashi/health/garmin-sample/<date>/`; `garmin/map.rs` is the one file to
  correct against them.
