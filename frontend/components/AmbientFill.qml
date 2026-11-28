import QtQuick
import "../core"

// W103 (docs/ux/time-and-weather.md "Ambient time", `clock.ambient = fill`): the bar's background fills with the ambient
// claim — the user's "fill the bar slowly till the tick is" — from the bar's start (top for a side bar) to the share, in
// the claim's role at a low alpha, under the modules. A mark tints the whole bar faintly; an alert pulses with motion on
// and holds steady without. Put it inside the bar's ground, filling it; `radius` follows the ground's corners.
Item {
    id: af
    property bool vertical: false
    property real radius: 0
    property bool shown: true
    readonly property bool want: Ambient.fill && shown && width > 0 && height > 0
    visible: want
    readonly property bool counted: want
    onCountedChanged: Ambient.viewers += counted ? 1 : -1
    Component.onCompleted: if (counted) Ambient.viewers += 1
    Component.onDestruction: if (counted) Ambient.viewers -= 1

    readonly property real share: Ambient.mark ? 1 : Ambient.share
    // Whole pixels only: the bar is not redrawn for a change it would not show.
    readonly property int px: Math.round(share * (vertical ? height : width))
    Rectangle {
        x: 0
        y: 0
        width: af.vertical ? af.width : af.px
        height: af.vertical ? af.px : af.height
        radius: af.radius
        color: Qt.alpha(Ambient.color, Ambient.mark ? 0.10 : 0.22)
    }
    readonly property bool pulsing: want && Ambient.pulse && Theme.stdMs > 0
    SequentialAnimation on opacity {
        running: af.pulsing
        loops: Animation.Infinite
        onRunningChanged: if (!running) af.opacity = 1
        NumberAnimation { to: 0.3; duration: 450; easing.type: Easing.InOutSine }
        NumberAnimation { to: 1; duration: 450; easing.type: Easing.InOutSine }
    }
}
