import QtQuick
import Quickshell
import Quickshell.Widgets
import qs.core
import qs.components

// One window standing on the water: its picture (live where the host can, else as last seen, and it says so), its name above.
Item {
    id: p
    required property var win          // {id, app_id, workspace, focused, …} of svc.workspaces
    property var still: null           // {path, w, h, at} of svc.previews
    property bool canLive: false
    property bool open: true
    property real picH: 200
    property bool current: false
    property string title: ""
    signal changed()
    signal picked()
    onIsLiveChanged: if (isLive) console.info("mizukagami: live " + win.id)

    readonly property bool isLive: cast.item !== null && cast.item.hasContent
    readonly property size natural: isLive ? cast.item.contentSize : still ? Qt.size(still.w, still.h) : Qt.size(16, 10)
    readonly property real aspect: natural.height > 0 ? Math.max(0.4, Math.min(3, natural.width / natural.height)) : 1.6
    readonly property var entry: DesktopEntries.heuristicLookup(String(win.app_id || ""))
    readonly property string appName: entry && entry.name ? String(entry.name) : String(win.app_id || "")
    readonly property string shownTitle: title !== "" ? title : (appName !== "" ? appName : I18n.tr("mod-mizukagami.untitled"))
    readonly property real captionH: Theme.controlH

    width: Math.round(picH * aspect)
    height: captionH + picH
    Accessible.role: Accessible.Button
    Accessible.name: I18n.tr("mod-mizukagami.goto").replace("{title}", shownTitle).replace("{app}", appName)
    Accessible.description: isLive ? "" : I18n.tr(still ? "mod-mizukagami.still" : "mod-mizukagami.never")
    Accessible.focused: current
    Accessible.onPressAction: picked()

    Row {
        id: caption
        y: 0
        width: parent.width
        height: p.captionH
        spacing: Theme.xs
        IconImage {
            anchors.verticalCenter: parent.verticalCenter
            implicitSize: Theme.fs + 5
            source: Quickshell.iconPath(p.entry && p.entry.icon ? p.entry.icon : String(p.win.app_id || ""), "application-x-executable")
            Accessible.ignored: true
        }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            width: Math.max(0, parent.width - Theme.fs - 5 - Theme.xs)
            text: p.shownTitle
            elide: Text.ElideRight
            color: p.current ? Theme.fg : Theme.dim
            font { family: Theme.families[0]; pixelSize: Theme.fsLabel; weight: p.current ? 600 : 400 }
            Accessible.ignored: true
        }
    }
    ClippingRectangle {
        id: glass
        y: p.captionH
        width: p.width
        height: p.picH
        // It stands on the water: only its upper corners are round.
        topLeftRadius: Theme.rSm + 2
        topRightRadius: Theme.rSm + 2
        color: Theme.container
        Image {
            anchors.fill: parent
            visible: !p.isLive && p.still !== null
            source: p.still && p.still.path ? "file://" + p.still.path : ""
            cache: false
            smooth: true
            mipmap: true
            opacity: 0.82
        }
        Loader {
            id: cast
            anchors.fill: parent
            active: p.canLive && p.open
            source: "LiveCast.qml"
            onLoaded: { item.windowId = p.win.id; item.live = Qt.binding(function () { return p.open }) }
        }
        Connections { target: cast.item; function onChanged() { p.changed() } }
        // No picture yet, or not the window as it is now: it says so.
        Rectangle {
            visible: !p.isLive
            anchors { left: parent.left; bottom: parent.bottom; margins: Theme.xs }
            width: Math.min(note.implicitWidth + 2 * Theme.xs, parent.width - 2 * Theme.xs)
            height: note.implicitHeight + Theme.xs
            radius: Theme.rSm
            color: Theme.container
            Text {
                id: note
                anchors { fill: parent; leftMargin: Theme.xs; rightMargin: Theme.xs }
                verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
                text: I18n.tr(p.still ? "mod-mizukagami.still" : "mod-mizukagami.never")
                color: Theme.fg
                font { family: Theme.families[0]; pixelSize: Theme.fsCaption }
                Accessible.ignored: true
            }
        }
    }
    Rectangle {
        x: 0; y: p.captionH
        width: p.width; height: p.picH
        topLeftRadius: Theme.rSm + 2
        topRightRadius: Theme.rSm + 2
        color: "transparent"
        border.width: p.current ? 2 : 1
        border.color: p.current ? Theme.focusRing : Qt.alpha(Theme.outline, 0.6)
    }
    TapHandler { onTapped: p.picked() }
}
