import QtQuick
import qs.core
import qs.kit
import "Voice.js" as V

// The Island's compact face of the voice mod (docs/ux/voice.md "Surfaces"; the daemon raises it: a question 96,
// listening 95, writing 90, a result 80 for a few seconds, a recording 60, speech 50). One line: the small orb with the
// voice in its petals, then what is happening in words — "Listening", the words as they were heard, "Typed into
// Firefox", "Lock the screen? Yes · No", or a recording's red dot and its clock. The microphone's state is in the
// error colour whenever it is open (Shōjiki). It reads the documents only while it shows (Ma); the recording's clock
// runs only while a recording is shown.
Item {
    // Handed in by ModLoader (K26 loader contract; K24 faces get the same props).
    required property var store
    required property var theme
    required property var i18n
    id: face

    Watch { doc: "mod.voice"; active: face.visible }
    Watch { doc: "mod.voice.recordings"; active: face.visible && face.recording }
    readonly property var d: Store.docs["mod.voice"] || ({})
    readonly property var rd: Store.docs["mod.voice.recordings"] || ({})
    readonly property bool live: !!(d.mic && d.mic.live)
    readonly property bool recording: !!(d.mic && d.mic.use === "record") || (d.phase === "idle" && rd.recording !== undefined)
    readonly property string tone: V.tone(d)
    readonly property color ink: tone === "live" ? Theme.error : tone === "ask" ? Theme.warning
        : tone === "fail" ? Theme.error : tone === "speak" ? Theme.secondary : Theme.accent
    function tr(k) { return I18n.tr(k) }

    property real now: Date.now()
    Timer { interval: 1000; repeat: true; running: face.visible && face.recording && !!(face.rd.recording && face.rd.recording.since_ms !== undefined); onTriggered: face.now = Date.now() }

    readonly property string line: {
        if (recording && d.phase !== "asking") return tr(rd.recording && rd.recording.paused ? "mod-voice.ui.rec.paused" : "mod-voice.ui.rec.on") + "  " + V.clock(V.recorded(rd.recording, now))
        var p = d.phase || "idle"
        if (p === "asking" && d.asking) return V.said(tr, d.asking.say) || tr("mod-voice.ui.ask.generic")
        if ((p === "done" || p === "failed") && d.outcome) {
            var l = V.said(tr, d.outcome.say)
            if (l === "" && d.outcome.reason) l = tr(d.outcome.reason)
            return l !== "" ? l : tr("mod-voice.ui.phase." + p)
        }
        if (p === "transcribing" || p === "cleaning" || p === "thinking") return d.heard ? d.heard : V.phaseWord(tr, d)
        if (d.speaking) return tr("mod-voice.ui.phase.speaking")
        return V.phaseWord(tr, d)
    }

    implicitWidth: row.implicitWidth
    implicitHeight: Math.max(row.implicitHeight, Theme.fs + 8)
    Accessible.role: Accessible.StaticText
    Accessible.name: (live ? tr("mod-voice.ui.mic.on") + ", " : "") + line

    Row {
        id: row
        anchors.centerIn: parent
        spacing: Theme.gap
        Orb {
            visible: !face.recording || face.d.phase === "asking"
            anchors.verticalCenter: parent.verticalCenter
            size: Math.max(20, Theme.fs + 10)
            petals: 14
            showGlyph: false
            level: face.live ? (face.d.mic.level || 0) : face.d.speaking ? (face.d.speaking.level || 0) : 0
            tint: face.ink
            mode: face.live ? "live" : face.d.speaking ? "speak"
                : face.d.phase === "asking" ? "ask" : face.d.phase === "done" ? "done" : face.d.phase === "failed" ? "fail"
                : (face.d.phase === "transcribing" || face.d.phase === "cleaning" || face.d.phase === "thinking") ? "busy" : "idle"
        }
        // The recording: the red dot, steady (paused: hollow), and the voice's bars.
        Rectangle {
            visible: face.recording && face.d.phase !== "asking"
            anchors.verticalCenter: parent.verticalCenter
            width: Theme.fs - 2
            height: width
            radius: width / 2
            color: face.rd.recording && face.rd.recording.paused ? "transparent" : Theme.error
            border.width: 2
            border.color: Theme.error
        }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: face.line
            width: Math.min(implicitWidth, 320)
            elide: Text.ElideRight
            color: face.d.phase === "failed" ? Theme.error : Theme.fg
            font.pixelSize: Theme.fsLabel
            font.features: ({ "tnum": 1 })
            font.family: Theme.fam(text, Theme.families)
        }
        Bars {
            visible: face.recording && face.live
            anchors.verticalCenter: parent.verticalCenter
            barH: Theme.fs
            count: 5
            live: face.live
            level: face.live ? (face.d.mic.level || 0) : 0
            tint: Theme.error
        }
        Text {
            visible: face.d.phase === "asking"
            anchors.verticalCenter: parent.verticalCenter
            text: face.tr("mod-voice.ui.ask.keys")
            color: Theme.dim
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
        }
    }
}
