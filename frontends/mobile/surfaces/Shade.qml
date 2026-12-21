import QtQuick
import "../core"
import "../components"
import "../parts"
import "../state"

// The shade: the controls and the notices on one page (two columns where the screen is wide), and the shell's own keys at
// the foot. Pulled from the status bar; a drag up on its head, its foot or its empty ground shuts it.
Sheet {
    id: sheet
    st: Nav.shade
    title: I18n.tr("island.quick.heading")
    fromTop: true
    heads: false
    keyFn: event => {
        if (event.key === Qt.Key_Escape && Nav.controlPage !== "") { Touch.keys = true; sheet.content?.back(); return true }
        if (event.key === Qt.Key_PageDown) { sheet.content?.column(1); return true }
        if (event.key === Qt.Key_PageUp) { sheet.content?.column(-1); return true }
        return false
    }
    Item {
        id: body
        readonly property bool two: sheet.cls === "wide" || sheet.cls === "large"
        readonly property real bodyW: Math.min(width - 2 * sheet.side, sheet.cls === "large" ? Touch.maxW : 9999)
        readonly property real x0: Math.round((width - bodyW) / 2)
        readonly property int head: Math.max(Touch.key, sheet.inset.top)
        function back() { pane.back() }
        function column(d) {
            Touch.keys = true
            if (two) Touch.move(d > 0 ? notes : pane, Qt.Key_Down)
            else left.contentY = d > 0 ? Math.max(0, left.contentHeight - left.height) : 0
        }
        // Opened at the notices: on one column they are scrolled to; a page kept from before a turn of the screen is there.
        function place() { if (!two && Nav.shadePage === "notices") left.contentY = Math.min(notes.y, Math.max(0, left.contentHeight - left.height)) }
        Connections {
            target: Nav.shade
            function onTargetChanged() { if (Nav.shade.target) { body.place(); notes.markRead() } }
        }
        Component.onCompleted: {
            if (Nav.controlPage !== "") pane.page = Nav.controlPage
            Qt.callLater(place)
            if (Nav.shade.target) notes.markRead()
        }
        Item {
            id: handle
            width: parent.width
            height: body.head
            StatusRow { anchors.fill: parent; withDate: true; pad: Math.max(16, body.x0); live: Nav.shade.up }
            SwipeAxis {
                onBegan: Nav.shade.begin(Nav.shade.screen)
                onMoved: d => Nav.shade.move(d / body.height)
                onEnded: (d, v) => Nav.shade.end(v, body.height)
            }
        }
        Flickable {
            id: left
            x: body.x0
            y: body.head + 4
            width: body.two ? Math.floor((body.bodyW - Theme.pad) / 2) : body.bodyW
            height: footer.y - y - Theme.gap
            contentHeight: col.implicitHeight
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            // A pull up that began at the end of the list shuts the shade.
            property bool atEnd: false
            Column {
                id: col
                width: left.width
                spacing: Theme.pad
                ControlsPane {
                    id: pane
                    width: parent.width
                    live: Nav.shade.up
                    onPageChanged: { Nav.controlPage = page; left.contentY = 0 }
                }
                Loader {
                    width: parent.width
                    active: !body.two && pane.page === ""
                    visible: active
                    sourceComponent: Item { implicitHeight: notes.implicitHeight }
                }
            }
        }
        ScrollEdge { view: left; anchors.fill: left }
        // The notices: under the controls, or in a column of their own.
        Flickable {
            id: right
            visible: body.two
            x: body.x0 + left.width + Theme.pad
            y: left.y
            width: body.bodyW - left.width - Theme.pad
            height: left.height
            contentHeight: notes.implicitHeight
            boundsBehavior: Flickable.StopAtBounds
            clip: true
        }
        ScrollEdge { view: right; anchors.fill: right }
        NoticeList {
            id: notes
            parent: body.two ? right.contentItem : left.contentItem
            visible: body.two || pane.page === ""
            width: parent ? parent.width : 0
            y: body.two ? 0 : pane.height + Theme.pad
            live: Nav.shade.up
        }
        Item {
            anchors.fill: footer
            SwipeAxis {
                onBegan: Nav.shade.begin(Nav.shade.screen)
                onMoved: d => Nav.shade.move(d / body.height)
                onEnded: (d, v) => Nav.shade.end(v, body.height)
            }
        }
        FooterKeys {
            id: footer
            x: body.x0
            y: parent.height - height - 4
            width: body.bodyW
        }
    }
}
