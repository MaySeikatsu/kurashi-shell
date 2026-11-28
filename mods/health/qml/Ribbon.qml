import QtQuick
import qs.core
import "Health.js" as H

// The day ribbon (W100, the health views' signature): today's 24 hours on one line. Under it all, the night's sleep (from
// midnight to waking) as a cool wash; along the foot, stress as a band of 15-minute cells whose warmth is its band (rest
// cool, then low, medium, high ever warmer); over it, Body Battery as a line; along the top, the calendar's busy blocks
// and the day's activities; a now marker, and past the last sync nothing at all (no figure is drawn that is not there,
// Shōjiki). `today` is `mod.health.today`. The hour labels and the legend are text under the canvas, so they take the
// look's fonts; `compact` (the peek, the desk) leaves them out. It paints on data, size or the now minute (Ma: the caller's
// clock runs only while it shows).
Item {
    id: rb
    property var today: null
    property real nowMin: -1
    property bool compact: false
    property bool hidden: false      // privacy: the shapes stay, the figures go (the ribbon has none)
    readonly property bool has: today !== null && today !== undefined && today.date !== undefined
    property bool legend: false      // the panel: the words of the ribbon's colours under the hours
    implicitHeight: canvas.height + (compact ? 0 : hours.height + Theme.xs) + (legend ? key.height + Theme.xs : 0)

    function tr(k) { return I18n.tr(k) }
    // What the ribbon shows, said (a11y): the night, the stress, the energy, the busy time.
    readonly property string summary: {
        if (!has) return tr("mod-health.ui.ribbon.empty")
        var parts = []
        if (today.wake_min !== undefined && today.wake_min !== null) parts.push(H.fill(tr("mod-health.ui.ribbon.a11y.woke"), { time: H.minHm(today.wake_min) }))
        if (today.stress_avg !== undefined) parts.push(H.fill(tr("mod-health.ui.ribbon.a11y.stress"), { avg: today.stress_avg, max: today.stress_max }))
        var bb = H.last(today.body_battery || [])
        if (bb) parts.push(H.fill(tr("mod-health.ui.ribbon.a11y.battery"), { v: bb[1] }))
        var busy = (today.busy || []).length
        if (busy > 0) parts.push(H.fill(tr("mod-health.ui.ribbon.a11y.busy"), { n: busy }))
        parts.push(H.fill(tr("mod-health.ui.ribbon.a11y.until"), { time: H.minHm(today.until_min || 0) }))
        return parts.join("; ")
    }
    Accessible.role: Accessible.Graphic
    Accessible.name: summary

    Canvas {
        id: canvas
        width: rb.width
        height: rb.compact ? Math.max(22, Theme.fs * 2) : Math.max(52, Theme.fs * 4)
        renderStrategy: Canvas.Cooperative
        readonly property var deps: [rb.today, rb.nowMin, Theme.darkScheme, Theme.dataColor(1), Theme.dataColor(2), Theme.dataColor(3), Theme.fg]
        onDepsChanged: requestPaint()
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onPaint: {
            var ctx = getContext("2d")
            ctx.reset()
            var W = width, Hh = height
            if (W <= 0) return
            var X = function (m) { return Math.round(m / 1440 * W) }
            var top = rb.compact ? 3 : 5          // the lane of busy blocks and activities
            var foot = rb.compact ? 5 : 9         // the stress band
            var y0 = top + 2, y1 = Hh - foot - 2   // the battery's field
            // The day's track, faint: the hours that are there.
            ctx.fillStyle = Qt.alpha(Theme.outline, 0.22)
            ctx.fillRect(0, Hh - foot, W, foot)
            if (!rb.has) return
            var t = rb.today
            var until = t.until_min || 0
            // The night: midnight to waking.
            if (t.wake_min !== undefined && t.wake_min !== null && t.wake_min > 0) {
                ctx.fillStyle = Qt.alpha(Theme.dataColor(1), Theme.darkScheme ? 0.13 : 0.10)
                ctx.fillRect(0, 0, X(t.wake_min), Hh - foot)
            }
            // Stress: one cell per sample, its band's warmth.
            var st = t.stress || []
            for (var i = 0; i < st.length; i++) {
                var m = st[i][0], v = st[i][1]
                var next = i + 1 < st.length ? st[i + 1][0] : Math.min(m + 15, until)
                var c = v <= 25 ? Qt.alpha(Theme.dataColor(1), 0.45)
                    : v <= 50 ? Qt.alpha(Theme.dataColor(3), 0.40)
                    : v <= 75 ? Qt.alpha(Theme.dataColor(3), 0.72) : Theme.dataColor(3)
                ctx.fillStyle = c
                ctx.fillRect(X(m), Hh - foot, Math.max(1, X(next) - X(m)), foot)
            }
            // Busy blocks (the calendar) and activities, along the top.
            var busy = t.busy || []
            ctx.fillStyle = Qt.alpha(Theme.fg, 0.38)
            for (var b = 0; b < busy.length; b++) ctx.fillRect(X(busy[b][0]), 0, Math.max(2, X(busy[b][1]) - X(busy[b][0])), top)
            var acts = t.activities || []
            ctx.fillStyle = Theme.dataColor(4)
            for (var a = 0; a < acts.length; a++) ctx.fillRect(X(acts[a][0]), 0, Math.max(2, X(acts[a][1]) - X(acts[a][0])), top)
            // Body Battery: a line over the day, a soft wash under it.
            var bb = t.body_battery || []
            if (bb.length > 1) {
                var Y = function (val) { return y1 - (val / 100) * (y1 - y0) }
                ctx.beginPath()
                ctx.moveTo(X(bb[0][0]), y1)
                for (var k = 0; k < bb.length; k++) ctx.lineTo(X(bb[k][0]), Y(bb[k][1]))
                ctx.lineTo(X(bb[bb.length - 1][0]), y1)
                ctx.closePath()
                ctx.fillStyle = Qt.alpha(Theme.dataColor(2), 0.14)
                ctx.fill()
                ctx.beginPath()
                ctx.moveTo(X(bb[0][0]), Y(bb[0][1]))
                for (var j = 1; j < bb.length; j++) ctx.lineTo(X(bb[j][0]), Y(bb[j][1]))
                ctx.strokeStyle = Theme.dataColor(2)
                ctx.lineWidth = rb.compact ? 1.25 : 1.75
                ctx.lineJoin = "round"
                ctx.stroke()
                var lb = bb[bb.length - 1]
                ctx.fillStyle = Theme.dataColor(2)
                ctx.beginPath()
                ctx.arc(X(lb[0]), Y(lb[1]), rb.compact ? 2 : 2.6, 0, 2 * Math.PI)
                ctx.fill()
            }
            // Hour ticks: every six hours, a hairline through the field.
            if (!rb.compact) {
                ctx.fillStyle = Qt.alpha(Theme.outline, 0.55)
                for (var hr = 6; hr < 24; hr += 6) ctx.fillRect(X(hr * 60), top + 1, 1, Hh - top - 1)
            }
            // Now: a line in the ink, past the last sync the day is still to come.
            if (rb.nowMin >= 0 && rb.nowMin <= 1440) {
                var nx = Math.min(W - 1, X(rb.nowMin))
                if (nx > X(until) + 2) {
                    ctx.strokeStyle = Qt.alpha(Theme.fg, 0.35)
                    ctx.setLineDash([1, 2])
                    ctx.lineWidth = 1
                    ctx.beginPath()
                    ctx.moveTo(X(until) + 0.5, Hh - foot / 2)
                    ctx.lineTo(nx, Hh - foot / 2)
                    ctx.stroke()
                    ctx.setLineDash([])
                }
                ctx.fillStyle = Theme.fg
                ctx.fillRect(nx, 0, rb.compact ? 1 : 1.5, Hh)
            }
        }
    }
    // The hours under the ribbon: 0, 6, 12, 18, 24, in the caption's face.
    Item {
        id: hours
        visible: !rb.compact
        y: canvas.height + Theme.xs
        width: rb.width
        height: visible ? Math.ceil(capM.height) : 0
        FontMetrics { id: capM; font.pixelSize: Theme.fsCaption; font.family: Theme.families[0] }
        Repeater {
            model: [0, 6, 12, 18, 24]
            Small {
                required property var modelData
                required property int index
                x: index === 0 ? 0 : index === 4 ? rb.width - width : Math.round(rb.width * modelData / 24 - width / 2)
                text: H.pad2(modelData % 24 === 0 && index === 4 ? 24 : modelData) + ":00"
                tnum: true
            }
        }
    }
    // The legend: each colour with its word (a colour never stands alone, docs/ux/health.md "Keyboard + a11y").
    Flow {
        id: key
        visible: rb.legend
        y: hours.y + hours.height + Theme.xs
        width: rb.width
        spacing: Theme.pad
        Repeater {
            model: [
                { c: Qt.alpha(Theme.dataColor(1), 0.45), k: "mod-health.ui.ribbon.sleep", line: false },
                { c: Theme.dataColor(3), k: "mod-health.ui.ribbon.stress", line: false },
                { c: Theme.dataColor(2), k: "mod-health.ui.ribbon.battery", line: true },
                { c: Qt.alpha(Theme.fg, 0.38), k: "mod-health.ui.ribbon.busy", line: false },
                { c: Theme.dataColor(4), k: "mod-health.ui.ribbon.activity", line: false }
            ]
            Row {
                required property var modelData
                spacing: Theme.xs
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: modelData.line ? 12 : 8
                    height: modelData.line ? 2 : 8
                    radius: modelData.line ? 1 : 2
                    color: modelData.c
                }
                Small {
                    text: I18n.tr(modelData.k)
                }
            }
        }
    }
}
