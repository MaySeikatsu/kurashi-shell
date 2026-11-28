import QtQuick
import qs.core
import qs.components
import "Health.js" as H

// The panel's Today (W100): the day ribbon in full with its hours and the words of its colours, the card's figures
// (`mods.health.card`) as tiles with today's or the month's micro chart, the day's notes as sentences, and live heart
// rate with its switch.
Column {
    id: t
    required property var pane
    readonly property var d: pane.d
    readonly property int cols: width >= 480 ? 3 : 2
    width: parent ? parent.width : 400
    spacing: Theme.pad + Theme.xs

    Ribbon {
        width: parent.width
        today: t.d.today || null
        nowMin: H.minuteOfDay(t.pane.now)
        legend: true
    }

    Grid {
        id: tiles
        width: parent.width
        columns: t.cols
        columnSpacing: Theme.pad + Theme.xs
        rowSpacing: Theme.pad
        Repeater {
            model: t.d.card || []
            Figure {
                required property var modelData
                readonly property var ser: H.seriesOf(modelData, t.d)
                width: Math.floor((tiles.width - (t.cols - 1) * tiles.columnSpacing) / t.cols)
                metric: modelData
                m: t.pane.figure(modelData)
                now: t.pane.now
                series: ser ? ser.values : null
                seriesMax: ser ? ser.xMax : 0
            }
        }
    }

    Column {
        width: parent.width
        spacing: Theme.gap
        visible: ((t.d.today || {}).notes || []).length > 0
        Heading { text: I18n.tr("mod-health.ui.notes.today") }
        Notes { width: parent.width; notes: (t.d.today || {}).notes || []; ink: Theme.dataColor(2) }
    }

    Column {
        width: parent.width
        spacing: Theme.gap
        Heading {
            text: I18n.tr("mod-health.action.live")
            aside: (t.pane.lv.live || {}).why === "hours" ? H.fill(I18n.tr("mod-health.ui.live.hours"), {
                from: H.minHm(((t.pane.lv.live || {}).hours || [0, 0])[0]), to: H.minHm(((t.pane.lv.live || {}).hours || [0, 0])[1]) }) : ""
        }
        LiveRow { width: parent.width; live: t.pane.lv.live || ({}) }
    }
}
