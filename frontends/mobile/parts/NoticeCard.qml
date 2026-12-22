import QtQuick
import "../core"
import "../components"
import "../components/bar"
import "../state"

// One notice: who, what, its actions as whole buttons. A tap does its first action, a swipe to the side (or Delete)
// dismisses it.
Item {
    id: c
    property var note: ({})
    property int bodyLines: 4
    signal gone()
    // (the next notice in the same place starts where a card stands, not where the last one went)
    readonly property var noteId: note.id
    onNoteIdChanged: if (!swipe.active) body.x = 0
    readonly property var acts: (note.actions || []).filter(function (a) { return a.key !== "default" })
    readonly property bool hasDefault: (note.actions || []).some(function (a) { return a.key === "default" })
    property string errText: ""
    implicitHeight: col.implicitHeight + 20 + 2 * blk.inset + Theme.shadowDy
    activeFocusOnTab: true
    function invoke(key) {
        errText = ""
        Store.act("notify.invoke", { id: note.id, key: key }, function (d, e) { if (e) c.errText = Nav.errorText(e); else if (key === "default") Nav.closeAll() })
    }
    function dismiss() {
        errText = ""
        Store.act("notify.dismiss", { id: note.id }, function (d, e) { if (e) { c.errText = Nav.errorText(e); body.x = 0 } })
        gone()
    }
    function tap() { if (hasDefault) invoke("default") }
    Keys.onReturnPressed: tap()
    Keys.onEnterPressed: tap()
    Keys.onDeletePressed: dismiss()
    Accessible.role: Accessible.ListItem
    Accessible.name: String(note.app_name || "") + ": " + String(note.summary || "")
    Accessible.description: String(note.body || "")
    Item {
        id: body
        width: parent.width
        height: parent.height
        opacity: 1 - Math.min(0.8, Math.abs(x) / width)
        Behavior on x { enabled: !swipe.active && Theme.springOn; NumberAnimation { duration: Theme.quickMs } }
        Block {
            id: blk
            anchors.fill: parent
            fill: area.pressed ? Theme.container : Theme.containerHigh
            flatBorder: c.note.urgency === "critical" ? Theme.error : "transparent"
            Press { id: area; enabled: c.hasDefault; onHit: c.tap() }
            Column {
                id: col
                x: 12
                y: 10
                width: blk.width - 2 * blk.inset - 24
                spacing: 4
                Row {
                    width: parent.width
                    spacing: 8
                    AppIcon {
                        width: 18; height: 18
                        anchors.verticalCenter: parent.verticalCenter
                        // (many programs send a file instead of a name)
                        Image {
                            readonly property string file: String(c.note.app_icon || "")
                            anchors.fill: parent
                            sourceSize: Qt.size(36, 36)
                            asynchronous: true
                            source: file.charAt(0) === "/" ? "file://" + file : file.indexOf("file://") === 0 ? file : ""
                        }
                        appId: String(c.note.app_name || "")
                        entry: { var r = Apps.rev, i = String(c.note.app_icon || ""); return i !== "" ? ({ icon: i, name: String(c.note.app_name || "") }) : Apps.entry(String(c.note.app_name || "")) }
                    }
                    Label {
                        width: parent.width - 18 - 8 - 8 - when.width
                        elide: Text.ElideRight
                        dim: true
                        font.pixelSize: Theme.fsCaption
                        text: String(c.note.app_name || "")
                    }
                    Label {
                        id: when
                        dim: true
                        font.pixelSize: Theme.fsCaption
                        text: c.note.time ? Qt.formatTime(new Date(Number(c.note.time)), "HH:mm") : ""
                    }
                }
                Label {
                    width: parent.width
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    elide: Text.ElideRight
                    font.weight: Theme.wBold
                    text: String(c.note.summary || "")
                }
                Label {
                    width: parent.width
                    visible: text !== ""
                    wrapMode: Text.Wrap
                    maximumLineCount: c.bodyLines
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: String(c.note.body || "").replace(/<[^>]*>/g, "")
                }
                Label { width: parent.width; visible: c.errText !== ""; wrapMode: Text.WordWrap; color: Theme.error; font.pixelSize: Theme.fsCaption; text: c.errText }
                Row {
                    visible: c.acts.length > 0
                    spacing: Theme.gap
                    topPadding: 4
                    Repeater {
                        model: c.acts.slice(0, 3)
                        delegate: TouchButton {
                            required property var modelData
                            width: Math.min(implicitWidth, (col.width - 2 * Theme.gap) / Math.min(3, c.acts.length))
                            text: String(modelData.label || modelData.key)
                            onClicked: c.invoke(modelData.key)
                        }
                    }
                }
            }
        }
        Focus { of: c; corner: Theme.rLg; anchors.bottomMargin: Theme.shadowDy }
    }
    SwipeAxis {
        id: swipe
        vertical: false
        onMoved: d => body.x = d
        onEnded: (d, v) => {
            if (Math.abs(d) > c.width * 0.35 || (Math.abs(v) > Touch.flick && d * v > 0)) {
                body.x = d < 0 ? -c.width : c.width
                c.dismiss()
            } else body.x = 0
        }
    }
}
