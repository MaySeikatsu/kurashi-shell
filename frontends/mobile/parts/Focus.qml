import QtQuick
import "../components"
import "../state"

// The focus of a mobile control: drawn once a key was used, gone with the next touch.
FocusRing {
    anchors.fill: parent
    shown: parent.activeFocus && Touch.keys
}
