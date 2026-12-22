import QtQuick
import Quickshell
import "../core"
import "../components"
import "../components/quick"
import "../parts"
import "../state"

// The lower screen of a pair while no app covers it: apps, controls, notices and tasks as four pages. An app opened here
// opens above. Left alone beside a running app it dims to a clock and the levels; the first touch only wakes it.
FocusScope {
    id: k
    property string output: ""
    property string cls: "deck"
    property var inset: ({ top: 0, right: 0, bottom: 0, left: 0 })
    property bool awake: true
    readonly property int side: Touch.side(cls)
    readonly property var pages: ["apps", "controls", "notices", "tasks"]
    readonly property int at: Math.max(0, pages.indexOf(Nav.deckPage))
    readonly property int unread: Number((Store.docs["svc.notifications"] || ({})).unread) || 0
    function go(i) {
        if (i < 0 || i >= pages.length || i === at) return
        Nav.showPage(pages[i])
    }
    // A page comes in from the side it lies on, however it was asked for.
    property int was: 0
    onAtChanged: { if (awake && !dimmed) page.enter(at > was ? 1 : -1); was = at }
    Watch { doc: "config"; active: k.awake }
    Keys.onPressed: event => {
        k.stir()
        if (hold.open) return
        if (event.key === Qt.Key_PageDown) { Touch.keys = true; k.go(k.at + 1); event.accepted = true }
        else if (event.key === Qt.Key_PageUp) { Touch.keys = true; k.go(k.at - 1); event.accepted = true }
        else if (event.key === Qt.Key_Escape) {
            if (Nav.deckPage === "controls" && page.item && page.item.back && page.item.back()) event.accepted = true
            else if (Nav.deckHolds) { Nav.closeAll(); event.accepted = true }
        }
        else if (Touch.arrow(stage, event)) event.accepted = true
        else if (event.key === Qt.Key_Tab || event.key === Qt.Key_Backtab) Touch.keys = true
        else if (event.text.length === 1 && event.text > " " && !(event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier))) {
            Nav.firstText = event.text
            Nav.openDrawer(false)
            event.accepted = true
        }
    }

    // ---- the dimmed Deck ----
    readonly property int dimS: { var s = Number(Quickshell.env("KURASHI_MOBILE_DIM_S")); return Quickshell.env("KURASHI_MOBILE_DIM_S") && !isNaN(s) ? s : 30 }
    readonly property bool besideApp: Screens.main !== null && !Nav.awake(Screens.roles.main)
    readonly property bool mayDim: awake && besideApp && dimS > 0 && !Nav.anyUp && !Nav.deckHolds
    readonly property bool dimmed: Nav.deckDimmed
    onMayDimChanged: if (!mayDim) Nav.deckDimmed = false
    Component.onDestruction: Nav.deckDimmed = false
    function stir() { Nav.deckDimmed = false; if (mayDim) idle.restart() }
    Timer { id: idle; interval: k.dimS * 1000; running: k.mayDim && !k.dimmed; onTriggered: Nav.deckDimmed = true }

    Item {
        id: stage
        anchors.fill: parent
        visible: !k.dimmed
        // Its own ground: the pages are lists and controls, not pictures on a wallpaper.
        Rectangle {
            anchors.fill: parent
            color: Theme.surface
            Loader { active: Theme.texShell; anchors.fill: parent; sourceComponent: Relief { anchors.fill: parent } }
        }
        SwipeAxis {
            id: turn
            vertical: false
            enabled: !hold.open
            onMoved: d => page.x = page.x0 + d * ((d > 0 && k.at === 0) || (d < 0 && k.at === k.pages.length - 1) ? 0.25 : 1)
            onEnded: (d, v) => {
                var to = Math.abs(v) > Touch.flick ? (v < 0 ? 1 : -1) : Math.abs(d) > k.width * 0.4 ? (d < 0 ? 1 : -1) : 0
                page.x = page.x0
                if (to !== 0) k.go(k.at + to)
            }
        }
        Row {
            id: tabs
            x: k.inset.left + k.side
            y: Math.max(Touch.statusH, k.inset.top) + 4
            spacing: 6
            readonly property real cell: (k.width - k.inset.left - k.inset.right - 2 * k.side - 3 * spacing) / 4
            Repeater {
                model: [{ p: "apps", icon: "apps", glyph: "▦", text: "mobile.deck.apps" }, { p: "controls", icon: "tune", glyph: "⚙", text: "mobile.deck.controls" },
                        { p: "notices", icon: "notifications", glyph: "◔", text: "mobile.deck.notices" }, { p: "tasks", icon: "layers", glyph: "❐", text: "mobile.tasks" }]
                delegate: Item {
                    id: tab
                    required property var modelData
                    required property int index
                    readonly property bool on: Nav.deckPage === modelData.p
                    width: tabs.cell
                    height: Touch.key
                    activeFocusOnTab: true
                    Keys.onReturnPressed: k.go(index)
                    Keys.onEnterPressed: k.go(index)
                    Keys.onSpacePressed: k.go(index)
                    Accessible.role: Accessible.PageTab
                    Accessible.name: I18n.tr(modelData.text)
                    Accessible.selected: on
                    Rectangle { anchors.fill: parent; anchors.margins: 2; radius: Theme.rLg; color: tab.on ? Theme.selected : area.pressed ? Theme.container : "transparent" }
                    Row {
                        anchors.centerIn: parent
                        spacing: 6
                        Icon { anchors.verticalCenter: parent.verticalCenter; name: tab.modelData.icon; glyph: tab.modelData.glyph; size: 20; color: tab.on ? Theme.fgOnSelected : Theme.fg }
                        Label {
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.min(implicitWidth, tab.width - 26 - 14)
                            elide: Text.ElideRight
                            color: tab.on ? Theme.fgOnSelected : Theme.fg
                            font.weight: tab.on ? Theme.wBold : Font.Normal
                            text: I18n.tr(tab.modelData.text) + (tab.modelData.p === "notices" && k.unread > 0 ? " " + k.unread : "")
                        }
                    }
                    Focus { corner: Theme.rLg }
                    Press { id: area; onHit: k.go(tab.index) }
                }
            }
        }
        Loader {
            id: page
            readonly property real x0: k.inset.left + k.side
            x: x0
            y: tabs.y + tabs.height + 6
            width: k.width - k.inset.left - k.inset.right - 2 * k.side
            height: k.height - y - Touch.pillH - k.inset.bottom - 4
            focus: true
            sourceComponent: ({ apps: appsC, controls: controlsC, notices: noticesC, tasks: tasksC })[Nav.deckPage] || appsC
            property bool jumps: false
            function enter(way) { jumps = true; x = x0 + way * (Theme.springOn ? k.width * 0.3 : 0); jumps = false; x = x0 }
            Behavior on x { enabled: Theme.springOn && !turn.active && !page.jumps; NumberAnimation { duration: Theme.stdMs; easing.type: Easing.OutCubic } }
        }
    }
    Component {
        id: appsC
        Item {
            id: pg
            Flickable {
                id: fl
                width: parent.width
                height: parent.height - (media.some ? media.height + 6 : 0)
                contentHeight: grid.implicitHeight + (most.visible ? most.height : 0)
                boundsBehavior: Flickable.StopAtBounds
                clip: true
                Label { id: most; visible: !Apps.favourites && Apps.home.length > 0; height: visible ? 22 : 0; dim: true; font.pixelSize: Theme.fsCaption; text: I18n.tr("mobile.home.most_used") }
                AppGrid {
                    id: grid
                    y: most.visible ? most.height : 0
                    width: fl.width
                    columns: Math.max(3, Math.min(6, Math.floor(width / 88)))
                    apps: Apps.home
                    favourites: true
                    onMenu: (app, cell) => hold.show(app.name, AppMenu.entries(app, k.output, function (t) { grid.errText = t }), cell)
                }
            }
            ScrollEdge { view: fl; anchors.fill: fl }
            MediaRow { id: media; y: parent.height - height; width: parent.width; live: k.awake }
        }
    }
    Component {
        id: controlsC
        Item {
            function back() { return pane.back() }
            Flickable {
                id: fl
                anchors.fill: parent
                contentHeight: pane.implicitHeight + 4
                boundsBehavior: Flickable.StopAtBounds
                clip: true
                ControlsPane { id: pane; width: fl.width; columns: 2; live: k.awake; page: Nav.controlPage; onPageChanged: { Nav.controlPage = page; fl.contentY = 0 } }
            }
            ScrollEdge { view: fl; anchors.fill: fl }
        }
    }
    Component {
        id: noticesC
        Item {
            Flickable {
                id: fl
                anchors.fill: parent
                contentHeight: list.implicitHeight + 4
                boundsBehavior: Flickable.StopAtBounds
                clip: true
                NoticeList { id: list; width: fl.width; live: k.awake; Component.onCompleted: markRead() }
            }
            ScrollEdge { view: fl; anchors.fill: fl }
        }
    }
    Component {
        id: tasksC
        TaskRow {
            live: k.awake
            first: Screens.roles.main
            side: 0
            cardW: 200
            cardH: Math.min(height - 8, 260)
            onMenu: (win, card) => hold.show(card.name, AppMenu.task(win, function (t) { card.errText = t }), card)
        }
    }
    HoldMenu { id: hold }

    // Any touch counts, wherever it lands.
    PointHandler { id: any; onActiveChanged: if (active) k.stir() }
    Loader {
        anchors.fill: parent
        active: k.dimmed
        z: 100
        sourceComponent: Rectangle {
            color: "black"
            AudioControl { id: snd }
            BrightnessControl { id: sun }
            PowerControl { id: bat }
            Column {
                anchors.centerIn: parent
                width: parent.width * 0.6
                spacing: 14
                opacity: 0.55
                Label { width: parent.width; horizontalAlignment: Text.AlignHCenter; color: "white"; font.pixelSize: 4 * Theme.fsTitle; font.features: { "tnum": 1 }; text: Clock.time }
                Watch { doc: "svc.clock" }
                Repeater {
                    model: [{ on: snd.ok, icon: snd.glanceIcon, v: snd.muted ? 0 : snd.level }, { on: sun.ok, icon: sun.glanceIcon, v: sun.level }, { on: bat.battery, icon: bat.batteryIcon, v: bat.percent / 100 }]
                    delegate: Item {
                        required property var modelData
                        visible: modelData.on
                        width: parent.width
                        height: 20
                        Icon { anchors.verticalCenter: parent.verticalCenter; name: parent.modelData.icon; glyph: "•"; size: 18; color: "white" }
                        Rectangle {
                            x: 30; width: parent.width - 30; height: 3; radius: 1.5; anchors.verticalCenter: parent.verticalCenter; color: "#404040"
                            Rectangle { width: parent.width * parent.parent.modelData.v; height: 3; radius: 1.5; color: "white" }
                        }
                    }
                }
            }
            MouseArea { anchors.fill: parent; preventStealing: true; onPressed: Touch.keys = false; onReleased: k.stir(); onCanceled: k.stir() }
        }
    }
}
