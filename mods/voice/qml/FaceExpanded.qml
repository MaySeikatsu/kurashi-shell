import QtQuick
import qs.core
import qs.kit
import "Voice.js" as V

// The expanded view of the voice face (K24, K72 `island-face:voice:expanded`): the orb at its size with the voice in
// its petals, the mode (Dictate · Command · Ask), what was heard and what was done with it, and the controls of the
// moment — Stop and Cancel while listening, Yes and No for a question, Pause and Stop for a recording, Talk again after
// a turn. Enter says yes (or stops listening), Esc says no (or cancels) and closes the card.
FocusScope {
    // Handed in by ModLoader (K26 loader contract; K24 faces get the same props).
    required property var store
    required property var theme
    required property var i18n
    id: fx

    Watch { doc: "mod.voice"; active: fx.visible }
    Watch { doc: "mod.voice.recordings"; active: fx.visible }
    readonly property var d: Store.docs["mod.voice"] || ({})
    readonly property var rd: Store.docs["mod.voice.recordings"] || ({})
    readonly property bool live: !!(d.mic && d.mic.live)
    readonly property string phase: d.phase || "idle"
    readonly property bool recording: rd.recording !== undefined && phase !== "asking"
    readonly property bool busy: phase === "transcribing" || phase === "cleaning" || phase === "thinking"
    readonly property string tone: V.tone(d)
    readonly property color ink: tone === "live" ? Theme.error : tone === "ask" ? Theme.warning
        : tone === "fail" ? Theme.error : tone === "speak" ? Theme.secondary : Theme.accent
    property string errorKey: ""
    width: parent ? parent.width : 420
    implicitHeight: col.implicitHeight + Theme.pad

    function tr(k) { return I18n.tr(k) }
    function act(name, args) {
        Store.act(name, args || {}, function (done, err) { fx.errorKey = err ? (err.msg || "mod-voice.error.args") : "" })
    }
    property real now: Date.now()
    Timer { interval: 1000; repeat: true; running: fx.visible && fx.recording && !!(fx.rd.recording && fx.rd.recording.since_ms !== undefined); onTriggered: fx.now = Date.now() }

    Keys.onReturnPressed: fx.enter()
    Keys.onEnterPressed: fx.enter()
    Keys.onEscapePressed: event => {
        if (fx.phase === "asking") fx.act("voice.confirm", { yes: false })
        else if (fx.live && !fx.recording) fx.act("voice.cancel")
        Store.act("ui.close", {}, function () {})
        event.accepted = true
    }
    function enter() {
        if (fx.phase === "asking") fx.act("voice.confirm", { yes: true })
        else if (fx.live && !fx.recording) fx.act("voice.stop")
        else if (!fx.recording && !fx.busy) fx.act("voice.listen", { mode: fx.d.mode || "dictate" })
    }
    Component.onCompleted: fx.forceActiveFocus()

    Column {
        id: col
        x: Theme.pad
        width: fx.width - 2 * Theme.pad
        spacing: Theme.gap

        Row {
            width: parent.width
            spacing: Theme.pad
            Orb {
                id: orb
                size: 112
                level: fx.live ? (fx.d.mic.level || 0) : fx.d.speaking ? (fx.d.speaking.level || 0) : 0
                tint: fx.ink
                mode: fx.live ? "live" : fx.d.speaking ? "speak" : fx.phase === "asking" ? "ask"
                    : fx.phase === "done" ? "done" : fx.phase === "failed" ? "fail" : fx.busy ? "busy" : "idle"
                glyph: fx.recording ? "fiber_manual_record" : ""
            }
            Column {
                width: parent.width - orb.width - Theme.pad
                anchors.verticalCenter: parent.verticalCenter
                spacing: Theme.xs
                Text {
                    width: parent.width
                    wrapMode: Text.Wrap
                    text: fx.recording ? fx.tr(fx.rd.recording.paused ? "mod-voice.ui.rec.paused" : "mod-voice.ui.rec.on")
                        : fx.phase === "asking" && fx.d.asking ? (V.said(fx.tr, fx.d.asking.say) || fx.tr("mod-voice.ui.ask.generic"))
                        : V.phaseWord(fx.tr, fx.d)
                    color: fx.phase === "failed" ? Theme.error : Theme.fg
                    font.pixelSize: Theme.fsTitle
                    font.weight: Theme.wMedium
                    font.family: Theme.fam(text, Theme.families)
                }
                Text {
                    visible: fx.recording
                    text: V.clock(V.recorded(fx.rd.recording, fx.now))
                    color: Theme.error
                    font.pixelSize: Theme.fsDisplay
                    font.features: ({ "tnum": 1 })
                    font.family: Theme.fam(text, Theme.families)
                }
                // What was heard: while writing it shimmers in, after the turn it stands.
                Text {
                    visible: !fx.recording && (fx.d.heard || "") !== ""
                    width: parent.width
                    wrapMode: Text.Wrap
                    maximumLineCount: 4
                    elide: Text.ElideRight
                    text: "“" + (fx.d.heard || "") + "”"
                    color: Theme.dim
                    font.pixelSize: Theme.fs
                    font.italic: true
                    font.family: Theme.fam(text, Theme.families)
                }
                Text {
                    visible: !fx.recording && fx.d.outcome !== undefined && (fx.phase === "done" || fx.phase === "failed")
                    width: parent.width
                    wrapMode: Text.Wrap
                    text: {
                        var o = fx.d.outcome || {}
                        var l = V.said(fx.tr, o.say)
                        var why = o.reason ? fx.tr(o.reason) : ""
                        return l !== "" ? l + (why !== "" && o.kind !== "ran" ? " — " + why : "") : why
                    }
                    color: fx.phase === "failed" ? Theme.error : Theme.fg
                    font.pixelSize: Theme.fsLabel
                    font.family: Theme.fam(text, Theme.families)
                }
                Text {
                    visible: fx.live && !fx.recording && fx.d.setup && fx.d.setup.recognizer && fx.d.setup.recognizer.local === false
                    width: parent.width
                    wrapMode: Text.Wrap
                    text: V.put(fx.tr("mod-voice.ui.cloud.sent"), { host: (fx.d.setup && fx.d.setup.recognizer.host) || "" })
                    color: Theme.warning
                    font.pixelSize: Theme.fsCaption
                    font.family: Theme.fam(text, Theme.families)
                }
            }
        }

        // The mode, before and between turns.
        Row {
            visible: !fx.recording && fx.phase !== "asking"
            spacing: Theme.xs
            Repeater {
                model: ["dictate", "command", "ask"]
                delegate: Button {
                    required property string modelData
                    icon: modelData === "dictate" ? "keyboard_voice" : modelData === "command" ? "record_voice_over" : "voice_chat"
                    label: fx.tr("mod-voice.ui.mode." + modelData)
                    primary: (fx.d.mode || "dictate") === modelData
                    enabled: !fx.busy
                    Accessible.role: Accessible.RadioButton
                    Accessible.name: label
                    onClicked: {
                        if (fx.live) fx.act("voice.cancel")
                        fx.act("voice.listen", { mode: modelData, target: modelData === "ask" ? "ai" : "window" })
                    }
                }
            }
        }

        Row {
            spacing: Theme.gap
            // A question.
            Button {
                visible: fx.phase === "asking"
                primary: true
                icon: "check"
                label: fx.tr("mod-voice.ui.ask.yes")
                onClicked: fx.act("voice.confirm", { yes: true })
            }
            Button {
                visible: fx.phase === "asking"
                icon: "close"
                label: fx.tr("mod-voice.ui.ask.no")
                onClicked: fx.act("voice.confirm", { yes: false })
            }
            // Listening.
            Button {
                visible: fx.live && !fx.recording
                primary: true
                icon: "stop_circle"
                label: fx.tr("mod-voice.ui.stop")
                onClicked: fx.act("voice.stop")
            }
            Button {
                visible: (fx.live && !fx.recording) || fx.busy
                icon: "close"
                label: fx.tr("mod-voice.ui.cancel")
                onClicked: fx.act("voice.cancel")
            }
            // A recording.
            Button {
                visible: fx.recording
                icon: fx.rd.recording && fx.rd.recording.paused ? "fiber_manual_record" : "pause"
                label: fx.tr(fx.rd.recording && fx.rd.recording.paused ? "mod-voice.ui.rec.resume" : "mod-voice.ui.rec.pause")
                onClicked: fx.act("voice.record.pause")
            }
            Button {
                visible: fx.recording
                primary: true
                icon: "stop"
                label: fx.tr("mod-voice.ui.rec.stop")
                onClicked: fx.act("voice.record.stop")
            }
            // Speaking.
            Button {
                visible: !!fx.d.speaking
                icon: "volume_off"
                label: fx.tr("mod-voice.action.hush")
                onClicked: fx.act("voice.hush")
            }
            Button {
                visible: !fx.recording && !fx.live && !fx.busy && fx.phase !== "asking"
                icon: "open_in_full"
                label: fx.tr("mod-voice.ui.open")
                onClicked: Store.act("mod.panel.open", { id: "voice", panel: "voice" }, function () {})
            }
        }
        Text {
            visible: fx.phase === "asking"
            text: fx.tr("mod-voice.ui.ask.hint")
            color: Theme.dim
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
        }
        Text {
            visible: fx.errorKey !== ""
            width: parent.width
            wrapMode: Text.Wrap
            text: fx.tr(fx.errorKey)
            color: Theme.error
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
        }
    }
}
