import QtQuick
import "../components"
import "../state"

// The focus of a mobile control (`of`: the item that has it, when the ring lies on a part that moves): drawn once a key
// was used, gone with the next touch.
FocusRing {
    property Item of: parent
    anchors.fill: parent
    shown: of.activeFocus && Touch.keys
}
