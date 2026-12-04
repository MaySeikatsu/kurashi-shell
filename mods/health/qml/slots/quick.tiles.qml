import QtQuick
import qs.core
import qs.components.quick
import ".."
import "../Health.js" as H

// The live heart rate tile in quick settings (W100; K28 slot `quick.tiles`, the QuickTile contract of
// docs/ux/COMPOSITION.md §5): on while live heart rate is switched on; its subtitle the beat now, or what the switch is
// waiting for — listening (start Broadcast Heart Rate on the watch), not connected yet (the sensor is still to come),
// the signal lost — or off. The main zone switches it (`health.live`); its arrow (Right) opens the panel. It watches
// `mod.health.live` and nothing else, only while it shows (Ma).
QuickTile {
    id: tile
    // Handed in by ModLoader (K26 loader contract; the core singletons are imported too).
    required property var store
    required property var theme
    required property var i18n

    Watch { doc: "mod.health.live"; active: tile.visible }
    readonly property var lv: Store.docs["mod.health.live"] || ({})
    readonly property var live: lv.live || ({})
    readonly property string st: live.state || "off"
    readonly property bool hidden: !!(lv.privacy && lv.privacy.hidden)

    glyph: "♥"
    label: I18n.tr("mod-health.action.live")
    subtitle: st === "on" ? (hidden ? "•••" : H.fill(I18n.tr("mod-health.ui.tile.bpm"), { n: live.hr }))
        : st === "pending" ? I18n.tr("mod-health.ui.tile.pending")
        : I18n.tr("mod-health.ui.live.state." + st)
    on: live.on === true
    toggles: false
    acts: true
    hasPage: true
    onActivated: Store.act("health.live", { on: !(tile.live.on === true) }, function () {})
    onPageRequested: Store.act("health.show", { tab: "today" }, function () {})
}
