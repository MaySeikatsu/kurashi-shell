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
        sourceSize: { var k = Math.ceil(a.size * Math.max(1, Screen.devicePixelRatio)); return Qt.size(k, k) }
        asynchronous: true
        visible: status === Image.Ready
        layer.enabled: Theme.iconTint !== "original"
        layer.effect: IconTint { mode: Theme.iconTint }
    }
    Rectangle {
        visible: found.item !== null && found.item.kind !== "image"
        anchors.fill: parent
        radius: Math.min(Theme.rLg, width / 2)
        color: Theme.container
        border.width: Math.max(1, Theme.outlineW)
        border.color: Theme.outlineW > 0 ? Theme.outlineColor : Theme.outline
    }
    // (only without a picture of its own: two of each would cost the memory twice)
    Loader {
        id: found
        anchors.fill: parent
        active: a.path === "" || img.status === Image.Error
        sourceComponent: AppIcon {
            appId: a.appId
            entry: a.entry || (a.name !== "" ? ({ name: a.name }) : null)
        }
    }
}
