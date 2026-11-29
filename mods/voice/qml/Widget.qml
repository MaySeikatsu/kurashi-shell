import QtQuick
import qs.core
import qs.kit
import "Voice.js" as V

// The voice glance (docs/ux/voice.md "Surfaces"): a microphone. While the microphone is open, five bars dance with the
// voice in the error colour (it is never open unseen); while the words are written they ripple; a recording shows its
// red dot and its clock. A click (Return, Enter, Space) starts or ends dictation; Shift+click a command; a click while
// recording ends the recording. The module menu (right-click) has Dictate · Command · Record · Recordings · Stop speaking.
// Visible = subscribed (Ma); the recording's clock ticks only while a recording shows.
Item {
    // Handed in by ModLoader (K26 loader contract).
    required property var store
    required property var theme
    required property var i18n
    id: w
    // Set by the bar (B48): a crowded bar's short form, and a side bar's column.
    property bool compact: false
    property bool vertical: false

    Watch { doc: "mod.voice"; active: w.visible }
    Watch { doc: "mod.voice.recordings"; active: w.visible && w.recording }
    readonly property var d: Store.docs["mod.voice"] || ({})
    readonly property var rd: Store.docs["mod.voice.recordings"] || ({})
    readonly property bool live: !!(d.mic && d.mic.live)
    readonly property bool recording: !!(d.mic && d.mic.use === "record") || (rd.recording !== undefined)
    readonly property bool busy: d.phase === "transcribing" || d.phase === "cleaning" || d.phase === "thinking"
    readonly property bool ready: d.ready !== false
    function tr(k) { return I18n.tr(k) }

    property real now: Date.now()
    Timer { interval: 1000; repeat: true; running: w.visible && w.recording && !w.compact && !!(w.rd.recording && w.rd.recording.since_ms !== undefined); onTriggered: w.now = Date.now() }
    readonly property string clockText: w.recording ? V.clock(V.recorded(w.rd.recording, w.now)) : ""

    function primary(command) {
        if (w.recording) Store.act("voice.record.stop", {}, function () {})
        else if (w.d.phase === "asking") Store.act("mod.panel.open", { id: "voice", panel: "voice" }, function () {})
        else Store.act("voice.listen", { mode: command ? "command" : "dictate" }, function () {})
    }

    TextMetrics { id: clockM; text: "00:00"; font.pixelSize: Theme.fs; font.features: ({"tnum": 1}); font.family: Theme.fam(text, Theme.families) }
    readonly property real markW: Math.round(Theme.iconSize * Theme.iconScale)
    readonly property real barsW: bars.implicitWidth
    readonly property real fullWidth: markW + (w.live || w.busy ? Theme.xs + barsW : 0) + (w.recording ? Theme.xs + Math.ceil(clockM.advanceWidth) : 0) + Theme.gap * 2
    readonly property real compactWidth: markW + Theme.gap * 2
    implicitWidth: w.vertical ? Theme.barH : (w.compact ? compactWidth : fullWidth)
    implicitHeight: w.vertical ? col.implicitHeight + Theme.gap : Theme.controlH
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: w.recording ? V.put(tr("mod-voice.ui.glance.recording"), { time: w.clockText })
        : w.live ? tr("mod-voice.ui.mic.on") + ", " + V.phaseWord(tr, w.d)
        : !w.ready ? tr("mod-voice.ui.glance.setup") : tr("mod-voice.ui.glance.idle")
    Keys.onReturnPressed: w.primary(false)
    Keys.onEnterPressed: w.primary(false)
    Keys.onSpacePressed: w.primary(false)

    // The live ground: the error colour's wash behind the glance while the microphone is open.
    Rectangle {
        z: -1
        visible: w.live && !w.vertical
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width
        height: Math.min(parent.height, Theme.controlH)
        radius: Theme.rSm
        color: Qt.alpha(Theme.error, 0.16)
    }

    Row {
        visible: !w.vertical
        anchors.centerIn: parent
        spacing: Theme.xs
        Icon {
            anchors.verticalCenter: parent.verticalCenter
            name: w.recording ? "fiber_manual_record" : w.live ? "mic" : w.busy ? "graphic_eq" : w.ready ? "mic_none" : "mic_off"
            glyph: "●"
            color: w.live || w.recording ? Theme.error : w.ready ? Theme.fg : Theme.dim
        }
        Bars {
            id: bars
            visible: (w.live || w.busy) && !w.compact
            anchors.verticalCenter: parent.verticalCenter
            barH: Theme.fs
            live: w.live
            busy: w.busy && !w.live
            level: w.live ? (w.d.mic.level || 0) : 0
            tint: w.live ? Theme.error : Theme.accent
        }
        Text {
            visible: w.recording && !w.compact
            anchors.verticalCenter: parent.verticalCenter
            text: w.clockText
            color: Theme.error
            font.pixelSize: Theme.fs
            font.features: ({"tnum": 1})
            font.family: Theme.fam(text, Theme.families)
        }
    }
    Column {
        id: col
        visible: w.vertical
        anchors.centerIn: parent
        spacing: Theme.xs
        Icon {
            anchors.horizontalCenter: parent.horizontalCenter
            name: w.recording ? "fiber_manual_record" : w.live ? "mic" : w.ready ? "mic_none" : "mic_off"
            glyph: "●"
            color: w.live || w.recording ? Theme.error : w.ready ? Theme.fg : Theme.dim
        }
        Bars {
            visible: w.live || w.busy
            anchors.horizontalCenter: parent.horizontalCenter
            barH: Theme.fs - 2
            count: 3
            live: w.live
            busy: w.busy && !w.live
            level: w.live ? (w.d.mic.level || 0) : 0
            tint: w.live ? Theme.error : Theme.accent
        }
    }

    FocusRing { anchors.fill: parent; shown: w.activeFocus; corner: Theme.rSm }
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton
        cursorShape: Qt.PointingHandCursor
        onClicked: mouse => w.primary((mouse.modifiers & Qt.ShiftModifier) !== 0)
    }
}
