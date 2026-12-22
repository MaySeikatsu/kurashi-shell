import QtQuick
import "../core"
import "../components"
import "../parts"
import "../state"

// Home: the empty workspace's ground. The time and what plays, the apps and the search. On its own screen it has the
// search at the thumb; as the upper screen of a pair it leaves that to the Deck. Asleep while a window covers it.
FocusScope {
    id: h
    property string output: ""
    property string cls: "narrow"
    property var inset: ({ top: 0, right: 0, bottom: 0, left: 0 })
    property bool awake: true
    property bool searches: true
    readonly property int side: Touch.side(cls)
    readonly property bool two: cls === "wide" || cls === "large"
    readonly property real bodyW: Math.min(width - inset.left - inset.right - 2 * side, cls === "large" ? Touch.maxW : 9999)
    readonly property real x0: Math.round((width - bodyW + inset.left - inset.right) / 2)
    readonly property int headY: Math.max(Touch.statusH, inset.top) + 10
    readonly property int foot: (searches ? Touch.pillH : 0) + inset.bottom + 12
    readonly property real gridW: two ? Math.min(560, bodyW - 280 - Theme.pad * 2) : bodyW
    readonly property int cell: two ? 104 : 96
    readonly property int columns: Math.max(3, Math.min(two ? 5 : 4, Math.floor((gridW - 16) / (two ? 92 : 76))))
    Watch { doc: "config"; active: h.awake }

    function key(event) {
        if (hold.open) return false
        if (event.key === Qt.Key_Escape) return false
        if (event.key === Qt.Key_Delete) return false
        if (Touch.arrow(stage, event)) return true
        if (event.text.length === 1 && event.text > " " && !(event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier))) {
            Nav.firstText = event.text
            Nav.openDrawer(false)
            return true
        }
        return false
    }
    Keys.onPressed: event => { if (h.key(event)) event.accepted = true; else if (event.key === Qt.Key_Tab) Touch.keys = true }

    SwipeAxis {
        enabled: h.searches && !hold.open
        onBegan: { Nav.drawerKeys = false; Nav.drawer.begin(Screens.byName(h.output)) }
        onMoved: d => Nav.drawer.move(-d / h.height)
        onEnded: (d, v) => Nav.drawer.end(-v, h.height)
    }
    Item {
        id: stage
        anchors.fill: parent
        Column {
            id: glance
            x: h.x0
            y: h.headY + (h.two ? Math.max(0, (h.height - h.headY - h.foot - height) / 2) : 0)
            width: h.two ? 280 : h.bodyW
            spacing: Theme.gap
            Block {
                width: parent.width
                height: clock.implicitHeight + 28 + 2 * inset + Theme.shadowDy
                fill: Theme.panel
                ClockBlock {
                    id: clock
                    x: 16
                    y: 12
                    width: parent.width - 32
                    live: h.awake
                    digits: (h.two ? 3 : 4) * Theme.fsTitle
                }
            }
            MediaRow { width: parent.width; live: h.awake }
        }
        Column {
            id: apps
            x: h.two ? h.x0 + h.bodyW - width : h.x0
            width: h.gridW
            y: h.two ? h.headY + Math.max(0, (h.height - h.headY - h.foot - height) / 2) : h.height - h.foot - height
            spacing: Theme.gap
            readonly property real room: h.height - h.headY - h.foot - (h.two ? 0 : glance.height + 16) - (h.searches ? Touch.bar + Theme.shadowDy + Theme.gap : 0) - 16 - (most.visible ? most.height : 0) - 2 * card.inset - Theme.shadowDy
            Block {
                id: card
                visible: Apps.home.length > 0
                width: parent.width
                height: grid.implicitHeight + 16 + (most.visible ? most.height : 0) + 2 * inset + Theme.shadowDy
                fill: Theme.panel
                Label {
                    id: most
                    visible: !Apps.favourites
                    x: 16
                    y: 8
                    height: visible ? 24 : 0
                    verticalAlignment: Text.AlignVCenter
                    dim: true
                    font.pixelSize: Theme.fsCaption
                    text: I18n.tr("mobile.home.most_used")
                }
                AppGrid {
                    id: grid
                    x: 8
                    y: 8 + most.height
                    width: card.width - 2 * card.inset - 16
                    columns: h.columns
                    cellH: h.cell
                    rows: Math.max(1, Math.min(h.two ? 3 : 4, Math.floor(apps.room / h.cell)))
                    apps: Apps.home
                    favourites: true
                    onMenu: (app, cell) => h.appMenu(app, cell)
                }
            }
            TouchButton {
                visible: h.searches
                width: parent.width
                implicitHeight: Touch.bar + Theme.shadowDy
                icon: "search"; glyph: "⌕"
                text: I18n.tr("mobile.search")
                onClicked: Nav.openDrawer(true)
            }
        }
    }
    function appMenu(app, cell) { hold.show(app.name, AppMenu.entries(app, h.output, function (t) { grid.errText = t }), cell) }
    HoldMenu { id: hold }
    property alias hold: hold
}
