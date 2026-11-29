# Weather (mod) — UX brief
Status: agreed (lead, session 5) — implementation card W12-weather (revised from this brief); W103 adds rain soon and storms ahead on the frame's edge (`time-and-weather.md`)

## Job
Know what the sky does *today and in the next hours* without opening anything, and see it where it matters: next to
the time and date, before leaving (rain soon?), on the lock screen. Weather is a **Time & day** family member
(COMPOSITION §2), not a standalone toy: its best surface is the clock's expanded view.

## References (research 2026-10-09, cited)
- **GNOME date menu**: one place, up to 5 upcoming entries (icon + temp), named states instead of blanks —
  "Select Weather Location…", "Loading…", "Go Online for Weather Information", "Weather Information Unavailable"
  (gitlab.gnome.org/GNOME/gnome-shell `js/ui/dateMenu.js`).
- **Windows 11 widgets**: glance card (temp, condition, UV, the day); hourly/10-day only in the app — glance vs detail.
- **Android At a Glance**: high/low + condition, also on the lock screen; a 2025 bug showed yesterday as today
  (droid-life 2025-04-02) → check the first daily date against the place's local date.
- **macOS Weather**: UV with protection hours, next-hour rain, per-place alerts; menu bar uses the first city, widgets
  their own → they can disagree (pitfall: one source of truth per place).
- **KDE Advanced Weather Widget**: 11 providers with failover, GeoClue2 or search, regional alerts, radar
  (github.com/pnedyalkov91/advanced-weather-widget).
- **Quickshell shells**: DankMaterialShell uses Open-Meteo with a refcount-gated timer (good) but no age/stale flag
  and an IP-geolocation fallback over plain HTTP (bad); Caelestia free-text place + "Auto" units hide the real value;
  end-4 pipes an unescaped city into `curl wttr.in` in a shell; Noctalia: Open-Meteo, current + 6 days.
- **Open-Meteo** (open-meteo.com/en/docs): keyless, `current` 15-minutely, hourly `apparent_temperature`,
  `precipitation_probability`, `weather_code`, `is_day`, `uv_index`, `wind_gusts_10m`, `minutely_15` precipitation
  (nowcast), daily sunrise/sunset; `timezone=auto`; geocoding API with `language=ja`; air-quality API (CAMS); no
  alerts; free tier non-commercial (< 10k calls/day), CC BY 4.0 credit required.
- **Japan alerts**: JMA per-prefecture warning JSON (`/bosai/warning/data/warning/{code}.json`), keyless — a later
  alert source for ja users (schema to verify).

## Beyond the basic job — what weather can become here
1. **Rain-soon as an Island relevance signal**: from `minutely_15` precipitation, the mod raises a transient face
   "☂ Rain in 15 min" (once per rain onset, TTL, never repeated while it rains). This is the single most useful
   thing a desktop weather module can do, and the Island arbiter exists exactly for it.
2. **Clock view integration** (`clock.expanded.aside` slot): today's icon, temperature, H/L, rain %; the month grid
   gets tiny per-day icons for the forecast range; the selected day shows sunrise/sunset/UV. One cache, subscribed
   only while that view is open.
3. **Places shared with world clocks**: one list of places (name, lat/lon, timezone) feeds both world clocks and
   weather; the clock footer shows "Tokyo 21:04 ☀ 18°" — two modules meeting in one row.
4. **Lock screen** (`lock.aside`): icon + temp + next-hours line, read from the cache (no fetch while locked unless
   already subscribed).
5. **Peek** (hover on the bar widget): place, feels-like, H/L, "rain from 15:00", data age.
6. **Day/night and polar**: `is_day` drives day/night glyphs; polar day/night handled without sunrise/sunset.
7. **Later**: air quality (one standard per region), pollen (Europe only), JMA warnings (ja), radar link,
   weather-tinted decor (decor packs, opt-in, never in core).

## Design
- **Bar widget** (`widget:weather`): `{glyph} 21°` (template configurable: `{glyph} {temp} ({feels})`). Stale → dimmed +
  "stale" in the peek (never colour only). No data → "—". No place → "Set place" (click opens the mod's Settings page).
  Click → panel; middle click → refresh (60 s cooldown); scroll → next saved place (named in a peek).
- **Panel** (`panel:weather`, Stage card ~400 px): header (place · age · refresh · settings) → hero (glyph, temp,
  feels, H/L) → chips with data only (rain next 3 h, wind+gusts, humidity, UV "6 · high") → hourly strip 12–24 h
  (temp line + rain bars, horizontal scroll by wheel/keys) → 7-day list with min–max bars on one shared scale →
  sun row (sunrise/sunset or polar note) → footer credit "Weather data by Open-Meteo.com" (CC BY 4.0) + age.
- **Clock aside** (slot): 140 × 120 px: glyph, temp, H/L, rain %; click opens the panel.
- **Settings page** (generated + one custom control): place search (debounced; results show name, admin area,
  country; picking one previews "Tokyo, JP · 35.68, 139.69 · Asia/Tokyo" before saving), saved places (pick list;
  first = default), units (from locale / metric / imperial, with provenance "from locale"), refresh (10–180 min,
  default 30), "rain-soon alerts" (on/off), "use device location" (opt-in via GeoClue2; never silent IP lookup).
- **Daemon** maps WMO codes to a condition enum + `is_day`; computes the age tier; converts units; the frontend
  only maps enum → glyph and formats.

## States
no place (call to action) · searching (0 / many / failed results) · loading first data · fresh · aging (> 1×
refresh: age shown) · stale (> 2× refresh: dimmed, reason) · very stale (> 6 h: temperatures hidden, only "last known
… at 09:10") · offline / 429 / 5xx (keep last data, reason, next try, backoff) · polar day/night · units imperial ·
ja copy (体感, 降水確率, 紫外線; 24 h time; ℃) · several outputs (widget per bar shares one subscription).

## Fit and constraints
Ma: fetch only while something subscribes (bar widget visible, panel/aside open, lock aside shown) **or** rain-soon
alerts are on (then one light `minutely_15` call per refresh — the user opted into a background job; shown as
"Running now: yes (rain alerts)" on the mod page). Shōjiki: every value carries its age; nothing stale looks fresh.
Privacy: no IP geolocation; place names are URL-encoded in the daemon, never passed to a shell. Budget: the bar
widget is one Text + one glyph per output.

## Contract notes
`mod.weather`: `{available, reason?, place?:{name, admin?, country?, lat, lon, tz}, now?:{temp, feels, code, is_day,
wind, gust?, humidity?, uv?}, hours?:[{t, temp, code, is_day, pop}], days?:[{date, min, max, code, pop, sunrise?,
sunset?, uv_max?}], rain_soon?:{from, intensity}, updated_at, age_s, tier: "fresh"|"aging"|"stale"|"very_stale"}`
(replaces the card's `stale` bool). Places list key `mods.weather.places` shared with world clocks later (a core
`places` service may take it over — BACKLOG).

## Definition of done
- [ ] bar widget: fresh / aging / stale / very stale / no place / offline screenshots
- [ ] panel: all sections with mock data; empty chips hidden; credit + age visible
- [ ] clock aside slot filled when the mod is on, absent (no gap) when off
- [ ] rain-soon face appears once for a mocked onset, never while it already rains
- [ ] place search with ja results; preview before save
- [ ] no fetch with no subscriber and rain alerts off (test with paused clock)
- [ ] ja copy reviewed; a11y names carry values; no colour-only state

## Later
AQI + pollen · JMA warnings · radar link · per-place widgets · weather-tinted decor pack (BACKLOG rows).

## The card redesigned (W110, session 38)
The user, on 0.7.0: "What did you do to the weather and calendar? It looks even worse than before." The card had four
outlined pills crowding under the hero, an hourly strip of three rows that said one thing (a flat line, a percent row,
then a "Rain" row of empty boxes) and was cut at the right edge, a seven-day list whose icon collided with "Today", one
weight for everything, and footer lines that were noise. Looked at again: **iOS Weather** (the hourly strip as one row —
time, icon, temperature, the chance of rain under the icon only from 10 %; ten days with range bars on one scale, a dot
for now on today's), **macOS Notification Center** (one hero, the rest small), **GNOME Weather** (hours as a scrolling
row, the day list), **KDE's weather widget** (details as a grid of quiet values), **Windows 11 widgets** (glance vs
detail), **Caelestia / end-4 / DMS / Noctalia** (an icon font, a hero temperature, compact forecast rows).

**Hierarchy.** One loud thing: the sky's icon (Material Symbols, the theme's secondary) and the temperature at twice
the display size. Beside it the condition, feels-like, today's high and low. Everything else is quiet.

**Layout.** The bar's card is 660 px wide while there is a forecast (420 for the states and the places): two columns —
hero, the alert line and the facts on the left, the seven days on the right — and the hours under both across the card,
so the whole forecast fits the card's height at 1080p without scrolling. Narrow (a sidebar, < 560 px) the blocks stack:
now, the hours, the days, the facts.

- **Alert line** (only when it matters): rain within the hour ("Rain in 15 min · light", the umbrella, the rain colour)
  or a thunderstorm in the next hours ("Thunderstorm from 16:00", the warning colour). Fair weather: nothing.
- **Hours** (`Hours.qml`): one readable row per hour — the time (the day's first hour after midnight names its weekday,
  with a hairline), the icon (in the rain colour when rain is likely), the temperature, and the chance of rain in the
  rain colour where it is ≥ 10 % — so no legend row is needed. Whole columns only (the width is fitted), it scrolls by
  wheel, keys and drag and rests on whole columns; a hairline under it shows which of the 24 hours are in view (no fade:
  a faded hour is a cut one). The desk card shows the columns that fit, fixed.
- **Days** (`Days.qml`): name (measured: "Today", 今日), icon, the chance of rain where worth a word, the low, the range
  bar on the week's one scale (cool to warm along it), the high; a dot on today's bar where the temperature is now.
- **Facts** (`Fact.qml`, the health mod's figure tiles are the family's model): wind (gusts under it), humidity (a
  meter), UV (a meter against 11 and its level), the sun (rise – set, or the polar note). No boxes.
- **Header**: the place; the age only when it matters (aging, stale, a failed fetch: "Offline · Next try in 1 min" in
  the error ink); refresh, places, Settings (the shell's SettingsLink).
- **Credit**: one line, "Weather data by Open-Meteo.com (CC BY 4.0)". "Auto-refresh every 30 min" is gone (Settings).

**States.** No place: the place icon, "Set a place", the hint and "Search for a place" (the narrow card). Loading: the
look's loading line. Offline / rate limited / server, with data: the values kept, the failure under the header; without
data: the cloud-off icon and the reason with the next try. Stale: everything dimmed, "Stale · Updated 2 h ago". Very
stale: values gone, "Last known at 09:10". ja: the day names and units from the locale; nothing is fixed-width text.

**One visual language** (Weather.js `icon`): the bar widget draws the icon where the template says `{glyph}` (the
template's other text stays text), the clock's aside, the desk card, the day marks, the rain face and the card draw the
same icon for the same sky; temperatures are `21°` everywhere (the unit once, in the accessible names).

**The module recolours** (time-and-weather.md): rain within the hour or a storm ahead tints the bar widget's ground
(rain colour, warning colour) and swaps its icon for the umbrella or the storm; the peek says it in words.

**Clock aside** (W110): compact beside the clock card's two-line date — icon, temperature, "↑23° ↓14°", the chance of
rain (rain colour) or the state; the age only when stale. It never wraps.

**Day marks** (MODS.md "Day marks"): the forecast's icons in the clock's month are **off by default**
(`mods.weather.daymarks`); the legend calls them "Forecast".

**Keyboard and a11y.** Tab reaches refresh, places, Settings, the hours (Left/Right one hour); every hour and day has an
accessible name with its values ("14:00, 21°, Partly cloudy, 30% chance of rain"); the alert is an alert message; colour
is never the only sign (the words say rain and storm). **Motion**: none of its own. **Budget**: the card is subscribed
only while open; no timer but the refresh wait's countdown.

### Definition of done (W110)
- [x] Hero, alert, hours, days, facts, credit; two columns in the bar's card without scrolling at 1080p; stacked narrow.
- [x] The hours readable without a legend row, never cut; the day list's columns measured (no collision in en or ja).
- [x] States: no place, loading, offline with and without data, stale and very stale (the suite's tiers), ja.
- [x] One icon language across the bar, card, aside, desk card, day marks, rain face; the widget recolours for rain
      and storms; the peek names a storm.
- [x] Looked at on nested niri: sekai and material, light and dark, en and ja (shots in the W110 report).
