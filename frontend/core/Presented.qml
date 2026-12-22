import QtQuick

// The first frame a surface's motion may start from (W119): the window has presented one at the size it asked for. A layer
// window's new size comes back from the compositor a frame or more after it was asked, and a card that starts to move before
// that is cut off at the old size for those frames — a hard edge, then a jump. Put one in the window, set `waiting` as the
// surface comes up and `wantW` × `wantH` to the size asked for, and start the motion on `ready`.
// A compositor that gives less than was asked for (an output smaller than the card) is waited for 120 ms, not for ever.
// Nothing runs once it has said so (Ma).
Item {
    id: fp
    property bool waiting: false
    property real wantW: 0
    property real wantH: 0
    signal ready()
    readonly property bool sized: Window.width >= wantW - 1 && Window.height >= wantH - 1
    Connections {
        target: fp.waiting ? fp.Window.window : null
        function onFrameSwapped() {
            if (!fp.waiting) return
            if (fp.sized) fp.ready()
            else if (!late.running) late.start()
        }
    }
    onWaitingChanged: if (!waiting) late.stop()
    Timer { id: late; interval: 120; onTriggered: if (fp.waiting) fp.ready() }
}
