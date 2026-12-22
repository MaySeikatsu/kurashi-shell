import QtQuick
import "../core"
import "../components"
import "../state"

// The menu of a press held (or the menu key): a few whole rows at the thing it belongs to, on a scrim that shuts it.
// `entries`: [{icon, glyph, text, why, run}]; `why` says why a row does nothing now.
FocusScope {
    id: m
    property string title: ""
    property var entries: []
    property point at: Qt.point(0, 0)
    readonly property bool open: entries.length > 0
    property var back: null
    anchors.fill: parent
    visible: open
    z: 50
    function show(name, list, item) {
        title = name
        entries = list
        back = item
        var p = item.mapToItem(m, item.width / 2, item.height / 2)
        at = Qt.point(p.x, p.y)
        grow.restart()
        forceActiveFocus()
        if (Touch.keys) Touch.first(card)
    }
    function shut() { entries = []; if (back) { back.forceActiveFocus(); back = null } }
    Keys.onPressed: event => {
        if (event.key === Qt.Key_Escape) { m.shut(); event.accepted = true }
        else if (Touch.arrow(card, event)) event.accepted = true
    }
    Rectangle { anchors.fill: parent; color: Theme.scrim; MouseArea { anchors.fill: parent; onClicked: m.shut() } }
    Block {
        id: card
        width: Math.min(280, m.width - 24)
        height: col.implicitHeight + 16 + 2 * inset + Theme.shadowDy
        x: Math.max(12, Math.min(m.width - width - 12, m.at.x - width / 2))
        y: Math.max(12, Math.min(m.height - height - 12, m.at.y - height / 2))
        fill: Theme.panel
        // It grows out of the thing that was held.
        transformOrigin: Item.Center
        NumberAnimation on scale { id: grow; running: false; from: Theme.springOn ? 0.9 : 1; to: 1; duration: Theme.quickMs; easing.type: Easing.OutCubic }
        Column {
            id: col
            x: 8
            y: 8
            width: card.width - 2 * card.inset - 16
            Label { width: parent.width; height: 32; leftPadding: 10; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight; dim: true; text: m.title }
            Repeater {
                model: m.entries
                delegate: Item {
                    id: row
                    required property var modelData
                    readonly property bool inert: !!modelData.why
                    width: col.width
                    height: Math.max(Touch.key, words.implicitHeight + 14)
                    activeFocusOnTab: !inert
                    opacity: inert ? Theme.staleOpacity : 1
                    function go() { if (inert) return; var f = modelData.run; m.shut(); f() }
                    Keys.onReturnPressed: go()
                    Keys.onEnterPressed: go()
                    Accessible.role: Accessible.MenuItem
                    Accessible.name: modelData.text
                    Accessible.description: modelData.why || ""
                    Rectangle { anchors.fill: parent; radius: Theme.rSm; color: Theme.fg; opacity: area.pressed ? 0.1 : 0 }
                    Icon { id: mark; x: 10; anchors.verticalCenter: parent.verticalCenter; name: row.modelData.icon; glyph: row.modelData.glyph || "•"; size: 22 }
                    Column {
                        id: words
                        x: 44
                        width: parent.width - 54
                        anchors.verticalCenter: parent.verticalCenter
                        Label { width: parent.width; wrapMode: Text.WordWrap; text: row.modelData.text }
                        Label { width: parent.width; visible: row.inert; wrapMode: Text.WordWrap; dim: true; font.pixelSize: Theme.fsCaption; text: row.modelData.why || "" }
                    }
                    Focus { corner: Theme.rSm }
                    Press { id: area; enabled: !row.inert; onHit: row.go() }
                }
            }
        }
    }
}
