# Health (mod) — UX brief and plan
Status: draft (lead, session 37) — feasibility researched, not yet agreed; no cards yet. Asked by the user: "sync and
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
- **Ma.** The API is polled only while a view of the mod is up or the break watch is on, every `refresh` (default 15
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
0. **Spike (lead, ~30 min, needs the user).** The user makes a Personal API key and turns on Broadcast Heart Rate.
   A probe script (scratchpad, not shipped) does the token exchange, fetches one day of daily/sleep/HRV/stress/activities,
   tries the VO2 max path, and records the real JSON and the sync delay. `bluetoothctl` + a GATT read check `0x2A37`
   and whether RR intervals come. The answers go into this brief; the open rows above close.
1. **QML first:** the fixture from the spike's real shapes; glance, peek, card and Settings against `just mock`;
   niri shots light/dark in three looks; the shape is frozen (DECISIONS entry, PROTOCOL fixture).
2. **Card A, the crate:** manifest, the shared secrets module, the `garmin_api` source, the document, actions,
   settings, i18n en/ja, tests against a fake server (as `crates/kurashi-mod-weather/tests/mock_server.rs`; it moves to `kurashi-testkit` when this second user needs it, K153).
3. **Card B, live heart rate:** the `ble_hr` source, the quick tile, the Island face, a fake GATT peripheral for the
   suite (or a recorded stream).
4. **Card C, break watch:** the job, notifications with actions, DND/fullscreen/idle gates, the timer link.
5. **Later (BACKLOG rows):** FIT files over USB, trends beyond 28 days (a local history), other vendors, a workout
   mode on the Island, ANT+ (a USB stick).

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

## Open questions for the user
1. Which watch model (broadcast over Bluetooth and the Personal API's metrics differ by model)?
2. Live heart rate needs Broadcast on the watch, which costs battery. Is that acceptable for desk hours, or should live
   HR only run when asked (quick tile)?
3. Break reminders: on by default once the mod is on, or opt-in (the brief says opt-in)?
4. A local history (SQLite in the mod's data dir) for trends beyond what one API call returns: now or later?
