import QtQuick
import "../core"
import "../components"
import "../state"

// What plays: its picture, title and artist, and the transport. Gone (and no space kept) while there is no player.
Item {
    id: m
    property bool live: true
    property bool card: true
    property string errText: ""
    Watch { doc: "svc.media"; active: m.live }
    readonly property var d: Store.docs["svc.media"] || ({})
    readonly property bool some: d.available !== false && String(d.title || "") !== ""
    readonly property var can: d.can || ({})
    visible: some
    implicitHeight: some ? 64 + Theme.shadowDy + (err.visible ? err.height + 4 : 0) : 0
    function send(action) {
        errText = ""
        Store.act(action, {}, function (done, e) { if (e) m.errText = Nav.errorText(e) })
    }
    Block {
        id: blk
        width: parent.width
        height: 64 + Theme.shadowDy
        bare: !m.card
        fill: m.card ? Theme.containerHigh : "transparent"
        Item {
            width: blk.width - 2 * blk.inset
            height: blk.faceH - 2 * blk.inset
            Rectangle {
                id: pic
                // (far enough from a round corner of the block that its own corner stays inside)
                x: Math.max(8, Math.round(0.3 * Math.min(Theme.rLg, blk.faceH / 2)) + 2)
                anchors.verticalCenter: parent.verticalCenter
                width: 46
                height: 46
                radius: Theme.rSm
                color: Theme.container
                clip: true
                Icon { anchors.centerIn: parent; visible: art.status !== Image.Ready; name: "music_note"; glyph: "♪"; color: Theme.accent }
                Image {
                    id: art
                    anchors.fill: parent
                    fillMode: Image.PreserveAspectCrop
                    sourceSize: Qt.size(128, 128)
                    asynchronous: true
                    source: m.some ? String(m.d.art_url || "") : ""
                }
            }
            Column {
                x: pic.x + pic.width + 10
                width: keys.x - x - 4
                anchors.verticalCenter: parent.verticalCenter
                Label { width: parent.width; elide: Text.ElideRight; font.weight: Theme.wBold; text: String(m.d.title || "") }
                Label { width: parent.width; elide: Text.ElideRight; dim: true; visible: text !== ""; font.pixelSize: Theme.fsCaption; text: String(m.d.artist || "") }
            }
            Row {
                id: keys
                x: parent.width - width - 4
                anchors.verticalCenter: parent.verticalCenter
                TouchButton {
                    visible: m.width >= 320     // (the title needs the room more than the way back does)
                    width: 44; implicitHeight: 48
                    tone: "bare"; icon: "skip_previous"; glyph: "⏮"; filled: true
                    a11y: I18n.tr("island.media.prev")
                    enabled: Store.connected && m.can.prev !== false
                    onClicked: m.send("media.prev")
                }
                TouchButton {
                    width: 48; implicitHeight: 48
                    tone: "bare"; filled: true; iconSize: 28
                    icon: m.d.playing === true ? "pause" : "play_arrow"
                    glyph: m.d.playing === true ? "⏸" : "▶"
                    a11y: I18n.tr(m.d.playing === true ? "island.media.pause" : "island.media.play")
                    enabled: Store.connected
                    onClicked: m.send("media.play_pause")
                }
                TouchButton {
                    width: 44; implicitHeight: 48
                    tone: "bare"; icon: "skip_next"; glyph: "⏭"; filled: true
                    a11y: I18n.tr("island.media.next")
                    enabled: Store.connected && m.can.next !== false
                    onClicked: m.send("media.next")
                }
            }
        }
    }
    Label {
        id: err
        visible: m.errText !== ""
        y: blk.height + 4
        width: parent.width
        wrapMode: Text.WordWrap
        color: Theme.error
        font.pixelSize: Theme.fsCaption
        text: m.errText
    }
}
