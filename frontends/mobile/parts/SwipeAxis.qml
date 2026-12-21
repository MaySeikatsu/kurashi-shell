import QtQuick
import "../state"

// A pressed drag along one axis, in px from where it began, with the speed it was let go at (px/s over the last 80 ms: a
// finger that rested has none). The finger stays with the surface it began on, so a bar can move a sheet of another
// window. Touch and mouse alike.
DragHandler {
    id: h
    property bool vertical: true
    property bool both: false
    signal began()
    signal moved(real d, real across)
    signal ended(real d, real v)
    property var trail: []
    target: null
    dragThreshold: Touch.slop
    xAxis.enabled: both || !vertical
    yAxis.enabled: both || vertical
    // (functions: a binding would still hold the value of the move before in the change's own handler)
    function along() { return vertical ? activeTranslation.y : activeTranslation.x }
    function across() { return vertical ? activeTranslation.x : activeTranslation.y }
    property real last: 0
    function note() {
        var now = Date.now()
        trail.push({ t: now, d: along() })
        while (trail.length > 2 && now - trail[0].t > 80) trail.shift()
        last = along()
    }
    function speed() {
        if (trail.length < 2) return 0
        var a = trail[0], b = trail[trail.length - 1]
        if (Date.now() - b.t > 80 || b.t - a.t < 4) return 0
        return (b.d - a.d) * 1000 / (b.t - a.t)
    }
    onActiveChanged: {
        if (active) { trail = []; last = 0; Touch.keys = false; began() }
        else ended(last, speed())       // (the translation is already 0 here)
    }
    onActiveTranslationChanged: if (active) { note(); moved(last, across()) }
}
