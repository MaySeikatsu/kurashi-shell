import QtQuick
import qs.core
import qs.kit
import "Auto.js" as A

// The automations glance (session 38, the user: "automations doesn't have an option to show in the bar"): a bolt and the
// count of rules that are on. A rule asking first turns it into the question's mark in the warning colour with the count
// of questions; paused: the pause mark, dimmed; nothing on: the bolt alone, dimmed. A click (Return, Enter, Space) opens
// the panel, or puts it away; the module menu has Pause all and Clear the log. Compact: the mark alone. Vertical (a side
// bar): the mark over the count. It watches only while it shows (Ma).
Item {
    id: w
    Watch { doc: "mod.automations"; active: w.visible }
    readonly property var d: Store.docs["mod.automations"] || ({})
    // Handed in by ModLoader (K26), and by the bar: the short form, a side bar's column.
    required property var store
    required property var theme
    required property var i18n
    property bool compact: false
    property bool vertical: false
    readonly property bool ok: d.available === true
    readonly property bool paused: d.paused === true
    readonly property int on: ((d.counts || {}).on) || 0
    readonly property int asking: (d.asking || []).length
    readonly property string mark: w.asking > 0 ? "help" : w.paused ? "pause_circle" : "bolt"
    readonly property color ink: w.asking > 0 ? Theme.warning : (w.paused || w.on === 0) ? Theme.dim : Theme.fg
    readonly property string countText: String(w.asking > 0 ? w.asking : w.on)
    readonly property bool showCount: !w.compact && w.ok && (w.asking > 0 || (!w.paused && w.on > 0))
    function tr(k) { return I18n.tr(k) }
    readonly property bool open: (Store.docs["runtime.ui"] || {}).panel === "mod:automations:automations"
    function primary() {
        if (w.open) Store.act("ui.close", {}, function () {})
        else Store.act("automations.open", {}, function () {})
    }

    implicitHeight: w.vertical ? col.implicitHeight + Theme.gap : Theme.controlH
    implicitWidth: w.vertical ? Theme.barH : Theme.gap * 2 + row.implicitWidth
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: {
        if (!w.ok) return w.tr("mod-automations-ui.glance.name")
        var s = A.put(w.tr("mod-automations-ui.head.counts"), { rules: (w.d.counts || {}).rules || 0, on: w.on, today: (w.d.counts || {}).today || 0 })
        if (w.paused) s = w.tr("mod-automations-ui.head.paused")
        if (w.asking > 0) s += ", " + A.put(w.tr("mod-automations-ui.glance.asking"), { n: w.asking })
        return w.tr("mod-automations-ui.glance.name") + ", " + s
    }
    Keys.onPressed: function (e) {
        if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) { w.primary(); e.accepted = true }
    }

    Row {
        id: row
        visible: !w.vertical
        anchors.centerIn: parent
        spacing: Theme.xs
        Icon {
            anchors.verticalCenter: parent.verticalCenter
            name: w.mark
            glyph: "⚡"
            color: w.ink
        }
        Text {
            visible: w.showCount
            anchors.verticalCenter: parent.verticalCenter
            text: w.countText
            color: w.ink
            font.pixelSize: Theme.fs
            font.features: ({ "tnum": 1 })
            font.family: Theme.fam(text, Theme.families)
        }
    }
    Column {
        id: col
        visible: w.vertical
        anchors.centerIn: parent
        spacing: 2
        Icon {
            anchors.horizontalCenter: parent.horizontalCenter
            name: w.mark
            glyph: "⚡"
            color: w.ink
        }
        Text {
            visible: w.ok && (w.asking > 0 || (!w.paused && w.on > 0))
            anchors.horizontalCenter: parent.horizontalCenter
            text: w.countText
            color: w.ink
            font.pixelSize: Theme.fsCaption
            font.features: ({ "tnum": 1 })
        }
    }

    FocusRing { anchors.fill: parent; shown: w.activeFocus; corner: Theme.rSm }
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton
        cursorShape: Qt.PointingHandCursor
        onClicked: w.primary()
    }
}
