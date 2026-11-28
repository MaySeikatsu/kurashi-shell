import QtQuick
import qs.core
import "Health.js" as H

// The breath's orb (W100, docs/ux/health.md Tier 2 "A guided breath on the Island"): a disc that grows while breathing
// in, holds, and shrinks while breathing out, timed from the breath's start and its phases (`mod.health.live.breath`), so
// a reopened view picks up where the breath is. Each phase is one eased animation to its end, started at the phase's
// edge by a timer (no per-frame script). Reduced motion (or motion off): the disc stands still at its middle size and the
// words count the seconds instead. `fill` (0..1) is the breath's depth now, for a caller that sizes itself with it.
Item {
    id: orb
    property var breath: ({})
    property real size: 120
    property bool counting: true      // the phase's word and its seconds under the disc
    readonly property bool active: breath.active === true
    readonly property bool still: Theme.tok("motion.profile", "calm") === "none" || Theme.tok("motion.profile", "") === "reduced"
        || Theme.motionKind === "none"
    property real fill: 0.5
    property int phaseKey: -1
    property var phase: ({ i: 0, left: 0, round: 1, done: false, into: 0, len: 0 })
    implicitWidth: size
    implicitHeight: size + (counting ? cue.implicitHeight + Theme.gap : 0)

    function tr(k) { return I18n.tr(k) }
    readonly property string word: !active ? "" : phase.done ? tr("mod-health.ui.breath.done")
        : tr("mod-health.ui.breath.phase." + phase.i)

    // The phase now, from the clock; at its edge the next one is scheduled.
    function sync() {
        if (!orb.active || !orb.visible) { edge.stop(); grow.stop(); return }
        var t = Date.now() - (orb.breath.started_ms || 0)
        var ph = H.breathAt(orb.breath.phases || [5, 0, 6, 0], orb.breath.rounds || 6, t)
        orb.phase = ph
        if (ph.done) { edge.stop(); grow.stop(); orb.fill = 0; return }
        var target = ph.i === 0 || ph.i === 1 ? 1 : 0
        var leftMs = Math.max(0, (ph.len - ph.into) * 1000)
        var key = ph.round * 4 + ph.i
        if (!orb.still) {
            // One animation per phase: a tick of the count inside the phase leaves it running.
            if (key !== orb.phaseKey || !grow.running) {
                grow.stop()
                orb.fill = H.breathFill(ph)
                grow.to = target
                grow.duration = leftMs
                grow.start()
            }
            orb.phaseKey = key
        } else {
            orb.fill = 0.5
        }
        // The whole seconds of the count (reduced motion) or the next edge (motion).
        edge.interval = orb.still || orb.counting ? Math.max(50, Math.min(leftMs, 1000 - (t % 1000)) + 10) : Math.max(50, leftMs + 10)
        edge.restart()
    }
    onActiveChanged: sync()
    onVisibleChanged: sync()
    onBreathChanged: if (active && !edge.running) sync()
    Component.onCompleted: sync()
    Timer { id: edge; repeat: false; onTriggered: orb.sync() }
    NumberAnimation { id: grow; target: orb; property: "fill"; easing.type: Easing.InOutSine }

    Item {
        id: stage
        width: orb.size
        height: orb.size
        // The resting ring: the size of a full breath, so the disc is seen filling it.
        Rectangle {
            anchors.centerIn: parent
            width: parent.width
            height: width
            radius: width / 2
            color: "transparent"
            border.width: 1
            border.color: Qt.alpha(Theme.dataColor(1), 0.45)
        }
        Rectangle {
            anchors.centerIn: parent
            readonly property real s: 0.34 + 0.66 * orb.fill
            width: Math.round(parent.width * s)
            height: width
            radius: width / 2
            color: Qt.alpha(Theme.dataColor(1), 0.30 + 0.35 * orb.fill)
            border.width: 2
            border.color: Theme.dataColor(1)
        }
    }
    Text {
        id: cue
        visible: orb.counting
        anchors.horizontalCenter: stage.horizontalCenter
        y: stage.height + Theme.gap
        text: orb.word + (orb.active && !orb.phase.done && orb.phase.left > 0 ? "  " + orb.phase.left : "")
        color: Theme.fg
        font.pixelSize: Theme.fsTitle
        font.features: ({ "tnum": 1 })
        font.family: Theme.fam(text, Theme.families)
        Accessible.role: Accessible.StaticText
        Accessible.name: orb.word
    }
}
