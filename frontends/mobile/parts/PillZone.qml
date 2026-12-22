import QtQuick
import "../core"
import "../components"
import "../state"

// The gesture bar's strip: up goes home (on Home: pulls the drawer), up and rest shows the tasks, sideways changes the
// window, a tap opens the tasks. At the foot of an open sheet it closes that sheet. The mark lifts with the finger, so a
// drag shows that it is held before it is let go.
Item {
    id: z
    property string output: ""
    property SheetState sheet: null     // the sheet it stands in; null: the bar itself
    property bool follows: false        // the sheet came from the top, so it goes up with the finger
    property real span: 600             // the way a sheet goes, px
    readonly property string app: Nav.appScreen(output)
    readonly property bool onHome: sheet === null && Nav.awake(app)
    height: Touch.pillH
    Accessible.role: Accessible.Button
    Accessible.name: sheet !== null ? I18n.tr("mobile.close") : I18n.tr("mobile.tasks")
    Accessible.onPressAction: z.tap()
    function tap() { if (sheet !== null) Nav.closeAll(); else Nav.toggleTasks() }

    property int axis: 0                // 1 up, 2 sideways, 0 not known yet
    property bool pulls: false          // the drag moves a sheet
    property bool rested: false
    property real lift: 0
    property real side: 0
    Rectangle {
        anchors.horizontalCenter: parent.horizontalCenter
        // (it follows the finger, and settles when that lets go)
        Behavior on anchors.horizontalCenterOffset { enabled: Theme.springOn && !drag.active; NumberAnimation { duration: Theme.quickMs; easing.type: Easing.OutCubic } }
        Behavior on y { enabled: Theme.springOn && !drag.active; NumberAnimation { duration: Theme.quickMs; easing.type: Easing.OutCubic } }
        anchors.horizontalCenterOffset: Math.max(-40, Math.min(40, z.side * 0.35))
        y: z.height - 11 - Math.max(0, Math.min(14, z.lift * 0.2))
        width: Math.min(132, parent.width * 0.34) + (z.axis === 1 ? 12 : 0)
        height: 5
        radius: 2.5
        color: Theme.fg
        opacity: area.pressed || drag.active ? 1 : 0.75
    }
    MouseArea {
        id: area
        property bool edge: true
        anchors.fill: parent
        onPressed: { Touch.keys = false; if (z.onHome && !Nav.anyUp && !(Screens.pair && Nav.deckOn)) Nav.drawer.warm(Screens.byName(z.output)) }
        onReleased: Nav.drawer.cool()
        onCanceled: Nav.drawer.cool()
        onClicked: z.tap()
    }
    Timer {
        id: rest
        interval: Touch.holdMs
        // (on Home the drawer has come up a little by then: it goes back, unless it was pulled far enough to be meant)
        onTriggered: if (drag.active && z.axis === 1 && z.sheet === null && z.lift >= Touch.holdPx && !(z.pulls && z.lift > z.span * 0.3)) {
            z.rested = true
            if (z.pulls) { z.pulls = false; Nav.drawer.end(-Touch.flick - 1, z.span) }
            Nav.openTasks()
        }
    }
    SwipeAxis {
        id: drag
        both: true
        onBegan: { z.axis = 0; z.rested = false; z.pulls = false; z.lift = 0; z.side = 0 }
        onMoved: (d, across) => {
            if (z.axis === 0) {
                if (Math.max(Math.abs(d), Math.abs(across)) < Touch.slop) return
                z.axis = Math.abs(across) > Math.abs(d) ? 2 : 1
                if (z.axis === 1 && z.sheet !== null && z.follows) { z.pulls = true; z.sheet.begin(z.sheet.screen) }
                else if (z.axis === 1 && z.onHome && !Nav.anyUp && !(Screens.pair && Nav.deckOn)) { z.pulls = true; Nav.drawer.begin(Screens.byName(z.output)) }
            }
            if (z.axis === 2) { z.side = across; return }
            if (Math.abs(-d - z.lift) > 3) rest.restart()
            z.lift = -d
            if (z.pulls) (z.sheet || Nav.drawer).move((z.sheet !== null ? -1 : 1) * -d / z.span)
        }
        onEnded: (d, v) => {
            rest.stop()
            if (z.pulls) (z.sheet || Nav.drawer).end((z.sheet !== null ? 1 : -1) * v, z.span)
            else if (z.axis === 2) { if (Math.abs(z.side) >= Touch.sidePx && z.sheet === null) Nav.sideways(z.app, z.side < 0 ? 1 : -1) }
            else if (z.axis === 1 && !z.rested && (-d >= 24 || v < -Touch.flick)) Nav.home(z.app)
            z.axis = 0; z.lift = 0; z.side = 0; z.pulls = false
        }
    }
}
