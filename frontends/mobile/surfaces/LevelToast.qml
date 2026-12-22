import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"
import "../components"
import "../components/island"
import "../state"

// The answer to a hardware key: volume, microphone, brightness, layout (`runtime.osd`). Under the status bar, never takes
// a touch, gone after the daemon's time.
Scope {
    id: t
    Watch { doc: "runtime.osd" }
    readonly property var d: Store.docs["runtime.osd"] || ({})
    readonly property int seq: d.seq !== undefined ? d.seq : -1
    property int seen: -2
    property bool up: false
    onSeqChanged: {
        if (seen === -2) { seen = seq; return }        // (the first document a start reads is no event)
        if (seq === seen || seq < 0) return
        seen = seq
        up = true
        hold.interval = Math.max(600, d.timeout_ms || 1500)
        hold.restart()
    }
    Timer { id: hold; onTriggered: t.up = false }
    readonly property bool levelled: d.value !== undefined && d.value !== null
    readonly property real level: levelled ? Math.max(0, Math.min(1, Number(d.value))) : 0
    readonly property bool muted: d.muted === true
    readonly property string title: d.kind === "volume" ? I18n.tr(muted ? "osd.muted" : "osd.volume") : d.kind === "mic" ? I18n.tr(muted ? "osd.mic_muted" : "osd.mic_on")
        : d.kind === "brightness" ? I18n.tr("osd.brightness") : String(d.label || "")
    LazyLoader {
        active: t.up && Screens.panel !== null
        PanelWindow {
            id: w
            screen: Screens.panel
            anchors.top: true
            exclusionMode: ExclusionMode.Normal
            exclusiveZone: 0
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "kurashi-mobile-level"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            color: "transparent"
            mask: Region {}
            implicitWidth: Math.min(340, screen.width - 32)
            implicitHeight: 56 + Theme.shadowDy + 16
            property var tileSheet: tiles.item
            Loader { id: tiles; active: Theme.texOn && Theme.texTilePx > 0; sourceComponent: TileSheet {} }
            Block {
                id: blk
                y: 8
                NumberAnimation on y { from: Theme.springOn ? -48 : 8; to: 8; duration: Theme.quickMs; easing.type: Easing.OutCubic }
                width: parent.width
                height: 56 + Theme.shadowDy
                radius: Theme.rFull
                fill: Theme.panel
                Accessible.role: Accessible.AlertMessage
                Accessible.name: t.title + (t.levelled ? " " + Math.round(t.level * 100) + "%" : "")
                Item {
                    width: blk.width - 2 * blk.inset
                    height: blk.faceH - 2 * blk.inset
                    Icon { x: 16; anchors.verticalCenter: parent.verticalCenter; name: String(t.d.icon || ""); glyph: "●"; color: t.muted ? Theme.dim : Theme.accent }
                    Label {
                        visible: !t.levelled
                        x: 52
                        width: parent.width - 68
                        anchors.verticalCenter: parent.verticalCenter
                        elide: Text.ElideRight
                        font.weight: Theme.wBold
                        text: t.title
                    }
                    LevelMeter {
                        visible: t.levelled
                        x: 52
                        width: parent.width - 52 - 68
                        anchors.verticalCenter: parent.verticalCenter
                        thickness: 8
                        level: t.level
                        color: t.muted ? Theme.dim : Theme.accent
                    }
                    Label {
                        visible: t.levelled
                        x: parent.width - width - 18
                        anchors.verticalCenter: parent.verticalCenter
                        font.weight: Theme.wBold
                        font.features: { "tnum": 1 }
                        text: t.muted ? I18n.tr("osd.muted") : Math.round(t.level * 100) + "%"
                    }
                }
            }
        }
    }
}
