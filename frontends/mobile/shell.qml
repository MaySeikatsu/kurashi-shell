import QtQuick
import Quickshell
import "core"
import "components"
import "state"
import "surfaces"
import "shared"

// The mobile shell (W116, docs/ux/mobile.md): kurashi for screens held in the hands. A thin view on the same daemon as
// the desktop shell, run instead of it. Every screen has its status bar and its ground (Home, or the Deck on the lower
// screen of a pair); the panels exist only while they are open.
ShellRoot {
    id: root
    ColorBlend {}
    Watch { doc: "theme" }
    Watch { doc: "i18n" }
    Watch { doc: "svc.workspaces" }
    Watch { doc: "runtime.ui" }
    Watch { doc: "mods" }
    Watch { doc: "config" }
    // The pictures of the task cards: taken by the daemon when a window or a workspace gets the focus, never on a clock,
    // and only while someone subscribes. So the shell does while a window is open: a card opened later has its picture.
    Watch { doc: "svc.previews"; active: ((Store.docs["svc.workspaces"] || ({})).windows || []).length > 0 }
    Connections {
        target: Store
        function onConnectedChanged() { if (Store.connected) Apps.askUsed() }
    }
    Component.onCompleted: { Nav.sync(); Apps.askUsed() }

    Variants { model: Quickshell.screens; delegate: StatusBar {} }
    Variants { model: Screens.panel ? [Screens.panel] : []; delegate: GestureBar {} }
    Variants { model: [Screens.main, Screens.companion].filter(function (s) { return s !== null }); delegate: Ground {} }
    Shade {}
    Drawer {}
    Tasks {}
    SessionSheet {}
    ModSheet {}
    HeadsUp {}
    LevelToast {}
    PolkitSheet {}
    LockScreen {}
    Remote {}
    Variants { model: Theme.texOverlay ? Quickshell.screens : []; delegate: TextureOverlay {} }
}
