import QtQuick
import qs.core

// An activity's route as a line (W100, docs/ux/health.md Tier 3 "Last run in full"): no map tiles (keyless and private),
// the way itself in its own proportions, each stretch in the colour of the heart-rate zone it was run in, the start an
// open ring and the end a dot. `route` is `[[x, y]]` (0..1, the daemon's), `hr` the heart rate along it (its own count of
// samples, spread over the route), `zones` the lower bounds of zones 1–5 and the maximum (`mod.health.zones`). It
// paints on data and size only.
Canvas {
    id: ro
    property var route: []
    property var hr: []
    property var zones: []
    renderStrategy: Canvas.Cooperative
    readonly property var deps: [route, hr, zones, Theme.dataColor(1), Theme.dataColor(3), Theme.error]
    onDepsChanged: requestPaint()
    onWidthChanged: requestPaint()
    onHeightChanged: requestPaint()

    function zoneOf(bpm) {
        var z = 0
        for (var i = 0; i < 5 && i < ro.zones.length; i++) if (bpm >= ro.zones[i]) z = i + 1
        return z
    }
    function zoneColor(z) {
        return z <= 0 ? Theme.dim : z === 5 ? Theme.error : Theme.dataColor(z)
    }
    onPaint: {
        var ctx = getContext("2d")
        ctx.reset()
        var pts = ro.route || []
        if (pts.length < 2 || width <= 0 || height <= 0) return
        var minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity
        for (var i = 0; i < pts.length; i++) {
            minX = Math.min(minX, pts[i][0]); maxX = Math.max(maxX, pts[i][0])
            minY = Math.min(minY, pts[i][1]); maxY = Math.max(maxY, pts[i][1])
        }
        var pad = 8
        var sx = (width - 2 * pad) / Math.max(1e-6, maxX - minX), sy = (height - 2 * pad) / Math.max(1e-6, maxY - minY)
        var k = Math.min(sx, sy)
        var ox = (width - (maxX - minX) * k) / 2, oy = (height - (maxY - minY) * k) / 2
        var P = function (p) { return [ox + (p[0] - minX) * k, oy + (maxY - p[1]) * k] }
        // A faint underlay, so a crossing of the way reads as one.
        ctx.lineJoin = "round"
        ctx.lineCap = "round"
        ctx.strokeStyle = Qt.alpha(Theme.outline, 0.5)
        ctx.lineWidth = 6
        ctx.beginPath()
        var a = P(pts[0])
        ctx.moveTo(a[0], a[1])
        for (var j = 1; j < pts.length; j++) { var q = P(pts[j]); ctx.lineTo(q[0], q[1]) }
        ctx.stroke()
        // The way in zones.
        var hr = ro.hr || []
        ctx.lineWidth = 3
        for (var s = 1; s < pts.length; s++) {
            var bpm = hr.length ? hr[Math.min(hr.length - 1, Math.floor(s / (pts.length - 1) * (hr.length - 1)))] : 0
            ctx.strokeStyle = ro.zoneColor(ro.zoneOf(bpm))
            var p0 = P(pts[s - 1]), p1 = P(pts[s])
            ctx.beginPath()
            ctx.moveTo(p0[0], p0[1])
            ctx.lineTo(p1[0], p1[1])
            ctx.stroke()
        }
        var st = P(pts[0]), en = P(pts[pts.length - 1])
        ctx.lineWidth = 2
        ctx.strokeStyle = Theme.fg
        ctx.fillStyle = Theme.surface
        ctx.beginPath()
        ctx.arc(st[0], st[1], 4.5, 0, 2 * Math.PI)
        ctx.fill()
        ctx.stroke()
        ctx.fillStyle = Theme.fg
        ctx.beginPath()
        ctx.arc(en[0], en[1], 3.5, 0, 2 * Math.PI)
        ctx.fill()
    }
}
