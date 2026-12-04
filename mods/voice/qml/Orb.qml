import QtQuick
import qs.core
import qs.kit

// The voice orb (docs/ux/voice.md "Surfaces"): a soft disc ringed by petals. While the microphone is live (or Piper
// speaks) the petals are the voice's last seconds — each new level from the daemon (15 Hz) enters at the top and moves
// down both sides, so the ring breathes with what was said; the disc swells with the level now. Transcribing, the
// petals stand even and a light travels round them; a question turns it amber, a result shows its mark. Every move is
// the motion profile's spring, and only while it is seen and live: with motion off or reduced the petals are gone and
// a still ring's thickness is the level (Ma, DESIGN-SYSTEM §9). No timer: the level's changes drive it.
Item {
    id: orb
    property real size: 120
    property real level: 0
    // idle · live · busy · ask · done · fail · speak
    property string mode: "idle"
    property int petals: 32
    property color tint: Theme.accent
    property string glyph: ""
    property bool showGlyph: true
    implicitWidth: size
    implicitHeight: size

    readonly property bool still: Theme.motionKind === "none" || Theme.tok("motion.profile", "") === "reduced"
    readonly property bool moving: !still && visible
    readonly property bool listening: mode === "live" || mode === "speak"
    readonly property real r0: size * 0.30
    readonly property real span: size * 0.18

    // The last levels, newest first (no timer: each change of `level` writes one).
    property var hist: []
    onLevelChanged: {
        if (!orb.listening || !orb.visible) return
        var h = orb.hist.slice(0, Math.ceil(orb.petals / 2))
        h.unshift(Math.max(0, Math.min(1, orb.level)))
        if (h.length > Math.ceil(orb.petals / 2) + 1) h.length = Math.ceil(orb.petals / 2) + 1
        orb.hist = h
    }
    onModeChanged: if (!listening) hist = []
    function petal(i) {
        if (!orb.listening) return 0.35
        var age = Math.min(i, orb.petals - i)
        var v = age < orb.hist.length ? orb.hist[age] : 0
        // A little of the neighbours', so the ring reads as one shape.
        var n = age + 1 < orb.hist.length ? orb.hist[age + 1] : v
        return 0.12 + 0.88 * (0.7 * v + 0.3 * n)
    }

    // The travelling light while the words are being written.
    property real sweep: 0
    NumberAnimation on sweep {
        running: orb.mode === "busy" && orb.moving
        from: 0; to: 1
        loops: Animation.Infinite
        duration: Theme.emphMs * 5
    }

    // The halo: how loud, at a glance.
    Rectangle {
        anchors.centerIn: parent
        width: orb.size
        height: width
        radius: width / 2
        color: "transparent"
        border.width: 1
        border.color: Qt.alpha(orb.tint, orb.listening ? 0.15 + 0.45 * orb.level : 0.18)
        scale: orb.listening ? 0.9 + 0.1 * orb.level : 0.92
        Behavior on scale { enabled: orb.moving; SpringAnimation { spring: Theme.spring; damping: Theme.damping } }
    }

    Repeater {
        model: orb.still ? 0 : orb.petals
        delegate: Item {
            id: p
            required property int index
            readonly property real ang: index * 360 / orb.petals
            readonly property real v: orb.petal(index)
            readonly property real glow: orb.mode === "busy"
                ? Math.pow(Math.max(0, Math.cos(((index / orb.petals) - orb.sweep) * Math.PI)), 10) : 0
            property real len: orb.span * v
            Behavior on len { enabled: orb.moving; SpringAnimation { spring: Theme.spring * 1.4; damping: Theme.damping } }
            x: orb.size / 2
            y: orb.size / 2
            rotation: ang
            Rectangle {
                width: Math.max(2, orb.size * 0.04)
                height: Math.max(2, p.len)
                radius: width / 2
                x: -width / 2
                y: -orb.r0 - height
                color: orb.tint
                opacity: orb.mode === "busy" ? 0.25 + 0.75 * p.glow
                    : orb.mode === "idle" ? 0.35 : 0.55 + 0.45 * p.v
            }
        }
    }

    // Motion off: a still ring whose thickness is the level.
    Rectangle {
        visible: orb.still
        anchors.centerIn: parent
        width: orb.r0 * 2 + orb.span
        height: width
        radius: width / 2
        color: "transparent"
        border.color: orb.tint
        border.width: Math.max(1.5, orb.listening ? 2 + orb.level * orb.span * 0.5 : 2)
    }

    // The disc: it swells with the voice.
    Rectangle {
        id: disc
        anchors.centerIn: parent
        width: orb.r0 * 1.8
        height: width
        radius: width / 2
        color: Qt.alpha(orb.tint, orb.listening ? 0.22 + 0.25 * orb.level : orb.mode === "idle" ? 0.12 : 0.22)
        border.width: 1.5
        border.color: Qt.alpha(orb.tint, 0.8)
        scale: orb.listening ? 0.92 + 0.16 * orb.level : 1
        Behavior on scale { enabled: orb.moving; SpringAnimation { spring: Theme.spring; damping: Theme.damping } }
    }

    Icon {
        id: mark
        visible: orb.showGlyph && name !== ""
        anchors.centerIn: parent
        name: orb.glyph !== "" ? orb.glyph
            : orb.mode === "done" ? "check" : orb.mode === "fail" ? "error"
            : orb.mode === "ask" ? "help" : orb.mode === "speak" ? "graphic_eq" : "mic"
        glyph: "●"
        size: Math.max(10, Math.round(orb.r0 * 0.9))
        color: orb.mode === "idle" ? Theme.dim : orb.tint
        // A result arrives with a small pop.
        property real pop: 1
        scale: pop
        SpringAnimation { id: popAnim; target: mark; property: "pop"; to: 1; spring: Theme.spring; damping: Theme.damping * 0.8 }
        Connections {
            target: orb
            function onModeChanged() {
                if (orb.moving && (orb.mode === "done" || orb.mode === "fail" || orb.mode === "ask")) {
                    mark.pop = 0.55
                    popAnim.restart()
                }
            }
        }
    }
    Accessible.ignored: true
}
