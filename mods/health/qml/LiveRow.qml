import QtQuick
import qs.core
import qs.components
import "Health.js" as H

// Live heart rate as one row (W100; docs/ux/health.md "Decisions" 2): the heart beating at the rate, the number, its zone
// and the last minute as a trace, with the switch. Off, it says so; listening, it says what to do on the watch; pending,
// the source's reason (the sensor is still to come); lost, "—" and that it reconnects. The trace repaints with each beat
// only while the row shows (Ma).
Item {
    id: lr
    property var live: ({})
    property bool hidden: false
    property bool switchable: true
    readonly property string st: live.state || "off"
    readonly property bool on: st === "on"
    implicitHeight: Math.max(head.implicitHeight, sw.implicitHeight)

    function tr(k) { return I18n.tr(k) }
    readonly property string sentence: st === "on" ? H.fill(tr("mod-health.ui.live.zone"), { n: live.zone || 0 })
        : st === "pending" ? tr(live.reason || "mod-health.source.pending")
        : tr("mod-health.ui.live.state." + st)
    Accessible.role: Accessible.StaticText
    Accessible.name: tr("mod-health.action.live") + ", " + (on && !hidden ? live.hr + " " + tr("mod-health.ui.unit.bpm") + ", " : "") + sentence

    Row {
        id: head
        width: parent.width - (lr.switchable ? sw.width + Theme.gap : 0)
        spacing: Theme.gap
        Pulse {
            anchors.verticalCenter: parent.verticalCenter
            size: Theme.iconSize + 4
            bpm: lr.on ? lr.live.hr : 0
            beating: lr.on && !lr.hidden
            color: lr.on ? Theme.dataColor(4) : Theme.dim
        }
        Text {
            id: bpm
            anchors.verticalCenter: parent.verticalCenter
            text: lr.hidden ? "•••" : lr.on ? String(lr.live.hr) : "—"
            color: lr.on ? Theme.fg : Theme.dim
            font.pixelSize: Theme.fsDisplay
            font.weight: Theme.wMedium
            font.features: ({ "tnum": 1 })
            font.family: Theme.fam(text, Theme.families)
        }
        Column {
            anchors.verticalCenter: parent.verticalCenter
            width: head.width - x
            spacing: 1
            Small {
                width: parent.width
                elide: Text.ElideRight
                text: (lr.on ? lr.tr("mod-health.ui.unit.bpm") + " · " : "") + lr.sentence
            }
            Spark {
                visible: lr.on && !lr.hidden && (lr.live.beats || []).length > 1
                width: Math.min(parent.width, 180)
                height: Math.max(14, Theme.fs)
                values: lr.live.beats || []
                stroke: Theme.dataColor(4)
                lineW: 1.25
                markLast: true
            }
        }
    }
    ToggleSwitch {
        id: sw
        visible: lr.switchable
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        checked: lr.live.on === true
        label: lr.tr("mod-health.action.live")
        onToggled: on => Store.act("health.live", { on: on }, function () {})
    }
}
