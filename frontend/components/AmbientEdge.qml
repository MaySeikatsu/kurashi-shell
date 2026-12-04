import QtQuick
import "../core"

// W103 (docs/ux/time-and-weather.md "Ambient time"): the ambient claim drawn along the sheet's inner edge. Two shapes:
// - ring (the frame is on): round the window cut — `x0 y0 x1 y1 radius` in output px, the hole the frame's strips and the
//   carried bars share (FG.hole) — on the band just outside it, from 12 o'clock clockwise. Every window of the sheet draws
//   the whole ring translated by its `origin`; what lies outside the window is clipped, so the ring reads as one line.
// - line (no frame): a straight run in this item's own coordinates, `ax ay bx by` (a bar's inner edge), from a to b.
// A running span fills with its elapsed share over a faint track of the whole, with a small head at the tip ("the tick");
// a value holds; a mark is the whole edge, faint. An alert pulses (once every 900 ms), only with
// motion on — under reduced motion it is a steady highlight (Ma: no animation that is not asked for). It repaints only
// when the drawn length moves by a pixel; nothing is made while no claim is shown on the edge.
Canvas {
    id: ae
    // The hole as the sheet hands it round (FG.hole): [x0, y0, x1, y1, radius], output px.
    property var hole: [0, 0, 0, 0, 0]
    readonly property real x0: hole[0]
    readonly property real y0: hole[1]
    readonly property real x1: hole[2]
    readonly property real y1: hole[3]
    readonly property real radius: hole[4]
    property point origin: Qt.point(0, 0)
    // The output's size (output px): an edge of the hole with no sheet lies far off (FG.hole), so the ring is kept on
    // the screen — along the screen's own edge there.
    property real sw: 0
    property real sh: 0
    // Line mode: set `line` true and give the run in local px.
    property bool line: false
    property real ax: 0
    property real ay: 0
    property real bx: 0
    property real by: 0
    // The window is shown (a bar slid away draws nothing).
    property bool shown: true
    // Drawn for `clock.ambient = fill` too: a bar whose strip is clear (its groups float) has no ground to fill.
    property bool forFill: false

    readonly property bool want: (Ambient.edge || (forFill && Ambient.fill)) && shown && (line ? (bx !== ax || by !== ay) : (x1 > x0 && y1 > y0))
    visible: want
    renderStrategy: Canvas.Cooperative
    // (counted while it is on screen: the singleton's clock runs only for a renderer someone sees)
    readonly property bool counted: want
    onCountedChanged: Ambient.viewers += counted ? 1 : -1
    Component.onCompleted: if (counted) Ambient.viewers += 1
    Component.onDestruction: if (counted) Ambient.viewers -= 1

    // An alert draws half as thick again: the end is the one moment the edge should be seen at once.
    readonly property real w: Ambient.pulse ? Math.round(Ambient.lineW * 1.5) : Ambient.lineW
    // The ring's total length, for the share → px step.
    readonly property real total: line ? Math.hypot(bx - ax, by - ay) : ringLength()
    readonly property int drawn: want ? Math.round(Ambient.share * total) : -1
    onDrawnChanged: requestPaint()
    onWChanged: requestPaint()
    onWidthChanged: requestPaint()
    onHeightChanged: requestPaint()
    readonly property color ink: Ambient.color
    onInkChanged: requestPaint()
    readonly property bool isMark: Ambient.mark
    onIsMarkChanged: requestPaint()
    onX0Changed: requestPaint()
    onY0Changed: requestPaint()
    onX1Changed: requestPaint()
    onY1Changed: requestPaint()
    onOriginChanged: requestPaint()

    // The pulse: the whole line's opacity, only while an alert is shown and motion is on.
    readonly property bool pulsing: want && Ambient.pulse && Theme.stdMs > 0
    SequentialAnimation on opacity {
        running: ae.pulsing
        loops: Animation.Infinite
        onRunningChanged: if (!running) ae.opacity = 1
        NumberAnimation { to: 0.25; duration: 450; easing.type: Easing.InOutSine }
        NumberAnimation { to: 1; duration: 450; easing.type: Easing.InOutSine }
    }

    // The ring on the band: the hole grown by half the line, its corners by as much.
    function geo() {
        var h = w / 2
        var l = x0 - h, t = y0 - h, rr = x1 + h, b = y1 + h
        if (sw > 0) { l = Math.max(l, h); rr = Math.min(rr, sw - h) }
        if (sh > 0) { t = Math.max(t, h); b = Math.min(b, sh - h) }
        var r = Math.max(0, Math.min(radius + h, (rr - l) / 2, (b - t) / 2))
        return { l: l, t: t, rr: rr, b: b, r: r }
    }
    function ringLength() {
        if (!(x1 > x0 && y1 > y0)) return 0
        var g = geo()
        return 2 * (g.rr - g.l - 2 * g.r) + 2 * (g.b - g.t - 2 * g.r) + 2 * Math.PI * g.r
    }

    // Traces `len` px of the ring from 12 o'clock clockwise (output px less the origin), and returns the tip.
    function traceRing(ctx, len) {
        var g = geo(), ox = origin.x, oy = origin.y
        var cx = (g.l + g.rr) / 2
        var left = len, tip = { x: cx - ox, y: g.t - oy }
        ctx.moveTo(tip.x, tip.y)
        function seg(xA, yA, xB, yB) {
            if (left <= 0) return
            var L = Math.hypot(xB - xA, yB - yA), f = Math.min(1, left / Math.max(L, 0.0001))
            tip = { x: xA + (xB - xA) * f - ox, y: yA + (yB - yA) * f - oy }
            ctx.lineTo(tip.x, tip.y)
            left -= L
        }
        function arc(cxA, cyA, a0) {
            if (left <= 0 || g.r <= 0) return
            var L = Math.PI / 2 * g.r, f = Math.min(1, left / L), a1 = a0 + Math.PI / 2 * f
            ctx.arc(cxA - ox, cyA - oy, g.r, a0, a1, false)
            tip = { x: cxA + g.r * Math.cos(a1) - ox, y: cyA + g.r * Math.sin(a1) - oy }
            left -= L
        }
        seg(cx, g.t, g.rr - g.r, g.t)
        arc(g.rr - g.r, g.t + g.r, -Math.PI / 2)
        seg(g.rr, g.t + g.r, g.rr, g.b - g.r)
        arc(g.rr - g.r, g.b - g.r, 0)
        seg(g.rr - g.r, g.b, g.l + g.r, g.b)
        arc(g.l + g.r, g.b - g.r, Math.PI / 2)
        seg(g.l, g.b - g.r, g.l, g.t + g.r)
        arc(g.l + g.r, g.t + g.r, Math.PI)
        seg(g.l + g.r, g.t, cx, g.t)
        return tip
    }
    function trace(ctx, len) {
        if (!line) return traceRing(ctx, len)
        var f = total > 0 ? Math.min(1, len / total) : 0
        var tip = { x: ax + (bx - ax) * f, y: ay + (by - ay) * f }
        ctx.moveTo(ax, ay)
        ctx.lineTo(tip.x, tip.y)
        return tip
    }
    function css(c, a) {
        return "rgba(" + Math.round(c.r * 255) + "," + Math.round(c.g * 255) + "," + Math.round(c.b * 255) + "," + a + ")"
    }

    onPaint: {
        var ctx = getContext("2d")
        ctx.reset()
        if (!want || total <= 0) return
        ctx.lineWidth = w
        ctx.lineCap = "butt"
        ctx.lineJoin = "round"
        if (isMark) {
            // A mark: the whole edge, faint — something to know, nothing running.
            ctx.strokeStyle = css(ink, 0.55)
            ctx.beginPath()
            trace(ctx, total + 1)
            ctx.stroke()
            return
        }
        // The track: the whole span, faint, so the part still to come reads too.
        ctx.strokeStyle = css(ink, 0.18)
        ctx.beginPath()
        trace(ctx, total + 1)
        ctx.stroke()
        if (drawn <= 0) return
        ctx.strokeStyle = css(ink, 1)
        ctx.beginPath()
        var tip = trace(ctx, drawn)
        ctx.stroke()
        // The tick: a dot at the tip while the span still runs.
        if (drawn < total - 1) {
            ctx.fillStyle = css(ink, 1)
            ctx.beginPath()
            ctx.arc(tip.x, tip.y, w * 1.25, 0, 2 * Math.PI)
            ctx.fill()
        }
    }
}
