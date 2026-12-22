import QtQuick
import "../core"
import "../core/motion"
import "."

// One panel's way between shut (0) and open (1). The daemon's word is `want`; a finger may hold the value meanwhile
// (`begin`, `move`, `end`), from the panel itself or from a bar in another window. Let go, it travels on the way the
// finger went, and the action is sent (`ask`): until the daemon answers it stays where it was sent, and a refusal
// takes it back. Nothing runs at rest.
QtObject {
    id: s
    property string name: ""
    property var screen: null
    property bool want: false
    property int asking: -1             // 1 or 0 while an action is on its way, else -1
    readonly property bool target: asking >= 0 ? asking === 1 : want
    property bool pulling: false
    property bool byHand: false         // opened by a pull (it stays on the screen where it was pulled)
    readonly property real value: Math.max(0, Math.min(1, drv.value))
    readonly property bool up: target || pulling || drv.running || drv.value > 0.001
    // A finger rests where a pull may start: the window is made already (empty, taking no input), so the panel follows
    // from the first moved pixel. `cool` when the finger is gone; a pull or a tap has taken over by then.
    property bool warming: false
    function warm(scr) { if (up) return; screen = scr; warming = true }
    function cool() { Qt.callLater(function () { s.warming = false }) }
    signal ask(bool open)

    onAskingChanged: if (asking >= 0) late.restart(); else late.stop()   // (a timer that fires costs every window a frame)
    onWantChanged: if (asking >= 0 && want === (asking === 1)) asking = -1
    onUpChanged: if (!up) byHand = false
    function refused() { asking = -1 }

    property real base: 0
    function begin(scr) {
        if (!up) { screen = scr; byHand = true }
        base = value
        pulling = true
        drv.track(base, 0, 1)
    }
    // `d`: how far the finger went since, as a share of the whole way (positive: opening).
    function move(d) { if (pulling) drv.track(Math.max(0, Math.min(1, base + d)), 0, 1) }
    // `v`: its speed in px/s (positive: opening), `span` the whole way in px.
    function end(v, span) {
        if (!pulling) return
        var open = v > Touch.flick ? true : v < -Touch.flick ? false
            : base < 0.5 ? drv.value >= Touch.openAt : drv.value >= 1 - Touch.openAt
        if (open !== want) asking = open ? 1 : 0
        pulling = false
        // (release() picks the end by its own rule: the speed handed over makes it this one)
        var sp = v / Math.max(1, span), need = (0.5 - drv.value) * 10
        drv.release(open ? Math.max(sp, need + 0.05) : Math.min(sp, need - 0.05))
        if (open !== want) ask(open)
    }
    // A press or a key: `want` follows once the daemon has answered.
    function send(open) {
        if (open === target) return
        asking = open === want ? -1 : open ? 1 : 0
        if (asking >= 0) ask(open)
    }
    property Driver drv: Driver {
        curves: Theme.motionCurves
        to: s.target ? 1 : 0
    }
    // No answer: the daemon's word stands again.
    property Timer late: Timer { interval: 2500; onTriggered: s.asking = -1 }
}
