import QtQuick
import qs.core
import qs.components
import "Health.js" as H

// The panel's Trends (W100): small multiples of the last 28 days (`mod.health.trends`), one per figure, on one grid so
// their days line up: the figure's name, today's value, the line with a day without data left as a gap (never joined
// over), today marked as a dot, and the month's lowest and highest. Each chart says itself in words for a screen reader.
Column {
    id: tr
    required property var pane
    readonly property var t: pane.d.trends || ({})
    readonly property int cols: width >= 440 ? 2 : 1
    readonly property var items: [
        { id: "sleep_score", metric: "sleep_score", hue: 1 },
        { id: "sleep_hours", metric: "sleep_duration", hue: 1 },
        { id: "resting_hr", metric: "resting_hr", hue: 4 },
        { id: "hrv", metric: "hrv", hue: 1 },
        { id: "stress", metric: "stress", hue: 3 },
        { id: "body_battery", metric: "body_battery", hue: 2 },
        { id: "steps", metric: "steps", hue: 2 },
        { id: "vo2max", metric: "vo2max", hue: 2 }
    ]
    width: parent ? parent.width : 400
    spacing: Theme.pad
    function tx(k) { return I18n.tr(k) }
    function fmt(id, v) {
        if (v === null || v === undefined) return "—"
        if (id === "steps") return H.group(v, Qt.locale())
        if (id === "sleep_hours" || id === "vo2max") return Number(v).toFixed(1)
        return H.num(Math.round(v))
    }

    Heading {
        text: tr.tx("mod-health.ui.trends.title")
        aside: tr.t.from ? H.dateOf(tr.t.from, tr.tx) + " – " + H.dateOf(tr.t.to, tr.tx) : ""
    }
    Grid {
        id: grid
        width: parent.width
        columns: tr.cols
        columnSpacing: Theme.pad + Theme.xs
        rowSpacing: Theme.pad + Theme.xs
        Repeater {
            model: tr.items
            Column {
                id: cell
                required property var modelData
                readonly property var values: tr.t[modelData.id] || []
                readonly property var r: H.range(values)
                readonly property var lastV: H.last(values)
                width: Math.floor((grid.width - (tr.cols - 1) * grid.columnSpacing) / tr.cols)
                spacing: 2
                Accessible.role: Accessible.Graphic
                Accessible.name: H.fill(tr.tx("mod-health.ui.trends.a11y"), { name: tr.tx("mod-health.ui.trend." + modelData.id),
                    now: tr.fmt(modelData.id, lastV), low: tr.fmt(modelData.id, r[0]), high: tr.fmt(modelData.id, r[1]),
                    gaps: values.filter(function (v) { return v === null || v === undefined }).length })
                Item {
                    width: parent.width
                    height: name.implicitHeight
                    Small {
                        id: name
                        text: tr.tx("mod-health.ui.trend." + cell.modelData.id)
                    }
                    Fig {
                        anchors.right: parent.right
                        anchors.baseline: name.baseline
                        text: tr.pane.hidden ? "•••" : tr.fmt(cell.modelData.id, cell.lastV)
                    }
                }
                Spark {
                    width: parent.width
                    height: Math.max(34, Theme.fs * 2.6)
                    values: cell.values
                    stroke: Theme.dataColor(cell.modelData.hue)
                    markLast: true
                    area: true
                }
                Item {
                    width: parent.width
                    height: lowText.implicitHeight
                    Small {
                        id: lowText
                        text: H.fill(tr.tx("mod-health.ui.trends.range"), { low: tr.fmt(cell.modelData.id, cell.r[0]), high: tr.fmt(cell.modelData.id, cell.r[1]) })
                        tnum: true
                    }
                    Small {
                        anchors.right: parent.right
                        text: tr.tx("mod-health.ui.today")
                    }
                }
            }
        }
    }
}
