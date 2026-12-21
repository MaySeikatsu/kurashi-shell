pragma Singleton
import QtQuick
import Quickshell
import "../core"

// The fixed measures of a touch layout, in one place (docs/ux/mobile.md "Common measures"; a `touch` density of the
// daemon's would replace them, CONTRACT-CHANGE 904), the thresholds of the gestures, and whether a finger or a key was
// used last: the focus is drawn only after a key.
Singleton {
    id: t
    readonly property int target: 44
    readonly property int statusH: 32
    readonly property int pillH: 24
    readonly property int key: 48
    readonly property int row: 56
    readonly property int bar: 52
    readonly property int maxW: 840
    function side(cls) { return cls === "deck" ? 12 : 16 }

    readonly property int slop: 8
    readonly property int flick: 400        // px/s: faster than this, the way the finger went decides
    readonly property real openAt: 0.4
    readonly property int holdPx: 72
    readonly property int holdMs: 180
    readonly property int sidePx: 60
    readonly property int pressMs: 450

    property bool keys: false

    // ---- the focus, moved by the arrows (a D-pad): the nearest thing that takes it, in that direction ----
    function each(item, fn) {
        if (!item || !item.visible || item.enabled === false) return
        if (item.activeFocusOnTab === true && item.width > 0 && item.height > 0) fn(item)
        if (item.leafFocus === true) return
        var c = item.children
        for (var i = 0; i < c.length; i++) each(c[i], fn)
    }
    function first(root) {
        var top = null
        each(root, function (it) { var p = it.mapToItem(root, 0, 0), s = p.y * 100 + p.x; if (top === null || s < top.s) top = { it: it, s: s } })
        if (top) top.it.forceActiveFocus()
    }
    function move(root, key) {
        keys = true
        var dx = key === Qt.Key_Left ? -1 : key === Qt.Key_Right ? 1 : 0
        var dy = key === Qt.Key_Up ? -1 : key === Qt.Key_Down ? 1 : 0
        var list = [], cur = null
        each(root, function (it) {
            var p = it.mapToItem(root, 0, 0)
            var r = { it: it, x: p.x, y: p.y, w: it.width, h: it.height }
            if (it.activeFocus) cur = r
            else list.push(r)
        })
        if (list.length === 0) return false
        if (cur === null) { list.sort(function (a, b) { return a.y - b.y || a.x - b.x }); list[0].it.forceActiveFocus(); return true }
        var best = null, score = 1e9
        var cx = cur.x + cur.w / 2, cy = cur.y + cur.h / 2
        for (var i = 0; i < list.length; i++) {
            var r = list[i], along, across
            if (dx !== 0) {
                along = dx > 0 ? r.x - (cur.x + cur.w) : cur.x - (r.x + r.w)
                across = Math.max(0, r.y - (cur.y + cur.h), cur.y - (r.y + r.h)) * 4 + Math.abs(r.y + r.h / 2 - cy) * 0.2
            } else {
                along = dy > 0 ? r.y - (cur.y + cur.h) : cur.y - (r.y + r.h)
                across = Math.max(0, r.x - (cur.x + cur.w), cur.x - (r.x + r.w)) * 2 + Math.abs(r.x + r.w / 2 - cx) * 0.2
            }
            if (along < -4) continue
            var s = Math.max(0, along) + across
            if (s < score) { score = s; best = r }
        }
        if (best === null) return false
        best.it.forceActiveFocus()
        reveal(best.it)
        return true
    }
    // A focused thing inside a scrolling view is brought into it.
    function reveal(it) {
        for (var p = it.parent; p; p = p.parent) {
            if (p.contentY === undefined || p.contentItem === undefined || p.flicking === undefined) continue
            var q = it.mapToItem(p.contentItem, 0, 0), m = 12
            if (p.contentHeight > p.height) {
                if (q.y - m < p.contentY) p.contentY = Math.max(0, q.y - m)
                else if (q.y + it.height + m > p.contentY + p.height)
                    p.contentY = Math.min(p.contentHeight - p.height, q.y + it.height + m - p.height)
            }
            if (p.contentWidth > p.width) {
                if (q.x - m < p.contentX) p.contentX = Math.max(p.originX, q.x - m)
                else if (q.x + it.width + m > p.contentX + p.width)
                    p.contentX = Math.min(p.originX + p.contentWidth - p.width, q.x + it.width + m - p.width)
            }
        }
    }
    // The keys every surface shares, once its focused control left them alone: true when one was used.
    function arrow(root, event) {
        if (event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return false
        switch (event.key) {
        case Qt.Key_Left: case Qt.Key_Right: case Qt.Key_Up: case Qt.Key_Down:
            move(root, event.key)
            return true
        }
        return false
    }

    // ---- for the tests: what under `root` takes a press and is smaller than a fingertip ----
    // [{what, w, h}]; an area marked `edge` (the bars) or `letter` (the keyboard's letters) is an agreed exception.
    function small(root) {
        var out = []
        var walk = function (it) {
            if (!it || !it.visible || it.enabled === false || it.opacity === 0) return
            if (it.pressedButtons !== undefined && it.containsMouse !== undefined && it.edge !== true && it.letter !== true
                && it.width > 0 && it.height > 0 && (it.width < t.target - 0.5 || it.height < t.target - 0.5))
                out.push({ what: String(it.parent).split("(")[0],
                           w: Math.round(it.width), h: Math.round(it.height) })
            for (var i = 0; i < it.children.length; i++) walk(it.children[i])
        }
        walk(root)
        return out
    }
}
