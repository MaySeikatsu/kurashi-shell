.pragma library
// The voice mod's view helpers (docs/ux/voice.md): words from the document's keys, times, the waveform's playhead.

// "{name}" in `text` replaced by `fields[name]`.
function put(text, fields) {
    var out = String(text)
    for (var k in (fields || {})) out = out.split("{" + k + "}").join(String(fields[k]))
    return out
}

// The result line of a turn or a question: `mod-voice.did.<key>` with its fields.
function said(tr, say) {
    if (!say || !say.key) return ""
    var f = Object.assign({}, say.fields || {})
    if (f.secs !== undefined) f.time = span(tr, Number(f.secs))
    return put(tr("mod-voice.did." + say.key), f)
}

// A length in words: "1 h 30 min", "5 min", "45 s".
function span(tr, secs) {
    var parts = []
    var add = function (unit, n) { parts.push(put(tr("mod-voice.time." + unit), { n: n })) }
    if (secs >= 3600) add("h", Math.floor(secs / 3600))
    if (secs % 3600 >= 60) add("min", Math.floor(secs % 3600 / 60))
    if (secs % 60 > 0 || parts.length === 0) add("s", secs % 60)
    return parts.join(" ")
}

// m:ss, or h:mm:ss from an hour.
function clock(ms) {
    var s = Math.max(0, Math.floor((ms || 0) / 1000))
    var h = Math.floor(s / 3600), m = Math.floor(s % 3600 / 60), r = s % 60
    var two = function (n) { return n < 10 ? "0" + n : String(n) }
    return h > 0 ? h + ":" + two(m) + ":" + two(r) : m + ":" + two(r)
}

// A recording's name: its title, else its date and time in the locale.
function title(rec, locale) {
    if (rec.title) return rec.title
    var d = new Date(rec.created_ms || 0)
    return d.toLocaleString(locale, "ddd d MMM, HH:mm")
}

function bytes(n, tr) {
    if (n >= 1048576) return (n / 1048576).toFixed(1) + " " + tr("mod-voice.ui.unit.mb")
    return Math.max(1, Math.round(n / 1024)) + " " + tr("mod-voice.ui.unit.kb")
}

// Where a recording's clock stands now (the daemon's start, the view's clock: no ticks over IPC).
function recorded(rec, now) {
    if (!rec) return 0
    return (rec.before_ms || 0) + (rec.since_ms !== undefined ? Math.max(0, now - rec.since_ms) : 0)
}

// The playhead of `play` now, in ms.
function played(play, now) {
    if (!play) return 0
    var at = (play.offset_ms || 0) + (play.since_ms !== undefined ? Math.max(0, now - play.since_ms) : 0)
    return Math.min(at, play.duration_ms || at)
}

// The phase's word for the face and the glance.
function phaseWord(tr, d) {
    var p = d.phase || "idle"
    if (p === "listening") return tr("mod-voice.ui.phase.listening." + (d.mode || "dictate"))
    return tr("mod-voice.ui.phase." + p)
}

// The colour role of the state: live is the error colour (the microphone is open), asking the warning colour.
function tone(d) {
    if (!d) return "fg"
    if (d.mic && d.mic.live) return "live"
    if (d.phase === "asking") return "ask"
    if (d.phase === "failed") return "fail"
    if (d.phase === "done") return "done"
    if (d.speaking) return "speak"
    return "fg"
}
