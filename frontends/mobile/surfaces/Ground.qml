import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"
import "../components"
import "../parts"
import "../state"

// The Bottom-layer surface of a screen: Home, or the Deck on the lower screen of a pair. The wallpaper shows round it.
PanelWindow {
    id: w
    required property var modelData
    readonly property string role: Screens.roleOf(modelData.name)
    readonly property bool deck: role === "companion"
    readonly property bool awake: Nav.awake(modelData.name)
    screen: modelData
    color: "transparent"
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Bottom
    WlrLayershell.namespace: w.deck ? "kurashi-mobile-deck" : "kurashi-mobile-home"
    WlrLayershell.keyboardFocus: !w.awake ? WlrKeyboardFocus.None : w.deck && Nav.deckHolds ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.OnDemand
    property var tileSheet: tiles.item
    Loader { id: tiles; active: Theme.texOn && Theme.texTilePx > 0; sourceComponent: TileSheet {} }
    Loader {
        id: ld
        anchors.fill: parent
        focus: true
        sourceComponent: w.deck ? deckC : homeC
    }
    Component {
        id: homeC
        Home {
            focus: true
            output: w.modelData.name
            cls: Screens.classOf(w.width, w.height)
            inset: Screens.insetsOf(w.modelData.name)
            awake: w.awake
            searches: !Screens.pair
        }
    }
    Component {
        id: deckC
        Deck {
            focus: true
            output: w.modelData.name
            cls: Screens.classOf(w.width, w.height)
            inset: Screens.insetsOf(w.modelData.name)
            awake: w.awake
        }
    }
    Component.onCompleted: Register.add("ground:" + modelData.name, ld)
    Component.onDestruction: Register.drop("ground:" + modelData.name)
}
