import QtQuick
import qs.core

// A few bars that dance with the voice (the glance, the tile, the compact face): the newest level in the middle, the
// older ones to the sides, each on the motion profile's spring. Writing (`busy`), they ripple in turn; motion off, they
// stand at the level now. Driven by the level's changes, not by a timer (Ma).
Row {
    id: bars
    property real level: 0
    property bool live: false
    property bool busy: false
    property int count: 5
    property real barH: Theme.iconSize
    property color tint: Theme.accent
    spacing: Math.max(1, Math.round(barH / 9))
    readonly property bool still: Theme.motionKind === "none" || Theme.tok("motion.profile", "") === "reduced"
    readonly property bool moving: !still && visible

    property var hist: []
    onLevelChanged: {
        if (!live || !visible) return
        var h = hist.slice(0, Math.ceil(count / 2))
        h.unshift(Math.max(0, Math.min(1, level)))
        hist = h
    }
    onLiveChanged: if (!live) hist = []
    property real wave: 0
    NumberAnimation on wave {
        running: bars.busy && bars.moving
        from: 0; to: 1
        loops: Animation.Infinite
        duration: Theme.emphMs * 3
    }

    Repeater {
        model: bars.count
        delegate: Rectangle {
            required property int index
            readonly property int age: Math.abs(index - Math.floor(bars.count / 2))
            readonly property real v: bars.busy
                ? 0.35 + 0.5 * Math.max(0, Math.sin((bars.wave - index / bars.count) * Math.PI * 2))
                : bars.live ? 0.18 + 0.82 * (age < bars.hist.length ? bars.hist[age] : 0) * (1 - age * 0.12) : 0.25
            property real h: Math.max(width, bars.barH * v)
            Behavior on h { enabled: bars.moving && !bars.busy; SpringAnimation { spring: Theme.spring * 1.6; damping: Theme.damping } }
            anchors.verticalCenter: parent.verticalCenter
            width: Math.max(2, Math.round(bars.barH / 6))
            height: h
            radius: width / 2
            color: bars.tint
            opacity: bars.live || bars.busy ? 1 : 0.6
        }
    }
    Accessible.ignored: true
}
