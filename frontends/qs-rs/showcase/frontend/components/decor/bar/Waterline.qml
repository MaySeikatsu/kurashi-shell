import QtQuick
import "../../../core"
import "../../water"

// Waterline (Mizukagami's bar, W121.2): the look's glass, and along the edge that faces the screen's middle a band of
// still water with its line of light. The pointer over the bar sends a ring along it; at rest nothing is drawn. A side
// bar keeps the line without the band.
BarBase {
    id: b
    readonly property color crest: Theme.darkScheme ? Qt.tint("#ffffff", Qt.alpha(Theme.accent, 0.35)) : "#ffffff"
    readonly property real band: 7
    Rectangle { anchors.fill: parent; color: Theme.surfaceAlpha }
    Water {
        id: water
        visible: !b.vertical
        width: b.width
        height: b.band
        y: b.inner === "bottom" ? b.height - b.band : 0
        rotation: b.inner === "bottom" ? 0 : 180
        moving: Theme.springOn && Theme.motionKind !== "none"
        uSwell: 1.4
        deep: Qt.alpha(Qt.tint(Theme.surface, Qt.alpha(Theme.accent, 0.55)), 0.55)
        light: b.crest
        glint: Theme.darkScheme ? 0.6 : 1
    }
    Rectangle {
        visible: b.vertical
        x: b.inner === "right" ? b.width - 1 : 0
        width: 1
        height: b.height
        color: Qt.alpha(b.crest, 0.5)
    }
    HoverHandler {
        property real was: -1000
        onPointChanged: {
            var x = point.position.x
            if (!hovered || b.vertical || Math.abs(x - was) < 60) return
            was = x
            water.drop(b.inner === "bottom" ? x : b.width - x, 1, 0.5)
        }
    }
}
