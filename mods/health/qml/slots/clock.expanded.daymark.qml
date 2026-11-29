import QtQuick
import qs.core
import "../Health.js" as H

// Day mark (W100; K28 slot `clock.expanded.daymark`, docs/ux/health.md Tier 2 "Calendar day marks"): a small dot under
// each past day of the clock's month that has a night's sleep score (`mod.health.daymarks[date]`), filled as deep as the
// night was good, and nothing for any other date. Its band is said in words to a screen reader. Hidden figures: no marks.
// The host gives `date` (yyyy-mm-dd) on each load and whenever it changes.
// W110 (docs/MODS.md "Day marks"): off by default — `mods.health.daymarks` (`marksOn`, named as `setting` so the clock
// card's switch can turn it on); the legend calls it "Sleep score", beside a sample dot (`legend`).
Item {
    // Handed in by ModLoader (K26 loader contract; the core singletons are imported too).
    required property var store
    required property var theme
    required property var i18n
    property string date: ""
    property bool legend: false
    id: mark

    readonly property string setting: "mods.health.daymarks"
    readonly property var cfg: (Store.docs["config"] || {}).values || ({})
    readonly property bool marksOn: (cfg[setting] || {}).value === true
    readonly property string label: I18n.tr("mod-health.ui.daymark.legend")

    Watch { doc: "mod.health"; active: mark.visible && mark.marksOn && !mark.legend }
    Watch { doc: "mod.health.live"; active: mark.visible && mark.marksOn && !mark.legend }
    readonly property var d: Store.docs["mod.health"] || ({})
    readonly property var lv: Store.docs["mod.health.live"] || ({})
    readonly property bool hidden: !!(lv.privacy && lv.privacy.hidden)
    readonly property var night: legend ? ({ band: "good" })
        : marksOn && !hidden && d.daymarks && date !== "" ? (d.daymarks[date] || null) : null
    readonly property real depth: night === null ? 0 : night.band === "excellent" ? 1 : night.band === "good" ? 0.8 : night.band === "fair" ? 0.5 : 0.22

    implicitWidth: night !== null ? 10 : 0
    implicitHeight: 10
    Accessible.role: Accessible.StaticText
    Accessible.name: !legend && night !== null ? H.fill(I18n.tr("mod-health.ui.daymark"), { score: night.score, band: I18n.tr("mod-health.band.sleep." + night.band) }) : ""

    Rectangle {
        visible: mark.night !== null
        anchors.centerIn: parent
        width: 6
        height: 6
        radius: 3
        color: Qt.alpha(Theme.dataColor(1), mark.depth)
        border.width: 1
        border.color: Theme.dataColor(1)
    }
}
