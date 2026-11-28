import QtQuick
import qs.core
import qs.kit
import qs.components
import ".."
import "../ScreenTime.js" as S

// The screen time card on the desk (W104, K46; docs/ux/screen-time.md "desk:screentime"): today's total beside the daily
// average, the week's seven days as small stacked bars, the first three apps. The desk has no keyboard (K43): a click
// opens the panel. Nothing counted this week: the card takes no room. Visible = the desk is shown (Ma).
Item {
    id: dc
    required property var store
    required property var theme
    required property var i18n
    readonly property var d: Store.docs["mod.screentime"] || ({})
    readonly property var today: d.today || ({})
    readonly property var week: d.week || ({})
    readonly property bool shows: d.available === true && ((today.total_ms || 0) > 0 || (week.total_ms || 0) > 0)
    width: parent ? parent.width : 300
    visible: shows
    implicitHeight: shows ? card.height : 0
    height: implicitHeight
    Watch { doc: "mod.screentime" }

    DeskCard {
        id: card
        width: dc.width
        Column {
            width: parent.width
            spacing: Theme.gap
            Item {
                width: parent.width
                height: title.implicitHeight
                Label { id: title; text: I18n.tr("mod-screentime.ui.name"); font.pixelSize: Theme.fsLabel; font.weight: Theme.wMedium }
                Label {
                    anchors.right: parent.right
                    anchors.baseline: title.baseline
                    dim: true
                    font.pixelSize: Theme.fsCaption
                    text: I18n.tr("mod-screentime.ui.state." + (dc.d.state || "counting"))
                }
            }
            Total {
                ms: dc.today.total_ms || 0
                aside: (dc.d.avg7_ms || 0) > 0 ? S.fill(I18n.tr("mod-screentime.ui.avg7"), { t: S.short(dc.d.avg7_ms, I18n.tr) }) : ""
            }
            Bars {
                width: parent.width
                height: 56
                bars: S.weekBars(dc.week, I18n.tr)
                avg: dc.week.avg_ms || 0
            }
            Repeater {
                model: (dc.today.apps || []).slice(0, 3)
                AppRow {
                    required property var modelData
                    width: parent.width
                    app: modelData.app
                    ms: modelData.ms
                    maxMs: dc.today.apps[0].ms
                    rank: S.rank(modelData.app, dc.week.top)
                    iconSize: Math.round(Theme.iconSize * 0.9)
                }
            }
        }
        TapHandler { onTapped: Store.act("screentime.show", { tab: "day" }, function () {}) }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
    }
}
