import QtQuick
import qs.core
import qs.kit
import "ScreenTime.js" as S

// The screen time peek (W104, docs/ux/screen-time.md "Surfaces"): today's total and the change against the daily
// average of the seven days before, the first five apps with their bars, pickups and first use, and the uptime. Hidden
// (sharing, or asked): the total and why the names are gone. The Stage draws it on hover or focus of the glance (K35);
// it watches only while it shows (Ma).
Item {
    id: pk
    required property var store
    required property var theme
    required property var i18n

    Watch { doc: "mod.screentime"; active: pk.visible }
    readonly property var d: Store.docs["mod.screentime"] || ({})
    readonly property var today: d.today || ({})
    readonly property var apps: (today.apps || []).slice(0, 5)
    readonly property var leaders: (d.week || {}).top || []
    property real now: Date.now()
    onVisibleChanged: if (visible) now = Date.now()
    function tr(k) { return I18n.tr(k) }
    readonly property real avg: d.avg7_ms || 0

    implicitWidth: Math.max(Theme.fs * 24, 300)
    implicitHeight: col.implicitHeight

    Column {
        id: col
        width: parent.implicitWidth
        spacing: Theme.gap
        Total {
            ms: pk.today.total_ms || 0
            aside: pk.avg > 0 ? S.fill(pk.tr("mod-screentime.ui.avg7"), { t: S.short(pk.avg, pk.tr) })
                : pk.tr("mod-screentime.ui.state." + (pk.d.state || "counting"))
        }
        Text {
            visible: pk.d.hidden !== undefined
            width: parent.width
            wrapMode: Text.Wrap
            text: pk.tr("mod-screentime.ui.hidden." + (pk.d.hidden || "manual"))
            color: Theme.dim
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
        }
        Text {
            visible: pk.d.hidden === undefined && pk.apps.length === 0
            text: pk.tr("mod-screentime.ui.empty")
            color: Theme.dim
            font.pixelSize: Theme.fsLabel
            font.family: Theme.fam(text, Theme.families)
        }
        Repeater {
            model: pk.apps
            AppRow {
                required property var modelData
                width: col.width
                app: modelData.app
                ms: modelData.ms
                maxMs: pk.apps.length ? pk.apps[0].ms : 1
                rank: S.rank(modelData.app, pk.leaders)
                limitMin: modelData.limit_min || 0
                iconSize: Math.round(Theme.iconSize * 0.95)
            }
        }
        Text {
            width: parent.width
            wrapMode: Text.Wrap
            text: {
                var n = pk.today.pickups || 0
                var parts = [S.fill(pk.tr(n === 1 ? "mod-screentime.ui.pickups.one" : "mod-screentime.ui.pickups"), { n: n })]
                if (pk.today.first_ms) parts.push(S.fill(pk.tr("mod-screentime.ui.first"), { t: S.clock(pk.today.first_ms) }))
                var up = (pk.d.uptime || {}).boot_ms
                if (up) parts.push(S.fill(pk.tr("mod-screentime.ui.up"), { t: S.since(up, pk.now, pk.tr) }))
                return parts.join(" · ")
            }
            color: Theme.dim
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
        }
    }
}
