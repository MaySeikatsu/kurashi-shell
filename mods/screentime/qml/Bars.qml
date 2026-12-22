import QtQuick
import qs.core
import qs.kit
import "ScreenTime.js" as S

// A bar chart of screen time (W104): one bar per hour of a day or per day of a week, each a stack of the week's top apps
// in their colours with the rest in a neutral ink (`segs: [{ms, rank}]`, bottom up; rank 5 = the accent, the hours), a dashed line at the average when
// given, a label under every bar that has one. Keyboard: the chart is one stop; Left and Right pick a bar (said with its
// time), Return or Space opens it (`opened(index)`). A future day is drawn hollow.
Item {
    id: chart
    // [{label, say, total, segs: [{ms, rank}], future}]
    property var bars: []
    property real avg: 0
    property bool interactive: false
    property int current: -1
    property real barGap: bars.length > 12 ? 2 : 6
    signal opened(int index)
    readonly property real peak: {
        var m = chart.avg
        for (var i = 0; i < chart.bars.length; i++) m = Math.max(m, chart.bars[i].total || 0)
        return Math.max(m, 60000)
    }
    readonly property real plotH: height - labels.height - Theme.xs
    activeFocusOnTab: interactive
    Accessible.role: Accessible.Chart
    Accessible.name: current >= 0 && bars[current] ? bars[current].say : I18n.tr("mod-screentime.ui.chart")
    Keys.onLeftPressed: if (bars.length) current = Math.max(0, current < 0 ? bars.length - 1 : current - 1)
    Keys.onRightPressed: if (bars.length) current = Math.min(bars.length - 1, current + 1)
    Keys.onReturnPressed: if (current >= 0) opened(current)
    Keys.onSpacePressed: if (current >= 0) opened(current)
    onActiveFocusChanged: if (!activeFocus) current = -1

    Row {
        id: plot
        width: parent.width
        height: chart.plotH
        spacing: chart.barGap
        Repeater {
            model: chart.bars
            Item {
                id: slot
                required property var modelData
                required property int index
                width: (plot.width - chart.barGap * (chart.bars.length - 1)) / Math.max(1, chart.bars.length)
                height: plot.height
                readonly property real h: plot.height * Math.min(1, (modelData.total || 0) / chart.peak)
                Rectangle {
                    visible: slot.modelData.future === true
                    anchors.bottom: parent.bottom
                    width: parent.width
                    height: 2
                    radius: 1
                    color: Qt.alpha(Theme.outline, 0.4)
                }
                Column {
                    anchors.bottom: parent.bottom
                    width: parent.width
                    // Bottom up: the first segment at the bottom.
                    rotation: 180
                    Repeater {
                        model: slot.modelData.segs || []
                        Rectangle {
                            required property var modelData
                            width: slot.width
                            height: Math.round(plot.height * Math.min(1, modelData.ms / chart.peak))
                            color: modelData.rank === 5 ? Theme.accent : modelData.rank > 0 ? Theme.dataColor(modelData.rank) : Qt.alpha(Theme.dim, 0.45)
                        }
                    }
                }
                Rectangle {
                    visible: chart.current === slot.index
                    anchors.fill: parent
                    anchors.margins: -2
                    color: "transparent"
                    radius: 2
                    border.width: 1.5
                    border.color: Theme.accent
                }
                MouseArea {
                    anchors.fill: parent
                    enabled: chart.interactive
                    cursorShape: chart.interactive ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onClicked: chart.opened(slot.index)
                }
            }
        }
    }
    // The average, as a dashed line across.
    Row {
        visible: chart.avg > 0
        y: plot.height - plot.height * Math.min(1, chart.avg / chart.peak)
        spacing: 3
        Repeater {
            model: Math.max(0, Math.floor(chart.width / 7))
            Rectangle { width: 4; height: 1; color: Theme.dim }
        }
    }
    Row {
        id: labels
        anchors.bottom: parent.bottom
        width: parent.width
        spacing: chart.barGap
        Repeater {
            model: chart.bars
            Label {
                required property var modelData
                required property int index
                width: (labels.width - chart.barGap * (chart.bars.length - 1)) / Math.max(1, chart.bars.length)
                horizontalAlignment: chart.bars.length > 12 ? Text.AlignLeft : Text.AlignHCenter
                text: modelData.label || ""
                color: chart.current === index ? Theme.fg : Theme.dim
                font.pixelSize: Theme.fsCaption
                font.features: ({ "tnum": 1 })
                // An hour label may be wider than its bar: it runs over the next ones, which have none.
                clip: false
            }
        }
    }
    FocusRing { anchors.fill: parent; anchors.margins: -3; shown: chart.activeFocus && chart.current < 0; corner: Theme.rSm }
}
