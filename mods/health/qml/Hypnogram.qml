import QtQuick
import qs.core
import "Health.js" as H

// Last night's stages as a hypnogram (W100): four lanes, awake on top and deep at the foot, each stretch a bar in its
// lane joined to the next by a hairline step, so the night reads as one line falling into deep sleep and climbing out.
// The lanes' names are text on the left, the night's start and end under it. `stages` is `[[kind, from_min, to_min]]`
// from the night's start (`sleep.stages`). It paints on data and size only.
Item {
    id: hy
    property var stages: []
    property real startMs: 0
    property real endMs: 0
    readonly property var kinds: ["awake", "rem", "light", "deep"]
    readonly property real labelW: Math.max(awakeM.advanceWidth, remM.advanceWidth, lightM.advanceWidth, deepM.advanceWidth) + Theme.gap
    implicitHeight: canvas.height + Theme.xs + Math.ceil(capM.height)

    function laneColor(i) {
        return i === 0 ? Theme.dataColor(3) : i === 1 ? Theme.dataColor(2) : i === 2 ? Qt.alpha(Theme.dataColor(1), 0.6) : Theme.dataColor(1)
    }
    FontMetrics { id: capM; font.pixelSize: Theme.fsCaption; font.family: Theme.families[0] }
    TextMetrics { id: awakeM; font: capM.font; text: I18n.tr("mod-health.ui.stage.awake") }
    TextMetrics { id: remM; font: capM.font; text: I18n.tr("mod-health.ui.stage.rem") }
    TextMetrics { id: lightM; font: capM.font; text: I18n.tr("mod-health.ui.stage.light") }
    TextMetrics { id: deepM; font: capM.font; text: I18n.tr("mod-health.ui.stage.deep") }

    Repeater {
        model: hy.kinds
        Small {
            required property var modelData
            required property int index
            y: Math.round(canvas.lane * index + (canvas.lane - height) / 2)
            text: I18n.tr("mod-health.ui.stage." + modelData)
        }
    }
    Canvas {
        id: canvas
        x: hy.labelW
        width: hy.width - hy.labelW
        height: Math.max(64, Theme.fs * 5.5)
        readonly property real lane: height / 4
        renderStrategy: Canvas.Cooperative
        readonly property var deps: [hy.stages, Theme.dataColor(1), Theme.dataColor(2), Theme.dataColor(3), Theme.outline]
        onDepsChanged: requestPaint()
        onWidthChanged: requestPaint()
        onPaint: {
            var ctx = getContext("2d")
            ctx.reset()
            var st = hy.stages || []
            if (!st.length || width <= 0) return
            var total = st[st.length - 1][2] || 1
            var X = function (m) { return m / total * width }
            // The lanes' guides.
            ctx.fillStyle = Qt.alpha(Theme.outline, 0.25)
            for (var g = 0; g < 4; g++) ctx.fillRect(0, Math.round(lane * g + lane / 2), width, 1)
            var barH = Math.max(6, Math.round(lane * 0.62))
            var prev = null
            for (var i = 0; i < st.length; i++) {
                var l = H.lane(st[i][0])
                var x0 = X(st[i][1]), x1 = X(st[i][2])
                var yc = lane * l + lane / 2
                if (prev !== null && prev.l !== l) {
                    ctx.fillStyle = Qt.alpha(Theme.outline, 0.9)
                    var ya = Math.min(prev.y, yc), yb = Math.max(prev.y, yc)
                    ctx.fillRect(Math.round(x0), ya, 1, yb - ya)
                }
                ctx.fillStyle = hy.laneColor(l)
                ctx.beginPath()
                var w = Math.max(1.5, x1 - x0)
                var r = Math.min(2, w / 2, barH / 2)
                ctx.roundedRect(x0, yc - barH / 2, w, barH, r, r)
                ctx.fill()
                prev = { l: l, y: yc }
            }
        }
    }
    Small {
        x: canvas.x
        y: canvas.height + Theme.xs
        visible: hy.startMs > 0
        text: H.hhmm(hy.startMs)
        tnum: true
    }
    Small {
        anchors.right: parent.right
        y: canvas.height + Theme.xs
        visible: hy.endMs > 0
        text: H.hhmm(hy.endMs)
        tnum: true
    }
}
