import QtQuick
import qs.core
import qs.kit
import "Voice.js" as V

// One voice memo (RecordingsTab): play or pause, the title (F2 or a double click renames: Enter keeps, Esc leaves),
// when and how long, the waveform with the playhead (a click seeks), the words once transcribed (two lines, a click
// shows all), and the tools. Trim shows two handles on the waveform with Keep and Cancel; Delete asks in the row.
Block {
    id: row
    required property var rec
    required property var panel
    property var playing: null
    property real now: 0
    property bool renaming: false
    property bool trimming: false
    property bool asking: false
    property bool wide: false
    implicitHeight: col.implicitHeight + 2 * Theme.gap + Theme.shadowDy
    function tr(k) { return I18n.tr(k) }
    readonly property bool isPlaying: playing !== null && playing.since_ms !== undefined
    readonly property real at: playing ? V.played(playing, now) / Math.max(1, rec.duration_ms) : -1

    function rename() {
        row.renaming = true
        Qt.callLater(function () { nameIn.text = row.rec.title || ""; nameIn.selectAll(); nameIn.forceActiveFocus() })
    }

    Column {
        id: col
        x: Theme.gap
        y: Theme.gap
        width: parent.width - 2 * Theme.gap
        spacing: Theme.xs

        Row {
            width: parent.width
            spacing: Theme.gap
            IconButton {
                id: playBtn
                anchors.verticalCenter: parent.verticalCenter
                icon: row.isPlaying ? "pause" : "play_arrow"
                lit: row.isPlaying
                a11y: row.tr(row.isPlaying ? "mod-voice.action.pause" : "mod-voice.action.play") + ": " + V.title(row.rec, Qt.locale())
                onClicked: row.isPlaying ? row.panel.act("voice.pause") : row.panel.act("voice.play", { id: row.rec.id })
                Keys.onPressed: event => {
                    if (event.key === Qt.Key_F2) { row.rename(); event.accepted = true }
                    else if (event.key === Qt.Key_Delete) { row.asking = true; event.accepted = true }
                }
            }
            Column {
                width: parent.width - playBtn.width - Theme.gap
                anchors.verticalCenter: parent.verticalCenter
                spacing: 2
                Text {
                    visible: !row.renaming
                    width: parent.width
                    elide: Text.ElideRight
                    text: V.title(row.rec, Qt.locale())
                    color: Theme.fg
                    font.pixelSize: Theme.fs
                    font.weight: Theme.wMedium
                    font.family: Theme.fam(text, Theme.families)
                    MouseArea { anchors.fill: parent; onDoubleClicked: row.rename() }
                }
                TextInput {
                    id: nameIn
                    visible: row.renaming
                    width: parent.width
                    color: Theme.fg
                    selectionColor: Theme.selected
                    selectedTextColor: Theme.fgOnSelected
                    font.pixelSize: Theme.fs
                    font.family: Theme.fam(text, Theme.families)
                    Accessible.role: Accessible.EditableText
                    Accessible.name: row.tr("mod-voice.action.rename")
                    Keys.onReturnPressed: { row.panel.act("voice.rename", { id: row.rec.id, title: text }); row.renaming = false; playBtn.forceActiveFocus() }
                    Keys.onEnterPressed: { row.panel.act("voice.rename", { id: row.rec.id, title: text }); row.renaming = false; playBtn.forceActiveFocus() }
                    Keys.onEscapePressed: event => { row.renaming = false; playBtn.forceActiveFocus(); event.accepted = true }
                    Rectangle { anchors.fill: parent; anchors.margins: -3; z: -1; radius: Theme.rSm; color: Theme.container; border.width: 1; border.color: Theme.focusRing }
                }
                Text {
                    text: V.put(row.tr("mod-voice.ui.rec.meta"), {
                        when: row.rec.title ? new Date(row.rec.created_ms).toLocaleString(Qt.locale(), "d MMM, HH:mm") : "",
                        length: row.playing ? V.clock(V.played(row.playing, row.now)) + " / " + V.clock(row.rec.duration_ms) : V.clock(row.rec.duration_ms),
                        size: V.bytes(row.rec.bytes || 0, row.tr)
                    }).replace(/^ · /, "")
                    color: Theme.dim
                    font.pixelSize: Theme.fsCaption
                    font.features: ({ "tnum": 1 })
                    font.family: Theme.fam(text, Theme.families)
                }
            }
        }

        Wave {
            id: wave
            width: parent.width
            height: 34
            peaks: row.rec.peaks || []
            at: row.at
            trimming: row.trimming
            tint: Theme.accent
            a11yName: V.put(row.tr("mod-voice.ui.rec.wave"), { title: V.title(row.rec, Qt.locale()) })
            onSeek: f => row.panel.act("voice.play", { id: row.rec.id, from_ms: Math.round(f * row.rec.duration_ms) })
        }

        // The words.
        Text {
            visible: !!row.rec.transcript
            width: parent.width
            wrapMode: Text.Wrap
            maximumLineCount: row.wide ? 40 : 2
            elide: Text.ElideRight
            text: row.rec.transcript || ""
            color: Theme.fg
            font.pixelSize: Theme.fsLabel
            font.family: Theme.fam(text, Theme.families)
            MouseArea { anchors.fill: parent; onClicked: row.wide = !row.wide }
        }
        LoadingText {
            visible: row.rec.transcribing === true
            loading: visible
            words: row.tr("mod-voice.ui.rec.transcribing")
        }

        // The tools, or the question of the moment.
        Row {
            visible: !row.trimming && !row.asking
            spacing: Theme.xs
            IconButton {
                visible: !row.rec.transcript && row.rec.transcribing !== true
                icon: "subtitles"
                a11y: row.tr("mod-voice.action.transcribe")
                onClicked: row.panel.act("voice.transcribe", { id: row.rec.id })
            }
            IconButton {
                visible: !!row.rec.transcript
                icon: "content_copy"
                a11y: row.tr("mod-voice.action.copy_text")
                onClicked: row.panel.act("voice.copy_text", { id: row.rec.id })
            }
            IconButton {
                visible: !!row.rec.transcript
                icon: "smart_toy"
                a11y: row.tr("mod-voice.action.share")
                onClicked: row.panel.act("voice.share", { id: row.rec.id })
            }
            IconButton { icon: "edit"; a11y: row.tr("mod-voice.action.rename"); onClicked: row.rename() }
            IconButton {
                icon: "content_cut"
                a11y: row.tr("mod-voice.action.trim")
                onClicked: { wave.trimStart = 0; wave.trimEnd = 1; row.trimming = true; wave.forceActiveFocus() }
            }
            IconButton { icon: "delete"; a11y: row.tr("mod-voice.action.delete"); onClicked: row.asking = true }
        }
        Row {
            visible: row.trimming
            spacing: Theme.gap
            Button {
                primary: true
                icon: "content_cut"
                label: row.tr("mod-voice.ui.rec.trim_keep")
                onClicked: {
                    row.panel.act("voice.trim", { id: row.rec.id, start_ms: Math.round(wave.trimStart * row.rec.duration_ms), end_ms: Math.round(wave.trimEnd * row.rec.duration_ms) })
                    row.trimming = false
                }
            }
            Button { label: row.tr("mod-voice.ui.cancel"); onClicked: row.trimming = false }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: V.clock(wave.trimStart * row.rec.duration_ms) + " – " + V.clock(wave.trimEnd * row.rec.duration_ms)
                color: Theme.dim
                font.pixelSize: Theme.fsCaption
                font.features: ({ "tnum": 1 })
                font.family: Theme.fam(text, Theme.families)
            }
        }
        Row {
            visible: row.asking
            spacing: Theme.gap
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: row.tr("mod-voice.ui.rec.delete_ask")
                color: Theme.fg
                font.pixelSize: Theme.fsLabel
                font.family: Theme.fam(text, Theme.families)
            }
            Button { primary: true; icon: "delete"; label: row.tr("mod-voice.action.delete"); onClicked: { row.asking = false; row.panel.act("voice.delete", { id: row.rec.id }) } }
            Button { label: row.tr("mod-voice.ui.cancel"); onClicked: row.asking = false }
        }
    }
}
