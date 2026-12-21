import QtQuick
import "../state"

// What every touch control is: a press area over its parent, a press held (or the menu key), and the keys.
MouseArea {
    id: p
    property bool holds: false
    signal hit()
    signal held()
    anchors.fill: parent
    pressAndHoldInterval: Touch.pressMs
    onPressed: Touch.keys = false
    onClicked: hit()
    onPressAndHold: if (holds) held(); else hit()
}
