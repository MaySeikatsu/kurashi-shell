import QtQuick
import qs.core

// A sparkline (W100): a series as one line, nulls as gaps (a day without data is not drawn as a guess, Shōjiki). The values
// are numbers or `[x, y]` pairs on `xMax` (a day's minutes). Optional: a shaded `band` [lo, hi] (HRV's usual range), a
// soft area under the line, the last point marked (today), a dashed `ref` level (an average). It paints only when its data
// or size changes (Ma); its colour comes from the caller (a data token).
Canvas {
    id: sp
    property var values: []
    property real xMax: 0            // > 0: the values are [x, y] pairs on 0..xMax
    property var lo: null            // fixed scale (else the data's own, with a little air)
    property var hi: null
    property var band: null          // [lo, hi]: shaded behind the line
    property var ref: null           // a dashed level
    property color stroke: Theme.dataColor(1)
    property real lineW: 1.5
    property bool area: false
    property bool markLast: false
    property bool dots: false        // every point as a dot (a short series)
    renderStrategy: Canvas.Cooperative

    readonly property var scale: {
        var r = [Infinity, -Infinity]
        var vs = sp.values || []
        for (var i = 0; i < vs.length; i++) {
            var v = vs[i]
            if (v === null || v === undefined) continue
            if (Array.isArray(v)) v = v[1]
            if (v === null || v === undefined) continue
            if (v < r[0]) r[0] = v
            if (v > r[1]) r[1] = v
        }
        if (sp.band) { r[0] = Math.min(r[0], sp.band[0]); r[1] = Math.max(r[1], sp.band[1]) }
        if (r[0] === Infinity) r = [0, 1]
        var air = (r[1] - r[0]) * 0.12 || 1
        return [sp.lo !== null ? sp.lo : r[0] - air, sp.hi !== null ? sp.hi : r[1] + air]
    }
    onValuesChanged: requestPaint()
    onBandChanged: requestPaint()
    onStrokeChanged: requestPaint()
    onWidthChanged: requestPaint()
    onHeightChanged: requestPaint()

    onPaint: {
        var ctx = getContext("2d")
        ctx.reset()
        var vs = sp.values || []
        var n = vs.length
        if (n === 0 || width <= 0 || height <= 0) return
        var pad = Math.max(sp.lineW, sp.markLast || sp.dots ? 3 : 1)
        var w = width - 2 * pad, h = height - 2 * pad
        var lo = sp.scale[0], hi = sp.scale[1], span = (hi - lo) || 1
        function X(i, v) { return pad + (sp.xMax > 0 ? (v[0] / sp.xMax) * w : (n === 1 ? w / 2 : (i / (n - 1)) * w)) }
        function Y(y) { return pad + h - ((y - lo) / span) * h }
        function yOf(v) { return Array.isArray(v) ? v[1] : v }
        if (sp.band) {
            ctx.fillStyle = Qt.alpha(sp.stroke, 0.14)
            var b0 = Y(sp.band[1]), b1 = Y(sp.band[0])
            ctx.fillRect(pad, b0, w, Math.max(1, b1 - b0))
        }
        if (sp.ref !== null) {
            ctx.strokeStyle = Qt.alpha(Theme.dim, 0.6)
            ctx.lineWidth = 1
            ctx.setLineDash([2, 3])
            ctx.beginPath()
            ctx.moveTo(pad, Math.round(Y(sp.ref)) + 0.5)
            ctx.lineTo(pad + w, Math.round(Y(sp.ref)) + 0.5)
            ctx.stroke()
            ctx.setLineDash([])
        }
        // The runs between gaps, each its own path.
        var runs = [], run = []
        for (var i = 0; i < n; i++) {
            var v = vs[i]
            var y = yOf(v)
            if (y === null || y === undefined) { if (run.length) runs.push(run); run = []; continue }
            run.push([X(i, Array.isArray(v) ? v : [i, v]), Y(y)])
        }
        if (run.length) runs.push(run)
        ctx.lineJoin = "round"
        ctx.lineCap = "round"
        for (var r = 0; r < runs.length; r++) {
            var pts = runs[r]
            if (sp.area && pts.length > 1) {
                ctx.beginPath()
                ctx.moveTo(pts[0][0], pad + h)
                for (var a = 0; a < pts.length; a++) ctx.lineTo(pts[a][0], pts[a][1])
                ctx.lineTo(pts[pts.length - 1][0], pad + h)
                ctx.closePath()
                ctx.fillStyle = Qt.alpha(sp.stroke, 0.16)
                ctx.fill()
            }
            ctx.strokeStyle = sp.stroke
            ctx.lineWidth = sp.lineW
            ctx.beginPath()
            ctx.moveTo(pts[0][0], pts[0][1])
            for (var p = 1; p < pts.length; p++) ctx.lineTo(pts[p][0], pts[p][1])
            if (pts.length === 1) ctx.lineTo(pts[0][0] + 0.1, pts[0][1])
            ctx.stroke()
            if (sp.dots) {
                ctx.fillStyle = sp.stroke
                for (var d = 0; d < pts.length; d++) {
                    ctx.beginPath()
                    ctx.arc(pts[d][0], pts[d][1], 1.8, 0, 2 * Math.PI)
                    ctx.fill()
                }
            }
        }
        if (sp.markLast && runs.length) {
            var lr = runs[runs.length - 1], lp = lr[lr.length - 1]
            ctx.fillStyle = sp.stroke
            ctx.beginPath()
            ctx.arc(lp[0], lp[1], 2.6, 0, 2 * Math.PI)
            ctx.fill()
        }
    }
}
