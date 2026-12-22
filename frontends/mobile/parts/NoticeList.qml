import QtQuick
import Quickshell
import "../core"
import "../components"
import "../state"

// The notices the daemon keeps, newest first, and "Clear all". Seen while it is on screen, so it marks them read.
Column {
    id: l
    property bool live: true
    property bool heading: true
    spacing: Theme.gap
    Watch { doc: "svc.notifications"; active: l.live }
    readonly property var d: Store.docs["svc.notifications"]
    readonly property var items: d ? d.items || [] : []
    property string errText: ""
    // (by id: an answer that changes one notice leaves the others where they are)
    property var ids: []
    onItemsChanged: {
        var n = items.map(function (x) { return x.id })
        if (n.join() !== ids.join()) ids = n
    }
    function byId(id) { for (var i = 0; i < items.length; i++) if (items[i].id === id) return items[i]; return ({}) }
    function markRead() { if (live && Store.connected && Number((d || {}).unread) > 0) Store.act("notify.mark_read", {}) }
    Item {
        visible: l.heading
        width: parent.width
        height: Touch.target
        Label {
            anchors.verticalCenter: parent.verticalCenter
            font.pixelSize: Theme.fsTitle
            font.weight: Theme.wBold
            text: I18n.tr("notifications.center.title")
            Accessible.role: Accessible.Heading
            Accessible.name: text
        }
        TouchButton {
            visible: l.items.length > 0
            x: parent.width - width
            anchors.verticalCenter: parent.verticalCenter
            tone: "bare"
            implicitHeight: Touch.target
            text: I18n.tr("notifications.center.clear_all")
            enabled: Store.connected
            onClicked: { l.errText = ""; Store.act("notify.dismiss", {}, function (x, e) { if (e) l.errText = Nav.errorText(e) }) }
        }
    }
    Label { visible: l.errText !== ""; width: parent.width; wrapMode: Text.WordWrap; color: Theme.error; text: l.errText }
    Label {
        visible: l.d !== undefined && l.items.length === 0
        width: parent.width
        topPadding: 12
        bottomPadding: 20
        horizontalAlignment: Text.AlignHCenter
        dim: true
        text: I18n.tr("notifications.center.empty")
    }
    // (what is left closes the gap; a key's focus goes to the neighbour of what it dismissed)
    move: Transition { enabled: Theme.springOn; NumberAnimation { properties: "y"; duration: Theme.stdMs; easing.type: Easing.OutCubic } }
    Repeater {
        id: rep
        model: ScriptModel { values: l.ids }
        delegate: NoticeCard {
            required property var modelData
            required property int index
            onGone: if (Touch.keys && activeFocus) { var n = rep.itemAt(index + 1) || rep.itemAt(index - 1); if (n) { n.forceActiveFocus(); Touch.reveal(n) } }
            width: l.width
            note: l.byId(modelData)
        }
    }
}
