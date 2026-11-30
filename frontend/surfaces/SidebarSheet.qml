import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"
import "../components"
import "../components/sidebar"

// A sidebar on the top or the bottom edge (K165, docs/ux/edge-sidebars.md): `side` top or bottom. A sheet that comes
// out of its edge — joined to the bar or the frame's band there, as the bar's cards and the terminal's sheet are — and
// holds the sidebars' sections, one page each with tabs (LeftColumn). Its width is the whole edge or a centred part of
// it (`sidebar.<side>.span`, `.length`), its height a share of the screen (`.height`). Open while `runtime.ui.sidebar`
// names its side, on the output that asked (else the focused one); one at a time with the Stage's panels, the launcher
// and the other sidebars (the daemon decides). Esc, the same toggle, a click outside it, `sidebar.close` and `ui.close`
// close it. K182: `sidebar.<side>.visibility = hover` also brings it out when the pointer rests on the part of the edge it
// spans (EdgeReveal, the side sidebars' dwell, per output); it goes 400 ms after the pointer has left it, never while it
// holds the keyboard, and takes no click elsewhere (it is not toggled). No window while it is closed and its motion has
// ended (0 frames, no section watched: Ma).
Scope {
    id: es
    required property string side            // "top" | "bottom"
    property var focusedScreen: null

    OpenOn { id: openOn; side: es.side; focusedScreen: es.focusedScreen }
    BarConfig { id: cfg; screen: null }
    readonly property var sections: {
        var v = cfg.valueOf("sidebar." + side + ".sections", [])
        return Array.isArray(v) ? v.filter(function (s) { return typeof s === "string" && s !== "" }) : []
    }
    readonly property bool full: String(cfg.valueOf("sidebar." + side + ".span", "part")) === "full"
    readonly property real lengthPct: full ? 100 : Math.max(30, Math.min(100, Number(cfg.valueOf("sidebar." + side + ".length", 66))))
    readonly property real heightFrac: Math.max(20, Math.min(95, Number(cfg.valueOf("sidebar." + side + ".height", 45)))) / 100
    // The page each output's sheet showed last (the column is made again each time it opens).
    property var pages: ({})

    // K182: out on hover at its edge — one reveal per output while the setting asks for it (no strip claimed otherwise).
    readonly property bool hoverMode: sections.length > 0
        && String(cfg.valueOf("sidebar." + side + ".visibility", "hidden")) === "hover"
    readonly property bool toggled: openOn.toggled && openOn.toggledOn !== ""
    // The output whose edge brought it out ("" while none), and what holds it there.
    property string hoverOn: ""
    property bool pointerIn: false
    property bool focusHeld: false
    Variants {
        id: reveals
        model: es.hoverMode ? Quickshell.screens : []
        delegate: EdgeReveal {
            required property var modelData
            screen: modelData
            edge: es.side
            key: "sidebar:" + es.side
            enabled: !es.toggled
            // The part of the edge the sheet spans (the whole edge when it takes it all).
            from: es.full ? 0 : modelData.width * (100 - es.lengthPct) / 200
            to: es.full ? -1 : modelData.width - from
            holdIn: es.hoverOn === modelData.name && (es.pointerIn || es.focusHeld)
            onRevealedChanged: {
                if (revealed) es.hoverOn = modelData.name
                else if (es.hoverOn === modelData.name) es.hoverOn = ""
            }
        }
    }
    function hide() {
        if (es.toggled) { Store.act("sidebar.close", {}); return }
        var l = reveals.instances
        for (var i = 0; i < l.length; i++) l[i].revealed = false
    }
    readonly property string target: toggled ? openOn.toggledOn : hoverOn
    readonly property bool want: target !== "" && sections.length > 0
    readonly property bool still: Theme.motionKind === "none"
    property real out: 0                  // 0 in, 1 out
    readonly property bool shown: out > 0 || want
    // The output stays while the sheet leaves.
    property string onName: ""
    onTargetChanged: if (target !== "") onName = target
    onWantChanged: {
        if (want) onName = target
        outAnim.to = want ? 1 : 0
        if (still) out = outAnim.to
        else outAnim.restart()
    }
    NumberAnimation {
        id: outAnim
        target: es
        property: "out"
        duration: Theme.stdMs
        easing.type: Easing.BezierSpline
        easing.bezierCurve: es.want ? Theme.enterCurve : Theme.continuousCurve
    }

    Loader {
        active: es.shown
        sourceComponent: PanelWindow {
            id: win
            readonly property var scr: openOn.screenNamed(es.onName)
            Watch { doc: "runtime.layout" }
            SheetGeom {
                id: sg
                outName: es.onName
                scrW: win.scr ? win.scr.width : 1920
                scrH: win.scr ? win.scr.height : 1080
                place: "edge"
                edgeSet: es.side
                lengthPct: es.lengthPct
                heightFrac: es.heightFrac
            }
            screen: win.scr
            anchors.top: true
            anchors.left: true
            margins.top: sg.winY
            margins.left: sg.winX
            implicitWidth: Math.max(1, sg.winW)
            implicitHeight: Math.max(1, sg.winH)
            exclusionMode: ExclusionMode.Ignore
            exclusiveZone: 0
            color: "transparent"
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "kurashi-sidebar-" + es.side
            WlrLayershell.keyboardFocus: es.want ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None
            // Out on hover on a bare edge: the 2 px on the screen's edge stay the shared strip's (EdgeReveal, row 524).
            readonly property int cut: es.hoverMode && !es.toggled && win.scr
                ? (es.side === "top" ? Math.max(0, 2 - sg.winY) : Math.max(0, sg.winY + sg.winH - (win.scr.height - 2))) : 0
            mask: Region { item: inputRect }
            // A window that goes under the pointer or with the keyboard says nothing more: what held it lets go.
            Component.onDestruction: { es.pointerIn = false; es.focusHeld = false }
            Item {
                id: inputRect
                y: es.side === "top" ? win.cut : 0
                width: win.width
                height: Math.max(0, win.height - win.cut)
            }

            // A click elsewhere on this output closes it (niri has no focus grab for layer surfaces).
            PanelWindow {
                screen: win.scr
                visible: es.want && es.toggled
                color: "transparent"
                exclusionMode: ExclusionMode.Ignore
                exclusiveZone: 0
                WlrLayershell.layer: WlrLayer.Top
                WlrLayershell.namespace: "kurashi-sidebar-away"
                WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
                anchors { top: true; bottom: true; left: true; right: true }
                MouseArea {
                    anchors.fill: parent
                    acceptedButtons: Qt.AllButtons
                    onPressed: Store.act("sidebar.close", {})
                }
            }

            SheetFrame {
                anchors.fill: parent
                geom: sg
                out: es.out
                still: es.still
                penSeed: 0x51DE
                Keys.onEscapePressed: es.hide()
                HoverHandler { onHoveredChanged: es.pointerIn = hovered }
                LeftColumn {
                    id: column
                    objectName: "sidebar-sheet-" + es.side
                    x: Theme.pad
                    y: Theme.pad
                    width: parent.width - 2 * Theme.pad
                    height: parent.height - 2 * Theme.pad
                    tabs: es.sections
                    side: es.side
                    outName: es.onName
                    pageId: es.pages[es.onName] || ""
                    onPageChosen: page => { var p = Object.assign({}, es.pages); p[es.onName] = page; es.pages = p }
                    focus: true
                    onActiveFocusChanged: es.focusHeld = activeFocus
                }
            }
        }
    }
}
