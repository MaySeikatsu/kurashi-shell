.pragma library

// Which screen is which, and which layout it gets (docs/ux/mobile.md "Size classes", "Which screen is which"). Pure:
// tested without a shell (test-roles.sh). A screen is {name, x, y, width, height (logical px), dpr, density (device px
// per mm, 0 = unknown)}. Sizes decide, never a device's name.

// The class from the logical size.
function classOf(w, h) {
    var long = Math.max(w, h), short = Math.min(w, h)
    if (short >= 600) return "large"
    if (short > 0 && long / short < 1.35) return "deck"
    return w > h ? "wide" : "narrow"
}

// The diagonal in inches; 0 = unknown (no density, or an answer no screen has).
function inches(s) {
    if (!s || !(s.density > 0)) return 0
    var d = Math.sqrt(s.width * s.width + s.height * s.height) * (s.dpr > 0 ? s.dpr : 1) / s.density / 25.4
    return d >= 2 && d < 200 ? d : 0
}

// "single", "single=<output>", "main=<output>,companion=<output>" as {mode, main, companion}; "" = automatic.
function parseScreens(text) {
    var out = { mode: "", main: "", companion: "" }
    var parts = String(text || "").split(",")
    for (var i = 0; i < parts.length; i++) {
        var p = parts[i].trim(), eq = p.indexOf("=")
        var k = eq < 0 ? p : p.substring(0, eq).trim(), v = eq < 0 ? "" : p.substring(eq + 1).trim()
        if (k === "single") { out.mode = "single"; out.main = v }
        else if (k === "main" && v !== "") { out.mode = "pair"; out.main = v }
        else if (k === "companion" && v !== "") { out.mode = "pair"; out.companion = v }
    }
    return out
}

function named(screens, name) {
    for (var i = 0; i < screens.length; i++) if (screens[i].name === name) return screens[i]
    return null
}

// Two small screens, one directly above the other: [upper, lower], else null.
function stacked(screens) {
    if (screens.length !== 2) return null
    for (var i = 0; i < 2; i++) { var d = inches(screens[i]); if (d <= 0 || d > 9) return null }
    var a = screens[0], b = screens[1]
    if (b.y < a.y) { var t = a; a = b; b = t }
    if (Math.abs(a.y + a.height - b.y) > 2) return null
    var over = Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x)
    return over >= 0.5 * Math.min(a.width, b.width) ? [a, b] : null
}

// The roles: {main, companion} by name ("" = none). `env` is the user's word (parseScreens), `last` the main screen
// so far: a single shell stays where it is while that screen is there.
function rolesOf(screens, env, last) {
    var none = { main: "", companion: "" }
    if (!screens || screens.length === 0) return none
    if (env.mode === "pair") {
        var c = named(screens, env.companion), m = named(screens, env.main)
        // (a companion alone: the lower screen by itself, for shots)
        if (screens.length === 1 && c && env.main === "") return { main: "", companion: c.name }
        if (c && !m) for (var i = 0; i < screens.length; i++) if (screens[i] !== c) { m = screens[i]; break }
        if (m && !c && env.companion === "") for (var j = 0; j < screens.length; j++) if (screens[j] !== m) { c = screens[j]; break }
        if (m && c && m !== c) return { main: m.name, companion: c.name }
    }
    if (env.mode === "single" && named(screens, env.main)) return { main: env.main, companion: "" }
    if (env.mode === "") {
        var pair = stacked(screens)
        if (pair) return { main: pair[0].name, companion: pair[1].name }
    }
    if (last && named(screens, last)) return { main: last, companion: "" }
    return { main: screens[0].name, companion: "" }
}

// "t,r,b,l", or "<output>:t,r,b,l;<output>:…", for one output.
function insetsOf(text, name) {
    var zero = { top: 0, right: 0, bottom: 0, left: 0 }, any = null
    var parts = String(text || "").split(";")
    for (var i = 0; i < parts.length; i++) {
        var p = parts[i].trim()
        if (p === "") continue
        var c = p.lastIndexOf(":"), who = c < 0 ? "" : p.substring(0, c).trim()
        var n = p.substring(c + 1).split(",").map(Number)
        if (n.length !== 4 || n.some(function (v) { return isNaN(v) || v < 0 })) continue
        var got = { top: n[0], right: n[1], bottom: n[2], left: n[3] }
        if (who === name) return got
        if (who === "") any = got
    }
    return any || zero
}
