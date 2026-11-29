import QtQuick
import qs.core
import qs.components.quick
import "../format.js" as F

// The trouble watch in quick settings (W111 / I228; K28 slot `quick.tiles`, the QuickTile contract of COMPOSITION §5): on
// while the watch runs — the monitor then samples every 10 s with nothing open and says when a level stays critical. Its
// subtitle is what is busy now ("CPU 12% · RAM 41%", or the trouble and its culprit), from `mod.sysmon.trouble` (the
// watch's 10 s cadence, held only while quick settings shows the tile, Ma). The main zone switches the watch
// (`sysmon.watch`), the arrow opens the monitor (`sysmon.show`). Paused in Settings: inert, with the reason.
QuickTile {
    id: tile
    // Handed in by ModLoader (K26 loader contract; the core singletons are imported too).
    required property var store
    required property var theme
    required property var i18n

    Watch { doc: "mod.sysmon.trouble"; active: tile.visible }
    readonly property var r: Store.docs["mod.sysmon.trouble"] || ({})
    readonly property var cfg: (Store.docs["config"] || {}).values || ({})
    readonly property bool watchOn: !!cfg["mods.sysmon.watch"] && cfg["mods.sysmon.watch"].value === true
    readonly property bool pausedInSettings: !!cfg["mods.sysmon.paused"] && cfg["mods.sysmon.paused"].value === true
    readonly property var t: r.trouble || null

    icon: "monitoring"
    glyph: "▦"
    label: I18n.tr("sysmon.tile.label")
    subtitle: {
        if (t) return F.fill(I18n.tr("sysmon.tile.trouble"), { kind: I18n.tr("sysmon.bar." + t.kind),
            value: t.kind === "temp" ? F.temp(t.value) : F.pct(t.value), name: t.culprit ? t.culprit.name : "" })
        if (r.available !== true) return I18n.tr(watchOn ? "sysmon.tile.on" : "sysmon.tile.off")
        return I18n.tr("sysmon.bar.cpu") + " " + F.pct(r.cpu) + " · " + I18n.tr("sysmon.bar.mem") + " " + F.pct(r.mem)
    }
    on: watchOn
    toggles: false
    acts: true
    reason: pausedInSettings ? I18n.tr("sysmon.panel.paused_settings_short") : ""
    hasPage: true
    onActivated: Store.act("sysmon.watch", { on: !tile.watchOn }, function () {})
    onPageRequested: Store.act("sysmon.show", {}, function () {})
}
