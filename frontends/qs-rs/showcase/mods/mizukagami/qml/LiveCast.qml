import QtQuick
import Quickshell.Wayland

// A window as it is now, by the compositor's window id, frame by frame from the GPU's own buffers. Only qs-rs's host has
// these two types (patch-free: its crates/quickshell-wayland/src/windowcast.rs); on Quickshell this file does not load and
// the pane keeps the still picture. Recording runs while the pond is open, and stops with it.
Item {
    id: c
    property int windowId: -1
    property bool live: true
    readonly property bool hasContent: cap.hasContent
    readonly property size contentSize: cap.bufferSize
    signal changed()
    QsWindowCapture {
        id: cap
        windowId: c.windowId
        live: c.live
        onFrameReady: { view.update(); c.changed() }
    }
    QsWindowCastItem {
        id: view
        anchors.fill: parent
        frames: cap.frames
    }
}
