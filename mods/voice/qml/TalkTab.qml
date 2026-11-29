import QtQuick
import qs.core
import qs.kit
import "Voice.js" as V

// Talk (docs/ux/voice.md "panel"): the orb at its largest, the mode as three pills, the talk button — hold the mouse
// or Space to talk (push to talk), click or Enter to start and end —, a question's Yes and No, what was heard and done,
// the last turns with Copy and Type again, and what to try saying. Dictation from here types into the window that had
// the keys before the panel: when the turn ends, the panel steps aside first.
Column {
    id: t
    required property var panel
    spacing: Theme.pad
    readonly property var d: panel.d
    readonly property bool live: !!(d.mic && d.mic.live) && d.mic.use === "listen"
    readonly property string phase: d.phase || "idle"
    readonly property bool busy: phase === "transcribing" || phase === "cleaning" || phase === "thinking"
    readonly property string mode: d.mode || "dictate"
    readonly property Item keys: talk
    property string chosen: mode
    function tr(k) { return I18n.tr(k) }

    function start() {
        if (t.busy || t.live) return
        t.panel.act("voice.listen", { mode: t.chosen, target: t.chosen === "ask" ? "ai" : "window" })
    }
    function end() {
        if (!t.live) return
        t.panel.act("voice.stop")
        // The words go to the window behind the panel: the panel steps aside before they are typed.
        if (t.mode === "dictate") Store.act("ui.close", {}, function () {})
    }
    function toggle() { if (t.live) t.end(); else t.start() }

    // ---- The orb and the words of the moment.
    Item {
        width: parent.width
        height: 200
        Orb {
            id: orb
            anchors.horizontalCenter: parent.horizontalCenter
            size: 168
            level: t.live ? (t.d.mic.level || 0) : t.d.speaking ? (t.d.speaking.level || 0) : 0
            tint: t.live ? Theme.error : t.phase === "asking" ? Theme.warning : t.phase === "failed" ? Theme.error
                : t.d.speaking ? Theme.secondary : Theme.accent
            mode: t.live ? "live" : t.d.speaking ? "speak" : t.phase === "asking" ? "ask"
                : t.phase === "done" ? "done" : t.phase === "failed" ? "fail" : t.busy ? "busy" : "idle"
            showGlyph: false
        }
        // The talk button sits in the orb: the disc is the button.
        Item {
            id: talk
            anchors.centerIn: orb
            width: 84
            height: 84
            activeFocusOnTab: true
            Accessible.role: Accessible.Button
            Accessible.name: t.tr(t.live ? "mod-voice.ui.talk.stop" : "mod-voice.ui.talk.start")
            Accessible.description: t.tr("mod-voice.ui.talk.hint")
            property bool held: false
            property real downAt: 0
            Keys.onSpacePressed: event => {
                if (event.isAutoRepeat) { event.accepted = true; return }
                talk.held = true
                talk.downAt = Date.now()
                t.start()
                event.accepted = true
            }
            Keys.onReleased: event => {
                if (event.key !== Qt.Key_Space || event.isAutoRepeat) return
                talk.held = false
                // A tap toggles, a hold talks until released.
                if (Date.now() - talk.downAt > 400) t.end()
                event.accepted = true
            }
            Keys.onReturnPressed: t.toggle()
            Keys.onEnterPressed: t.toggle()
            Rectangle {
                anchors.fill: parent
                radius: width / 2
                color: talk.held || ma.pressed ? Qt.alpha(orb.tint, 0.35) : "transparent"
            }
            Icon {
                anchors.centerIn: parent
                name: t.live ? "stop" : t.busy ? "graphic_eq" : t.chosen === "command" ? "record_voice_over" : t.chosen === "ask" ? "voice_chat" : "mic"
                glyph: "●"
                size: 36
                color: t.live ? Theme.error : Theme.fg
            }
            FocusRing { anchors.fill: parent; shown: talk.activeFocus; corner: width / 2 }
            MouseArea {
                id: ma
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                property real downAt: 0
                property bool started: false
                onPressed: {
                    downAt = Date.now()
                    started = !t.live
                    if (started) t.start()
                }
                onReleased: {
                    if (started && Date.now() - downAt > 400) t.end()
                    else if (!started) t.end()
                }
            }
        }
    }

    Text {
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        text: t.phase === "asking" && t.d.asking ? (V.said(t.tr, t.d.asking.say) || t.tr("mod-voice.ui.ask.generic"))
            : t.phase === "idle" && !t.d.speaking ? t.tr("mod-voice.ui.talk.hint") : V.phaseWord(t.tr, t.d)
        color: t.phase === "failed" ? Theme.error : t.phase === "idle" ? Theme.dim : Theme.fg
        font.pixelSize: t.phase === "idle" ? Theme.fsLabel : Theme.fsTitle
        font.family: Theme.fam(text, Theme.families)
    }
    Text {
        visible: (t.d.heard || "") !== "" && t.phase !== "idle"
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        text: "“" + (t.d.heard || "") + "”"
        color: Theme.dim
        font.pixelSize: Theme.fs
        font.italic: true
        font.family: Theme.fam(text, Theme.families)
    }
    Text {
        visible: t.d.outcome !== undefined && (t.phase === "done" || t.phase === "failed")
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        text: {
            var o = t.d.outcome || {}
            var l = V.said(t.tr, o.say)
            var why = o.reason ? t.tr(o.reason) : ""
            return l !== "" ? l + (why !== "" && o.kind !== "ran" ? " — " + why : "") : why
        }
        color: t.phase === "failed" ? Theme.error : Theme.fg
        font.pixelSize: Theme.fsLabel
        font.family: Theme.fam(text, Theme.families)
    }
    Row {
        visible: t.phase === "asking"
        anchors.horizontalCenter: parent.horizontalCenter
        spacing: Theme.gap
        Button { primary: true; icon: "check"; label: t.tr("mod-voice.ui.ask.yes"); onClicked: t.panel.act("voice.confirm", { yes: true }) }
        Button { icon: "close"; label: t.tr("mod-voice.ui.ask.no"); onClicked: t.panel.act("voice.confirm", { yes: false }) }
    }

    // ---- The mode.
    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        spacing: Theme.xs
        Repeater {
            model: ["dictate", "command", "ask"]
            delegate: Button {
                required property string modelData
                icon: modelData === "dictate" ? "keyboard_voice" : modelData === "command" ? "record_voice_over" : "voice_chat"
                label: t.tr("mod-voice.ui.mode." + modelData)
                primary: t.chosen === modelData
                Accessible.role: Accessible.RadioButton
                Accessible.name: label + (primary ? ": " + t.tr("mod-voice.ui.tab.open") : "")
                onClicked: t.chosen = modelData
            }
        }
    }
    Text {
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        text: t.tr("mod-voice.ui.mode." + t.chosen + ".hint")
        color: Theme.dim
        font.pixelSize: Theme.fsCaption
        font.family: Theme.fam(text, Theme.families)
    }

    // ---- What to try saying (commands).
    Flow {
        visible: t.chosen === "command"
        width: parent.width
        spacing: Theme.xs
        Repeater {
            model: ["timer", "dnd", "open", "task", "search", "lock"]
            delegate: Chip {
                required property string modelData
                text: "“" + t.tr("mod-voice.ui.try." + modelData) + "”"
            }
        }
    }

    // ---- The last turns (memory only).
    Label {
        visible: (t.d.history || []).length > 0
        text: t.tr("mod-voice.ui.history")
        font.pixelSize: Theme.fsLabel
    }
    Repeater {
        model: (t.d.history || []).slice(0, 6)
        delegate: Block {
            id: turn
            required property var modelData
            width: t.width
            implicitHeight: tcol.implicitHeight + 2 * Theme.gap
            Row {
                x: Theme.gap
                y: Theme.gap
                width: parent.width - 2 * Theme.gap
                spacing: Theme.gap
                Icon {
                    name: turn.modelData.mode === "command" ? "record_voice_over" : turn.modelData.mode === "ask" ? "voice_chat" : "keyboard_voice"
                    glyph: "●"
                    color: Theme.dim
                }
                Column {
                    id: tcol
                    width: parent.width - 2 * Theme.iconSize - 2 * 28 - 3 * Theme.gap
                    spacing: 2
                    Text {
                        width: parent.width
                        elide: Text.ElideRight
                        maximumLineCount: 2
                        wrapMode: Text.Wrap
                        text: turn.modelData.text || turn.modelData.heard || ""
                        color: Theme.fg
                        font.pixelSize: Theme.fs
                        font.family: Theme.fam(text, Theme.families)
                    }
                    Text {
                        width: parent.width
                        elide: Text.ElideRight
                        text: V.said(t.tr, turn.modelData.say)
                        color: Theme.dim
                        font.pixelSize: Theme.fsCaption
                        font.family: Theme.fam(text, Theme.families)
                    }
                }
                IconButton {
                    icon: "content_copy"
                    a11y: t.tr("mod-voice.action.copy")
                    onClicked: t.panel.act("voice.copy", { turn: turn.modelData.id })
                }
                IconButton {
                    visible: turn.modelData.mode === "dictate" && !!turn.modelData.text
                    icon: "replay"
                    a11y: t.tr("mod-voice.action.repeat")
                    onClicked: {
                        Store.act("ui.close", {}, function () {})
                        t.panel.act("voice.repeat", { turn: turn.modelData.id })
                    }
                }
            }
        }
    }
}
