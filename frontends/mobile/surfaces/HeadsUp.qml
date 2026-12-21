import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"
import "../components"
import "../parts"
import "../state"

// The newest notice the daemon wants shown (`toasts`), over the app, under the status bar. The daemon decides how long it
// stays. Nothing is mapped while there is none, or while the notices themselves are in view.
Scope {
    id: h
    Watch { doc: "svc.notifications" }
    readonly property var d: Store.docs["svc.notifications"] || ({})
    readonly property var toasts: d.toasts || []
    readonly property var note: {
        if (toasts.length === 0) return null
        var id = Math.max.apply(null, toasts), l = d.items || []
        for (var i = 0; i < l.length; i++) if (l[i].id === id) return l[i]
        return null
    }
    readonly property bool seen: Nav.shade.up || (Nav.deckOn && Nav.deckPage === "notices")
    LazyLoader {
        active: h.note !== null && !h.seen && Screens.panel !== null
        PanelWindow {
            id: w
            screen: Screens.panel
            anchors { top: true; left: true; right: true }
            exclusionMode: ExclusionMode.Normal
            exclusiveZone: 0
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "kurashi-mobile-headsup"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            color: "transparent"
            implicitHeight: card.implicitHeight + 24
            mask: Region { item: card }
            property var tileSheet: tiles.item
            Loader { id: tiles; active: Theme.texOn && Theme.texTilePx > 0; sourceComponent: TileSheet {} }
            NoticeCard {
                id: card
                width: Math.min(480, w.width - 2 * Touch.side(Screens.classOf(w.screen.width, w.screen.height)))
                x: Math.round((w.width - width) / 2)
                bodyLines: 2
                note: h.note || ({})
                NumberAnimation on y { from: Theme.springOn ? -60 : 8; to: 8; duration: Theme.stdMs; easing.type: Easing.OutCubic }
            }
            Component.onCompleted: Register.add("headsup", card)
            Component.onDestruction: Register.drop("headsup")
        }
    }
}
