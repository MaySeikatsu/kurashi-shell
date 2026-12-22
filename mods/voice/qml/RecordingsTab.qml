import QtQuick
import qs.core
import qs.kit
import "Voice.js" as V

// Recordings (docs/ux/voice.md "The recorder"): the record button and, while recording, its clock, the voice's bars,
// Pause and Stop; then the library, newest first — each memo its title (the date until renamed), length and size, its
// waveform with the playhead (a click seeks), its words once transcribed, and its tools: play, transcribe, copy the
// words, ask the AI about it, rename, trim, delete (asked). Empty: what it is for. The playhead's clock runs only while
// something plays and the tab shows (Ma). Keys: the record button first; Tab through the rows' controls.
Column {
    id: r
    required property var panel
    property real fillHeight: 0
    spacing: Theme.pad
    readonly property var d: panel.d
    readonly property var rd: panel.rd
    readonly property var rec: rd.recording
    readonly property bool recording: rec !== undefined
    readonly property var list: rd.list || []
    readonly property Item keys: recBtn
    function tr(k) { return I18n.tr(k) }

    property real now: Date.now()
    Timer {
        interval: 100
        repeat: true
        running: r.visible && ((r.rd.playing && r.rd.playing.since_ms !== undefined) || (r.recording && r.rec.since_ms !== undefined))
        onTriggered: r.now = Date.now()
    }

    // ---- The recorder.
    Block {
        width: r.width
        implicitHeight: head.implicitHeight + 2 * Theme.pad + chromeH
        Row {
            id: head
            x: Theme.pad
            y: Theme.pad
            width: parent.width - 2 * Theme.pad
            spacing: Theme.pad
            Item {
                id: recBtn
                width: 56
                height: 56
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: r.tr(r.recording ? "mod-voice.ui.rec.stop" : "mod-voice.ui.rec.start")
                Keys.onReturnPressed: r.panel.act("voice.record")
                Keys.onEnterPressed: r.panel.act("voice.record")
                Keys.onSpacePressed: r.panel.act("voice.record")
                Rectangle {
                    anchors.fill: parent
                    radius: width / 2
                    color: "transparent"
                    border.width: 3
                    border.color: Theme.error
                }
                // Round while ready, a rounded square while it records: the button says what a press does.
                Rectangle {
                    anchors.centerIn: parent
                    width: r.recording ? 22 : 40
                    height: width
                    radius: r.recording ? Theme.rSm : width / 2
                    color: Theme.error
                    Behavior on width { enabled: Theme.springOn; SpringAnimation { spring: Theme.spring; damping: Theme.damping } }
                }
                FocusRing { anchors.fill: parent; anchors.margins: -3; shown: recBtn.activeFocus; corner: width / 2 }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: r.panel.act("voice.record") }
            }
            Column {
                width: parent.width - recBtn.width - (pauseBtn.visible ? pauseBtn.width + Theme.pad : 0) - Theme.pad
                anchors.verticalCenter: parent.verticalCenter
                spacing: Theme.xs
                Text {
                    text: r.recording ? V.clock(V.recorded(r.rec, r.now)) : r.tr("mod-voice.ui.rec.start")
                    color: r.recording ? Theme.error : Theme.fg
                    font.pixelSize: r.recording ? Theme.fsDisplay : Theme.fsTitle
                    font.features: ({ "tnum": 1 })
                    font.family: Theme.fam(text, Theme.families)
                }
                Bars {
                    visible: r.recording
                    count: 24
                    barH: 22
                    live: !!(r.d.mic && r.d.mic.live)
                    level: r.d.mic && r.d.mic.live ? (r.d.mic.level || 0) : 0
                    tint: Theme.error
                }
                Text {
                    visible: !r.recording
                    width: parent.width
                    wrapMode: Text.Wrap
                    text: r.tr("mod-voice.ui.rec.hint")
                    color: Theme.dim
                    font.pixelSize: Theme.fsCaption
                    font.family: Theme.fam(text, Theme.families)
                }
            }
            Button {
                id: pauseBtn
                visible: r.recording
                anchors.verticalCenter: parent.verticalCenter
                icon: r.rec && r.rec.paused ? "fiber_manual_record" : "pause"
                label: r.tr(r.rec && r.rec.paused ? "mod-voice.ui.rec.resume" : "mod-voice.ui.rec.pause")
                onClicked: r.panel.act("voice.record.pause")
            }
        }
    }

    // ---- The library.
    Text {
        visible: r.list.length === 0 && !r.recording
        width: r.width
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        topPadding: Theme.pad
        bottomPadding: Theme.pad
        text: r.tr("mod-voice.ui.rec.empty")
        color: Theme.dim
        font.pixelSize: Theme.fs
        font.family: Theme.fam(text, Theme.families)
    }
    Item {
        visible: r.list.length > 0
        width: r.width
        height: Math.min(lib.contentHeight, r.fillHeight > 0 ? Math.max(200, r.fillHeight - y) : 460)
        Flickable {
            id: lib
            FocusFollow { view: lib }
            anchors.fill: parent
            clip: true
            contentHeight: libCol.implicitHeight
            boundsBehavior: Flickable.StopAtBounds
            Column {
                id: libCol
                width: lib.width
                spacing: Theme.gap
                Repeater {
                    model: r.list
                    delegate: RecordingRow {
                        required property var modelData
                        width: libCol.width
                        rec: modelData
                        playing: r.rd.playing && r.rd.playing.id === modelData.id ? r.rd.playing : null
                        now: r.now
                        panel: r.panel
                    }
                }
            }
        }
        ScrollEdge { view: lib }
    }
    Text {
        visible: r.list.length > 0
        width: r.width
        text: V.put(r.tr("mod-voice.ui.rec.footer" + ((r.rd.count || 0) === 1 ? ".one" : "") + (r.rd.keep_days > 0 ? ".keep" : "")),
            { n: r.rd.count || 0, size: V.bytes(r.rd.total_bytes || 0, r.tr), days: r.rd.keep_days || 0 })
        color: Theme.dim
        font.pixelSize: Theme.fsCaption
        font.family: Theme.fam(text, Theme.families)
    }
}
