import QtQuick
import "../core"
import "../components"
import "../components/quick"
import "../state"

// What the status bar says, drawn in the bar and again at the head of every sheet that covers it: the time (and the date
// where there is room), then what is on or missing at the right. A thing without a service or a device is not shown.
Item {
    id: r
    property bool withDate: false
    property bool noTime: false
    property bool live: true
    property int pad: 16
    readonly property bool away: !Store.connected
    Watch { doc: "svc.clock"; active: r.live }
    Watch { doc: "svc.notifications"; active: r.live }
    // Something the daemon shows for a moment (the power, a device, a timer), in words beside the time. Levels and notices
    // have their own places here.
    Watch { doc: "runtime.island.main"; active: r.live }
    readonly property var island: Store.docs["runtime.island.main"] || ({})
    readonly property string passing: island.reason === "transient" && ["volume", "brightness", "notifications", "clock"].indexOf(island.face) < 0
        ? String((island.detail || ({}))[island.face] || "") : ""
    readonly property var notes: Store.docs["svc.notifications"] || ({})
    readonly property int unread: Number(notes.unread) || 0
    PowerControl { id: power; live: r.live }
    WifiControl { id: net; live: r.live }

    Row {
        x: r.pad
        height: parent.height
        spacing: Theme.gap
        Label {
            visible: !r.noTime && !r.away && Clock.time !== ""
            anchors.verticalCenter: parent.verticalCenter
            font.weight: Theme.wBold
            font.features: { "tnum": 1 }
            text: Clock.time
        }
        Label {
            visible: (r.withDate || r.passing !== "") && !r.away && text !== ""
            anchors.verticalCenter: parent.verticalCenter
            dim: r.passing === ""
            width: Math.min(implicitWidth, r.width - signs.width - 2 * r.pad - 60)
            elide: Text.ElideRight
            text: r.passing !== "" ? r.passing : r.width < 480 ? Clock.shortDate : Clock.date
        }
        Label {
            visible: r.away
            anchors.verticalCenter: parent.verticalCenter
            dim: true
            text: I18n.tr("mobile.offline")
        }
    }
    Row {
        id: signs
        x: r.width - width - r.pad
        height: parent.height
        spacing: 6
        opacity: r.away ? Theme.staleOpacity : 1
        Icon {
            visible: r.notes.dnd === true
            anchors.verticalCenter: parent.verticalCenter
            size: 16; name: "do_not_disturb_on"; glyph: "⊖"; filled: true
        }
        Rectangle {
            visible: r.unread > 0
            anchors.verticalCenter: parent.verticalCenter
            height: 18
            width: Math.max(18, n.implicitWidth + 10)
            radius: 9
            color: Theme.accent
            Label {
                id: n
                anchors.centerIn: parent
                color: Theme.fgOnAccent
                font.pixelSize: Theme.fsCaption
                font.weight: Theme.wBold
                text: r.unread > 99 ? "99+" : r.unread
            }
        }
        Icon {
            visible: net.ok
            anchors.verticalCenter: parent.verticalCenter
            size: 18; name: net.glanceIcon; glyph: net.glanceGlyph
            color: net.primary === null ? Theme.dim : Theme.fg
        }
        Label {
            visible: power.battery
            anchors.verticalCenter: parent.verticalCenter
            font.features: { "tnum": 1 }
            text: power.percent + "%"
            color: power.percent <= 10 && !power.charging ? Theme.error : Theme.fg
        }
        Icon {
            visible: power.battery
            anchors.verticalCenter: parent.verticalCenter
            size: 18; name: power.batteryIcon; glyph: "▮"; filled: true
            color: power.percent <= 10 && !power.charging ? Theme.error : Theme.fg
        }
    }
}
