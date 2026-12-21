import QtQuick

// A window that is mapped but shows nothing that moves (a hidden card, a screen corner, a strip that only takes the
// pointer) draws no frame (Ma, B57, B119): Qt's threaded render loop posts an update to every window whenever an animation
// starts in one of them, so the clock's minute drew the whole shell. Put one in the window and bind
//   updatesEnabled: still.draws
// It draws while `live`, and after anything it shows changed (`shows`, its size, its scale) until that has been presented:
// a moment for what follows the change, then two whole frames (the first may have been under way before the change).
Item {
    id: still
    property bool live: false
    property string shows: ""
    readonly property bool draws: live || !rested
    property bool rested: false
    property int owed: 0
    readonly property string frame: Window.width + "x" + Window.height + "@" + Screen.devicePixelRatio + " " + Screen.name
    function wake() {
        rested = false
        owed = 0
        settle.restart()
    }
    onLiveChanged: wake()
    onShowsChanged: wake()
    onFrameChanged: wake()
    Timer {
        id: settle
        interval: 1000
        running: true
        onTriggered: {
            if (still.live || !still.Window.window) return
            still.owed = 2
            still.Window.window.update()
        }
    }
    Connections {
        target: still.owed > 0 ? still.Window.window : null
        function onFrameSwapped() {
            if (still.owed > 0 && --still.owed > 0) still.Window.window.update()
            else if (!still.live) still.rested = true
        }
    }
}
