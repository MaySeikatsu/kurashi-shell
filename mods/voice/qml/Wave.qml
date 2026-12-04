import QtQuick
import qs.core
import qs.kit

// A recording's waveform (docs/ux/voice.md "The recorder"): its 64 bars, mirrored round the middle; the part played in
// the accent colour, the playhead a thin line. A click or a drag seeks (`seek(fraction)`); in trim mode two handles mark
// what is kept (`trimStart`, `trimEnd`, fractions) and the rest is dimmed. Left/Right move the playhead (or the focused
// handle) by a twentieth when it has the keys.
Item {
    id: w
    property var peaks: []
    property real at: -1            // the playhead, 0..1; -1 for none
    property bool trimming: false
    property real trimStart: 0
    property real trimEnd: 1
    property color tint: Theme.accent
    property string a11yName: ""
    signal seek(real fraction)
    implicitHeight: 36
    activeFocusOnTab: true
    Accessible.role: Accessible.Slider
    Accessible.name: a11yName

    property int handle: 0          // the handle the keys move in trim mode: 0 start, 1 end
    function nudge(d) {
        if (w.trimming) {
            if (w.handle === 0) w.trimStart = Math.max(0, Math.min(w.trimEnd - 0.05, w.trimStart + d))
            else w.trimEnd = Math.min(1, Math.max(w.trimStart + 0.05, w.trimEnd + d))
        } else {
            w.seek(Math.max(0, Math.min(1, (w.at < 0 ? 0 : w.at) + d)))
        }
    }
    Keys.onLeftPressed: nudge(-0.05)
    Keys.onRightPressed: nudge(0.05)
    Keys.onTabPressed: event => { if (w.trimming && w.handle === 0) { w.handle = 1; event.accepted = true } else event.accepted = false }

    Row {
        id: row
        anchors.fill: parent
        spacing: 1
        Repeater {
            model: w.peaks.length
            delegate: Rectangle {
                required property int index
                readonly property real f: (index + 0.5) / Math.max(1, w.peaks.length)
                readonly property bool kept: !w.trimming || (f >= w.trimStart && f <= w.trimEnd)
                width: Math.max(1, (row.width - (w.peaks.length - 1)) / Math.max(1, w.peaks.length))
                height: Math.max(2, row.height * (w.peaks[index] || 0) / 100)
                anchors.verticalCenter: parent.verticalCenter
                radius: width / 2
                color: w.at >= 0 && f <= w.at ? w.tint : Theme.dim
                opacity: kept ? (w.at >= 0 && f <= w.at ? 1 : 0.55) : 0.15
            }
        }
    }
    Rectangle {
        visible: w.at >= 0 && !w.trimming
        x: Math.round(w.at * (w.width - width))
        width: 2
        height: w.height
        radius: 1
        color: w.tint
    }
    // The trim handles.
    Repeater {
        model: w.trimming ? 2 : 0
        delegate: Rectangle {
            required property int index
            readonly property real f: index === 0 ? w.trimStart : w.trimEnd
            x: Math.round(f * w.width) - width / 2
            y: -2
            width: 6
            height: w.height + 4
            radius: 3
            color: w.tint
            border.width: w.activeFocus && w.handle === index ? 2 : 0
            border.color: Theme.focusRing
            MouseArea {
                anchors.fill: parent
                anchors.margins: -6
                cursorShape: Qt.SizeHorCursor
                preventStealing: true
                onPressed: w.handle = index
                onPositionChanged: mouse => {
                    var p = mapToItem(w, mouse.x, mouse.y)
                    var fr = Math.max(0, Math.min(1, p.x / Math.max(1, w.width)))
                    if (index === 0) w.trimStart = Math.min(fr, w.trimEnd - 0.05)
                    else w.trimEnd = Math.max(fr, w.trimStart + 0.05)
                }
            }
        }
    }
    MouseArea {
        anchors.fill: parent
        enabled: !w.trimming
        cursorShape: Qt.PointingHandCursor
        onPressed: mouse => { w.forceActiveFocus(); w.seek(Math.max(0, Math.min(1, mouse.x / Math.max(1, width)))) }
    }
    FocusRing { anchors.fill: parent; anchors.margins: -3; shown: w.activeFocus && !w.trimming; corner: Theme.rSm }
}
