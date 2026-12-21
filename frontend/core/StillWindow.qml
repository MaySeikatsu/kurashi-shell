import QtQuick

// A window that is mapped but shows nothing that moves (a hidden card, a screen corner, a strip that only takes the
// pointer) draws no frame (Ma, B57, B119): Qt's threaded render loop posts an update to every window whenever an animation
// starts in one of them, so the clock's minute drew the whole shell. Put one in the window and bind
//   updatesEnabled: still.draws
// It draws while `live`, and after anything it shows changed (`shows`, its size, its scale) until that has been presented:
// at least one frame since the change, and none for a while after it. It asks for no frame of its own.
Item {
    id: still
    property bool live: false
    property string shows: ""
    readonly property bool draws: live || !rested
    property bool rested: false
    readonly property string frame: Window.width + "x" + Window.height + "@" + Screen.devicePixelRatio + " " + Screen.name
    function wake() {
        settle.stop()
        rested = false
    }
    onLiveChanged: wake()
    onShowsChanged: wake()
    onFrameChanged: wake()
    Timer {
        id: settle
        interval: 3000
        onTriggered: still.rested = true
    }
    Connections {
        target: still.draws && !still.live ? still.Window.window : null
        function onFrameSwapped() { settle.restart() }
    }
}
