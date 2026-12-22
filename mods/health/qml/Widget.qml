import QtQuick
import qs.core
import qs.kit
import "Health.js" as H

// The health glance (W100, docs/ux/health.md "Places"): the figures the user chose for the bar (`mods.health.glance`, up
// to three, in order), each a symbol and a tabular number over a hairline meter of its scale. Heart rate beats at the
// measured rate while live heart rate runs (a still heart with motion off). A stale figure is dimmed and its accessible
// name says from when; with the figures hidden (`privacy.hidden`) each reads "•••"; demo data carries a small open ring
// (the peek says it in words). A click (Return, Enter, Space) opens the panel. Compact (a crowded bar): the first figure
// alone. Vertical (a side bar): the figures stacked, symbol over number. It watches the documents only while it shows (Ma).
ModWidget {
    id: w
    glance: row

    Watch { doc: "mod.health"; active: w.visible }
    Watch { doc: "mod.health.live"; active: w.visible }
    Clock { id: clock; wanted: w.visible && w.anyStale }

    readonly property var d: Store.docs["mod.health"] || ({})
    readonly property var lv: Store.docs["mod.health.live"] || ({})
    readonly property bool ok: d.available === true
    readonly property bool hidden: !!(lv.privacy && lv.privacy.hidden)
    readonly property bool demo: d.demo === true
    readonly property var live: lv.live || ({})
    readonly property bool liveOn: live.state === "on"
    readonly property var metrics: d.metrics || ({})
    readonly property var chosen: (d.glance || []).slice(0, 3)
    // Heart rate from the live document while it beats (it changes every second there; mod.health only after a fetch).
    function figure(id) {
        if (id === "hr" && live.on === true) {
            if (liveOn) return { v: live.hr, live: true, zone: live.zone, at_ms: live.at_ms, stale: false }
            return { v: null, live: true, state: live.state }
        }
        return metrics[id] || null
    }
    // The ids drawn (a new list only when the choice changes: the chips are not made again on each beat).
    readonly property var ids: w.compact ? w.chosen.slice(0, 1) : w.chosen
    readonly property var shown: ids.map(function (id) { return { id: id, m: w.figure(id) } })
    readonly property bool anyStale: shown.some(function (f) { return f.m && f.m.stale })
    readonly property string srcState: !ok ? "off" : (d.source && d.source.state) || "loading"

    function primary() { Store.act("mod.panel.open", { id: "health", panel: "health" }, function () {}) }

    readonly property real fullWidth: row.implicitWidth + Theme.gap * 2
    readonly property real compactWidth: fullWidth
    onActivated: w.primary()
    Accessible.name: {
        var name = I18n.tr("mod-health.ui.name")
        if (!ok) return name
        if (srcState === "loading" && shown.every(function (f) { return !f.m })) return name + ", " + I18n.tr("mod-health.ui.state.loading")
        var parts = [name]
        for (var i = 0; i < shown.length; i++) {
            var f = shown[i]
            parts.push(hidden ? H.fill(I18n.tr("mod-health.ui.a11y.hidden"), { name: H.label(f.id, I18n.tr) })
                : f.m && f.m.v === null ? H.label(f.id, I18n.tr) + " " + I18n.tr("mod-health.ui.live.state." + f.m.state)
                : H.spoken(f.id, f.m, I18n.tr, Qt.locale(), clock.now))
        }
        if (demo) parts.push(I18n.tr("mod-health.ui.demo"))
        return parts.join(", ")
    }

    // One figure in the bar: its symbol (the heart beats), its number, a hairline of its scale under the number.
    component Chip: GlanceRow {
        id: chip
        property string metric: ""
        property var m: null
        readonly property bool has: m !== null && m !== undefined && m.v !== null && m.v !== undefined
        readonly property real share: has && !w.hidden ? H.share(metric, m) : -1
        readonly property color ink: Theme.dataColor(H.hue(metric))
        anchors.centerIn: undefined
        vertical: w.vertical
        opacity: has && m.stale ? Theme.staleOpacity : 1
        Pulse {
            visible: chip.metric === "hr"
            size: Theme.iconSize - 1
            bpm: chip.has ? chip.m.v : 0
            beating: chip.has && chip.m.live === true && !w.hidden
            color: chip.ink
        }
        Icon {
            visible: chip.metric !== "hr"
            name: H.icon(chip.metric)
            glyph: H.glyph(chip.metric)
            size: Theme.iconSize - 1
            color: chip.ink
        }
        GlanceText {
            text: w.hidden ? "•••" : chip.has ? H.value(chip.metric, chip.m, I18n.tr, Qt.locale()) : "—"
            GlanceMeter { visible: chip.share >= 0 && !w.vertical; share: chip.share; ink: chip.ink }
        }
    }

    GlanceRow {
        id: row
        vertical: w.vertical
        spacing: w.vertical ? Theme.xs : Theme.gap + 2
        // Demo data: a small open diamond before the figures (not a ring: after a number a ring reads as degrees). The
        // peek and the panel say it in words.
        Item {
            visible: w.demo
            width: 6
            height: 6
            Rectangle {
                anchors.centerIn: parent
                width: 5
                height: 5
                rotation: 45
                color: "transparent"
                border.width: 1
                border.color: Theme.dim
            }
        }
        Icon {
            visible: w.shown.length === 0
            name: "monitor_heart"
            glyph: "♥"
            color: w.srcState === "error" ? Theme.error : Theme.dim
        }
        Repeater {
            model: w.ids
            Chip {
                required property var modelData
                metric: modelData
                m: w.figure(modelData)
            }
        }
    }
}
