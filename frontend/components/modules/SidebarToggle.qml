import QtQuick
import "../../core"
import "../../surfaces" as S
import ".."

// Modules `sidebar_left`, `sidebar_right` (I154; K71 folded `sidebar.bar_buttons` into the zones), `sidebar_top` and
// `sidebar_bottom` (K182): the button that opens that side's sidebar on this output (`sidebar.toggle`). All but the right
// one are present only while their sidebar has sections (the daemon refuses it otherwise). `sidebar.from_bar` (the quick button opens the right sidebar) no longer
// hides the right one (session 20: the switch read as "buttons in the bar" and took one away).
ModuleBase {
    id: m
    property string side: "right"
    S.BarConfig { id: cfg; screen: m.screen }
    readonly property var ui: Store.docs["runtime.ui"] || ({})
    present: side === "right" || cfg.sidebarHasSections(side)
    width: b.width
    height: b.height
    slotHeights: [thickness]
    // SidebarButton is its own tab stop.
    ownsFocus: true
    function geo() { return [["sidebar-" + m.side, m]] }
    SidebarButton {
        id: b
        side: m.side
        open: m.ui.sidebar === m.side && (!m.ui.sidebar_output || m.ui.sidebar_output === m.output)
        onClicked: Store.act("sidebar.toggle", {side: m.side, output: m.output})
    }
}
