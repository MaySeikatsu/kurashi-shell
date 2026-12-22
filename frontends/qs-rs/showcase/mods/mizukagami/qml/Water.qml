import QtQuick

// The water: `scene` (an item that ends at the horizon, the water's upper edge) mirrored in it. `drop(x, y, strength)`
// sends a ring from a point of the water; the clock runs while a ring lives, else nothing is drawn (Ma).
ShaderEffect {
    id: w
    property Item over: null
    // Of `over`, in its own px; empty = all of it. The mirror starts at the part's foot.
    property rect part: Qt.rect(0, 0, 0, 0)
    property real radius: 0
    property bool moving: true
    property color deep: "#10202c"
    property color light: "#ffffff"
    property real glint: 1
    property int next: 0
    property real last: -10
    readonly property alias alive: beat.running

    property vector4d uSize: Qt.vector4d(width, height, part.height > 0 ? part.height : over ? over.height : 1, radius)
    property vector4d uDeep: Qt.vector4d(deep.r, deep.g, deep.b, deep.a)
    property vector4d uLight: Qt.vector4d(light.r, light.g, light.b, glint)
    property real uClock: 0
    property real uSwell: 1
    property real uSquash: 1.06
    property vector4d uR0
    property vector4d uR1
    property vector4d uR2
    property vector4d uR3
    property vector4d uR4
    property vector4d uR5
    property vector4d uR6
    property vector4d uR7
    property var scene: ShaderEffectSource {
        sourceItem: w.over
        sourceRect: w.part
        live: true
        smooth: true
    }
    fragmentShader: Qt.resolvedUrl("shaders/water.frag.qsb")

    function drop(x, y, strength) {
        if (!moving || !visible) return
        if (!beat.running) { uClock = 0; last = 0 }
        w["uR" + next] = Qt.vector4d(x, y, uClock, strength)
        next = (next + 1) % 8
        last = uClock
        beat.running = true
    }
    function calm() {
        beat.running = false
        for (var i = 0; i < 8; i++) w["uR" + i] = Qt.vector4d(0, 0, 0, 0)
    }
    onMovingChanged: if (!moving) calm()
    onVisibleChanged: if (!visible) calm()
    FrameAnimation {
        id: beat
        running: false
        onTriggered: {
            w.uClock += Math.min(0.05, frameTime)
            if (w.uClock - w.last > 4) w.calm()
        }
    }
}
