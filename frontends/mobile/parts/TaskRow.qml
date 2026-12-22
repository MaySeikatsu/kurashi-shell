import QtQuick
import Quickshell
import "../core"
import "../components"
import "../state"

// The open windows as one row of cards: the app screen's first, the focused one marked.
Item {
    id: r
    property bool live: true
    property int cardW: 252
    property int cardH: 420
    property int side: 16
    property string first: ""           // the output whose windows come first
    readonly property var windows: {
        var all = ((Store.docs["svc.workspaces"] || ({})).windows || []).slice()
        var f = r.first
        return all.sort(function (a, b) { return (a.output === f ? 0 : 1) - (b.output === f ? 0 : 1) || a.id - b.id })
    }
    readonly property bool none: windows.length === 0
    readonly property int current: { for (var i = 0; i < windows.length; i++) if (windows[i].focused) return i; return -1 }
    property var ids: []
    onWindowsChanged: { var n = windows.map(function (x) { return x.id }); if (n.join() !== ids.join()) ids = n }
    function byId(id) { for (var i = 0; i < windows.length; i++) if (windows[i].id === id) return windows[i]; return ({ id: id }) }
    function closeAll() { for (var i = 0; i < windows.length; i++) Store.act("window.close", { id: windows[i].id }) }
    signal menu(var win, var card)
    ListView {
        id: list
        width: parent.width
        height: r.cardH
        anchors.verticalCenter: parent.verticalCenter
        orientation: ListView.Horizontal
        spacing: 12
        leftMargin: Math.max(r.side, (width - r.ids.length * (r.cardW + spacing) + spacing) / 2)
        rightMargin: leftMargin
        boundsBehavior: Flickable.StopAtBounds
        model: ScriptModel { values: r.ids }
        displaced: Transition { enabled: Theme.springOn; NumberAnimation { properties: "x"; duration: Theme.stdMs; easing.type: Easing.OutCubic } }
        currentIndex: -1
        delegate: TaskCard {
            id: card
            required property var modelData
            required property int index
            onGone: if (Touch.keys && activeFocus) { var n = list.itemAtIndex(index + 1) || list.itemAtIndex(index - 1); if (n) { n.forceActiveFocus(); Touch.reveal(n) } }
            width: r.cardW
            height: r.cardH
            win: r.byId(modelData)
            marked: win.focused === true
            onMenu: r.menu(win, card)
        }
        // The window in use is in the middle when the row opens.
        Component.onCompleted: Qt.callLater(function () { if (r.current > 0) { list.positionViewAtIndex(r.current, ListView.Center) } })
    }
    Column {
        visible: r.none
        anchors.centerIn: parent
        spacing: Theme.gap
        Icon { anchors.horizontalCenter: parent.horizontalCenter; name: "layers"; glyph: "❐"; size: 40; color: Theme.dim }
        Label { anchors.horizontalCenter: parent.horizontalCenter; dim: true; font.pixelSize: Theme.fsTitle; text: I18n.tr("mobile.tasks.none") }
    }
}
