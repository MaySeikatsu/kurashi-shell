import QtQuick
import "../core"
import "../components"
import "../state"

// One app in a grid: its picture and its name, two lines at most.
Item {
    id: c
    property var app: ({})
    property int pic: 48
    signal launched()
    signal menu()
    signal removed()
    activeFocusOnTab: true
    Keys.onReturnPressed: launched()
    Keys.onEnterPressed: launched()
    Keys.onSpacePressed: launched()
    Keys.onMenuPressed: menu()
    Keys.onDeletePressed: event => { c.removed(); event.accepted = true }
    Keys.onPressed: event => { if (event.key === Qt.Key_F10 && (event.modifiers & Qt.ShiftModifier)) { c.menu(); event.accepted = true } }
    Accessible.role: Accessible.Button
    Accessible.name: String(app.name || "")
    Accessible.onPressAction: launched()
    Rectangle {
        anchors.fill: parent
        anchors.margins: 2
        radius: Theme.rLg
        color: Theme.fg
        opacity: area.pressed ? 0.12 : 0
    }
    Column {
        width: parent.width - 8
        x: 4
        y: Math.max(4, (parent.height - 96) / 2 + 8)
        spacing: 6
        AppPicture {
            anchors.horizontalCenter: parent.horizontalCenter
            size: c.pic
            appId: String(c.app.id || "")
            name: String(c.app.name || "")
            scale: area.pressed && Theme.springOn ? 0.94 : 1
            Behavior on scale { enabled: Theme.springOn; NumberAnimation { duration: Theme.quickMs } }
        }
        Label {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
            lineHeight: 0.95
            font.pixelSize: Theme.fsCaption
            text: String(c.app.name || "")
        }
    }
    Focus { corner: Theme.rLg }
    Press { id: area; holds: true; onHit: c.launched(); onHeld: c.menu() }
}
