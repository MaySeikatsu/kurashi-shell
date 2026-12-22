import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"
import "../components"
import "../parts"
import "../state"

// The strip at the head of every screen. Pulled down or tapped it opens the shade, on the screen it was pulled on.
PanelWindow {
    id: w
    required property var modelData
    readonly property var inset: Screens.insetsOf(modelData.name)
    screen: modelData
    anchors { top: true; left: true; right: true }
    implicitHeight: Math.max(Touch.statusH, inset.top)
    exclusiveZone: implicitHeight
    color: Theme.surface
    WlrLayershell.layer: WlrLayer.Top
    WlrLayershell.namespace: "kurashi-mobile-status"
    property var tileSheet: tiles.item
    Loader { id: tiles; active: Theme.texOn && Theme.texTilePx > 0; sourceComponent: TileSheet {} }
    Item {
        id: all
        anchors.fill: parent
        Loader { active: Theme.texShell; anchors.fill: parent; sourceComponent: Relief { anchors.fill: parent } }
        StatusRow {
            anchors.fill: parent
            pad: Math.max(16, w.inset.left, w.inset.right)
        }
        Rectangle {
            visible: Theme.outlineW > 0
            y: parent.height - height
            width: parent.width
            height: Theme.outlineW
            color: Theme.outlineColor
        }
        MouseArea {
            property bool edge: true
            anchors.fill: parent
            onPressed: Nav.shade.warm(w.modelData)
            onReleased: Nav.shade.cool()
            onCanceled: Nav.shade.cool()
            onClicked: { Touch.keys = false; Nav.openShade("tiles") }
        }
        SwipeAxis {
            readonly property real span: w.modelData.height
            onBegan: { Nav.shadePage = "tiles"; Nav.shade.begin(w.modelData) }
            onMoved: d => Nav.shade.move(d / span)
            onEnded: (d, v) => Nav.shade.end(v, span)
        }
        // The Deck rests: its bar is dark too, and a touch only wakes them.
        Loader {
            active: Nav.deckDimmed && Screens.roleOf(w.modelData.name) === "companion"
            anchors.fill: parent
            z: 10
            sourceComponent: Rectangle {
                color: "black"
                MouseArea { anchors.fill: parent; preventStealing: true; onPressed: Touch.keys = false; onReleased: Nav.deckDimmed = false; onCanceled: Nav.deckDimmed = false }
            }
        }
        Accessible.role: Accessible.Button
        Accessible.name: I18n.tr("island.quick.heading")
        Accessible.onPressAction: Nav.openShade("tiles")
    }
    Component.onCompleted: Register.add("status:" + modelData.name, all)
    Component.onDestruction: Register.drop(all)
}
