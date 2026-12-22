import QtQuick

// A window that is mapped but shows nothing that moves (a hidden card, a screen corner, a strip that only takes the
// pointer) draws no frame (Ma, B57, B119): Qt's threaded render loop posts an update to every window whenever an animation
// starts in one of them, so the clock's minute drew the whole shell. Put one in the window and bind
//   updatesEnabled: still.draws
// It draws while `live`, and after anything it shows changed (`shows`, its size, its scale) until that has been presented.
// It counts frames and asks for none; no Timer, whose end starts Qt's animation driver and so draws every other window.
Item {
    id: still
    property bool live: false
    property string shows: ""
    readonly property bool draws: live || !rested
    property bool rested: false
    readonly property string frame: Window.width + "x" + Window.height + "@" + Screen.devicePixelRatio + " " + Screen.name
    // -1: no frame prepared since the change; else the presents reported since one was. The first report may still be of the
    // frame before the change (the render thread's signal is queued), the second is not.
    property int presents: -1
    function wake() {
        presents = -1
        rested = false
    }
    onLiveChanged: wake()
    onShowsChanged: wake()
    onFrameChanged: wake()
    Connections {
        target: still.draws && !still.live ? still.Window.window : null
        function onAfterAnimating() { if (still.presents < 0) still.presents = 0 }
        function onFrameSwapped() { if (still.presents >= 0 && ++still.presents >= 2) still.rested = true }
    }
}
