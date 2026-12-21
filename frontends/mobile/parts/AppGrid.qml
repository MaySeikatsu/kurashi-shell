import QtQuick
import "../core"
import "../components"
import "../state"

// Apps in rows. A launch that was refused says so under the grid until the next press; a press held opens the menu.
Item {
    id: g
    property var apps: []
    property int columns: Math.max(3, Math.floor(width / 82))
    property int cellH: 96
    property int rows: 0                // 0 = all of them
    property string output: ""          // where a press opens the app ("" = main)
    property string busy: ""
    property string errText: ""
    readonly property int shown: rows > 0 ? Math.min(apps.length, rows * columns) : apps.length
    implicitHeight: Math.ceil(shown / Math.max(1, columns)) * cellH + (note.visible ? note.height + Theme.gap : 0)
    signal menu(var app, var cell)
    function start(app) {
        errText = ""
        busy = app.id
        Nav.launch(app.id, output, function (text) { g.busy = ""; g.errText = text })
    }
    Repeater {
        model: g.shown
        delegate: AppCell {
            id: cell
            required property int index
            app: g.apps[index] || ({})
            width: g.width / g.columns
            height: g.cellH
            x: (index % g.columns) * width
            y: Math.floor(index / g.columns) * g.cellH
            opacity: Store.connected ? 1 : Theme.staleOpacity
            onLaunched: g.start(app)
            onMenu: g.menu(app, cell)
        }
    }
    Label {
        id: note
        visible: g.errText !== ""
        y: Math.ceil(g.shown / Math.max(1, g.columns)) * g.cellH
        width: g.width
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.WordWrap
        color: Theme.error
        text: g.errText
    }
}
