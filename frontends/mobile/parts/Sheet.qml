import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"
import "../components"
import "../state"

// The window every panel stands in (mobile-build.md section 5): over everything, made with the first moved pixel or the
// daemon's word, gone when the panel is shut and at rest. Its content travels with `st` from the top or the foot.
// `full`: the whole screen with a status row and the gesture strip of its own; else as high as its content, on a scrim.
Scope {
    id: sh
    property SheetState st: null
    property string title: ""
    property bool fromTop: false
    property bool full: true
    property bool heads: true           // draws the status row (full only)
    property bool dismissable: true
    property var keyFn: null            // (event) → true when used; asked before the arrows
    default property Component body
    readonly property var win: ld.item
    readonly property string cls: win ? Screens.classOf(win.width, win.height) : "narrow"
    readonly property var inset: Screens.insetsOf(st && st.screen ? st.screen.name : "")
    readonly property int side: Touch.side(cls)
    readonly property var content: win ? win.content : null
    signal opened()

    LazyLoader {
        id: ld
        active: sh.st !== null && sh.st.up && sh.st.screen !== null
        PanelWindow {
            id: w
            readonly property alias content: inner.item
            screen: sh.st.screen
            color: "transparent"
            anchors { top: true; bottom: true; left: true; right: true }
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "kurashi-mobile-" + sh.st.name
            WlrLayershell.keyboardFocus: sh.st.target ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
            mask: Region { width: sh.st.target || sh.st.pulling ? w.width : 0; height: w.height }
            property var tileSheet: tiles.item
            Loader { id: tiles; active: Theme.texOn && Theme.texTilePx > 0; sourceComponent: TileSheet {} }
            LightSense {}

            Rectangle {
                anchors.fill: parent
                color: Theme.scrim
                opacity: sh.st.value
                visible: !sh.full || sh.st.value < 1
                MouseArea { anchors.fill: parent; onClicked: if (sh.dismissable) Nav.closeAll() }
            }
            Item {
                id: mover
                readonly property int foot: sh.full ? Touch.pillH + sh.inset.bottom : Math.max(Theme.pad, sh.inset.bottom + Theme.gap)
                readonly property int head: sh.full ? (sh.heads ? Math.max(Touch.statusH, sh.inset.top) : sh.inset.top) : 28
                readonly property int most: sh.full ? w.width : Math.min(w.width, 560)
                width: most
                x: Math.round((w.width - most) / 2)
                height: sh.full ? w.height : Math.min(w.height - 40 - sh.inset.top, head + (inner.item ? inner.item.implicitHeight : 0) + foot)
                y: sh.fromTop ? Math.round((sh.st.value - 1) * height) : Math.round(w.height - sh.st.value * height)
                Rectangle {
                    anchors.fill: parent
                    anchors.bottomMargin: sh.full ? 0 : -radius
                    radius: sh.full ? 0 : Theme.rLg
                    color: Theme.surface
                    border.width: sh.full ? 0 : Theme.outlineW
                    border.color: Theme.outlineColor
                    MouseArea { anchors.fill: parent }
                    Loader {
                        active: Theme.texShell
                        anchors.fill: parent
                        sourceComponent: Relief { anchors.fill: parent; radius: sh.full ? 0 : Theme.rLg }
                    }
                }
                StatusRow {
                    visible: sh.full && sh.heads
                    width: parent.width
                    height: mover.head
                    live: visible && sh.st.up
                    pad: Math.max(16, sh.inset.left, sh.inset.right)
                }
                // The handle of a sheet that does not fill the screen: a drag down shuts it.
                Item {
                    visible: !sh.full
                    width: parent.width
                    height: 28
                    Rectangle { anchors.centerIn: parent; width: 40; height: 4; radius: 2; color: Theme.dim; opacity: 0.6 }
                    SwipeAxis {
                        enabled: !sh.full && sh.dismissable
                        onBegan: sh.st.begin(sh.st.screen)
                        onMoved: d => sh.st.move(-d / mover.height)
                        onEnded: (d, v) => sh.st.end(-v, mover.height)
                    }
                }
                FocusScope {
                    id: fs
                    focus: true
                    x: sh.inset.left
                    y: mover.head
                    width: mover.width - sh.inset.left - sh.inset.right
                    height: mover.height - mover.head - mover.foot
                    Loader {
                        id: inner
                        anchors.fill: parent
                        focus: true
                        // (under a finger the ground comes at once and its content a few frames later)
                        asynchronous: sh.st.pulling
                        sourceComponent: sh.body
                    }
                    Keys.onPressed: event => {
                        if (sh.keyFn && sh.keyFn(event)) { event.accepted = true; return }
                        if (event.key === Qt.Key_Escape && sh.dismissable) { Touch.keys = true; Nav.closeAll(); event.accepted = true }
                        else if (Touch.arrow(fs, event)) event.accepted = true
                        else if (event.key === Qt.Key_Tab || event.key === Qt.Key_Backtab) Touch.keys = true
                    }
                    Accessible.role: Accessible.Dialog
                    Accessible.name: sh.title
                }
                PillZone {
                    visible: sh.full
                    y: mover.height - height - sh.inset.bottom
                    width: parent.width
                    output: sh.st.screen ? sh.st.screen.name : ""
                    sheet: sh.st
                    follows: sh.fromTop
                    span: mover.height
                }
            }
            Component.onCompleted: { Register.add("sheet:" + sh.st.name, mover); sh.opened() }
            Component.onDestruction: Register.drop("sheet:" + sh.st.name)
        }
    }
}
