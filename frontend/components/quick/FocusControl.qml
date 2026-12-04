import QtQuick
import "../../core"

// Focus, do not disturb (svc.notifications `dnd`, `dnd_until`): on, on until a time, or off; the page offers the lengths
// (FocusPage). W70: the logic QuickPanel held.
Control {
    id: c
    mid: "focus"
    page: "focus"
    Watch { doc: "svc.notifications"; active: c.live }
    readonly property var d: Store.docs["svc.notifications"] || ({})
    readonly property bool dnd: d.dnd === true
    readonly property bool timed: typeof d.dnd_until === "number"
    // W103: a mod holds it (a focus, a meeting) while the user's own switch is off: the tile names the hold.
    readonly property var hold: {
        var h = d.held_by || []
        for (var i = 0; i < h.length; i++) if (h[i].waived !== true) return h[i]
        return null
    }
    readonly property bool held: dnd && hold !== null && d.dnd_own !== true
    known: Store.docs["svc.notifications"] !== undefined
    label: I18n.tr("island.quick.tile.focus")
    glyph: "☾"
    icon: "bedtime"
    readonly property string glanceIcon: "do_not_disturb_on"
    reason: known ? "" : I18n.tr("island.quick.tile.no_notify")
    forcedBy: String(d.forced_by || "")
    on: dnd
    req: rqDnd
    value: !dnd ? I18n.tr("island.quick.off")
        : held ? String(hold.label)
        : timed ? I18n.tr("island.quick.tile.until").replace("{t}", hhmm(d.dnd_until))
        : I18n.tr("island.quick.on")
    readonly property string statusText: held ? String(hold.label)
        : timed ? I18n.tr("island.quick.status.dnd_until").replace("{t}", hhmm(d.dnd_until))
        : I18n.tr("island.quick.status.dnd_on")
    Request {
        id: rqDnd
        value: c.dnd
        start: function (to, report) { Store.act("notify.dnd", {on: to}, c.cb(report, "island.quick.focus.failed")) }
    }
}
