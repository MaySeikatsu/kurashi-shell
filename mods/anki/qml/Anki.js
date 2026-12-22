.pragma library
// The Anki views' small helpers (W101, docs/ux/anki.md): words with their `{name}`s filled, an age in words, a run's
// pixel size from its step, and a ruby paragraph cut into pieces that wrap (Japanese between characters, Latin between
// words, a base and its reading as one). No state, nothing that decides: the daemon did that.

function fill(text, args) {
    var out = String(text)
    for (var k in args) out = out.split("{" + k + "}").join(String(args[k]))
    return out
}

// "just now", "4 min ago", "2 h ago", "3 d ago" from Unix ms.
function ago(ms, now, tr) {
    if (!ms) return tr("mod-anki.ui.never")
    var m = Math.max(0, Math.round((now - ms) / 60000))
    if (m < 1) return tr("mod-anki.ui.ago.now")
    if (m < 60) return fill(tr("mod-anki.ui.ago.min"), { n: m })
    var h = Math.round(m / 60)
    if (h < 36) return fill(tr("mod-anki.ui.ago.h"), { n: h })
    return fill(tr("mod-anki.ui.ago.d"), { n: Math.round(h / 24) })
}

// "in 8 min" for a time ahead (the next learning card).
function inMin(ms, now, tr) {
    // (down, not to the nearest: `now` is up to a minute old, and "in 10 min" must not read 11)
    var m = Math.max(1, Math.floor((ms - now) / 60000))
    return m < 60 ? fill(tr("mod-anki.ui.in.min"), { n: m }) : fill(tr("mod-anki.ui.in.h"), { n: Math.round(m / 60) })
}

// A run's pixel size: the card's base times its step (-1 small … 3 largest); sub/sup and the reading are smaller.
var STEPS = { "-1": 0.8, "0": 1, "1": 1.25, "2": 1.6, "3": 2.1 }
function px(base, step, small) {
    var f = STEPS[String(step || 0)] || 1
    return Math.round(base * f * (small ? 0.72 : 1))
}

function isWide(c) {
    var n = c.charCodeAt(0)
    return (n >= 0x2e80 && n <= 0x9fff) || (n >= 0xac00 && n <= 0xd7af) || (n >= 0xf900 && n <= 0xfaff) || (n >= 0xff00 && n <= 0xffef)
}

// The pieces of a ruby paragraph: each { t, r, run } where a run with a reading stays whole and the others are cut where
// a line may break.
function pieces(runs) {
    var out = []
    for (var i = 0; i < runs.length; i++) {
        var run = runs[i]
        if (run.r) { out.push({ t: run.t, r: run.r, run: run }); continue }
        var word = ""
        var t = run.t
        for (var j = 0; j < t.length; j++) {
            var c = t.charAt(j)
            if (isWide(c)) {
                if (word !== "") { out.push({ t: word, r: "", run: run }); word = "" }
                out.push({ t: c, r: "", run: run })
            } else if (c === " ") {
                out.push({ t: word + " ", r: "", run: run }); word = ""
            } else {
                word += c
            }
        }
        if (word !== "") out.push({ t: word, r: "", run: run })
    }
    return out
}

function esc(s) {
    return String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
}

// A paragraph without ruby as one styled text (Qt's rich text wraps it): each run a span; `ink(i)` gives a data colour's
// hex, `accent` the cloze's.
function rich(runs, base, ink, accent) {
    var out = ""
    for (var i = 0; i < runs.length; i++) {
        var r = runs[i]
        var css = "font-size:" + px(base, r.s, r.sm) + "px;"
        if (r.b || r.cz) css += "font-weight:600;"
        if (r.i) css += "font-style:italic;"
        if (r.u) css += "text-decoration:underline;"
        if (r.cz) css += "color:" + accent + ";"
        else if (r.c) css += "color:" + ink(r.c) + ";"
        if (r.hl) css += "background-color:#40" + String(ink(r.hl)).slice(1) + ";"
        out += "<span style=\"" + css + "\">" + esc(r.t) + "</span>"
    }
    return out
}

// The whole of a paragraph as text (a screen reader's name; readings in brackets after their base).
function spoken(blocks) {
    var parts = []
    for (var i = 0; i < (blocks || []).length; i++) {
        var b = blocks[i]
        if (b.k !== "p") continue
        parts.push(b.runs.map(function (r) { return r.r ? r.t + " (" + r.r + ")" : r.t }).join(""))
    }
    return parts.join(". ")
}
