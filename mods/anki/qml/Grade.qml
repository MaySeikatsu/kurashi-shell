import QtQuick
import qs.core
import qs.kit

// One of the four answer buttons (W101, docs/ux/anki.md "Review tab"): Anki's interval over its name ("<10m", "4d"), its
// key (1–4) beside the name, a hairline in Anki's colour for it (Again red, Hard the ink, Good green, Easy cool). Drawn as
// the look's button (Block), so every look keeps its own; reachable by Tab, pressed by Return or Space, by its number
// from anywhere in the reviewer.
Item {
    id: g
    property string label: ""
    property string interval: ""
    property int key: 1
    property int hue: 0
    property bool primary: false
    signal pressed()
    implicitWidth: Math.max(col.implicitWidth + 2 * Theme.pad, 88)
    implicitHeight: col.implicitHeight + Theme.gap * 2
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: g.label + (g.interval !== "" ? ", " + g.interval : "") + ", " + g.key
    Keys.onReturnPressed: g.pressed()
    Keys.onEnterPressed: g.pressed()
    Keys.onSpacePressed: g.pressed()

    Block {
        id: face
        anchors.fill: parent
        radius: Theme.groups ? Theme.rFull : Theme.rSm
        fill: g.primary ? Theme.accent : (Theme.groups ? Theme.container : Theme.containerHigh)
        pressed: area.pressed
    }
    Rectangle {
        visible: g.hue > 0 && !g.primary
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Math.round(Theme.gap / 2)
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.round(parent.width * 0.4)
        height: 2
        radius: 1
        color: Theme.dataColor(g.hue)
    }
    Column {
        id: col
        anchors.centerIn: parent
        spacing: 1
        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            text: g.interval
            visible: text !== ""
            color: g.primary ? Qt.alpha(Theme.fgOnAccent, 0.8) : g.hue > 0 ? Theme.dataColor(g.hue) : Theme.dim
            font.pixelSize: Theme.fsCaption
            font.features: ({ "tnum": 1 })
        }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: Theme.xs + 2
            Text {
                text: g.label
                color: g.primary ? Theme.fgOnAccent : Theme.fg
                font.pixelSize: Theme.fsLabel
                font.weight: Theme.wMedium
                font.family: Theme.fam(text, Theme.families)
            }
            Label {
                anchors.baseline: parent.children[0].baseline
                text: String(g.key)
                color: g.primary ? Qt.alpha(Theme.fgOnAccent, 0.7) : Theme.dim
                font.pixelSize: Theme.fsCaption
            }
        }
    }
    FocusRing { anchors.fill: parent; shown: g.activeFocus; corner: face.radius }
    MouseArea {
        id: area
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: g.pressed()
    }
}
