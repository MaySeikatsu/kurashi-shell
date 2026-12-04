# Screen time (mod) — UX brief and plan
Status: planned and built in one card (W104, session 37); "Built" at the end says what differs from the plan. Asked by
the user: "Implement a mod to track display time, app usage and uptime — similar to Screen Time in iOS or Android.
Noctalia shell also has a mature integration I like."

## Job
Know, without asking anything, **how long the screen was in use today and on what**: the total, the apps by time, when
the day started and ended, how often the session was picked up, how this week compares with the last one, and how long
the machine and the session have been up. Optionally be told, gently and once, when an app or the day passes a limit
the user set. Nothing leaves the machine; the record is the user's to read, export and forget.

## How others do it (research 2026-11-28)
| | What it shows | How it counts | Limits | Keeps |
|---|---|---|---|---|
| **iOS / iPadOS Screen Time** | Today and the week: total, daily average, a bar per day (stacked by category), "most used" apps, pickups (first pickup at …), notifications per app, a change against last week ("12 % less than last week"). | Screen on and unlocked, per foreground app. | App limits per app or category (a shield with "One more minute", "Ignore limit for 15 minutes"), Downtime, Always allowed. | About four weeks. |
| **Android Digital Wellbeing** | A donut of today's apps around the total; unlocks and notifications; a day chart per app. | Foreground app while the screen is on. | App timers (the icon greys out at the end of the day's time), Bedtime mode, Focus mode. | Around 10 days in the UI. |
| **macOS Screen Time** | iOS's views per device or all devices; first and last use. | Display awake and the user active (idle excluded). | As iOS. | About four weeks. |
| **GNOME 48 Wellbeing** (Settings › Wellbeing) | Today's screen time and a week of bars with the average; break reminders (eye breaks, movement). | Session active and the user not idle (mutter's idle monitor); kept in `~/.local/share/gnome-shell/session-active-history.json`. | One daily limit: a notification, and optionally a greyscale screen. | Weeks. |
| **KDE Plasma** | No screen time view; KActivities records recent files and apps only. | — | — | — |
| **ActivityWatch** | A timeline, top apps and window titles, categories by rules, an AFK track. | A window watcher (heartbeats of the focused window) and an AFK watcher (no input for 3 min = away, back-dated to the last input). | None. | Everything, locally; export to JSON. |
| **Noctalia** (built in, `src/system/screen_time_service.cpp`, Control Center tab) | A total for Today / 3 days / 14 days, a stacked bar per hour (today) or per day, one colour per app (hashed from the id, offset from the primary hue), the top 12 apps with icon, bar and time; a day opens on a click. A community plugin puts today's total in the bar. | Event-driven from the active toplevel (`zwlr_foreign_toplevel`), a tick on each minute boundary while an app is active; paused while locked or suspended; **idle is not handled**. The shell's own surfaces and portal, polkit and keyring helpers are left out. | None. | 14 days, one JSON file of daily totals, per hour and per app per hour. |

What the user likes in Noctalia, kept: the event-driven count, a colour per app that stays the same everywhere, the hour
chart for a day and the day chart for a range, the app list with icons and bars, a day that opens from the chart. What
it lacks and this mod adds: idle is not screen time; suspend is not screen time; time held awake by a video or music is
said apart; pickups, first and last use; the week against the last; uptime; limits; a history longer than 14 days;
export and forget; privacy while sharing; every surface of the shell, not one tab.

## What is counted, and how honestly (Shōjiki)
- **Screen time** = the session in use: `svc.idle.stage == "active"` and `runtime.lock.locked == false`, and counting
  not paused. Every second of it is credited to exactly one place: the **focused window's app** (`svc.workspaces.windows`,
  the entry with `focused: true`, its `app_id`), or **no window** (an empty workspace, the desktop) — the total is
  always the sum of the apps and "no window".
- **Idle is not screen time.** The idle policy says the user left only after its first timeout (`idle.dim_after`, else
  `lock_after`, else `screen_off_after`, from the `config` document). When the stage leaves `active` on its own, that
  timeout's seconds are taken back from the stretch that just ended (as ActivityWatch back-dates AFK to the last input),
  never more than the stretch.
- **Suspend is not screen time.** A stretch is credited with the smaller of its wall-clock and its monotonic length:
  the monotonic clock stops while the machine sleeps, so a lid closed without a lock counts nothing for the night.
- **Kept awake.** While something holds idle back (`svc.idle.inhibitors`: a video, music with
  `idle.inhibit_while_media`, a call, caffeine) no one may be there and the policy cannot tell. That time still counts —
  the screen was on, and watching a video is screen time — but it is also summed apart (`awake_ms`) and the views say
  "of which 40 min kept awake".
- **Idle watch off** (`idle.enabled = false`, or the compositor has no idle notifications): the mod cannot tell use from
  absence. It keeps counting and says so once, on the panel (`notes: ["idle_off"]`).
- **Multi-output:** focus is one window, so screen time is the session's, never per output; two screens are not twice
  the time.
- **Pickups** = the session taken up again after at least a minute away (idle or locked); **unlocks** are counted apart.
  **First use** and **last use** are the first and last counted second of the local day; **longest stretch** is the
  longest run of use without a minute away.
- **Midnight and the hour:** a stretch is split at local hour and day boundaries, so the hour chart and the days are
  exact; no timer is needed to count.
- **Uptime:** the machine's since boot (`/proc/stat` `btime`) and the session's (since `kurashid` started, from
  `/proc/self`), drawn as a running time; neither is a count of use.
- **Private apps** (`private` setting): their time counts in the total under "Private apps", their names are never
  written. **Pause** (`screentime.pause`): nothing is counted until resumed; the views say it is paused.
- **Not counted:** the lock screen and the greeter; time before the mod was switched on; another seat or user.

## Surfaces
| Variant | What it is |
|---|---|
| `widget:screentime` (glance) | An hourglass and today's total (`3h 12m`); with a daily limit, a thin ring of the share used (the warm colour past it); paused: the icon struck through; hidden while sharing: the icon alone. `glance = app` shows the focused app's time today instead. Vertical: the icon over `3h`. Click → the panel. |
| `peek:screentime` | Today's total, the change against the daily average of the last 7 days, the top five apps (icon, name, bar, time), pickups and first use, the uptime line. |
| `panel:screentime` (Stage card, sidebar section) | Header: today's total large, the average line, state ("Counting · Firefox", "Paused", "Idle"), Pause and Privacy buttons. Tabs **Day · Week**. Day: the 24 hour bars, the app list (icon, name, bar in the app's colour, time; a limit's chip), the figures row (pickups, unlocks, first and last use, longest stretch, kept awake), ‹ › to step through the days kept. Week: seven bars stacked by the top four apps (one per data colour) with the average as a line, the total, the average, the change against the week before, the week's app list, ‹ › to step back. A bar opens its day. `focusTarget`: the tab row. |
| `desk:screentime` | Today's total, the seven days as small bars, the top three apps. Nothing counted yet: no room taken. |
| `slot:clock.expanded.daymark` | Off by default (`daymarks`): a short bar under each day of the clock's month, as long as its screen time against 8 h. |
| `command` | `> screen time` (the panel), `> uptime` (the panel), `> pause screen time`. |
| `launcher:screentime` | No prefix; rows after the apps for "screen", "usage", "uptime", and an app's name: "Firefox — 1 h 4 min today". |
| `menu` (module) | Pause / resume, Hide while sharing (privacy), Export, Settings. |
| island face, quick tile | Skipped: a limit's reminder is a notification with its buttons, a count has no live activity, and pausing is not a quick setting anyone flips daily. |

## States
- **Loading:** the first document is built from the history at enable; there is no loading moment beyond the frame.
- **Empty:** nothing counted today: "Nothing counted yet today", the week still shows; the desk card takes no room.
- **Paused / idle / locked / counting:** `state`, said in words in the header and the glance's accessible name.
- **Hidden** (`hidden: "sharing" | "manual"`): the app names and the lists leave every view (the total stays), the
  views say why; the launcher's rows go.
- **Error:** the history cannot be written (`history.error`: the reason key) — counting goes on in memory, the panel
  says the record is not being kept.
- **Unavailable:** `svc.workspaces` unanswered: the total counts, per-app time says "Apps unknown" (`notes:
  ["apps_unknown"]`).

## Limits and reminders (opt-in, gentle, Ma)
- `daily_limit` (minutes, 0 = none) and `limits` (records: `app`, `minutes`). No limit is set by default.
- When the focused app's time today reaches its limit, or the day's total reaches the daily limit, one notification
  says so ("Firefox: 1 h today, your limit") with **15 more minutes** and **OK**. "15 more minutes" asks again once
  after 15 minutes of that app; "OK" is the end of it for the day. Nothing is blocked, greyed or closed: the shell
  informs, the user decides.
- The reminder's moment is computed (now + what is left of the limit) and slept until; no tick. It never fires while
  paused, idle or locked, and do-not-disturb applies as for every notification.

## History (private, the health mod's store, K153)
- One JSON file per month under `$XDG_DATA_HOME/kurashi/screentime/history/`, the folder 0700, the files 0600 —
  `kurashi_mod_kit::history::Months`, the store the health mod now uses too.
- A day: `total_ms`, `bare_ms`, `awake_ms`, `private_ms`, `apps {app_id: ms}`, `hours [24 × ms]`, `pickups`,
  `unlocks`, `first_ms`, `last_ms`, `longest_ms`.
- Written when a stretch ends (idle, lock, pause), at a day's change, at most every 5 minutes while counting, and at
  disable — never on a timer of its own while nothing is counted.
- Retention: `keep_days` (default 365, 0 = everything). **Export** (`screentime.export {format: csv|json}`) to the
  Downloads folder; **Forget** (`screentime.forget {app?}`): all of it, or one app's time (removed, and the day's
  totals lowered with it).

## Privacy while sharing (K169)
`hide_when_sharing` (default on): while `svc.workspaces.sharing` is true the app names leave the views and the launcher;
`screentime.privacy {on?}` hides them by hand. Where the compositor cannot say (sway, Hyprland), the setting's help says
so and the manual switch stands.

## Keyboard, a11y, look
Every control in Tab order with the FocusRing; the tab row takes Left/Right; ‹ › take `[` and `]` too; a bar of the
charts is a focusable item named "Tuesday, 3 h 4 min". Durations are words for a screen reader ("3 hours 12 minutes").
The app colours are `Theme.dataColor(i)` by the app's rank in the week (the same app, the same colour on every surface
of one view); light and dark from the tokens; ja copy for every string. Motion: none of its own.

## Budget (Ma)
- Daemon: the job wakes on a change of idle stage, lock, the focused app (not every `svc.workspaces` churn), sharing,
  settings, a reminder's moment, and a 5-minute flush while counting. Nothing while idle or locked: 0 wakeups.
- The document is republished on each change and on each minute boundary only while it has a subscriber and counting
  goes on (a glance in the bar is a subscriber: one wakeup a minute while the user works).
- Views: no timer except the uptime line's minute while it shows.

## Design questions, with the answers built on
1. **Does a fullscreen video without input count?** Yes — it is screen time — but summed apart as "kept awake" and
   said. (Alternative: not counting it would undercount films and calls.)
2. **Idle threshold:** the shell's own idle timeout, back-dated. No second threshold of the mod's own.
3. **Week start:** Monday (ISO weeks, as the clock's peek shows). A setting later if asked (backlog).
4. **Retention:** 365 days by default, a year of weeks for the trend; a day is ~1 KB.
5. **App names in the daemon:** the views name apps through the shell's desktop-entry chain (the window list's
   `AppIcon`); the daemon's own words (reminders, launcher rows) use the app id's last part, capitalised (backlog: a
   shared app-name lookup).
6. **Categories** (iOS's "Social", "Productivity"): not now; desktop entries' `Categories` could give them (backlog).
7. **Preview:** `preview = true` until the user has used it for a few days.

## Definition of done
- Counting: focus A, B, A in a sandbox and the document's apps follow to the second; a lock and an idle stretch count
  nothing; the idle timeout is taken back; a suspend counts nothing (paused-clock tests).
- Hours and days split exactly at the boundaries (tests); the history survives a restart; retention, export and forget
  work; files 0600 in a 0700 folder.
- Limits: the notification at the computed moment, "15 more minutes" once more, "OK" ends the day's reminder; none
  while paused or idle.
- Every surface above drawn from the fixture's shape; hidden while sharing; empty and paused states drawn.
- Ma: no wakeup while idle or locked (test: the job's sleep is unbounded then).
- en/ja copy; keyboard path through the panel; niri shots, dark and light, reviewed against this brief.

## Proposed decision (the lead assigns its K-id)
Screen time is a first-party native mod `screentime` (off by default, `preview`), counting use event-driven from the
shell's own documents (`svc.idle`, `runtime.lock`, `svc.workspaces`, `config`), never by polling or a compositor
protocol of its own. Use = active and unlocked; idle is back-dated by the idle policy's own timeout; suspend is excluded
by the monotonic clock; time held awake is counted and said apart. A private monthly JSON history shared with the health
mod through `kurashi_mod_kit::history`. Evidence: Noctalia's service (no idle handling, 14 days), ActivityWatch's AFK
back-dating, GNOME 48's "active and not idle".

## Built (session 37, W104)
As planned, with these differences and details:
- **Checkpoints and the idle take-back.** While a view watches, the document's service credits the running stretch on
  each minute boundary (so the glance moves); the idle policy's back-dating then may reach before the last checkpoint,
  so the counter takes that part back out of the history (`Credit { back: true }`, `Day::take`, hour by hour from the
  end). Without a watcher nothing is checkpointed and the stretch is credited once, when it ends.
- **The week is stacked by its top four apps**, not five: the theme has four data colours, and an app keeps its colour
  on every surface by its rank in the week (`week.top`); the hours are drawn in the accent.
- **A running stretch reaches a document on the minute** (or at once on any change of focus, idle, lock or pause): a
  subscriber that arrives between two minutes sees the count of the last minute boundary. The views count in minutes.
- **Panel:** the app list is one keyboard stop (Up/Down, Return opens the app's limits: None, 30m, 1h, 2h —
  `screentime.limit`); a week's bar opens its day; `[` and `]` step through days or weeks; Forget all asks twice.
- **Names:** the views name an app by its desktop entry (Quickshell `DesktopEntries`, the window list's `AppIcon`); the
  daemon's words (reminders, launcher) by the app id's last part, skipping a generic one (`org.telegram.desktop` →
  Telegram).
- **Uptime** reads `/proc/stat` `btime` and `/proc/self/stat` once at enable (`fs:read`); the views draw the running
  time with a minute timer while they show.
- **Island face and quick tile** are skipped (`[skips]`), as the brief decided.
- Shots: `mods/screentime/shots/niri/{dark,light}-{bar,peek,day,week,past-day,desk}.png` (nested niri,
  `mods/screentime/test/shots-niri.sh`, two weeks seeded); suite `mods/screentime/test/test-screentime.sh`.
