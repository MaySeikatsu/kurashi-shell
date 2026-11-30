import QtQuick
import "../core"

// Under a side sidebar's Visibility (W102, I595; was one block under "Quick settings opens the right sidebar", I154): the
// side's own line — a switch for its button in the bar (K71 folded the bar buttons into the zones), Open (the page's link
// to what it configures, docs/ux/settings-rework.md §4) and its key as Keys has it. The left, top and bottom ones (K182:
// under their Visibility too) only while their sidebar has sections.
Column {
    id: so
    property string side: "right"
    spacing: Theme.gap
    width: parent ? parent.width : 400
    objectName: "sidebar-open-" + so.side
    readonly property var sections: Store.valueOf("sidebar." + so.side + ".sections")
    readonly property bool has: so.side === "right" || (Array.isArray(so.sections) && so.sections.length > 0)
    visible: so.has
    property string error: ""

    // Session 20: the side's button in the bar, as a switch — on when a zone of the bar's edge lists its module
    // (`sidebar_left` / `sidebar_right`, K71), so the switch is the layout's own state, not a second one. On adds it at
    // that end of the bar (left: the start zone's front, right: the end zone's end; top and bottom: the end zone, before a
    // right sidebar's button that ends it); off takes it out of every zone.
    readonly property var edgeNames: ["top", "bottom", "left", "right"]
    readonly property var zoneNames: ["start", "center", "end"]
    readonly property string barEdge: {
        for (var i = 0; i < so.edgeNames.length; i++) {
            var e = so.edgeNames[i]
            if (Store.valueOf("edges." + e + ".bar") === true) return e
        }
        return "top"
    }
    function zone(e, z) {
        var v = Store.valueOf("edges." + e + "." + z)
        return Array.isArray(v) ? v.slice() : []
    }
    function inBar() {
        var id = "sidebar_" + so.side
        for (var i = 0; i < so.zoneNames.length; i++)
            if (so.zone(so.barEdge, so.zoneNames[i]).indexOf(id) >= 0) return true
        return false
    }
    function setInBar(on) {
        var id = "sidebar_" + so.side, ops = []
        if (on) {
            var z = so.side === "left" ? "start" : "end"
            var l = so.zone(so.barEdge, z)
            if (so.side === "left") l.unshift(id)
            else if (so.side !== "right" && l.length > 0 && l[l.length - 1] === "sidebar_right") l.splice(l.length - 1, 0, id)
            else l.push(id)
            ops.push({ set: "edges." + so.barEdge + "." + z, value: l })
        } else {
            for (var i = 0; i < so.zoneNames.length; i++) {
                var cur = so.zone(so.barEdge, so.zoneNames[i])
                if (cur.indexOf(id) >= 0)
                    ops.push({ set: "edges." + so.barEdge + "." + so.zoneNames[i],
                               value: cur.filter(function (x) { return x !== id }) })
            }
        }
        if (ops.length) Store.apply(ops)
    }
    function open() {
        Store.act("sidebar.open", { side: so.side }, function (m) {
            so.error = m.t === "done" ? "" : Store.actError(m, "sidebar.header.failed")
        })
    }
    // The key in effect: the one Keys writes for the compositor; without writing, the defaults the Home-Manager module binds.
    readonly property string combo: {
        Store.config
        var v = Store.valueOf("keys.sidebar_" + so.side)
        return typeof v === "string" ? v : ""
    }

    Flow {
        width: so.width
        spacing: Theme.gap
        Row {
            spacing: Theme.gap / 2
            Toggle {
                objectName: "sidebar-in-bar-" + so.side
                label: I18n.tr("settings.sidebar.in_bar")
                checked: so.inBar()
                enabled: Store.live
                onToggled: v => so.setInBar(v)
            }
            Label {
                height: Theme.controlH
                verticalAlignment: Text.AlignVCenter
                text: I18n.tr("settings.sidebar.in_bar")
            }
        }
        Button {
            objectName: "sidebar-open-now-" + so.side
            label: I18n.tr("settings.sidebar.open")
            accessibleName: I18n.tr("action.sidebar." + so.side + ".toggle")
            enabled: Store.live
            onClicked: so.open()
        }
    }
    // (without Keys writing them, the Home-Manager module's defaults and what they need, once: under the right one)
    Label {
        visible: text !== ""
        width: so.width
        wrapMode: Text.WordWrap
        dim: true
        font.pixelSize: Theme.fs - 1
        text: Store.valueOf("keys.write") === true
            ? (so.combo !== "" ? I18n.fmt("settings.sidebar.key", { combo: so.combo }) : I18n.tr("settings.sidebar.no_key"))
            : so.side === "right" ? I18n.fmt("sidebar.keys", { right: "Mod+Shift+N", left: "Mod+A" }) : ""
    }
    Label {
        visible: so.error !== ""
        width: so.width
        wrapMode: Text.WordWrap
        color: Theme.error
        font.pixelSize: Theme.fs - 1
        text: "⊘ " + so.error
    }
}
