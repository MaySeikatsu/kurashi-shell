import QtQuick
import "../core"
import "../components"
import "../components/launcher"
import "../parts"
import "../state"

// Every app, and the launcher's search. Its field is words over a string, never a text input: a focused input would raise
// the external keyboard over the shell's own keys. A real keyboard types into it all the same.
Sheet {
    id: sheet
    st: Nav.drawer
    title: I18n.tr("mobile.search")
    keyFn: event => sheet.content ? sheet.content.key(event) : false
    Item {
        id: body
        readonly property bool two: sheet.cls === "wide" || sheet.cls === "large"
        readonly property real bodyW: Math.min(width - 2 * sheet.side, sheet.cls === "large" ? Touch.maxW : 9999)
        readonly property real x0: Math.round((width - bodyW) / 2)
        property string query: ""
        property var rows: []
        property bool asked: false
        property string errText: ""
        property int sel: 0
        readonly property bool keysOn: Nav.drawerKeys
        readonly property bool empty: query === ""
        onQueryChanged: { Nav.drawerQuery = query; sel = 0; errText = ""; run() }
        Component.onCompleted: {
            var first = String((Nav.ui || ({})).launcher_query || "") || Nav.firstText
            Nav.firstText = ""
            query = first !== "" ? first : Nav.drawerQuery
            run()
        }
        Connections { target: Store; function onConnectedChanged() { if (Store.connected) body.run() } }
        function run() {
            var q = query
            Store.query("launcher", q, function (list, err) {
                if (q !== body.query) return
                body.asked = true
                if (err) { body.errText = Nav.errorText(err); return }
                body.errText = ""
                body.rows = list
                Apps.learn(list)
                if (q === "") Apps.used = list.filter(function (r) { return r.kind === "app" })
            })
        }
        function type(t) { query += t }
        function erase() { query = query.slice(0, -1) }
        function start(r) {
            if (!r) return
            errText = ""
            if (r.kind === "fill" && r.fill) { query = r.fill; return }
            if (!r.id || r.kind === "keygroup" || r.kind === "key") return
            if (r.kind === "app") { Nav.launch(r.id, "", function (t) { body.errText = t }); return }
            var id = String(r.id), closes = id.indexOf("cmd:") === 0 || id.indexOf("settings:") === 0
            if (closes) { Store.act("ui.close", {}, function () { Store.act("launcher.launch", { id: id }) }); return }
            Store.act("launcher.launch", { id: id }, function (d, e) { if (e) body.errText = Nav.errorText(e); else Nav.closeAll() })
        }
        function go() { if (rows.length > 0) start(rows[Math.min(sel, rows.length - 1)]) }
        function key(event) {
            if (hold.open) return false
            var ctl = event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)
            if (event.key === Qt.Key_Escape && query !== "") { query = ""; Touch.keys = true; return true }
            if (event.key === Qt.Key_Backspace) { if (ctl) query = ""; else erase(); return true }
            if (!empty && (event.key === Qt.Key_Down || event.key === Qt.Key_Up)) {
                Touch.keys = true
                sel = Math.max(0, Math.min(rows.length - 1, sel + (event.key === Qt.Key_Down ? 1 : -1)))
                list.positionViewAtIndex(sel, ListView.Contain)
                return true
            }
            if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { if (!empty) { go(); return true } return false }
            if ((event.key === Qt.Key_Menu || (event.key === Qt.Key_F10 && (event.modifiers & Qt.ShiftModifier))) && !empty) {
                var it = list.itemAtIndex(sel); if (it) it.more(); return true
            }
            if (!ctl && event.text.length > 0 && event.text >= " " && event.key !== Qt.Key_Delete) {
                if (event.text === " " && empty) return false
                type(event.text)
                return true
            }
            return false
        }
        // The field, and the handle of the sheet: a drag down on it shuts the drawer.
        Item {
            id: head
            x: body.x0
            y: 4
            width: body.two && body.keysOn ? Math.floor((body.bodyW - Theme.pad) / 2) : body.bodyW
            height: Touch.bar + Theme.shadowDy
            Block {
                id: field
                anchors.fill: parent
                radius: Theme.rFull
                fill: Theme.containerHigh
                Item {
                    width: field.width - 2 * field.inset
                    height: field.faceH - 2 * field.inset
                    Icon { id: glass; x: 14; anchors.verticalCenter: parent.verticalCenter; name: "search"; glyph: "⌕"; color: Theme.dim }
                    Label {
                        id: words
                        x: 46
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.min(implicitWidth, parent.width - x - 60)
                        elide: Text.ElideLeft
                        dim: body.empty
                        font.pixelSize: Theme.fsTitle
                        text: body.empty ? I18n.tr("mobile.search") : body.query
                    }
                    Rectangle {
                        visible: body.keysOn || !body.empty
                        x: body.empty ? words.x - 6 : words.x + words.width + 1
                        anchors.verticalCenter: parent.verticalCenter
                        width: 2
                        height: Theme.fsTitle * 1.3
                        color: Theme.accent
                    }
                }
                MouseArea { anchors.fill: parent; onClicked: { Touch.keys = false; Nav.drawerKeys = true } }
            }
            SwipeAxis {
                onBegan: Nav.drawer.begin(Nav.drawer.screen)
                onMoved: d => Nav.drawer.move(-d / body.height)
                onEnded: (d, v) => Nav.drawer.end(-v, body.height)
            }
            TouchButton {
                visible: !body.empty
                x: parent.width - width - 2
                y: 2
                tone: "bare"
                implicitHeight: Touch.key
                icon: "close"; glyph: "✕"
                a11y: I18n.tr("mobile.search.clear")
                onClicked: body.query = ""
            }
            Accessible.role: Accessible.EditableText
            Accessible.name: I18n.tr("mobile.search")
        }
        readonly property real listW: head.width
        readonly property real listH: height - list.y - (keysOn && !two ? keys.height + 12 : 0)
        Label {
            id: note
            x: body.x0
            y: head.y + head.height + (visible ? 6 : 0)
            visible: body.errText !== ""
            width: body.listW
            height: visible ? implicitHeight : 0
            wrapMode: Text.WordWrap
            color: Theme.error
            text: body.errText
        }
        ListView {
            id: list
            visible: !body.empty
            x: body.x0
            y: note.y + note.height + Theme.gap
            width: body.listW
            height: body.listH
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: body.empty ? [] : body.rows
            delegate: ResultRow {
                id: res
                required property var modelData
                required property int index
                width: list.width
                row: modelData
                selected: index === body.sel
                onRun: { body.sel = index; body.start(modelData) }
                onMenu: if (modelData.kind === "app") hold.show(modelData.name, AppMenu.entries(modelData, "", function (t) { body.errText = t }), res)
            }
        }
        ScrollEdge { view: list; anchors.fill: list; on: list.visible }
        Label {
            visible: !body.empty && body.asked && body.rows.length === 0 && body.errText === ""
            x: body.x0
            y: list.y + 24
            width: body.listW
            horizontalAlignment: Text.AlignHCenter
            dim: true
            text: I18n.tr("mobile.search.none")
        }
        Flickable {
            id: all
            visible: body.empty
            x: body.x0
            y: list.y
            width: body.listW
            height: body.listH
            contentHeight: col.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Column {
                id: col
                width: all.width
                AppGrid {
                    id: grid
                    width: parent.width
                    cellH: 100
                    apps: body.empty ? Apps.used : []
                    onMenu: (app, cell) => hold.show(app.name, AppMenu.entries(app, "", function (t) { grid.errText = t }), cell)
                }
                Label {
                    visible: Apps.used.length >= 30
                    width: parent.width
                    topPadding: 8
                    bottomPadding: 16
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                    dim: true
                    text: I18n.tr("mobile.search.rest")
                }
            }
        }
        ScrollEdge { view: all; anchors.fill: all; on: all.visible }
        // No answer after 300 ms: say so in the list's place.
        Timer { id: slow; interval: 300; running: !body.asked && Store.connected; onTriggered: late = true; property bool late: false }
        LoadingText {
            visible: slow.late && !body.asked && (!body.empty || Apps.used.length === 0)
            loading: visible
            x: body.x0
            y: list.y + 24
            width: body.listW
            horizontalAlignment: Text.AlignHCenter
            color: Theme.dim
            font.pixelSize: Theme.fs
            words: I18n.tr("frontend.tray.loading")
        }
        KeyPad {
            id: keys
            visible: body.keysOn
            x: body.two ? body.x0 + body.bodyW - width : 6
            y: body.two ? Math.max(4, (body.height - height) / 2) : body.height - height - 4
            width: body.two ? Math.floor((body.bodyW - Theme.pad) / 2) : body.width - 12
            keyH: body.two ? Math.min(52, Math.floor((body.height - 20) / 4)) : Touch.key
            go: "arrow_forward"
            goGlyph: "→"
            goName: I18n.tr("mobile.keys.go")
            onTyped: t => { if (t !== " " || !body.empty) body.type(t) }
            onErased: body.erase()
            onCleared: body.query = ""
            onDone: if (body.empty) Nav.drawerKeys = false; else body.go()
        }
        HoldMenu { id: hold }
    }
}
