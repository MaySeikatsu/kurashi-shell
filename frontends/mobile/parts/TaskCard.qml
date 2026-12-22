import QtQuick
import "../core"
import "../components"
import "../state"

// One open window: its app, its title, and how it was last seen (never passed off as live). A press brings it up, a swipe
// up (or Delete, or the key at its corner) closes it, a press held opens its menu.
Item {
    id: c
    property var win: ({})
    property bool marked: false
    readonly property string appId: String(win.app_id || "")
    readonly property string name: Apps.nameOf(appId)
    // Its own picture, else its workspace's when it is the only window there (the usual case here: an app a workspace);
    // that one is the whole screen, so the bars' strips are cut off it (`cut`: their share of its height).
    readonly property var shot: {
        var d = Store.current("svc.previews") || ({}), p = (d.windows || ({}))[win.id]
        if (p && p.path) return { p: p, whole: false }
        var w = (d.workspaces || ({}))[win.workspace]
        return w && w.still && w.still.path && (w.windows || []).length === 1 ? { p: w.still, whole: true } : null
    }
    readonly property var pic: shot ? shot.p : null
    readonly property var scr: Screens.byName(win.output)
    readonly property real cut: shot && shot.whole && scr ? Touch.statusH / scr.height : 0
    property string title: ""
    property string errText: ""
    signal menu()
    signal gone()
    activeFocusOnTab: true
    function ask() { Store.act("window.title", { id: win.id }, function (m) { if (c) c.title = m && m.data && m.data.title ? String(m.data.title) : "" }) }
    Component.onCompleted: ask()
    function raise() { errText = ""; Nav.focusWindow(win.id, function (t) { if (c) c.errText = t }) }
    function shut() { errText = ""; gone(); Store.act("window.close", { id: win.id }, function (d, e) { if (e) { c.errText = Nav.errorText(e); face.y = 0 } }) }
    Keys.onReturnPressed: raise()
    Keys.onEnterPressed: raise()
    Keys.onSpacePressed: raise()
    Keys.onDeletePressed: shut()
    Keys.onMenuPressed: menu()
    Keys.onPressed: event => { if (event.key === Qt.Key_F10 && (event.modifiers & Qt.ShiftModifier)) { c.menu(); event.accepted = true } }
    Accessible.role: Accessible.Button
    Accessible.name: name + (title !== "" && title !== name ? ", " + title : "")
    Accessible.description: pic ? I18n.tr("mobile.tasks.picture") : ""
    Item {
        id: face
        width: parent.width
        height: parent.height
        opacity: 1 - Math.min(0.85, Math.abs(y) / height)
        Behavior on y { enabled: !swipe.active && Theme.springOn; NumberAnimation { duration: Theme.quickMs } }
        Block {
            id: blk
            anchors.fill: parent
            fill: c.marked ? Theme.selected : Theme.containerHigh
            readonly property real iw: width - 2 * inset
            readonly property real ih: faceH - 2 * inset
            Press { id: area; holds: true; onHit: c.raise(); onHeld: c.menu() }
            AppPicture { id: icon; x: 10; y: 10; size: 28; appId: c.appId; name: c.name }
            Column {
                x: 46
                y: 24 - height / 2
                width: blk.iw - x - 46
                Label { width: parent.width; elide: Text.ElideRight; font.weight: Theme.wBold; color: c.marked ? Theme.fgOnSelected : Theme.fg; text: c.name }
                Label { width: parent.width; elide: Text.ElideRight; visible: text !== "" && text !== c.name; color: c.marked ? Theme.fgOnSelected : Theme.dim; font.pixelSize: Theme.fsCaption; text: c.title }
            }
            Rectangle {
                id: frame
                x: 8
                y: 50
                width: blk.iw - 16
                height: blk.ih - y - 8
                radius: Theme.rSm
                color: Theme.container
                clip: true
                Image {
                    id: still
                    readonly property real k: c.pic ? Math.max(frame.width / c.pic.w, frame.height / (c.pic.h * (1 - 2 * c.cut))) : 1
                    visible: status === Image.Ready
                    source: c.pic ? "file://" + c.pic.path + "?" + c.pic.at : ""
                    cache: false
                    smooth: true
                    asynchronous: true
                    width: c.pic ? c.pic.w * k : 0
                    height: c.pic ? c.pic.h * k : 0
                    x: 0
                    y: -height * c.cut
                }
                AppPicture { visible: !still.visible; anchors.centerIn: parent; size: Math.min(72, frame.height * 0.5); appId: c.appId; name: c.name }
                Rectangle {
                    visible: c.errText !== ""
                    anchors.bottom: parent.bottom
                    width: parent.width
                    height: err.implicitHeight + 12
                    color: Theme.panel
                    Label { id: err; x: 8; y: 6; width: parent.width - 16; wrapMode: Text.WordWrap; color: Theme.error; font.pixelSize: Theme.fsCaption; text: c.errText }
                }
            }
        }
        TouchButton {
            x: parent.width - width - blk.inset
            y: blk.inset + 1
            width: Touch.key
            tone: "bare"
            icon: "close"; glyph: "✕"
            a11y: I18n.tr("mobile.tasks.close").replace("{name}", c.name)
            activeFocusOnTab: false
            onClicked: c.shut()
        }
        Focus { of: c; corner: Theme.rLg; anchors.bottomMargin: Theme.shadowDy }
    }
    SwipeAxis {
        id: swipe
        onMoved: d => face.y = Math.min(0, d)
        onEnded: (d, v) => {
            if (d < 0 && (-d > c.height * 0.3 || v < -Touch.flick)) { face.y = -c.height; c.shut() } else face.y = 0
        }
    }
}
