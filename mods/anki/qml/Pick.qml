import QtQuick
import qs.core
import qs.kit

// A pill to pick one of a few (W101: the deck, the note type, a tab): its words, lit while chosen; Tab reaches it, Return
// or Space picks it, Left and Right are the row's (the row's owner moves the focus). A screen reader hears it as a
// radio button with its state.
Item {
    id: p
    property string text: ""
    property bool on: false
    property int count: -1
    signal picked()
    implicitWidth: row.implicitWidth + 2 * Theme.pad
    implicitHeight: Math.round(Theme.controlH * 0.85)
    activeFocusOnTab: true
    Accessible.role: Accessible.RadioButton
    Accessible.name: p.count >= 0 ? p.text + ", " + p.count : p.text
    Accessible.checked: p.on
    Keys.onReturnPressed: p.picked()
    Keys.onEnterPressed: p.picked()
    Keys.onSpacePressed: p.picked()

    Rectangle {
        anchors.fill: parent
        radius: height / 2
        color: p.on ? Qt.alpha(Theme.accent, 0.18) : area.containsMouse ? Qt.alpha(Theme.fg, 0.06) : "transparent"
        border.width: 1
        border.color: p.on ? Theme.accent : Qt.alpha(Theme.outline, 0.9)
    }
    Row {
        id: row
        anchors.centerIn: parent
        spacing: Theme.xs + 2
        Text {
            text: p.text
            color: p.on ? Theme.fg : Theme.dim
            font.pixelSize: Theme.fsLabel
            font.weight: p.on ? Theme.wMedium : Theme.wRegular
            font.family: Theme.fam(text, Theme.families)
        }
        Text {
            visible: p.count >= 0
            text: String(p.count)
            color: p.count > 0 ? Theme.dataColor(2) : Theme.dim
            font.pixelSize: Theme.fsCaption
            font.features: ({ "tnum": 1 })
            anchors.baseline: parent.children[0].baseline
        }
    }
    FocusRing { anchors.fill: parent; anchors.margins: -2; shown: p.activeFocus; corner: height / 2 }
    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: p.picked()
    }
}
