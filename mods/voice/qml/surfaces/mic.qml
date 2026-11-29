import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.core
import qs.kit

// The privacy dot (docs/ux/voice.md "The microphone and privacy"; `surface:mic`): on every output while the
// microphone is open — a small pill in the top corner in the error colour, "Microphone on" for screen readers, the
// recording's red dot when it is a memo. No setting turns it off. While the microphone is closed there is no window at
// all (0 frames, Ma). It takes no input and reserves no room.
PanelWindow {
    id: dot
    required property var screen

    Watch { doc: "mod.voice" }
    readonly property var d: Store.docs["mod.voice"] || ({})
    readonly property bool live: !!(d.mic && d.mic.live)
    readonly property bool memo: live && d.mic.use === "record"

    screen: dot.screen
    visible: live
    anchors.top: true
    anchors.right: true
    margins.top: Math.round(Theme.gap / 2)
    margins.right: Theme.pad
    implicitWidth: pill.width
    implicitHeight: pill.height
    // Normal: placed in the usable area, so it sits under a top bar instead of over its clock.
    exclusionMode: ExclusionMode.Normal
    exclusiveZone: 0
    color: "transparent"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "kurashi-voice-mic"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
    mask: Region {}

    Rectangle {
        id: pill
        width: row.implicitWidth + Theme.gap * 2
        height: Math.round(Theme.fs + 8)
        radius: height / 2
        color: Qt.alpha(Theme.surface, 0.92)
        border.width: 1
        border.color: Theme.error
        Accessible.role: Accessible.Indicator
        Accessible.name: I18n.tr(dot.memo ? "mod-voice.ui.mic.recording" : "mod-voice.ui.mic.on")
        Row {
            id: row
            anchors.centerIn: parent
            spacing: Theme.xs
            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: Math.round(Theme.fs * 0.6)
                height: width
                radius: width / 2
                color: Theme.error
            }
            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: dot.memo ? "fiber_manual_record" : "mic"
                glyph: "●"
                size: Theme.fs
                color: Theme.error
            }
        }
    }
}
