pragma Singleton
import QtQuick

// Ambient time (W103, docs/ux/time-and-weather.md "Ambient time"): the one claim `svc.ambient` names — a running focus, a
// timer's end, the next event, the coming rain — read once for every renderer (the frame's strips, the bars). The daemon
// chose it (alert, then session, then schedule, then sky, then the newest); this only reads it, follows the user's
// `clock.ambient` (edge, fill, off) and moves the share of a running span on. The clock ticks only while a span runs and
// a renderer is on screen (`viewers`, Ma), and only as often as an edge of `pathPx` gains a pixel (at most once a second).
QtObject {
    id: amb
    property Watch docWatch: Watch { doc: "svc.ambient" }
    property Watch cfgWatch: Watch { doc: "config" }

    readonly property var d: Store.docs["svc.ambient"] || ({})
    readonly property var cur: d.current || null
    readonly property var others: d.others || []
    function cfg(key, fallback) {
        var c = Store.docs["config"]
        var p = c && c.values ? c.values[key] : undefined
        return p && p.value !== undefined ? p.value : fallback
    }
    // Where it is drawn: "edge", "fill" or "off".
    readonly property string show: String(cfg("clock.ambient", "edge"))
    readonly property int lineW: Math.max(1, Math.min(6, Number(cfg("clock.ambient_width", 3)) || 3))
    // A claim exists (whatever the setting): the clock's peek names it, with "(not shown)" while `show` is off.
    readonly property bool claimed: cur !== null
    readonly property bool on: claimed && show !== "off"
    readonly property bool edge: on && show === "edge"
    readonly property bool fill: on && show === "fill"
    // (each reads `cur` itself, never `claimed`: a binding may run before another one followed `cur` to null)
    readonly property bool spanning: cur !== null && cur.start_ms !== undefined && cur.end_ms !== undefined
    readonly property bool mark: cur !== null && cur.start_ms === undefined && cur.value === undefined
    readonly property bool pulse: on && cur !== null && cur.pulse === true
    readonly property string label: cur !== null ? String(cur.label || "") : ""
    readonly property string icon: cur !== null ? String(cur.icon || "") : ""
    readonly property string by: cur !== null ? String(cur.mod || "") : ""
    readonly property color color: {
        var r = cur !== null ? cur.role : ""
        return r === "secondary" ? Theme.secondary : r === "tertiary" ? Theme.tertiary
            : r === "warning" ? Theme.warning : r === "error" ? Theme.error : Theme.accent
    }

    // The renderers on screen: each counts itself while it is visible (AmbientEdge, AmbientBar).
    property int viewers: 0
    // The longest edge a renderer draws, px: a pixel of it is the step the clock waits for.
    readonly property real pathPx: 6000
    property real now: Date.now()
    readonly property real span: cur !== null && cur.start_ms !== undefined && cur.end_ms !== undefined
        ? Math.max(1, cur.end_ms - cur.start_ms) : 1
    // The share drawn: a span's elapsed part, a fixed value, or the whole edge for a mark.
    readonly property real share: cur === null ? 0
        : cur.start_ms !== undefined && cur.end_ms !== undefined ? Math.max(0, Math.min(1, (now - cur.start_ms) / Math.max(1, cur.end_ms - cur.start_ms)))
        : cur.value !== undefined ? Math.max(0, Math.min(1, Number(cur.value))) : 1
    // The span ran out: nothing more to move (set by the clock, so `ticking` does not read `now`).
    property bool done: false
    readonly property bool ticking: spanning && on && viewers > 0 && !done
    // (read from `cur` itself: `spanning` may not have followed it yet when this runs)
    onCurChanged: { now = Date.now(); done = cur !== null && cur.end_ms !== undefined && now >= cur.end_ms }
    property Timer tick: Timer {
        interval: Math.max(1000, Math.min(60000, Math.round(amb.span / amb.pathPx)))
        repeat: true
        running: amb.ticking
        onRunningChanged: if (running) amb.now = Date.now()
        onTriggered: {
            amb.now = Date.now()
            if (amb.cur !== null && amb.cur.end_ms !== undefined && amb.now >= amb.cur.end_ms) amb.done = true
        }
    }

    // The mod's name, for "(Timer)": the `mods` document's entry, else its id.
    function modName(id) {
        var m = (Store.docs["mods"] || {}).mods || []
        for (var i = 0; i < m.length; i++) if (m[i].id === id) return I18n.tr(String(m[i].name || id))
        return id
    }
}
