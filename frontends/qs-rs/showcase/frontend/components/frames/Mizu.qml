import QtQuick
import "../../core"
import "../water"

// Mizu (Mizukagami's frame, W121.2): a glass rim, and a card's foot stands in shallow water: a waterline a few px above
// its lower edge, under it the mirror image of what stands just above. The water lies in the card's own padding, over no
// text. As a ground (the lock): a night or morning sky down to a horizon, the face mirrored below it. Static: it is drawn
// again only when what it mirrors changes. Colours from roles (rule 4).
FrameBase {
    id: f
    readonly property real r: Math.max(0, radius)
    readonly property real footH: 13
    readonly property color deep: Qt.alpha(Qt.tint(Theme.surface, Qt.alpha(Theme.accent, 0.30)), 0.5)
    readonly property color crest: Theme.darkScheme ? Qt.tint("#ffffff", Qt.alpha(Theme.accent, 0.35)) : "#ffffff"

    // What the card holds: a frame is handed the block, not its content, so it looks for the item beside itself (or beside
    // one of its next three parents) that fills most of the card. None found: water without an image in it.
    property Item held: null
    function look() {
        var me = f, up = f.parent
        for (var n = 0; n < 4 && up; n++) {
            var kids = up.children
            for (var i = kids.length - 1; i >= 0; i--) {
                var k = kids[i]
                if (k === me || !k.visible || k.children.length === 0) continue
                if (k.width >= f.width * 0.7 && k.height >= f.height * 0.6 && k.width <= f.width * 1.1 && k.height <= f.height * 1.1) {
                    held = k
                    return
                }
            }
            me = up
            up = up.parent
        }
    }
    // A card opens before it holds anything, and grows: it looks again once its size has stood still for a moment, and when
    // what it mirrored is gone.
    Timer { id: soon; interval: 140; onTriggered: if (f.visible && f.card) f.look() }
    function later() { if (f.card && !f.ground) soon.restart() }
    onHeightChanged: later()
    onWidthChanged: later()
    onVisibleChanged: if (visible) later(); else soon.stop()
    onHeldChanged: if (held === null) later()
    Component.onCompleted: later()

    Rectangle {
        visible: !f.ground
        anchors.fill: parent
        radius: f.r
        color: "transparent"
        border.width: 1
        border.color: Qt.alpha(f.crest, (Theme.darkScheme ? 0.16 : 0.55) * (f.small ? 0.6 : 1))
    }
    Rectangle {
        visible: !f.ground
        anchors { top: parent.top; topMargin: 1; left: parent.left; right: parent.right; leftMargin: Math.max(2, f.r); rightMargin: Math.max(2, f.r) }
        height: 1
        color: Qt.alpha(f.crest, (Theme.darkScheme ? 0.30 : 0.8) * (f.small ? 0.6 : 1))
    }
    Loader {
        active: f.card && f.height >= 90
        x: 1
        y: f.height - f.footH - 1
        width: f.width - 2
        height: f.footH
        sourceComponent: Water {
            readonly property point at: f.held ? f.held.mapFromItem(f, 0, f.height - f.footH) : Qt.point(0, 0)
            over: f.held
            part: f.held ? Qt.rect(at.x, Math.max(0, at.y - 44), f.width, Math.min(44, Math.max(1, at.y))) : Qt.rect(0, 0, 0, 0)
            uSquash: 3.2
            uSwell: 0.7
            radius: Math.max(0, f.r - 1)
            moving: false
            deep: f.deep
            light: f.crest
            glint: Theme.darkScheme ? 0.5 : 0.9
        }
    }
    Loader {
        active: f.ground
        anchors.fill: parent
        sourceComponent: Item {
            id: g
            readonly property real horizon: Math.round(height * 0.66)
            Item {
                id: sky
                width: g.width
                height: g.horizon
                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop { position: 0; color: Theme.surface }
                        GradientStop { position: 1; color: Qt.tint(Theme.surface, Qt.alpha(Theme.accent, 0.30)) }
                    }
                }
                // The one light: a lantern's glow at the horizon.
                Repeater {
                    model: 5
                    Rectangle {
                        required property int index
                        readonly property real d: 40 + index * 90
                        x: sky.width * 0.72 - d / 2
                        y: sky.height - 54 - d / 2
                        width: d; height: d; radius: d / 2
                        color: Qt.alpha(Theme.tertiary, index === 0 ? 0.85 : 0.10 / index)
                    }
                }
            }
            Water {
                y: g.horizon
                width: g.width
                height: g.height - g.horizon
                over: sky
                uSquash: 1.5
                uSwell: 2.4
                moving: false
                deep: Qt.tint(Theme.surface, Qt.alpha(Theme.accent, 0.12))
                light: f.crest
                glint: Theme.darkScheme ? 0.35 : 0.8
            }
        }
    }
}
