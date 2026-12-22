import QtQuick
import "../core"

// The shake of a wrong password (W119): one hand for the lock faces, the greeter and the authentication dialog, where
// each had its own steps in fixed milliseconds. Put it in the `transform` of what shakes and call `restart()`: a swing of
// `amount` px that dies away on one smooth curve, its length three quick motion tokens, so the profile and the speed count.
// None with motion off or reduced (`Theme.springOn`): the message and the colour say it. One-shot; at rest nothing runs (Ma).
Translate {
    id: s
    property real amount: 12
    // Whole steps of this many px (a pixel look's grid); 0: none.
    property real grid: 0
    property real t: 1
    readonly property real off: t >= 1 ? 0 : amount * Math.sin(t * Math.PI * 5) * Math.pow(1 - t, 1.4)
    x: grid > 0 ? Math.round(off / grid) * grid : off
    function restart() { if (Theme.springOn && Theme.quickMs > 0) swing.restart() }
    readonly property NumberAnimation swing: NumberAnimation {
        target: s
        property: "t"
        from: 0
        to: 1
        duration: Theme.quickMs * 3
    }
}
