.pragma library

// The health views' helpers (W100, docs/ux/health.md): formatting only. Every figure, band, note and pattern comes from
// the daemon (`mod.health`, `mod.health.live`); this file turns them into words and numbers, and nothing here decides
// what is true (rule 1, Shōjiki).

// "{name}" placeholders from an object; numbers are said as numbers (an integer without ".0").
function fill(text, args) {
    var out = String(text)
    for (var k in (args || {})) out = out.split("{" + k + "}").join(num(args[k]))
    return out
}

function num(v) {
    if (typeof v !== "number") return v === null || v === undefined ? "" : String(v)
    return Math.round(v) === v ? String(v) : String(Math.round(v * 10) / 10)
}

// A count with the locale's grouping ("4,599"; "4.599" in German).
function group(v, locale) {
    if (typeof v !== "number") return ""
    return Number(Math.round(v)).toLocaleString(locale, "f", 0)
}

function pad2(n) { return (n < 10 ? "0" : "") + n }

// Local "HH:MM" of an epoch ms, and of minutes after midnight.
function hhmm(ms) {
    var d = new Date(ms)
    return pad2(d.getHours()) + ":" + pad2(d.getMinutes())
}
function minHm(min) {
    var m = Math.max(0, Math.round(min))
    return pad2(Math.floor(m / 60) % 24) + ":" + pad2(m % 60)
}
// Minutes after local midnight, now.
function minuteOfDay(ms) {
    var d = new Date(ms)
    return d.getHours() * 60 + d.getMinutes() + d.getSeconds() / 60
}

// "7 h 59 min" / "45 min".
function dur(min, tr) {
    var m = Math.max(0, Math.round(min))
    if (m < 60) return fill(tr("mod-health.ui.dur.m"), { m: m })
    return fill(tr("mod-health.ui.dur.hm"), { h: Math.floor(m / 60), m: m % 60 })
}
// A duration in seconds as "41:39" or "1:14:59".
function clock(s) {
    var t = Math.max(0, Math.round(s)), h = Math.floor(t / 3600), m = Math.floor(t / 60) % 60, x = t % 60
    return (h > 0 ? h + ":" + pad2(m) : String(m)) + ":" + pad2(x)
}
// A pace in seconds per km as "5:39".
function pace(s) { return clock(s) }

// The age of a figure in words: "just now", "14 min ago", "3 h ago", "yesterday 21:40", or the date.
function ago(ms, now, tr) {
    if (!ms) return ""
    var min = Math.floor((now - ms) / 60000)
    if (min < 1) return tr("mod-health.ui.age.now")
    if (min < 60) return fill(tr("mod-health.ui.age.min"), { n: min })
    if (min < 12 * 60) return fill(tr("mod-health.ui.age.h"), { n: Math.floor(min / 60) })
    var d = new Date(ms), t = new Date(now)
    var y = new Date(t.getFullYear(), t.getMonth(), t.getDate() - 1)
    if (d.getFullYear() === y.getFullYear() && d.getMonth() === y.getMonth() && d.getDate() === y.getDate())
        return fill(tr("mod-health.ui.age.yesterday"), { time: hhmm(ms) })
    if (d.getFullYear() === t.getFullYear() && d.getMonth() === t.getMonth() && d.getDate() === t.getDate())
        return fill(tr("mod-health.ui.age.today"), { time: hhmm(ms) })
    return dateShort(ms, tr)
}

// "21 Nov" / "11月21日" (the month names are keys).
function dateShort(ms, tr) {
    var d = new Date(ms)
    return fill(tr("mod-health.ui.date"), { d: d.getDate(), month: tr("mod-health.ui.month." + (d.getMonth() + 1)) })
}
function dateOf(iso, tr) {
    var p = String(iso || "").split("-")
    if (p.length !== 3) return ""
    var args = { d: Number(p[2]), month: tr("mod-health.ui.month." + Number(p[1])), year: Number(p[0]) }
    // A date of another year says its year ("since 26 Nov 2025"), this year's does not.
    var key = Number(p[0]) === new Date().getFullYear() ? "mod-health.ui.date" : "mod-health.ui.date.year"
    return fill(tr(key), args)
}
// Monday = 0 (the daemon's weekday index).
function weekdayOf(iso) {
    var p = String(iso || "").split("-")
    if (p.length !== 3) return 0
    return (new Date(Number(p[0]), Number(p[1]) - 1, Number(p[2])).getDay() + 6) % 7
}

// ---- The figures (`metrics.<id>` of mod.health; the ids of `metrics_all`).

// The symbol of each figure (Material Symbols names, with a plain glyph for a look without the icon font).
var GLYPHS = {
    hr: ["favorite", "♥"], resting_hr: ["ecg_heart", "♥"], body_battery: ["battery_charging_full", "⚡"],
    stress: ["psychology", "≈"], sleep_score: ["bedtime", "☾"], sleep_duration: ["bedtime", "☾"],
    hrv: ["monitor_heart", "∿"], steps: ["footprint", "·"], vo2max: ["sprint", "↗"], spo2: ["water_drop", "○"],
    respiration: ["air", "~"], training_status: ["exercise", "↗"], last_activity: ["directions_run", "→"]
}
function icon(id) { return (GLYPHS[id] || ["monitor_heart", "·"])[0] }
function glyph(id) { return (GLYPHS[id] || ["monitor_heart", "·"])[1] }

// The figure's own name, short (the bar's chip and the tiles); the daemon's setting labels are the long ones.
function label(id, tr) { return tr("mod-health.metric." + id) }

// The value as text, without its unit ("82", "7:59", "4,599", "51.5", "Productive").
function value(id, m, tr, locale) {
    if (!m || m.v === undefined || m.v === null) return "—"
    var v = m.v
    if (id === "sleep_duration") return Math.floor(v / 60) + ":" + pad2(v % 60)
    if (id === "steps") return group(v, locale)
    if (id === "vo2max" || id === "respiration") return Number(v).toFixed(1)
    if (id === "training_status") return tr("mod-health.ui.training." + v)
    if (id === "last_activity") return tr("mod-health.ui.kind." + v)
    return num(v)
}

// The unit key of a figure ("" for none).
var UNITS = { hr: "bpm", resting_hr: "bpm", hrv: "ms", spo2: "pct", respiration: "brpm", sleep_duration: "h", vo2max: "vo2" }
function unit(id, tr) { return UNITS[id] ? tr("mod-health.ui.unit." + UNITS[id]) : "" }

// The word that goes with a figure: its band, HRV status, the steps against the goal, the last activity's distance.
function word(id, m, tr) {
    if (!m) return ""
    if (id === "stress" && m.band) return tr("mod-health.band.stress." + m.band)
    if (id === "body_battery" && m.band) return tr("mod-health.band.battery." + m.band)
    if (id === "sleep_score" && m.band) return tr("mod-health.band.sleep." + m.band)
    if (id === "hrv" && m.status) return tr("mod-health.hrv." + m.status)
    if (id === "hr" && m.zone !== undefined) return zoneText(m.zone, tr)
    if (id === "steps" && m.goal) return fill(tr("mod-health.ui.of_goal"), { pct: Math.round(100 * m.v / m.goal) })
    if (id === "last_activity" && m.distance_m) return fill(tr("mod-health.ui.km"), { km: (m.distance_m / 1000).toFixed(1) })
    return ""
}

// How full the figure's meter is, 0..1, or -1 for a figure without a scale.
function share(id, m) {
    if (!m || typeof m.v !== "number") return -1
    if (id === "body_battery" || id === "stress" || id === "sleep_score") return Math.max(0, Math.min(1, m.v / 100))
    if (id === "steps" && m.goal) return Math.max(0, Math.min(1, m.v / m.goal))
    if (id === "hr" && m.zone !== undefined) return Math.max(0.08, m.zone / 5)
    if (id === "sleep_duration") return Math.max(0, Math.min(1, m.v / 540))
    return -1
}

// The data colour (1..4: cool, green, warm, accent; tokens `color.data.*`) a figure is drawn in.
var HUES = { hr: 4, resting_hr: 4, body_battery: 2, stress: 3, sleep_score: 1, sleep_duration: 1, hrv: 1, steps: 2,
    vo2max: 2, spo2: 1, respiration: 1, training_status: 2, last_activity: 2 }
function hue(id) { return HUES[id] || 1 }

// The accessible sentence of a figure: "Body Battery 49, Low, from 14:45" (the age when it is stale).
function spoken(id, m, tr, locale, now) {
    if (!m) return fill(tr("mod-health.ui.a11y.none"), { name: label(id, tr) })
    var u = unit(id, tr), w = word(id, m, tr)
    var s = label(id, tr) + " " + value(id, m, tr, locale) + (u ? " " + u : "") + (w ? ", " + w : "")
    if (m.stale) s += ", " + fill(tr("mod-health.ui.a11y.stale"), { age: ago(m.at_ms, now, tr) })
    if (m.live) s += ", " + tr("mod-health.ui.live")
    return s
}

// The micro chart of a figure: today's series for the quarter-hour figures, the 28 days for the daily ones.
// {values, xMax} (xMax 1440 for today's [minute, value] pairs), or null.
function seriesOf(id, d) {
    var t = d.today || {}, tr = d.trends || {}
    if (id === "hr" && t.hr) return { values: t.hr, xMax: 1440 }
    if (id === "stress" && t.stress) return { values: t.stress, xMax: 1440 }
    if (id === "body_battery" && t.body_battery) return { values: t.body_battery, xMax: 1440 }
    if (id === "steps" && t.steps) return { values: t.steps, xMax: 1440 }
    var key = { sleep_score: "sleep_score", sleep_duration: "sleep_hours", resting_hr: "resting_hr", hrv: "hrv", vo2max: "vo2max" }[id]
    if (key && tr[key]) return { values: tr[key], xMax: 0 }
    return null
}

// ---- Notes and patterns: `{k, a}` with the key to translate and the values to fill; some values are words.
function note(n, tr) {
    if (!n || !n.k) return ""
    var a = {}
    for (var k in (n.a || {})) a[k] = n.a[k]
    if (a.band !== undefined) {
        var kind = n.k.indexOf("battery") >= 0 ? "battery" : n.k.indexOf("stress") >= 0 ? "stress" : "sleep"
        a.band = tr("mod-health.band." + kind + "." + a.band)
    }
    if (a.weekday !== undefined) a.weekday = tr("mod-health.ui.weekday." + a.weekday)
    if (a.what !== undefined) a.what = tr("mod-health.ui.what." + a.what)
    if (a.hours !== undefined && typeof a.hours === "number") a.hours = num(a.hours)
    if (a.steps !== undefined && typeof a.steps === "number") a.steps = group(a.steps)
    return fill(tr(n.k), a)
}

// ---- Series.

// min and max of the numbers in a list (nulls skipped); [0, 1] for none.
function range(list) {
    var lo = Infinity, hi = -Infinity
    for (var i = 0; i < (list || []).length; i++) {
        var v = list[i]
        if (v === null || v === undefined) continue
        if (Array.isArray(v)) v = v[1]
        if (v < lo) lo = v
        if (v > hi) hi = v
    }
    return lo === Infinity ? [0, 1] : [lo, hi]
}
// The last number of a list, or null.
function last(list) {
    for (var i = (list || []).length - 1; i >= 0; i--) if (list[i] !== null && list[i] !== undefined) return list[i]
    return null
}

// A stage's lane in the hypnogram (top to bottom: awake, REM, light, deep) and its data colour.
var LANES = { awake: 0, rem: 1, light: 2, deep: 3 }
function lane(kind) { return LANES[kind] === undefined ? 2 : LANES[kind] }

// What the Island's face speaks for, in the daemon's order of relevance (`jobs.rs` `update_face`): the breath, a break
// due, the morning brief, a walk, the wind-down, else live heart rate.
function faceMode(lv) {
    if (!lv) return "live"
    if (lv.breath && lv.breath.active) return "breath"
    if (lv.brk && lv.brk.due) return "break"
    if (lv.brief && lv.brief.due) return "brief"
    if (lv.walk && lv.walk.due) return "walk"
    if (lv.winddown && lv.winddown.due) return "winddown"
    return "live"
}

// The breath's phase at `t` ms after it started: {i: 0 in, 1 hold, 2 out, 3 hold; left: s; round: 1..; done}.
function breathAt(phases, rounds, t) {
    var cycle = 0
    for (var i = 0; i < 4; i++) cycle += phases[i] || 0
    if (cycle <= 0) return { i: 0, left: 0, round: 1, done: true, into: 0, len: 0 }
    var s = Math.max(0, t / 1000)
    var round = Math.floor(s / cycle)
    if (round >= rounds) return { i: 3, left: 0, round: rounds, done: true, into: 0, len: 0 }
    var x = s - round * cycle
    for (var j = 0; j < 4; j++) {
        var p = phases[j] || 0
        if (p > 0 && x < p) return { i: j, left: Math.ceil(p - x), round: round + 1, done: false, into: x, len: p }
        x -= p
    }
    return { i: 0, left: 0, round: round + 1, done: false, into: 0, len: 0 }
}
// How far the breath has filled, 0 (empty) .. 1 (full), at a phase (in grows, hold after in stays, out shrinks).
function breathFill(ph) {
    if (ph.len <= 0) return ph.i === 1 ? 1 : 0
    var f = ph.into / ph.len
    var e = 0.5 - 0.5 * Math.cos(Math.PI * f)
    if (ph.i === 0) return e
    if (ph.i === 1) return 1
    if (ph.i === 2) return 1 - e
    return 0
}

// A heart-rate zone in words: below zone 1 is rest, not "zone 0".
function zoneText(zone, tr) {
    return zone > 0 ? fill(tr("mod-health.ui.zone"), { n: zone }) : tr("mod-health.ui.zone.rest")
}
