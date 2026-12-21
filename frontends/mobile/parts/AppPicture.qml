import QtQuick
import "../core"
import "../components"
import "../components/bar"
import "../state"

// An app's icon: the path the launcher found, else the look-up by its id, else its letter on a tile.
Item {
    id: a
    property string appId: ""
    property string path: Apps.paths[appId] || ""
    property string name: ""            // for the letter, when there is no picture
    property int size: 48
    width: size
    height: size
    readonly property var entry: { var r = Apps.rev; return appId !== "" ? Apps.entry(appId) : null }
    Image {
        id: img
        anchors.fill: parent
        source: a.path !== "" ? "file://" + a.path : ""
        sourceSize: Qt.size(a.size * 2, a.size * 2)
        asynchronous: true
        visible: status === Image.Ready
        layer.enabled: Theme.iconTint !== "original"
        layer.effect: IconTint { mode: Theme.iconTint }
    }
    Rectangle {
        visible: !img.visible && found.kind !== "image"
        anchors.fill: parent
        radius: Math.min(Theme.rLg, width / 2)
        color: Theme.container
        border.width: Math.max(1, Theme.outlineW)
        border.color: Theme.outlineW > 0 ? Theme.outlineColor : Theme.outline
    }
    AppIcon {
        id: found
        anchors.fill: parent
        visible: !img.visible
        appId: a.appId
        entry: a.entry || (a.name !== "" ? ({ name: a.name }) : null)
    }
}
