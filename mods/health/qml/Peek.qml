import QtQuick
import qs.core
import qs.components
import "Health.js" as H

// The health peek (W100, docs/ux/health.md "peek:health"): today in one card under the glance — the day ribbon, small,
// then the card's figures (`mods.health.card`) three to a row, then how fresh it all is ("Synced 4 min ago") and, for the
// demo source, "Demo data: a made-up year" in words. Hidden figures read "•••"; while the source loads or fails it says
// so. The Stage draws it on hover or focus of the glance (K35); it watches the documents only while it shows (Ma).
Item {
    id: peek
    // Handed in by ModLoader (K26); the core singletons are imported too.
    required property var store
    required property var theme
    required property var i18n

    Watch { doc: "mod.health"; active: peek.visible }
    Watch { doc: "mod.health.live"; active: peek.visible }
    Clock { id: clock; wanted: peek.visible }

    readonly property var d: Store.docs["mod.health"] || ({})
    readonly property var lv: Store.docs["mod.health.live"] || ({})
    readonly property bool hidden: !!(lv.privacy && lv.privacy.hidden)
    readonly property var src: d.source || ({})
    readonly property var card: (d.card || []).slice(0, 6)
    readonly property int columns: 3
    function tr(k) { return I18n.tr(k) }
    function figure(id) {
        var l = lv.live || {}
        if (id === "hr" && l.state === "on") return { v: l.hr, live: true, zone: l.zone, at_ms: l.at_ms, stale: false }
        return (d.metrics || {})[id] || null
    }

    implicitWidth: Math.max(320, Theme.fs * 26)
    implicitHeight: col.implicitHeight

    Column {
        id: col
        width: peek.implicitWidth
        spacing: Theme.gap
        Row {
            spacing: Theme.gap
            Text {
                text: peek.tr("mod-health.ui.today")
                color: Theme.fg
                font.pixelSize: Theme.fs
                font.weight: Theme.wMedium
                font.family: Theme.fam(text, Theme.families)
            }
            Text {
                anchors.baseline: parent.children[0].baseline
                text: peek.src.state === "error" ? H.fill(peek.tr("mod-health.ui.state.error"), { reason: peek.tr(peek.src.reason || "") })
                    : peek.src.state === "loading" ? peek.tr("mod-health.ui.state.loading")
                    : H.fill(peek.tr("mod-health.ui.synced"), { age: H.ago(peek.src.synced_ms, clock.now, peek.tr) })
                color: peek.src.state === "error" ? Theme.error : Theme.dim
                font.pixelSize: Theme.fsCaption
                font.family: Theme.fam(text, Theme.families)
            }
        }
        Ribbon {
            width: parent.width
            compact: true
            today: peek.d.today || null
            nowMin: H.minuteOfDay(clock.now)
            visible: !peek.hidden
        }
        Grid {
            width: parent.width
            columns: peek.columns
            columnSpacing: Theme.pad
            rowSpacing: Theme.gap
            Repeater {
                model: peek.card
                Figure {
                    required property var modelData
                    width: Math.floor((col.width - (peek.columns - 1) * Theme.pad) / peek.columns)
                    metric: modelData
                    m: peek.figure(modelData)
                    now: clock.now
                    hidden: peek.hidden
                }
            }
        }
        LiveRow {
            visible: (peek.lv.live || {}).on === true
            width: parent.width
            live: peek.lv.live || ({})
            hidden: peek.hidden
            switchable: false
        }
        Small {
            visible: peek.d.demo === true
            width: parent.width
            wrapMode: Text.Wrap
            text: peek.tr("mod-health.ui.demo.long")
        }
    }
}
