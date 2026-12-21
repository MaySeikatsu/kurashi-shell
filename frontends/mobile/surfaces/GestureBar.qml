import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"
import "../components"
import "../parts"
import "../state"

// The strip at the foot of the screen the shell lives on (docs/ux/mobile.md "Gestures").
PanelWindow {
    id: w
    required property var modelData
    readonly property var inset: Screens.insetsOf(modelData.name)
    screen: modelData
    anchors { bottom: true; left: true; right: true }
    implicitHeight: Touch.pillH + inset.bottom
    exclusiveZone: implicitHeight
    color: Nav.awake(modelData.name) ? "transparent" : Theme.surface
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "kurashi-mobile-pill"
    PillZone {
        id: pill
        width: parent.width
        output: w.modelData.name
        span: w.modelData.height
    }
    Component.onCompleted: Register.add("pill:" + modelData.name, pill)
    Component.onDestruction: Register.drop("pill:" + modelData.name)
}
