import QtQuick
import qs.core
import qs.kit
import "ScreenTime.js" as S

// The screen time glance (W104, docs/ux/screen-time.md "Surfaces"): an hourglass and today's total (`glance = app`: the
// app in use and its time today), a hairline of the daily limit's share under it when one is set (warm once reached).
// Paused: the paused mark, dimmed; idle or locked: the total, dimmed. Compact: the time alone. Vertical (a side bar):
// the mark over the hours. A click (Return, Enter, Space) opens the panel, or puts it away. It watches only while it
// shows (Ma); the daemon republishes on the minute while use is counted.
Item {
    id: w
    Watch { doc: "mod.screentime"; active: w.visible }
    readonly property var d: Store.docs["mod.screentime"] || ({})
    // Handed in by ModLoader (K26), and by the bar: the short form, a side bar's column.
    required property var store
    required property var theme
    required property var i18n
    property bool compact: false
    property bool vertical: false
    readonly property bool ok: d.available === true
    readonly property var today: d.today || ({})
    readonly property bool counting: d.state === "counting"
    readonly property bool paused: d.state === "paused"
    // The app in use, when asked for and named (not hidden, not private).
    readonly property string app: d.glance === "app" && counting && d.app ? d.app : ""
    readonly property real appMs: {
        var list = today.apps || []
        for (var i = 0; i < list.length; i++) if (list[i].app === w.app) return list[i].ms
        return 0
    }
    readonly property real shownMs: w.app !== "" ? w.appMs : (today.total_ms || 0)
    readonly property int limitMin: ((d.limit || {}).daily_min) || 0
    readonly property real share: w.limitMin > 0 ? (today.total_ms || 0) / (w.limitMin * 60000) : 0
    readonly property color ink: w.counting ? Theme.fg : Theme.dim
    function tr(k) { return I18n.tr(k) }
    readonly property bool open: (Store.docs["runtime.ui"] || {}).panel === "mod:screentime:screentime"
    function primary() {
        if (w.open) Store.act("mod.panel.open", { id: "screentime", panel: "screentime" }, function () {})
        else Store.act("screentime.show", { tab: "day" }, function () {})
    }

    readonly property real fullWidth: Theme.gap * 2 + row.implicitWidth
    readonly property real compactWidth: Theme.gap * 2 + time.implicitWidth
    implicitHeight: w.vertical ? col.implicitHeight + Theme.gap : Theme.controlH
    implicitWidth: w.vertical ? Theme.barH : (w.compact ? compactWidth : fullWidth)
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: {
        var parts = [w.tr("mod-screentime.ui.name")]
        if (!w.ok) return parts.concat([w.tr("mod-screentime.ui.off")]).join(", ")
        parts.push(S.fill(w.tr(w.app !== "" ? "mod-screentime.ui.glance.app" : "mod-screentime.ui.glance.total"),
            { t: S.spoken(w.shownMs, w.tr), app: w.app }))
        parts.push(w.tr("mod-screentime.ui.state." + (d.state || "counting")))
        if (w.limitMin > 0) parts.push(S.fill(w.tr("mod-screentime.ui.limit.share"), { n: Math.round(w.share * 100) }))
        return parts.join(", ")
    }
    Keys.onPressed: function (e) {
        if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) { w.primary(); e.accepted = true }
    }

    Row {
        id: row
        visible: !w.vertical
        anchors.centerIn: parent
        spacing: Theme.xs + 1
        Icon {
            visible: !w.compact
            anchors.verticalCenter: parent.verticalCenter
            name: w.paused ? "pause_circle" : "hourglass_top"
            glyph: "⧗"
            size: Math.round(Theme.iconSize * 0.9)
            color: w.paused ? Theme.dim : (w.share >= 1 ? Theme.warning : w.ink)
        }
        Item {
            anchors.verticalCenter: parent.verticalCenter
            width: time.implicitWidth
            height: time.implicitHeight + (w.limitMin > 0 ? 4 : 0)
            Text {
                id: time
                visible: w.ok
                text: S.short(w.shownMs, w.tr)
                color: w.ink
                opacity: w.counting ? 1 : Theme.staleOpacity + 0.25
                font.pixelSize: Theme.fs
                font.features: ({ "tnum": 1 })
            }
            Rectangle {
                visible: w.limitMin > 0
                anchors.bottom: parent.bottom
                width: parent.width
                height: 2
                radius: 1
                color: Qt.alpha(Theme.outline, 0.5)
                Rectangle {
                    width: parent.width * Math.min(1, w.share)
                    height: 2
                    radius: 1
                    color: w.share >= 1 ? Theme.warning : Theme.accent
                }
            }
        }
    }
    Column {
        id: col
        visible: w.vertical
        anchors.centerIn: parent
        spacing: 1
        Icon {
            anchors.horizontalCenter: parent.horizontalCenter
            name: w.paused ? "pause_circle" : "hourglass_top"
            glyph: "⧗"
            size: Math.round(Theme.iconSize * 0.85)
            color: w.paused ? Theme.dim : (w.share >= 1 ? Theme.warning : w.ink)
        }
        Text {
            visible: w.ok
            anchors.horizontalCenter: parent.horizontalCenter
            text: S.fill(w.tr("mod-screentime.ui.dur.h_short"), { h: Math.floor(w.shownMs / 3600000) })
            color: w.ink
            font.pixelSize: Theme.fsCaption
            font.features: ({ "tnum": 1 })
        }
    }
    TapHandler { onTapped: w.primary() }
    HoverHandler { cursorShape: Qt.PointingHandCursor }
    FocusRing { anchors.fill: parent; shown: w.activeFocus; corner: Theme.rSm }
}
