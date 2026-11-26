import QtQuick

// The health views' wall clock (Ma): it runs only while `wanted` (a view that says an age, a now marker or a breath is on
// screen) and wakes on the whole `step` (ms), so "14 min ago" changes on the minute and a breath's count on the second.
// `now` is Unix ms, current when the clock starts.
Timer {
    id: c
    property bool wanted: false
    property int step: 60000
    property real now: Date.now()
    repeat: false
    function arm() {
        c.now = Date.now()
        c.interval = c.step - (c.now % c.step) + 5
        c.start()
    }
    Component.onCompleted: if (c.wanted) c.arm()
    onWantedChanged: c.wanted ? c.arm() : c.stop()
    onStepChanged: if (c.wanted) c.arm()
    onTriggered: c.arm()
}
