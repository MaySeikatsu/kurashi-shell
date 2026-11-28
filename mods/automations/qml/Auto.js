.pragma library
// The Automations views' small helpers (W105): words for a rule's parts, how long ago, and the editor's draft. The
// grammar itself is the daemon's (`automations.preview` prints and checks a draft); nothing here parses it.

// "{name} ran" with the words put in.
function put(text, words) {
    var s = String(text)
    Object.keys(words || {}).forEach(function (k) { s = s.split("{" + k + "}").join(String(words[k])) })
    return s
}

// "now", "5 min", "3 h", "2 d", as `tr` words.
function since(ms, now, tr) {
    var m = Math.max(0, Math.round((now - ms) / 60000))
    if (!ms) return ""
    if (m < 1) return tr("mod-automations-ui.ago.now")
    if (m < 60) return put(tr("mod-automations-ui.ago.min"), { n: m })
    if (m < 60 * 24) return put(tr("mod-automations-ui.ago.h"), { n: Math.round(m / 60) })
    return put(tr("mod-automations-ui.ago.d"), { n: Math.round(m / 1440) })
}

var DAYS = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]
var MONTHS = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"]

// One fact in words: "Steam is open", "not: Discord is open", "22:00 to 07:00".
function fact(f, tr) {
    var k = "mod-automations-ui.fact." + f.kind + ".words"
    var w = {}
    if (f.value !== undefined) w.value = String(f.value)
    if (f.op !== undefined) { w.op = f.op; w.n = f.n }
    if (f.kind === "time") w.value = f.to ? f.from + "–" + f.to : f.from
    if (f.kind === "weekday" || f.kind === "month") {
        var names = f.kind === "weekday" ? DAYS : MONTHS
        w.value = (f.days || []).map(function (n) { return tr("mod-automations-ui.short." + names[n - 1]) }).join(", ")
    }
    if (f.kind === "doc") w.value = f.doc + " " + f.path + (f.op ? " " + f.op + " " + f.value : "")
    var s = put(tr(k), w)
    return f.not ? put(tr("mod-automations-ui.fact.not"), { fact: s }) : s
}

// A list of facts in words, joined as the rule joins them.
function facts(part, text, tr) {
    if (!part || part.editable === false) return text || ""
    var list = (part.facts || []).map(function (f) { return fact(f, tr) })
    return list.join(tr(part.join === "or" ? "mod-automations-ui.join.or_words" : "mod-automations-ui.join.and_words"))
}

// One step in words.
function step(s, tr, catalogue) {
    if (s.kind === "wait") return put(tr("mod-automations-ui.step.wait.words"), { n: s.secs })
    if (s.kind === "launch") {
        var on = s.on ? put(tr("mod-automations-ui.step.launch.on"), { output: s.on }) : ""
        return put(tr("mod-automations-ui.step.launch.words"), { app: String(s.app).replace(/\.desktop$/, "") }) + on
    }
    var hit = (catalogue || []).filter(function (a) { return a.id === s.action })[0]
    return hit ? tr(hit.label) : s.action
}

function steps(list, tr, catalogue) {
    return (list || []).map(function (s) { return step(s, tr, catalogue) }).join(" · ")
}

// A deep copy of plain data (the draft is edited in place, the document never).
function copy(v) { return JSON.parse(JSON.stringify(v === undefined ? null : v)) }

// The editor's draft of a rule from the document's row (its `parts`), or a new one.
function draftOf(r) {
    var parts = r.parts || {}
    var exprOf = function (part, text) {
        return part && part.editable === false ? String(text || "") : copy(part || { join: "and", facts: [] })
    }
    return {
        id: r.id, name: r.name || "", enabled: r.enabled !== false, ask: !!r.ask, ask_forced: !!r.ask_forced,
        when: exprOf(parts.when, (r.text || {}).when), only_if: exprOf(parts.only_if, (r.text || {}).only_if),
        then: copy(parts.then || []), else: copy(parts.else || []),
    }
}

function blank() {
    return { id: "", name: "", enabled: true, ask: false, when: { join: "and", facts: [{ kind: "app", value: "" }] },
             only_if: { join: "and", facts: [] }, then: [{ kind: "act", action: "", args: {} }], else: [] }
}

// What a new fact row of `kind` starts with.
function freshFact(kind) {
    switch (kind) {
    case "windows": return { kind: kind, op: "=", n: 1 }
    case "battery": return { kind: kind, op: "<", n: 20 }
    case "time": return { kind: kind, from: "22:00", to: "07:00" }
    case "weekday": return { kind: kind, days: [1, 2, 3, 4, 5] }
    case "month": return { kind: kind, days: [new Date().getMonth() + 1] }
    case "doc": return { kind: kind, doc: "svc.media", path: "state", op: "=", value: "playing" }
    case "pomodoro": return { kind: kind, value: "focus" }
    case "app": case "focused": case "output": case "wifi": case "bluetooth": return { kind: kind, value: "" }
    default: return { kind: kind }
    }
}

function freshStep(kind) {
    if (kind === "wait") return { kind: kind, secs: 5 }
    if (kind === "launch") return { kind: kind, app: "" }
    return { kind: "act", action: "", args: {} }
}

// The names of an undeclared action's arguments from its display form, `{on?, until?}` → ["on", "until"].
function argNames(display) {
    var inner = String(display || "").replace(/^\{|\}$/g, "")
    return inner.split(",").map(function (s) { return s.trim().replace(/\?$/, "") }).filter(function (s) { return s !== "" })
}

// A typed word as JSON: true/false, a number, else the words.
function typed(text) {
    var t = String(text).trim()
    if (t === "true") return true
    if (t === "false") return false
    if (t !== "" && !isNaN(Number(t))) return Number(t)
    return t
}
