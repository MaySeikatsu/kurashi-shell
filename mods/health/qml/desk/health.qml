import QtQuick
import qs.core
import qs.components
import ".."
import "../Health.js" as H

// The health card on the desk (W100, K46; docs/ux/health.md "desk:health"): a quiet card of the chosen figures
// (`mods.health.card`), each with its micro chart (today's curve, or the month's), over the day ribbon, and how fresh it
// is. The desk has no keyboard focus (K43): a click opens the panel. While the figures are hidden (sharing the screen,
// or asked) the card takes no room at all — the desk is the most visible place there is. Visible = the desk is shown (Ma).
Item {
    // Handed in by ModLoader (K26 loader contract).
    required property var store
    required property var theme
    required property var i18n
    id: dc

    // The card lives while the desk is shown (its ModLoader is gated on that), so it watches for its lifetime: hidden, it
    // must still hear the figures come back.
    Watch { doc: "mod.health" }
    Watch { doc: "mod.health.live" }
    Clock { id: clock; wanted: dc.visible }

    readonly property var d: Store.docs["mod.health"] || ({})
    readonly property var lv: Store.docs["mod.health.live"] || ({})
    readonly property bool hidden: !!(lv.privacy && lv.privacy.hidden)
    readonly property bool ok: d.available === true
    readonly property var src: d.source || ({})
    readonly property int cols: width >= 320 ? 3 : 2
    function tr(k) { return I18n.tr(k) }
    function figure(id) {
        var l = dc.lv.live || {}
        if (id === "hr" && l.state === "on") return { v: l.hr, live: true, zone: l.zone, at_ms: l.at_ms, stale: false }
        return (dc.d.metrics || {})[id] || null
    }

    width: parent ? parent.width : 300
    // (not `visible` itself: the desk hides a card of height 0, and a height read from `visible` would then stay 0)
    readonly property bool shows: !dc.hidden && dc.ok
    visible: shows
    implicitHeight: shows ? card.height : 0
    height: implicitHeight

    DeskCard {
        id: card
        width: dc.width
        MouseArea {
            width: parent.width
            height: body.implicitHeight
            cursorShape: Qt.PointingHandCursor
            onClicked: Store.act("mod.panel.open", { id: "health", panel: "health" }, function () {})
        }
        Column {
            id: body
            width: parent.width
            spacing: Theme.gap + 2
            Item {
                width: parent.width
                height: title.implicitHeight
                Text {
                    id: title
                    text: dc.tr("mod-health.ui.name")
                    color: Theme.fg
                    font.pixelSize: Theme.fsLabel
                    font.weight: Theme.wMedium
                    font.family: Theme.fam(text, Theme.families)
                }
                Text {
                    anchors.right: parent.right
                    anchors.baseline: title.baseline
                    text: (dc.d.demo === true ? dc.tr("mod-health.ui.demo") + " · " : "")
                        + (dc.src.state === "loading" ? dc.tr("mod-health.ui.state.loading")
                        : dc.src.state === "error" ? dc.tr("mod-health.ui.state.error.short")
                        : H.ago(dc.src.synced_ms, clock.now, dc.tr))
                    color: dc.src.state === "error" ? Theme.error : Theme.dim
                    font.pixelSize: Theme.fsCaption
                    font.family: Theme.fam(text, Theme.families)
                }
            }
            Grid {
                id: grid
                width: parent.width
                columns: dc.cols
                columnSpacing: Theme.pad
                rowSpacing: Theme.gap + 2
                Repeater {
                    model: dc.d.card || []
                    Figure {
                        required property var modelData
                        readonly property var ser: H.seriesOf(modelData, dc.d)
                        width: Math.floor((grid.width - (dc.cols - 1) * grid.columnSpacing) / dc.cols)
                        metric: modelData
                        m: dc.figure(modelData)
                        now: clock.now
                        series: ser ? ser.values : null
                        seriesMax: ser ? ser.xMax : 0
                    }
                }
            }
            Ribbon {
                width: parent.width
                compact: true
                today: dc.d.today || null
                nowMin: H.minuteOfDay(clock.now)
            }
        }
    }
}
