import QtQuick
import "../core"

// PanelHead (qs.kit, W118): the top of a mod's panel — its title, a quiet line under it (`sub`: how fresh, what it does
// now; `subInk` the error colour when it says what went wrong), and its keys at the end (the children: IconButtons, a
// Button, a Chip). A long line wraps beside the keys, never under them.
//   PanelHead { title: …; sub: …; IconButton { … } }
Item {
    id: h
    property string title: ""
    property string sub: ""
    property color subInk: Theme.dim
    default property alias tools: keys.data
    width: parent ? parent.width : 0
    implicitHeight: Math.max(words.implicitHeight, keys.implicitHeight)
    height: implicitHeight
    Column {
        id: words
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width - (keys.width > 0 ? keys.width + Theme.gap : 0)
        spacing: 2
        Label {
            width: parent.width
            elide: Text.ElideRight
            font.pixelSize: Theme.fsTitle
            font.weight: Theme.wBold
            text: h.title
            Accessible.role: Accessible.Heading
            Accessible.name: text
            TextFx { title: true }
        }
        Label {
            width: parent.width
            visible: h.sub !== ""
            wrapMode: Text.Wrap
            maximumLineCount: 3
            elide: Text.ElideRight
            color: h.subInk
            font.pixelSize: Theme.fsCaption
            text: h.sub
        }
    }
    Row {
        id: keys
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        spacing: Theme.xs
    }
}
