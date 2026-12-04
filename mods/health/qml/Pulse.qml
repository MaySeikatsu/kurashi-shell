import QtQuick
import qs.core
import "Health.js" as H

// The heart that beats at the measured rate (W100, docs/ux/health.md Tier 1 "A heartbeat that is the real one"): one
// quick swell and a slow settle per beat, 60000 / bpm ms apart. It moves only while it shows, the beat is live and motion
// is on (Ma; reduced motion or `motion.profile = none`: a still heart).
Item {
    id: pu
    property int bpm: 0
    property bool beating: false
    property color color: Theme.dataColor(4)
    property int size: Theme.iconSize
    readonly property bool still: Theme.tok("motion.profile", "calm") === "none" || Theme.tok("motion.profile", "") === "reduced"
        || Theme.motionKind === "none"
    implicitWidth: size
    implicitHeight: size

    // The heart as a drawn shape (an icon font's filled heart breaks up at bar sizes in some looks): two arcs and a point.
    Canvas {
        id: heart
        anchors.centerIn: parent
        width: Math.round(pu.size * 0.86)
        height: width
        transformOrigin: Item.Center
        renderStrategy: Canvas.Cooperative
        onWidthChanged: requestPaint()
        property color ink: pu.color
        onInkChanged: requestPaint()
        onPaint: {
            var c = getContext("2d"), w = width, h = height
            c.reset()
            c.fillStyle = heart.ink
            c.beginPath()
            c.moveTo(w / 2, h * 0.9)
            c.bezierCurveTo(w * 0.12, h * 0.62, -w * 0.02, h * 0.3, w * 0.2, h * 0.14)
            c.bezierCurveTo(w * 0.34, h * 0.04, w * 0.47, h * 0.12, w / 2, h * 0.26)
            c.bezierCurveTo(w * 0.53, h * 0.12, w * 0.66, h * 0.04, w * 0.8, h * 0.14)
            c.bezierCurveTo(w * 1.02, h * 0.3, w * 0.88, h * 0.62, w / 2, h * 0.9)
            c.closePath()
            c.fill()
        }
    }
    SequentialAnimation {
        running: pu.visible && pu.beating && pu.bpm > 20 && !pu.still
        loops: Animation.Infinite
        onRunningChanged: if (!running) heart.scale = 1
        NumberAnimation { target: heart; property: "scale"; to: 1.2; duration: 90; easing.type: Easing.OutQuad }
        NumberAnimation { target: heart; property: "scale"; to: 1; duration: Math.max(120, Math.round(60000 / Math.max(30, pu.bpm)) * 0.45); easing.type: Easing.OutCubic }
        PauseAnimation { duration: Math.max(60, Math.round(60000 / Math.max(30, pu.bpm)) - 90 - Math.max(120, Math.round(60000 / Math.max(30, pu.bpm)) * 0.45)) }
    }
}
