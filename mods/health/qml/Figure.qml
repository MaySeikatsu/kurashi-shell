import QtQuick
import qs.core
import qs.components
import "Health.js" as H

// One figure as a tile (W100): its name over a large tabular number with its unit, a hairline meter where the figure has
// a scale (or a micro chart, `series`), and its word (the band, the HRV status, the share of the goal). A stale figure is
// dimmed and says from when (Shōjiki); hidden (privacy) it reads "•••" and draws no meter. No box: the tiles stand on the
// card's ground, ruled by the hairline under them, so a row of them reads as one instrument.
Item {
    id: f
    property string metric: ""
    property var m: null             // `metrics.<id>`
    property real now: Date.now()
    property bool hidden: false
    property var series: null        // a micro chart: numbers or [minute, value] pairs
    property real seriesMax: 0       // the pairs' x range (1440 for a day)
    property bool big: false         // the panel's lead figure
    readonly property bool has: m !== null && m !== undefined && m.v !== undefined && m.v !== null
    readonly property bool stale: has && m.stale === true
    readonly property color ink: Theme.dataColor(H.hue(metric))
    readonly property real share: has && !hidden ? H.share(metric, m) : -1
    readonly property string valueText: hidden ? "•••" : H.value(metric, m, I18n.tr, Qt.locale())
    readonly property string wordText: hidden || !has ? "" : H.word(metric, m, I18n.tr)
    implicitWidth: Math.max(nameRow.implicitWidth, valueRow.implicitWidth, 96)
    implicitHeight: col.implicitHeight

    Accessible.role: Accessible.StaticText
    Accessible.name: hidden ? H.fill(I18n.tr("mod-health.ui.a11y.hidden"), { name: H.label(metric, I18n.tr) })
        : H.spoken(metric, has ? m : null, I18n.tr, Qt.locale(), now)

    Column {
        id: col
        width: f.width
        spacing: 2
        opacity: f.stale ? Theme.staleOpacity : 1
        Row {
            id: nameRow
            spacing: Theme.xs
            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: H.icon(f.metric)
                glyph: H.glyph(f.metric)
                size: Theme.fsLabel + 2
                color: f.ink
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: H.label(f.metric, I18n.tr)
                color: Theme.dim
                font.pixelSize: Theme.fsCaption
                font.letterSpacing: 0.3
                font.family: Theme.fam(text, Theme.families)
                elide: Text.ElideRight
                width: Math.min(implicitWidth, f.width - Theme.fsLabel - 2 - Theme.xs)
            }
        }
        Row {
            id: valueRow
            spacing: 3
            Fig {
                id: valueText
                text: f.valueText
                size: f.big ? Theme.fsDisplay + 4 : Theme.fsDisplay
            }
            Small {
                anchors.baseline: valueText.baseline
                visible: !f.hidden && f.has && text !== ""
                text: H.unit(f.metric, I18n.tr)
            }
        }
        // The meter: the share of the figure's scale, in its data colour, on a faint track.
        Item {
            width: f.width
            height: f.series ? Math.max(18, Theme.fs + 6) : 3
            visible: (f.share >= 0 || f.series) && !f.hidden
            Rectangle {
                visible: !f.series
                width: parent.width
                height: 2
                radius: 1
                color: Qt.alpha(Theme.outline, 0.45)
                Rectangle {
                    width: Math.max(2, parent.width * Math.max(0, f.share))
                    height: parent.height
                    radius: 1
                    color: f.ink
                }
            }
            Spark {
                visible: !!f.series
                anchors.fill: parent
                values: f.series || []
                xMax: f.seriesMax
                stroke: f.ink
                lineW: 1.25
                area: true
                markLast: true
            }
        }
        Text {
            width: f.width
            elide: Text.ElideRight
            text: f.hidden ? " " : !f.has ? I18n.tr("mod-health.ui.no_data")
                : f.stale ? H.fill(I18n.tr("mod-health.ui.from"), { age: H.ago(f.m.at_ms, f.now, I18n.tr) })
                : f.wordText !== "" ? f.wordText : " "
            color: f.stale ? Theme.fg : Theme.dim
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
        }
    }
}
