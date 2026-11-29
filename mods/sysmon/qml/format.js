// Numbers, units, icons and states for the system monitor views (W111, docs/ux/sysmon.md "Design"). Words come from the
// i18n catalogue (rule 8); the daemon has already computed every value and level, so nothing here decides anything — it
// only says the daemon's facts the way the time family says its own (W110: the same glyph set, figures with tabular digits,
// a percentage as "42%", a temperature as "72°", a missing value as a dash, never a zero).
.pragma library

function has(v) {
    return v !== undefined && v !== null && !isNaN(v)
}

// A percentage; "—" while there is no value.
function pct(v) {
    return has(v) ? Math.round(v) + "%" : "—"
}

function temp(c) {
    return has(c) ? Math.round(c) + "°" : "—"
}

function load(v) {
    return has(v) ? v.toFixed(2) : "—"
}

// Watts with one decimal, as a battery's draw is shown.
function watts(w) {
    return has(w) ? w.toFixed(1) + " W" : "—"
}

// Bytes in binary units, labelled as such (GiB is what the kernel counts in).
function bytes(n) {
    if (!has(n)) return "—"
    var units = ["B", "KiB", "MiB", "GiB", "TiB"]
    var v = n
    var i = 0
    while (v >= 1024 && i < units.length - 1) {
        v /= 1024
        i++
    }
    return (v >= 10 || i === 0 ? Math.round(v) : v.toFixed(1)) + " " + units[i]
}

function rate(bps) {
    return bytes(bps) + "/s"
}

// A process or app name shortened to `max` characters with an ellipsis; the full name stays in the accessible name.
function name(s, max) {
    var t = String(s)
    return t.length > max ? t.slice(0, max - 1) + "…" : t
}

// `{name}` placeholders of a catalogue string.
function fill(template, subs) {
    var s = template
    for (var k in subs) s = s.split("{" + k + "}").join(String(subs[k]))
    return s
}

// The stat's icon (Material Symbols) and its text fallback.
function icon(stat) {
    switch (stat) {
    case "cpu": return "memory"
    case "mem": return "memory_alt"
    case "temp": return "device_thermostat"
    case "gpu": return "developer_board"
    case "load": return "speed"
    default: return "monitoring"
    }
}

function glyph(stat) {
    switch (stat) {
    case "cpu": return "▦"
    case "mem": return "▤"
    case "temp": return "°"
    case "gpu": return "▣"
    case "load": return "≈"
    default: return "•"
    }
}

// What the summary says of one stat: {value (number or null), share (0..1, or -1 without a scale), level, text}.
// `cores` scales the load (a load equal to the cores is a full machine).
function stat(s, which) {
    var out = { value: null, share: -1, level: "normal", text: "—" }
    if (!s || s.available !== true) return out
    var src = which === "cpu" ? s.cpu : which === "mem" ? s.mem : which === "temp" ? s.temp : null
    if (which === "load") {
        if (!has(s.load1)) return out
        var cores = s.cpu && s.cpu.cores > 0 ? s.cpu.cores : 1
        out.value = s.load1
        out.share = Math.min(1, s.load1 / cores)
        out.text = load(s.load1)
        return out
    }
    if (!src) return out
    var v = which === "temp" ? src.c : src.pct
    if (!has(v)) return out
    out.value = v
    out.share = Math.min(1, Math.max(0, which === "temp" ? v / 100 : v / 100))
    out.level = src.level || "normal"
    out.text = which === "temp" ? temp(v) : pct(v)
    return out
}

// The GPU the panel shows (the daemon marks it `primary`).
function gpu(s) {
    var list = s && s.gpus ? s.gpus : []
    for (var i = 0; i < list.length; i++) if (list[i].primary === true) return list[i]
    return list.length > 0 ? list[0] : null
}

// The level's colour role: calm (the family's quiet ink), warning, error. Never the only cue: the views swap the icon too.
function ink(theme, level) {
    return level === "critical" ? theme.error : level === "activity" ? theme.warning : theme.secondary
}

// The worst level of a list: critical beats activity beats normal.
function worst(levels) {
    var w = "normal"
    for (var i = 0; i < levels.length; i++) {
        if (levels[i] === "critical") return "critical"
        if (levels[i] === "activity") w = "activity"
    }
    return w
}

// The verdict (W111, the job's answer): "trouble" (a sustained critical level), "busy" (a level above normal now),
// "paused", "none" (no figures), "fine".
function verdict(s) {
    if (!s || s.loading === true) return "loading"
    if (s.paused === true) return "paused"
    if (s.available !== true) return "none"
    if (s.trouble) return "trouble"
    var lv = [s.cpu ? s.cpu.level : "", s.mem ? s.mem.level : "", s.temp ? s.temp.level : ""]
    return worst(lv) === "normal" ? "fine" : "busy"
}

// The stat above normal that matters most now (critical first, in the order CPU, memory, temperature), or "".
function busiest(s) {
    var order = ["cpu", "mem", "temp"]
    var best = ""
    for (var i = 0; i < order.length; i++) {
        var l = stat(s, order[i]).level
        if (l === "critical") return order[i]
        if (l === "activity" && best === "") best = order[i]
    }
    return best
}

// The culprit's name as the trouble says it: the process, and its app when that is another name ("stress (Ghostty)").
function culpritName(c) {
    if (!c) return ""
    return c.app_name && c.app_name !== "" && c.app_name !== c.name ? c.name + " (" + c.app_name + ")" : c.name
}

// The verdict in one line, the words every surface leads with (the panel's hero, the peek, the desk card, the tile).
function headline(s, tr) {
    var v = verdict(s)
    if (v === "loading") return tr("sysmon.panel.loading")
    if (v === "paused") return tr(s.paused_by === "settings" ? "sysmon.verdict.paused_settings" : "sysmon.verdict.paused")
    if (v === "none") return tr("sysmon.verdict.none")
    if (v === "trouble") {
        var t = s.trouble
        var line = fill(tr("sysmon.verdict.trouble_line"), {
            kind: tr("sysmon.face.kind." + t.kind), time: since(t.since, tr)
        })
        return t.culprit ? line + " · " + culpritName(t.culprit) : line
    }
    if (v === "busy") {
        var b = busiest(s)
        return fill(tr("sysmon.verdict.busy_line"), { kind: tr("sysmon.face.kind." + b), value: stat(s, b).text })
    }
    return tr("sysmon.verdict.fine")
}

// "2 min", "45 s", "1 h 5 min" from seconds, with the catalogue's units.
function since(secs, tr) {
    var t = Math.max(0, Math.floor(secs || 0))
    if (t < 60) return fill(tr("sysmon.time.s"), { n: t })
    if (t < 3600) return fill(tr("sysmon.time.m"), { n: Math.floor(t / 60) })
    return fill(tr("sysmon.time.hm"), { h: Math.floor(t / 3600), m: Math.floor((t % 3600) / 60) })
}
