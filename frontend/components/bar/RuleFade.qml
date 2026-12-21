import QtQuick
import "../../core"

// How a rule opens for a surface that joins it (session 29, I694): the piece that goes fades out, the one that comes back
// fades in, over a quarter of a second, while the surface builds or leaves — cut at once the rule "disappears before the
// surface is spawning there", held until it stands it "looks like it's not belonging" (the user). One place for the bar's
// rule (Bar.qml) and the frame's band (FramePieces). Only on a change of the pieces; nothing runs at rest (Ma).
//   segs     the rule's pieces now: [[from, to, line]] (`line` tells rules apart; left out where there is one)
//   enabled  motion on and the rule on screen; else a change is a cut
//   penned   the pen draws the rule: what comes back is the pen's own line, drawn once it stands still
//   hard     asked on each change: true cuts at once
// Draw `shown` whole, `goes` at 1 − `t`, `comes` at `t`; `joinK` is the weight of what the join adds (its fillets' tails).
QtObject {
    id: rf
    property var segs: []
    property bool enabled: true
    property bool penned: false
    property var hard: function () { return false }
    property var goes: []
    property var comes: []
    property real t: 1
    property var last: null
    readonly property real joinK: goes.length > 0 ? t : 1
    readonly property var shown: comes.length > 0 ? minus(segs, comes) : segs
    // The pieces of `a` that `b` does not cover (sorted along each line).
    function minus(a, b) {
        var out = []
        for (var i = 0; i < a.length; i++) {
            var s = a[i][0], e = a[i][1], l = a[i][2]
            for (var j = 0; j < b.length && s < e; j++) {
                if (b[j][2] !== l || b[j][1] <= s || b[j][0] >= e) continue
                if (b[j][0] > s) out.push([s, b[j][0], l])
                s = Math.max(s, b[j][1])
            }
            if (s < e) out.push([s, e, l])
        }
        return out
    }
    // (a string: the list is rebuilt on every patch)
    readonly property string key: JSON.stringify(segs)
    onKeyChanged: {
        var cur = segs, prev = last, cut = hard()
        last = cur
        anim.stop()
        var on = prev !== null && !cut && enabled
        goes = on ? minus(prev, cur) : []
        comes = on && !penned ? minus(cur, prev) : []
        if (goes.length > 0 || comes.length > 0) { t = 0; anim.start() }
        else t = 1
    }
    property NumberAnimation anim: NumberAnimation {
        target: rf; property: "t"
        from: 0; to: 1
        duration: 260
        easing.type: Easing.InOutQuad
        onFinished: { rf.goes = []; rf.comes = [] }
    }
}
