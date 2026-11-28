import QtQuick
import qs.core
import qs.kit
import "Anki.js" as A

// The Anki glance (W101, docs/ux/anki.md "widget:anki"): the cards mark and the cards due in the review deck, the
// streak beside it with a flame (`glance_streak`), a small dot while a review runs. Anki closed: the last count known,
// dimmed, and its accessible name says from when; not installed or refusing: the mark alone in the dim ink. A click
// (Return, Enter, Space) starts a review in the panel — Anki is started when the settings allow. Compact: the count
// alone. Vertical (a side bar): mark over number. It watches `mod.anki` only while it shows (Ma).
Item {
    id: w
    // Set by the bar: the short form, and a side bar's column (B48).
    property bool vertical: false
    property bool compact: false
    // Handed in by ModLoader (K26 loader contract).
    required property var i18n
    required property var theme
    required property var store

    Watch { doc: "mod.anki"; active: w.visible }
    readonly property var d: Store.docs["mod.anki"] || ({})
    readonly property var anki: d.anki || ({})
    readonly property bool ready: anki.state === "ready"
    readonly property var due: d.due || ({})
    readonly property bool known: due.at_ms > 0
    readonly property int total: due.total || 0
    readonly property var streak: d.streak || ({})
    readonly property bool showStreak: !w.compact && (d.glance || {}).streak === true && (streak.days || 0) > 0
    function tr(k) { return I18n.tr(k) }
    // A click opens the reviewer, or puts the open panel away (as every module's glance does).
    readonly property bool open: (Store.docs["runtime.ui"] || {}).panel === "mod:anki:anki"
    function primary() {
        if (w.open) Store.act("mod.panel.open", { id: "anki", panel: "anki" }, function () {})
        else Store.act("anki.review", {}, function () {})
    }

    // The bar's fit (K112): one width whatever the room.
    readonly property real fullWidth: Theme.gap * 2 + row.implicitWidth
    readonly property real compactWidth: fullWidth
    implicitHeight: w.vertical ? col.implicitHeight + Theme.gap : Theme.controlH
    implicitWidth: w.vertical ? Theme.barH : fullWidth
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: {
        var parts = [w.tr("mod-anki.ui.name")]
        if (w.known) parts.push(A.fill(w.tr("mod-anki.ui.due"), { n: w.total }))
        if (!w.ready) parts.push(w.tr("mod-anki.state." + (w.anki.state || "closed")))
        if (w.showStreak) parts.push(A.fill(w.tr(w.streak.today ? "mod-anki.ui.streak.on" : "mod-anki.ui.streak.keep"), { n: w.streak.days }))
        if (d.reviewing) parts.push(w.tr("mod-anki.ui.reviewing"))
        return parts.join(", ")
    }
    Keys.onReturnPressed: w.primary()
    Keys.onEnterPressed: w.primary()
    Keys.onSpacePressed: w.primary()

    readonly property color ink: w.ready && w.total > 0 ? Theme.fg : Theme.dim

    Row {
        id: row
        visible: !w.vertical
        anchors.centerIn: parent
        spacing: Theme.xs + 1
        Item {
            width: mark.width
            height: mark.height
            anchors.verticalCenter: parent.verticalCenter
            Icon { id: mark; name: "style"; glyph: "▤"; size: Math.round(Theme.iconSize * 0.9); color: w.d.reviewing ? Theme.accent : w.ink }
        }
        Text {
            visible: w.known
            anchors.verticalCenter: parent.verticalCenter
            text: String(w.total)
            color: w.ink
            opacity: w.ready ? 1 : Theme.staleOpacity
            font.pixelSize: Theme.fs
            font.features: ({ "tnum": 1 })
        }
        Item { visible: w.showStreak; width: Theme.xs; height: 1 }
        Icon {
            visible: w.showStreak
            anchors.verticalCenter: parent.verticalCenter
            name: "local_fire_department"
            glyph: "✦"
            size: Math.round(Theme.iconSize * 0.75)
            color: w.streak.today ? Theme.dataColor(3) : Theme.dim
        }
        Text {
            visible: w.showStreak
            anchors.verticalCenter: parent.verticalCenter
            text: String(w.streak.days || 0)
            color: w.streak.today ? Theme.fg : Theme.dim
            font.pixelSize: Theme.fsLabel
            font.features: ({ "tnum": 1 })
        }
    }
    Column {
        id: col
        visible: w.vertical
        anchors.centerIn: parent
        spacing: 1
        Icon { anchors.horizontalCenter: parent.horizontalCenter; name: "style"; glyph: "▤"; size: Math.round(Theme.iconSize * 0.85); color: w.d.reviewing ? Theme.accent : w.ink }
        Text {
            visible: w.known
            anchors.horizontalCenter: parent.horizontalCenter
            text: String(w.total)
            color: w.ink
            opacity: w.ready ? 1 : Theme.staleOpacity
            font.pixelSize: Theme.fsCaption
            font.features: ({ "tnum": 1 })
        }
    }
    FocusRing { anchors.fill: parent; shown: w.activeFocus; corner: Theme.rSm }
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: w.primary()
    }
}
