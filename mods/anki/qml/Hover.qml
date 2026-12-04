import QtQuick
import qs.core
import qs.kit

// A list row's backdrop (W101: Decks, Browse): a faint wash under the pointer or the keyboard's focus, the focus ring,
// and the click. Put it first in the row, so the row's own words draw over it; `active` is the row's focus.
Item {
    id: h
    property bool active: false
    signal clicked()
    anchors.fill: parent
    Rectangle {
        anchors.fill: parent
        radius: Theme.rSm
        color: Qt.alpha(Theme.fg, h.active || area.containsMouse ? 0.06 : 0)
    }
    FocusRing { anchors.fill: parent; shown: h.active; corner: Theme.rSm }
    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: h.clicked()
    }
}
