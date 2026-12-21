import QtQuick
import "../core"
import "../components"
import "../state"

// One answer of the launcher as a whole row: an app with its picture, anything else with its sign.
Item {
    id: r
    property var row: ({})
    property bool selected: false
    signal run()
    signal menu()
    function more() { menu() }
    readonly property string kind: String(row.kind || "")
    readonly property bool app: kind === "app"
    readonly property string name: kind === "web" ? I18n.tr("launcher.web").replace("{q}", row.name || "")
        : kind === "note" ? I18n.tr(row.name || "").replace("{path}", row.arg || "") : String(row.name || "")
    readonly property string sub: String(row.generic || row.sub || row.keys || "")
    height: Math.max(Touch.row, words.implicitHeight + 14)
    Accessible.role: Accessible.ListItem
    Accessible.name: name
    Accessible.description: sub
    Rectangle {
        anchors.fill: parent
        anchors.topMargin: 2
        anchors.bottomMargin: 2
        radius: Theme.rLg
        color: area.pressed ? Theme.container : r.selected ? Theme.selected : "transparent"
        opacity: area.pressed || r.selected ? 1 : 0
    }
    AppPicture {
        visible: r.app
        x: 10
        size: 40
        anchors.verticalCenter: parent.verticalCenter
        appId: r.app ? String(r.row.id || "") : ""
        name: r.app ? r.name : ""
    }
    Icon {
        visible: !r.app && r.kind !== "emoji"
        x: 18
        anchors.verticalCenter: parent.verticalCenter
        size: 24
        color: r.selected ? Theme.fgOnSelected : Theme.accent
        name: r.kind === "calc" ? "calculate" : r.kind === "web" ? "public" : r.kind === "clip" ? "content_paste" : r.kind === "note" ? "info" : (r.row.icon && !r.app ? r.row.icon : "bolt")
        glyph: "›"
    }
    Column {
        id: words
        x: r.kind === "emoji" ? 18 : 62
        width: parent.width - x - 12
        anchors.verticalCenter: parent.verticalCenter
        Label {
            width: parent.width
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
            color: r.selected ? Theme.fgOnSelected : Theme.fg
            textFormat: Text.PlainText
            text: r.kind === "emoji" ? String(r.row.emoji || r.row.id || "") + "  " + r.name : r.name
        }
        Label {
            width: parent.width
            visible: text !== ""
            elide: Text.ElideRight
            color: r.selected ? Theme.fgOnSelected : Theme.dim
            opacity: 0.85
            font.pixelSize: Theme.fsCaption
            text: r.sub
        }
    }
    Focus { shown: r.selected && Touch.keys; corner: Theme.rLg }
    Press { id: area; holds: true; onHit: r.run(); onHeld: r.menu() }
}
