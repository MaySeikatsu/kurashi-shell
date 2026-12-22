import QtQuick
import QtQuick.Shapes
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "../core"
import "../components"
import "../components/sidebar"
import "../components/island"
import "../components/motion"

// An edge sidebar (cards W29, W44; docs/ux/sidebar.md, docs/ux/layout.md): `side` left or right. Where it stands and how it
// meets its neighbours comes from `runtime.layout` (`sidebars.<side>`: draw, visibility, width, inset, span, joins, radius;
// `edges.<side>.holder`), never re-derived here (rule 1). Per output (each output's layout names its own visibility):
// - `hidden` (default): open while runtime.ui.sidebar names its side (key, bar button, `sidebar.toggle`,
//   `layout.toggle {target: "sidebar:<side>"}` — row 486), on runtime.ui.sidebar_output, else the focused output, latched
//   while open; one at a time with the Stage's panels and the launcher (the daemon decides). While open its window takes
//   the usable area's input: a click outside the column closes it (I152; niri has no focus grab for layer surfaces).
// - `hover` (point 14): the shared edge strip on its side (EdgeReveal, the dwell); it goes 400 ms after the pointer has
//   left the column, never while it holds the keyboard or is being resized. A key still opens it as above.
// - `always`: pinned open; it keeps its zone when the layout names it the edge's `holder` (windows tile beside it).
// - `empty_desktop`: shown while the output's active workspace has no window, else as `hover`.
// No window while closed (0 frames, no subscription of its sections: Ma).
// Draw (K71): dynamic = flush to its side from what stands on the top edge to what stands on the bottom one, concave
// fillets of `radius` where it meets a bar or the frame's band (ColumnShape, the island's neck turned to the neighbour);
// connected = the same with straight joins (radius 0); floating = inset by the gap on every side, every corner rounded,
// the look's chrome. Motion (K71, user decision; supersedes W34's grow-from-the-button): the column slides in from its
// screen edge in every mode, its fillets and content with it, on the theme's spring (interruptible: a toggle mid-way turns
// it round with its velocity; `Theme.springOn` false cuts). It never passes its rest: the free end stops at the screen's
// edge. Resize (point 12): an 8 px grip along the inner edge, live while dragging, written on release as
// `sidebar.<side>.width` (one undo step); double-click resets it; Ctrl+Left/Right by 10 px while the column has focus.
// K183 (session 38, the user: "top/bottom sidebar should behave the same as side ones and offer the same options"): `side`
// top or bottom is the same sidebar turned to its edge — every mode above, the pin, the space it keeps, the draw modes,
// the joins (its ends meet the side bars or the band across the whole edge; a centred part has free ends), the slide and
// the motion forms. Its drawing is the canonical column turned (`canon`: the column's outer side on the screen's edge,
// its start at the edge's left end); its reach is a share of the output's height (`sidebar.<side>.height`, %), resized by
// its inner edge and Ctrl+Up/Down. Its zone is held by its edge's holder on top of the holder's own (SidebarGeom.openZone;
// runtime.layout `sidebars.<side>.zone`), or by its own window where nothing holds that edge. It exists only with sections.
Scope {
    id: sb
    required property string side            // "left" | "right" | "top" | "bottom"
    // K183: a sidebar on the top or the bottom edge (the canonical column turned), and the sides whose canonical frame is
    // mirrored: the screen's edge at the window's 0 on the axis across the edge.
    readonly property bool horiz: side === "top" || side === "bottom"
    readonly property bool mirror: side === "left" || side === "top"
    readonly property real dirSign: mirror ? -1 : 1
    // shell.qml's focused output, read when the sidebar opens without a named output.
    property var focusedScreen: null

    // One refcounted subscription while the shell runs (the bars and the frame hold it too): visibility decides whether a
    // column exists at all.
    Watch { doc: "runtime.layout" }
    // Which output it is open on (OpenOn: shared with the top and bottom sidebars).
    OpenOn { id: openOn; side: sb.side; focusedScreen: sb.focusedScreen }
    readonly property var ui: openOn.ui
    readonly property bool toggled: openOn.toggled
    readonly property string toggledOn: openOn.toggledOn
    function screenNamed(n) { return openOn.screenNamed(n) }
    onToggledChanged: if (traceLog) console.log("sb-trace " + Date.now() + " " + side + " toggled=" + toggled)

    // The sidebar keys are global (`sidebar.<side>.*`).
    BarConfig { id: cfg; screen: null }
    readonly property string widthKey: "sidebar." + side + (horiz ? ".height" : ".width")
    readonly property var widthEntry: cfg.entry(widthKey)
    // A layer above the user's sets the width: the grip is inert and says by whom (Shōjiki).
    readonly property string widthForcedBy: widthEntry && widthEntry.forced_by ? String(widthEntry.forced_by) : ""
    readonly property var sections: {
        var v = cfg.valueOf("sidebar." + side + ".sections", side === "left" ? ["mod:ai:ai"]
            : side === "right" ? ["header", "toggles", "sliders", "notifications", "calendar"] : [])
        return Array.isArray(v) ? v.filter(function (s) { return typeof s === "string" && s !== "" }) : []
    }
    // I283: one column (the right's default) or pages with tabs (the left's).
    readonly property string mode: {
        var v = cfg.valueOf("sidebar." + side + ".mode", side === "right" ? "stack" : "pages")
        return v === "pages" || v === "stack" ? v : (side === "right" ? "stack" : "pages")
    }
    // K183: a top or bottom sidebar exists only with sections (K165).
    readonly property bool present: !horiz || sections.length > 0
    readonly property bool instant: !Theme.springOn
    // W119: reduced motion (no springs, short fades): the column fades where it stands, as the cards do; with motion off it cuts.
    readonly property bool fades: instant && Theme.quickMs > 0
    readonly property bool geometryLog: Quickshell.env("KURASHI_SIDEBAR_GEOMETRY") === "1"
    readonly property bool traceLog: Quickshell.env("KURASHI_SIDEBAR_TRACE") === "1"
    // Test only (frontend/test-texture.sh, the carried sheet): the column holds at this slide progress instead of moving.
    readonly property real holdP: Quickshell.env("KURASHI_SIDEBAR_HOLD") ? Number(Quickshell.env("KURASHI_SIDEBAR_HOLD")) : -1
    // Test only (frontend/test-sidebars.sh): KURASHI_SIDEBAR_FREEZE names a file read at each open and close; "open 120"
    // holds the slide still 120 ms after it starts (for a shot), for 1.5 s, and logs it. Without the variable no file is
    // touched.
    readonly property string freezePath: Quickshell.env("KURASHI_SIDEBAR_FREEZE") || ""
    FileView { id: freezeFile; blockAllReads: true; printErrors: false }
    function readFreeze(phase) {
        if (freezePath === "") return null
        // A new path each time: FileView reads it afresh (a reload of the same path kept the first text).
        freezeFile.path = ""
        freezeFile.path = freezePath
        freezeFile.reload()
        freezeFile.waitForJob()
        var t = String(freezeFile.text() || "").trim().split(/\s+/)
        if (geometryLog) console.log("sidebar-freeze-read '" + t.join(" ") + "' " + phase)
        if (t.length >= 2 && t[0] === phase) return { ms: Number(t[1]), hold: t.length >= 3 ? Number(t[2]) : 1500 }
        return null
    }
    function num(v, d) { return typeof v === "number" && !isNaN(v) ? v : d }
    // B46: the tab (its id) each output's pages-mode column showed last. View state of this side only: no key, no daemon.
    // Written on a choice, read when the column is made (the Loader makes it again each time the sidebar opens).
    property var pages: ({})
    function pageOf(out) { return pages[out] !== undefined ? String(pages[out]) : "" }
    function rememberPage(out, id) { pages[out] = String(id) }

    Variants {
        model: Quickshell.screens
        Scope {
            id: col
            required property var modelData
            readonly property var scr: modelData
            readonly property string out: scr ? scr.name : ""
            readonly property int sw: scr ? scr.width : 1920
            readonly property int sh: scr ? scr.height : 1080
            // K183: the output's length along the sidebar's edge, and across it.
            readonly property int alongScr: sb.horiz ? sw : sh
            readonly property int acrossScr: sb.horiz ? sh : sw

            // ---- the layout of this side on this output ----
            readonly property var lay: ShellLayout.of(out)
            readonly property var sl: (lay.sidebars || {})[sb.side] || ({})
            readonly property var edges: lay.edges || ({})
            readonly property string vis: typeof sl.visibility === "string" ? sl.visibility
                : String(cfg.valueOf("sidebar." + sb.side + ".visibility", "hidden"))
            readonly property string draw: typeof sl.draw === "string" ? sl.draw : "dynamic"
            readonly property bool floating: draw === "floating"
            readonly property int inset: sb.num(sl.inset, floating ? ShellLayout.gap : 0)
            // K183: a top or bottom sidebar on a part of its edge stands centred (`length` % of the edge; its ends free).
            readonly property real partLen: sb.horiz && typeof sl.length === "number" ? Math.round(sw * Math.max(30, Math.min(100, sl.length)) / 100) : -1
            // I692: a pinned side column keeps its whole height, so a top or bottom sidebar ends beside it — a free end, clear
            // of it by the room both fillets into the shared bar or band take. `pastSide`: px from that side, 0 without one.
            function pastSide(e) {
                if (!sb.horiz) return 0
                var s = (lay.sidebars || {})[e] || ({})
                if (s.visibility !== "always" || !(s.width > 0)) return 0
                return sb.num(s.inset, 0) + s.width + Math.max(ShellLayout.gap, 2 * joinR)
            }
            readonly property int pastLeft: pastSide("left")
            readonly property int pastRight: pastSide("right")
            // (a part stays centred on the screen while it fits between them, else it is centred, and at most as long, there)
            readonly property int partW: Math.min(partLen, sw - pastLeft - pastRight)
            readonly property int partAt: Math.max(pastLeft, Math.min(sw - pastRight - partW, Math.round((sw - partW) / 2)))
            readonly property int spanStart: partLen >= 0 ? partAt : Math.max(pastLeft, sb.num((sl.span || {}).start, floating ? ShellLayout.gap : 0))
            readonly property int spanEnd: partLen >= 0 ? sw - partAt - partW : Math.max(pastRight, sb.num((sl.span || {}).end, floating ? ShellLayout.gap : 0))
            // What each end meets: a bar, the band, the screen edge — or nothing (`"none"`, I253 a: under a floating bar the
            // column starts a gap below it, a free end with rounded corners and no fillet; "" here, as a floating column's).
            function free(j) { var s = String(j || ""); return s === "none" ? "" : s }
            readonly property string joinStart: !floating && sl.joins && pastLeft === 0 ? free(sl.joins.start) : ""
            readonly property string joinEnd: !floating && sl.joins && pastRight === 0 ? free(sl.joins.end) : ""
            readonly property int joinR: Math.max(0, sb.num(sl.radius, floating ? 0 : ShellLayout.joinRadius))
            // I341: a floating column on a framed output stands concentric with the frame's hole — its corners the hole's
            // radius less the gap it keeps (K74, Theme.nested), so the gap is one width all round the hole's corner; on an
            // output without a frame, the look's radius.
            readonly property int floatR: Theme.rLg
            // A docked bar on the sidebar's own side: its outer side meets the bar (one sheet).
            readonly property var sideEdge: edges[sb.side] || ({})
            // K183: what a top or bottom sidebar's outer side meets (the layout's `joins.outer`: none under a floating bar).
            readonly property string joinOuter: sb.horiz ? (!floating && sl.joins ? free(sl.joins.outer) : "") : (floating ? "" : "edge")
            readonly property bool sideBar: sb.horiz ? joinOuter.indexOf("bar:") === 0
                : !floating && sideEdge.bar === true && sideEdge.draw !== "floating"
            // Fillets where the outer side meets its neighbour (they need a free end along it to show): a side column's at a
            // docked bar on its side; a top or bottom sidebar's at its bar or the frame's band — a centred part's ends turn
            // into the band as into a bar (session 38, the user: "that merge is still wrong on part of the edge, centered").
            readonly property bool outerNeck: sb.horiz ? (joinOuter === "frame" || joinOuter.indexOf("bar:") === 0) : sideBar
            // (a top or bottom sidebar is never its edge's holder in the layout: its zone rides on the holder's, K183)
            readonly property bool holder: !sb.horiz && sideEdge.holder === "sidebar"
            readonly property int reserve: holder ? sb.num(sideEdge.reserve, 0) : 0
            // A bar the column meets at an end or along its side (the rule's opening, SidebarGeom; the log's `bar`).
            readonly property string barEdge: joinStart.indexOf("bar:") === 0 ? joinStart.substring(4)
                : (joinEnd.indexOf("bar:") === 0 ? joinEnd.substring(4) : (sideBar ? sb.side : "none"))
            // The edges its start and its end meet (K183: a top or bottom sidebar's ends are on the left and right).
            readonly property string startEdge: sb.horiz ? "left" : "top"
            readonly property string endEdge: sb.horiz ? "right" : "bottom"
            // A docked bar the column meets at an end that slides (hover): the column's end follows the bar's edge, down
            // to the band while the bar is away (IslandGeom.lifts; the window is the screen's height, nothing resizes).
            function liftAt(j) { return j.indexOf("bar:") === 0 ? IslandGeom.liftOf(out, j.substring(4)) : 0 }
            readonly property real liftStart: liftAt(joinStart)
            readonly property real liftEnd: liftAt(joinEnd)
            function zoneOf(e) { var x = edges[e] || {}; return x.holder && x.holder !== "none" ? sb.num(x.reserve, 0) : 0 }
            // A change of draw mode while the column is out moves its edges and its fillets (the radius grows or goes)
            // over `motion.std`, never a jump (docs/ux/layout.md "Motion"); cut without motion. Nothing runs at rest.
            readonly property bool morphs: held && Theme.springOn
            property real aInset: inset
            property real aStart: spanStart
            property real aEnd: spanEnd
            property real aR: joinR
            Behavior on aInset { enabled: col.morphs; NumberAnimation { duration: Theme.stdMs; easing.type: Easing.OutCubic } }
            Behavior on aStart { enabled: col.morphs; NumberAnimation { duration: Theme.stdMs; easing.type: Easing.OutCubic } }
            Behavior on aEnd { enabled: col.morphs; NumberAnimation { duration: Theme.stdMs; easing.type: Easing.OutCubic } }
            Behavior on aR { enabled: col.morphs; NumberAnimation { duration: Theme.stdMs; easing.type: Easing.OutCubic } }

            // ---- width (K183: a top or bottom sidebar's reach, px here, a share of the output's height in the config) ----
            readonly property int minW: sb.horiz ? Math.round(sh * 0.2) : 320
            readonly property int maxW: sb.horiz ? Math.max(minW, Math.min(Math.round(sh * 0.95), sh - inset - Theme.gap))
                : Math.max(320, Math.min(640, sw - inset - Theme.gap))
            function clampW(w) { return Math.max(minW, Math.min(maxW, Math.round(w))) }
            // The value the config holds for `w` px: multiples of 10 from 320 (the schema's step; an off-step value is
            // refused); a whole percent of the output's height from 20 to 95 on the top and bottom.
            function valueOf(w) {
                if (sb.horiz) return Math.max(20, Math.min(95, Math.round(w * 100 / Math.max(1, sh))))
                return Math.max(320, Math.min(maxW - (maxW - 320) % 10, 320 + Math.round((w - 320) / 10) * 10))
            }
            function pxOf(v) { return sb.horiz ? clampW(sh * v / 100) : v }
            function stepW(w) { return pxOf(valueOf(w)) }
            readonly property int docW: sb.horiz ? clampW(sh * sb.num(sl.height, Number(cfg.valueOf(sb.widthKey, 45)) || 45) / 100)
                : clampW(sb.num(sl.width, Number(cfg.valueOf(sb.widthKey, 420)) || 420))
            // While dragged (or written and not yet answered), the width the user is giving it.
            property int liveW: -1
            property int pendingW: -1
            onDocWChanged: if (pendingW >= 0 && docW === pendingW) { pendingW = -1; if (!resizing) liveW = -1 }
            readonly property int colW: liveW >= 0 ? clampW(liveW) : docW

            // The column's content, made inside this output's scope so the output is known when it is made: the page memory
            // (B46) and the header's pin (B47) are per output. (A Loader has no initialProperties: the components carry it.)
            Component {
                id: pagesC
                LeftColumn {
                    tabs: sb.sections; side: sb.side
                    outName: col.out
                    // Session 30: the pin sits in the tab row's outer end (one row, I500).
                    pinSide: sb.side
                    // B46: the page this output's column showed last (the Loader makes the column again each time the sidebar
                    // opens, so the memory lives on the Sidebar; per output: the key).
                    pageId: sb.pageOf(col.out)
                    onPageChosen: page => sb.rememberPage(col.out, page)
                }
            }
            Component {
                id: stackC
                RightColumn {
                    sections: sb.sections
                    side: sb.side
                    pinSide: sb.side
                    outName: col.out
                    fromTop: cfg.atTop && !cfg.atBottom
                }
            }

            // ---- when it is out ----
            readonly property bool toggledHere: sb.present && sb.toggled && sb.toggledOn === out
            readonly property bool pinned: sb.present && vis === "always"
            readonly property bool emptyMode: vis === "empty_desktop"
            Watch { doc: "svc.workspaces"; active: col.emptyMode }
            readonly property bool emptyDesk: {
                if (!emptyMode) return false
                var t = (Store.docs["svc.workspaces"] || {}).tasks
                if (!t) return false
                var l = t[out] || t["*"]
                return Array.isArray(l) && l.length === 0
            }
            readonly property bool hoverOn: vis === "hover" || (emptyMode && !emptyDesk)
            property bool pointerIn: false
            // B127 (session 32, K149): the pointer on the docked Settings over this column's section (another process's
            // window: its own hover comes through runtime.settings `hover`) holds the column as its own hover does.
            Watch { doc: "runtime.settings"; active: col.hoverOn }
            readonly property bool onDock: {
                var r = Store.docs["runtime.settings"] || ({})
                return col.hoverOn && r.hover === true && !!r.dock && String(r.dock.output) === col.out
            }
            // Session 32 (the user): the same for the web dock's page over this column (the host's window): `sidebar.hover`.
            Watch { doc: "mod.webdock"; active: col.hoverOn }
            readonly property bool onWebPage: {
                var sd = (Store.docs["mod.webdock"] || ({})).sidebar
                return col.hoverOn && !!sd && sd.hover === true && !!sd.place && String(sd.place.output) === col.out
            }
            property bool focusHeld: false
            property bool resizing: false
            EdgeReveal {
                id: reveal
                screen: col.scr
                edge: sb.side
                key: "sidebar:" + sb.side
                enabled: sb.present && col.hoverOn && !col.toggledHere && col.out !== ""
                from: col.spanStart
                to: col.alongScr - col.spanEnd
                holdIn: col.pointerIn || col.focusHeld || col.resizing || col.onDock || col.onWebPage
            }
            readonly property bool wanted: pinned || (sb.present && emptyMode && emptyDesk) || toggledHere || reveal.revealed
            // Session 28 (colour flow "while something is open", core/ColorFlow.qml): a column that is out and not pinned
            // counts as open; a pinned one is part of the desk.
            property QtObject flowHolder: QtObject {
                readonly property bool on: col.wanted && !col.pinned
                onOnChanged: ColorFlow.hold(on ? 1 : -1)
                Component.onCompleted: if (on) ColorFlow.hold(1)
                Component.onDestruction: if (on) ColorFlow.hold(-1)
            }
            // I301: out or not, for the holder of this edge's zone (SidebarGeom.openZone).
            readonly property int openZone: SidebarGeom.openZone(out, sb.side)
            readonly property string outKey: out + "|" + wanted
            onOutKeyChanged: { SidebarGeom.setOut(out, sb.side, wanted) }
            // K183: the zone a top or bottom sidebar keeps (the layout's `zone`, px from the screen's edge: its inset and its
            // reach), always or while it is out. Its own window holds it, placed after every zone holder of its edge and of
            // the side edges (the frame's side strips, side bars, a pinned side sidebar): those keep their whole height and
            // it stands between them, as the layout joins it. A side holder that turns up later has it made again, after it
            // (`sidesKey`); a holder that never says it is there holds it back 1.5 s at most.
            readonly property int sheetZone: !sb.horiz || !sb.present ? 0
                : (sl.zone === "always" || (sl.zone === "open" && wanted)) ? inset + docW : 0
            function expectOf(e) { var x = edges[e] || {}; return x.holder && x.holder !== "none" ? sb.num(x.reserve, 0) : 0 }
            readonly property string sidesKey: sb.horiz ? Light.zoneSum(out, "left") + "|" + Light.zoneSum(out, "right") : ""
            readonly property bool sidesReady: Light.zoneSum(out, "left") >= expectOf("left") && Light.zoneSum(out, "right") >= expectOf("right")
            property bool sidesWaited: false
            Timer { id: sidesWait; interval: 1500; running: col.sheetZone > 0 && !col.sidesReady && !col.sidesWaited; onTriggered: col.sidesWaited = true }
            // (made again: unmapped a moment and mapped anew — a new layer surface, placed after the others — never
            // destroyed: a motion form's layer let go in a window already gone took the shell down)
            property bool remaking: false
            property string madeSides: ""
            onSidesKeyChanged: {
                if (sheetZone > 0 && madeSides !== "" && sidesKey !== madeSides) Qt.callLater(remake)
            }
            // (later, not in the change itself: unmapping writes the zones `sidesKey` is being read from, a binding loop)
            function remake() { if (held) { remaking = true; remakeTimer.restart() } }
            // A column on screen that becomes its side's holder (the frame turned off) was mapped before the bar that now
            // holds the top: the compositor put it over the bar's row, 32 px off its place. Mapped anew, after the bar.
            // (not one the pin has just made the holder: it was mapped after the bar, and would blink and lose the next click)
            onHolderChanged: if (holder && held && wasPinned) Qt.callLater(remake)
            property bool wasPinned: false
            onPinnedChanged: { wasPinned = false; if (pinned) pinTimer.restart(); else pinTimer.stop() }
            Timer { id: pinTimer; interval: 1000; onTriggered: col.wasPinned = true }
            Timer { id: remakeTimer; interval: 60; onTriggered: { col.madeSides = col.sidesKey; col.remaking = false } }
            readonly property bool sidesFirst: !sb.horiz || sheetZone === 0 || madeSides !== "" || sidesReady || sidesWaited
            // The window is on screen: out, sliding in or out.
            property bool held: false
            // B102 (session 29, K139; `sidebar.keep_loaded`, on by default): a column that has closed keeps its window and
            // its content for a minute, unmapped — no surface, no frame — so opening it again makes nothing (measured:
            // 177 ms to make the window and its content, 182 ms more to its first picture). Its sections keep their
            // subscriptions for that minute; a mod's panel is unloaded at once (the window's `live`). After the
            // minute, and with the setting off, everything goes as before (Ma: nothing while closed).
            readonly property bool keepOn: cfg.valueOf("sidebar.keep_loaded", true) === true
            property bool kept: false
            onHeldChanged: {
                if (held) { keepTimer.stop(); kept = false }
                else if (keepOn && !pinned) { kept = true; keepTimer.restart() }
            }
            onKeepOnChanged: if (!keepOn) { keepTimer.stop(); kept = false }
            Timer { id: keepTimer; interval: 60000; onTriggered: col.kept = false }

            // ---- the slide: 0 = behind its screen edge, 1 = at rest ----
            property real p: 0
            property bool gate: false
            property bool frozen: false
            property bool expanding: true
            readonly property bool holding: sb.holdP >= 0 && held
            readonly property bool springing: held && !gate && !sb.instant && !frozen && !holding
            Behavior on p {
                enabled: col.springing && !Theme.timed
                SpringAnimation {
                    id: spring
                    // Stiffer than the island's: a column a screen tall must not creep in its last tenth.
                    spring: Theme.spring * (col.expanding ? 1.25 : 1.6)
                    damping: Math.min(1, Theme.damping * (col.expanding ? 1 : 1.25))
                    epsilon: 0.002
                    onRunningChanged: col.settled()
                }
            }
            // K74 (expressive): Caelestia's curves instead of the spring — out on `openCurve`, back on `closeCurve`; a new
            // target starts from where the column stands. Its overshoot past rest widens the column inward (`overPx`).
            NumberAnimation {
                id: timedP
                target: col
                property: "p"
                easing.type: Easing.BezierSpline
                onRunningChanged: col.settled()
            }
            readonly property real overPx: Math.max(0, p - 1) * colW
            // K83 (W59.3, row 656): a sheet form (roll, fold: W59.4) opens and closes the column instead of its slide — the
            // column stands at rest while the sheet unrolls it from its screen edge (the hinge) or rolls it back, and goes
            // once the sheet has. The window's FormHost (below) draws it; every other form keeps the slide.
            // W59.9a: the shape forms (expand, iris, stamp, outline) too — the column stands at rest while the window's
            // ShapeLayer draws it through the form's mask (its frame and origin: the window's Bindings below).
            SurfaceForm {
                id: sbRun
                surface: "sidebar"
                // (B90: the form and its picture are made before the travel starts, FormHost `run`)
                warm: true
                onPendingChanged: if (sb.traceLog) console.log("sb-trace " + Date.now() + " " + sb.side + " form " + (pending ? "waits" : "starts"))
                // (a column a screen tall: its form takes a little longer than a card's)
                extent: col.alongScr
                shapes: ["expand", "iris", "stamp", "outline"]
                // (a slide still in flight keeps its way: a reversal continues it)
                hold: col.held && (spring.running || timedP.running || (col.p > 0.001 && col.p < 0.999))
                // (a form that lands open is the column's rest too: the tests' `sidebar-rest`)
                onLanded: at => {
                    if (at <= 0 && !col.wanted && col.held) { col.held = false; col.p = 0 }
                    else if (at >= 1) col.settled()
                }
            }
            onWantedChanged: drive()
            Component.onCompleted: if (wanted) drive()
            property var openedPress: null
            // The fade of reduced motion (`sb.fades`): 1 but while it runs.
            property real fade: 1
            NumberAnimation {
                id: fadeP
                target: col
                property: "fade"
                easing.type: Easing.OutCubic
                onFinished: col.faded()
            }
            function faded() {
                if (wanted) { settled(); return }
                held = false; p = 0; fade = 1
            }
            function drive() {
                timedP.stop()
                fadeP.stop()
                if (holding || sb.holdP >= 0) {
                    if (wanted) {
                        held = true; gate = false; p = Math.max(0, Math.min(1, sb.holdP))
                        // (test-texture.sh reads how far the held column stands from its rest.)
                        if (sb.geometryLog) console.log("sidebar-hold " + sb.side + " " + out + " p=" + p.toFixed(3) + " off=" + Math.round(off))
                    }
                    else { held = false; p = 0 }
                    return
                }
                // W59.9a (row 658): the sidebar button pressed on this output just now opened it (an iris opens there).
                var lp = IslandGeom.lastPress
                if (wanted) openedPress = lp.output === out && Date.now() - lp.t < 1500 && lp.mid.indexOf("sidebar") === 0 ? lp : null
                sbRun.want = wanted && !sb.instant
                if (sbRun.formed) {
                    if (wanted) {
                        // (at rest at once: `gate` keeps the slide's Behavior off for this write)
                        if (!held) { frozen = false; held = true }
                        gate = true; p = 1; gate = false
                    }
                    return
                }
                var fz = sb.readFreeze(wanted ? "open" : "close")
                freezeMs = fz ? fz.ms : -1
                freezeHoldMs = fz ? fz.hold : 1500
                if (wanted) {
                    if (!held) {
                        frozen = false
                        p = sb.fades ? 1 : 0
                        fade = sb.fades ? 0 : 1
                        gate = !sb.instant || sb.fades
                        held = true
                    }
                    if (sb.instant && !sb.fades) { p = 1; fade = 1; settled() }
                    else if (!gate) toward(1)
                } else if (held) {
                    gate = false
                    if (sb.instant && !sb.fades) { p = 0; held = false }
                    else { toward(0); gone() }
                }
            }
            function toward(v) {
                expanding = v > 0.5
                if (sb.fades) {
                    if (fade === v) { faded(); return }
                    fadeP.to = v
                    fadeP.duration = expanding ? 160 : 90
                    fadeP.restart()
                    return
                }
                if (frozen) { unfreezeTimer.stop(); frozen = false }
                if (Theme.timed && !sb.instant) {
                    timedP.stop()
                    timedP.from = p
                    timedP.to = v
                    timedP.duration = Math.max(1, expanding ? Theme.openMs : Theme.closeMs)
                    timedP.easing.bezierCurve = expanding ? Theme.openCurve : Theme.closeCurve
                    timedP.start()
                } else p = v
                if (freezeMs >= 0) freezeTimer.restart()
            }
            onPChanged: {
                if (sb.traceLog) console.log("sb-trace " + Date.now() + " " + sb.side + " p=" + p.toFixed(3) + " exp=" + expanding)
                gone()
            }
            // Slid back behind its edge: the window goes.
            function gone() {
                if (wanted || !held || holding || p > 0.002) return
                freezeTimer.stop(); unfreezeTimer.stop(); frozen = false
                held = false
                p = 0
            }
            function settled() {
                if (spring.running || timedP.running) return
                if (sb.geometryLog && held && wanted && !frozen && p === 1) console.log("sidebar-rest " + sb.side + " " + out + " p=1.000")
            }
            property int freezeMs: -1
            property int freezeHoldMs: 1500
            Timer {
                id: freezeTimer
                interval: Math.max(1, col.freezeMs)
                onTriggered: {
                    console.log("sidebar-frozen " + sb.side + " " + (col.expanding ? "open" : "close") + " " + col.freezeMs
                        + " p=" + col.p.toFixed(3))
                    // Held where it is (the Behavior off, the value written back), not paused: a resumed SpringAnimation
                    // integrates the paused time at once.
                    timedP.stop()
                    col.frozen = true
                    col.freezeMs = -1
                    var v = col.p
                    col.p = v
                    unfreezeTimer.start()
                }
            }
            Timer {
                id: unfreezeTimer
                interval: Math.max(1, col.freezeHoldMs)
                onTriggered: { col.frozen = false; col.toward(col.wanted ? 1 : 0) }
            }
            // How far it stands from its rest, toward its screen edge (never past the rest: the free end stops there).
            readonly property real travel: colW + inset + Theme.gap + Theme.softR + Math.abs(Theme.sinkX) + 4
            readonly property real off: Math.max(0, 1 - p) * travel

            // ---- resize ----
            function writeWidth(w) {
                var val = valueOf(w), v = pxOf(val)
                liveW = v
                if (v === docW) { liveW = -1; return }
                pendingW = v
                // I500 (session 30): the width is per output — a resize on one monitor leaves the others.
                var op = { set: sb.widthKey, value: val }
                if (col.out !== "") op.output = col.out
                Store.apply([op], function (errors) {
                    if (!errors) return
                    col.pendingW = -1
                    col.liveW = -1
                    if (sb.geometryLog) console.log("sidebar-width refused " + JSON.stringify(errors))
                })
                if (sb.geometryLog) console.log("sidebar-width " + sb.side + " " + val)
            }
            function resetWidth() {
                liveW = -1
                pendingW = -1
                var op = { reset: sb.widthKey }
                if (col.out !== "") op.output = col.out
                Store.apply([op], function (errors) {
                    if (errors && sb.geometryLog) console.log("sidebar-width reset refused " + JSON.stringify(errors))
                })
                if (sb.geometryLog) console.log("sidebar-width " + sb.side + " reset")
            }
            // Ctrl+Left/Right: 10 px a press, written after a short pause (one undo step for a run of presses).
            function nudge(dir) {
                if (sb.widthForcedBy !== "") return
                liveW = clampW(colW + dir * (sb.horiz ? Math.max(1, sh / 100) : 10))
                keyWrite.restart()
            }
            Timer { id: keyWrite; interval: 450; onTriggered: col.writeWidth(col.colW) }

            // A column that holds its side's zone is mapped after the top and bottom bars that hold theirs: the compositor
            // places a holder inside the zones of the holders mapped before it (W43-frame's probe), and the horizontal bars
            // own the corners (K71) — mapped after the column, a bottom bar came out between the two pinned columns' zones
            // (measured: 420..1500 of 1920). A bar that turns up later takes the column down until it is on screen.
            readonly property bool barsFirst: {
                if (!holder) return true
                var es = ["top", "bottom"]
                for (var i = 0; i < es.length; i++) {
                    var x = edges[es[i]] || {}
                    if (x.bar !== true || x.holder !== "bar" || !(x.reserve > 0)) continue
                    var b = IslandGeom.barOf(out, es[i])
                    if (!b || !b.mapped) return false
                }
                return true
            }
            LazyLoader {
                active: (col.held || col.kept) && col.barsFirst && col.sidesFirst
                PanelWindow {
                    // (kept after a close, B102: unmapped until it opens again or its minute is over)
                    visible: col.held && !col.remaking
                    // What the content asks: on screen, or only kept (a mod's panel is loaded only while live).
                    readonly property bool live: col.held
                    // (what was last said of it: the window's own visibility also changes while it is being made)
                    property bool up: false
                    function say(on) {
                        if (on === up) return
                        up = on
                        if (on) {
                            // (in a moment: a toggle maps the window before `catcher` has followed it)
                            Qt.callLater(settleWide)
                            Light.setZone(win, col.out, sb.side, heldZone)
                            if (sb.geometryLog) console.log("sidebar-window up " + sb.side + " " + col.out)
                            logGeom()
                        } else {
                            // A kept window waits at its whole size, unmapped: one that grew after it was mapped lost a click
                            // outside made at once (it fell past the window). One that comes out on hover shrinks as it maps.
                            wide = true
                            Light.setZone(win, "", sb.side, 0)
                            SidebarGeom.clear(outName, sb.side)
                            col.focusHeld = false
                            col.pointerIn = false
                            if (sb.geometryLog) console.log("sidebar-window down " + sb.side + " " + outName)
                        }
                    }
                    onVisibleChanged: {
                        if (sb.traceLog && visible && !up) console.log("sb-trace " + Date.now() + " " + sb.side + " window shown")
                        say(visible)
                    }
                    // (the change of colour as a cross-fade: components/ColorFade.qml)
                    ColorFade {}
                    id: win
                    screen: col.scr
                    // A toggled column (hidden mode) takes the usable area's input: a click outside closes it.
                    readonly property bool catcher: col.toggledHere && !col.pinned
                    anchors {
                        top: sb.side !== "bottom"; bottom: sb.side !== "top"
                        left: sb.side !== "right"; right: sb.side !== "left"
                    }
                    // The column's part of the output: as wide as the widest column (a drag never resizes the window, so
                    // the pointer's place stays put), the whole width while it catches clicks. K183: a top or bottom
                    // sidebar's as deep as its reach (its widest while its grip is dragged: one resize as the drag starts,
                    // the grip measures on the output).
                    readonly property real boxExtra: col.inset + col.joinR + Theme.gap + Theme.softR + Math.abs(Theme.sinkX)
                        + Math.abs(Theme.sinkY) + 12
                    readonly property real boxW: sb.horiz ? Math.min(col.sh, (col.resizing ? col.maxW : col.colW) + boxExtra)
                        : Math.min(col.sw, 640 + col.inset + col.joinR + Theme.gap + Theme.softR + Math.abs(Theme.sinkX) + 12)
                    // (once it is the whole width it stays so until the window goes: a toggled column that closes stops
                    // catching clicks at once, and a window that shrank at that moment drew one frame with the column
                    // out of place or missing before its form began — session 29, seen on nested niri)
                    property bool wide: false
                    // (a column pinned while it was toggled keeps its window narrow: it is not closing)
                    onCatcherChanged: if (catcher) wide = true; else if (col.pinned) wide = false
                    function settleWide() { if (up) wide = catcher }
                    implicitWidth: sb.horiz ? 0 : (catcher || wide ? col.sw : Math.ceil(boxW))
                    implicitHeight: sb.horiz ? (catcher || wide ? col.sh : Math.ceil(boxW)) : 0
                    // K183: the window's extent along its edge and across it, and the canonical frame turned to the window:
                    // the column's outer side (canonical x = boxW) on the screen's edge, its start (canonical y = 0) at the
                    // edge's top (left, right) or left end (top, bottom).
                    readonly property real alongLen: sb.horiz ? width : height
                    readonly property real acrossLen: sb.horiz ? height : width
                    readonly property matrix4x4 canon: sb.side === "left" ? Qt.matrix4x4(-1, 0, 0, boxW, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)
                        : sb.side === "top" ? Qt.matrix4x4(0, 1, 0, 0, -1, 0, 0, boxW, 0, 0, 1, 0, 0, 0, 0, 1)
                        : sb.side === "bottom" ? Qt.matrix4x4(0, 1, 0, 0, 1, 0, 0, height - boxW, 0, 0, 1, 0, 0, 0, 0, 1)
                        : Qt.matrix4x4(1, 0, 0, width - boxW, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)
                    // A rect of the canonical frame (x across, y along) in the window.
                    function wrect(a0, a1, l0, l1) {
                        var a = realX(a0, a1)
                        return sb.horiz ? Qt.rect(l0, a, l1 - l0, a1 - a0) : Qt.rect(a, l0, a1 - a0, l1 - l0)
                    }
                    // K71: only the edge's holder keeps the zone (windows tile beside a pinned column); every other
                    // column ignores zones and stands where the layout says, from the screen's edges.
                    // I301: where nothing holds the edge's zone, a column that keeps space only while it is out holds it then.
                    // K183: a top or bottom sidebar holds its own zone (placed after its edge's holders: the part past them).
                    readonly property bool holdsOpen: sb.horiz ? col.sheetZone > 0
                        : !col.holder && col.wanted && col.sideEdge.holder === "none" && col.openZone > 0
                    exclusionMode: col.holder || holdsOpen ? ExclusionMode.Normal : ExclusionMode.Ignore
                    // Only a holder sets the zone: setting `exclusiveZone` at all turns the window to ExclusionMode.Normal
                    // (measured: a column with `exclusiveZone: 0` was placed below the top bar's zone).
                    Binding on exclusiveZone {
                        when: col.holder || win.holdsOpen
                        value: col.holder ? col.reserve : sb.horiz ? Math.max(1, col.sheetZone - win.offAcross) : col.openZone
                        restoreMode: Binding.RestoreNone
                    }
                    color: "transparent"
                    WlrLayershell.layer: WlrLayer.Top
                    WlrLayershell.namespace: "kurashi-sidebar"
                    // K171: a column a bind or an action toggled out takes the keyboard at once (on demand it had none on niri,
                    // and the typing went to the window behind); its click-away closes it and gives the keys back. One that
                    // came out on hover or is pinned waits for a click, so a pointer at the edge never takes the app's keys.
                    // (A column with Settings docked in it leaves the keyboard to that dock, another process's layer, which
                    // takes it outright then: settings/components/DockHost.qml. Two layers that grab it would fight.)
                    WlrLayershell.keyboardFocus: col.toggledHere && !col.pinned && sb.sections.indexOf("settings") < 0
                        ? WlrKeyboardFocus.Exclusive
                        : col.wanted ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None
                    mask: Region {
                        item: catchArea
                        Region { item: inputRect }
                        Region { item: grip }
                    }
                    // Glass only (Theme.blur), rounded as the body is drawn (I276), at the body's box as numbers (I296: the
                    // box moves every frame of the slide; as the dock's, the region must not depend on the item tracking it).
                    // I296: cut as the column is drawn (`clipX1`, `clipY0/1`): while it slides its rect lies past the band it
                    // joins, and niri fills a blur region with the blurred wallpaper over the layers under it — the band
                    // showed the wallpaper while the column moved.
                    readonly property real blurY0: Math.max(y0, clipY0)
                    readonly property real blurY1: Math.min(y1, clipY1)
                    // (session 38, the user: a sidebar "spawns with a different pattern" than at rest: the region stood at the
                    // rest box while the column slid, so the column's edge showed unblurred and blur lay where it was not yet —
                    // it moves with the slide now, as numbers (`off`), and is cut where the column is cut)
                    readonly property real blurSX0: shX0 + col.off
                    readonly property real blurSX1: Math.min(shX1 + col.off, clipX1)
                    readonly property rect blurRect: wrect(blurSX0, Math.max(blurSX0, blurSX1), blurY0, blurY1)
                    readonly property bool blurs: Theme.blur && !win.flyouts && !win.formBlurOff && col.fade >= 0.6
                    // The body's corners as they lie on screen (the canonical frame's turned: K183).
                    readonly property real cTL: sb.side === "left" ? shape.rTR : sb.side === "top" ? shape.rTR : shape.rTL
                    readonly property real cTR: sb.side === "left" ? shape.rTL : sb.side === "top" ? shape.rBR : sb.side === "bottom" ? shape.rBL : shape.rTR
                    readonly property real cBL: sb.side === "left" ? shape.rBR : sb.side === "top" ? shape.rTL : sb.side === "bottom" ? shape.rTR : shape.rBL
                    readonly property real cBR: sb.side === "left" ? shape.rBL : sb.side === "top" ? shape.rBL : shape.rBR
                    BackgroundEffect.blurRegion: Region {
                        x: win.blurRect.x
                        y: win.blurRect.y
                        width: win.blurs ? Math.max(0, win.blurRect.width) : 0
                        height: win.blurs ? Math.max(0, win.blurRect.height) : 0
                        // (the round corner within the sheet's corner shape: Theme.blurCorner)
                        readonly property real capR: Math.min(width, height) / 2
                        topLeftRadius: Math.min(capR, Theme.blurCorner(win.cTL))
                        topRightRadius: Math.min(capR, Theme.blurCorner(win.cTR))
                        bottomLeftRadius: Math.min(capR, Theme.blurCorner(win.cBL))
                        bottomRightRadius: Math.min(capR, Theme.blurCorner(win.cBR))
                        // W53.3: under flyouts the blur lies under each flyout's plate only (up to four: the notifications,
                        // the calendar and the sections after them; I325).
                        Region {
                            readonly property var plates: win.flyouts && Theme.blur && colLoader.item && colLoader.item.flyItems
                                ? colLoader.item.flyItems : []
                            item: plates.length > 0 ? plates[0] : null
                            radius: Theme.rLg
                        }
                        Region {
                            readonly property var plates: win.flyouts && Theme.blur && colLoader.item && colLoader.item.flyItems
                                ? colLoader.item.flyItems : []
                            item: plates.length > 1 ? plates[1] : null
                            radius: Theme.rLg
                        }
                        Region {
                            readonly property var plates: win.flyouts && Theme.blur && colLoader.item && colLoader.item.flyItems
                                ? colLoader.item.flyItems : []
                            item: plates.length > 2 ? plates[2] : null
                            radius: Theme.rLg
                        }
                        Region {
                            readonly property var plates: win.flyouts && Theme.blur && colLoader.item && colLoader.item.flyItems
                                ? colLoader.item.flyItems : []
                            item: plates.length > 3 ? plates[3] : null
                            radius: Theme.rLg
                        }
                    }

                    readonly property string outName: col.out
                    // K59: this window's tile set, shared by its reliefs, and the pointer light's sensor. K61: the content
                    // rides with the column; the column's own relief carries its sheet (`carry`), the window none.
                    property var tileSheet: tilesLoader.item
                    // I269: a section's plate lies `pad` inside the column's corner: concentric with it (the column's
                    // corner: the look's radius floating, the hole's joined).
                    readonly property int sectionR: Theme.nested(col.floating ? col.floatR : col.joinR, Theme.pad)
                    // W53.3 (`[decor] centre.form = flyouts`): a floating right column draws no body — its sections are
                    // flyouts of their own (RightColumn), blurred each where it lies.
                    readonly property bool flyouts: col.floating && sb.side === "right"
                        && Theme.decor("centre.form", "column") === "flyouts"
                    readonly property point sheetCarry: Qt.point(0, 0)
                    Loader { id: tilesLoader; active: Theme.texOn && Theme.texTilePx > 0; sourceComponent: TileSheet {} }
                    LightSense {}
                    // A holder sits inside the zones of the holders the compositor placed before it (W43-frame's probe):
                    // its top on the output, as Light counts the other windows' zones. Every other column starts at the
                    // screen's top. K183: a top or bottom sidebar that holds its own zone (nothing else holds its edge) is
                    // placed inside the side zones before it, and its edge's: its start and its outer side move in by them.
                    readonly property real offTop: sb.horiz ? 0 : (col.holder ? Light.zoneOf(win, "top") : 0)
                    // (from what it holds, not from its exclusion mode: the zone it writes turns that mode, a binding loop)
                    readonly property real offAlong: sb.horiz ? (holdsOpen ? Light.zoneSum(col.out, "left") : 0) : offTop
                    readonly property real offAcross: sb.horiz && holdsOpen ? Light.zoneSum(col.out, sb.side) : 0
                    // (a top or bottom sidebar's own zone is not told: the windows of its edge were placed before it, and their
                    // origins must not count it)
                    readonly property int heldZone: col.holder ? col.reserve : (holdsOpen && !sb.horiz ? col.openZone : 0)
                    // Where the usable area starts in this window (Placement reports a mod panel's rect from there).
                    readonly property point placementOrigin: sb.horiz
                        ? Qt.point(Math.max(0, col.zoneOf("left") - offAlong), sb.side === "top" ? Math.max(0, col.zoneOf("top") - offAcross) : 0)
                        : Qt.point(Math.max(0, col.zoneOf(sb.side) - (col.holder ? col.reserve : 0)), col.zoneOf("top") - offTop)
                    readonly property string zoneKey: [col.out, sb.side, heldZone].join("|")
                    onZoneKeyChanged: Light.setZone(win, col.out, sb.side, heldZone)

                    // ---- geometry: the canonical frame is the window's side part, `boxW` wide, its outer side at the
                    // screen's edge (mirrored for the left side); y as the window's ----
                    readonly property real y0: col.aStart - col.liftStart - offAlong
                    readonly property real y1: col.alongScr - col.aEnd + col.liftEnd - offAlong
                    readonly property real rx1: boxW - Math.max(0, col.aInset - offAcross)
                    readonly property real rx0: rx1 - col.colW
                    // (at rest: the slide is `slider`'s translation, below)
                    readonly property real shX0: rx0 - col.overPx
                    readonly property real shX1: rx1
                    // How far the column stands from its place at rest, in the canonical frame (towards the screen's edge).
                    readonly property real slideX: 0
                    readonly property bool openT: col.joinStart !== ""
                    readonly property bool openB: col.joinEnd !== ""
                    readonly property bool openO: col.joinOuter !== ""
                    // What may be drawn: never over the neighbours a joined column meets (their fill is translucent); a
                    // floating column slides out from behind the screen's edge.
                    readonly property real clipX1: col.floating ? boxW : rx1
                    readonly property real clipY0: openT ? y0 : 0
                    readonly property real clipY1: openB ? y1 : alongLen
                    // Canonical → window: where the canonical span [x0c, x1c] across the edge starts on the window's axis
                    // across it.
                    function realX(x0c, x1c) { return sb.mirror ? boxW - x1c : acrossLen - boxW + x0c }
                    readonly property rect restRect: wrect(rx0, rx1, y0, y1)
                    // K61: the column's material comes with it (output axes).
                    readonly property point shapeCarry: sb.horiz ? Qt.point(0, sb.dirSign * col.off) : Qt.point(sb.dirSign * col.off, 0)
                    // Where this window stands on its output (K183: the openings, the grip, the material's registration). A top
                    // or bottom sidebar says it (Light.originOf reads `sheetOrigin`): placed after the zones it counts.
                    readonly property point origin: sb.horiz ? Qt.point(offAlong, sb.side === "top" ? offAcross : col.sh - offAcross - height)
                        : Light.originOf(win)
                    readonly property var sheetOrigin: sb.horiz ? origin : null
                    // K83 (W59.9a): the shape forms' frame — ShapeLayer's on this window, y away from the screen's edge (the
                    // canonical x mirrored: boxW − x), x along it (the window's y). The column at rest, and its origin: the
                    // sidebar button's press when one opened it, else a third of the column at its middle, on its outer side.
                    readonly property bool formBlurOff: sbHost.sheetBlurOff || (sbRun.busy && sbRun.mode === "shape")
                    readonly property point formPress: {
                        var rev = IslandGeom.revision
                        var q = col.openedPress ? IslandGeom.pressOf(col.openedPress) : null
                        if (!q) return Qt.point(NaN, NaN)
                        if (sb.horiz) return Qt.point(q.x - offAlong, sb.side === "top" ? q.y : col.sh - q.y)
                        return Qt.point(q.y - offTop, sb.side === "left" ? q.x : col.sw - q.x)
                    }
                    Binding { target: sbRun; property: "fromCx"; value: (win.y0 + win.y1) / 2 }
                    Binding { target: sbRun; property: "fromW"; value: (win.y1 - win.y0) * 0.3 }
                    Binding { target: sbRun; property: "fromTop"; value: win.boxW - win.rx1 }
                    Binding { target: sbRun; property: "fromFoot"; value: win.boxW - win.rx1 }
                    Binding { target: sbRun; property: "toCx"; value: (win.y0 + win.y1) / 2 }
                    Binding { target: sbRun; property: "toW"; value: win.y1 - win.y0 }
                    Binding { target: sbRun; property: "toTop"; value: win.boxW - win.rx1 }
                    Binding { target: sbRun; property: "toFoot"; value: win.boxW - win.rx0 }
                    Binding { target: sbRun; property: "toR"; value: col.floating ? col.floatR : col.joinR }
                    Binding { target: sbRun; property: "edgeY"; value: win.boxW - win.rx1 }
                    Binding { target: sbRun; property: "pressX"; value: win.formPress.x }
                    Binding { target: sbRun; property: "pressY"; value: win.formPress.y }

                    function logGeom() {
                        if (!sb.geometryLog) return
                        var ox = sb.horiz ? origin.x : (sb.side === "left" ? 0 : col.sw - width)
                        var oy = sb.horiz ? origin.y : offTop
                        console.log("sidebar-geom " + col.out + " " + sb.side + " " + (col.floating ? "floating" : "panel")
                            + " win " + Math.round(width) + " " + Math.round(height) + " frame " + Math.round(ox + restRect.x)
                            + "," + Math.round(oy + restRect.y) + "," + Math.round(restRect.width) + "," + Math.round(restRect.height)
                            + " bar " + col.barEdge + " " + Theme.barH + " gap " + Theme.gap + " draw " + col.draw + " vis " + col.vis
                            + " joins " + (col.joinStart || "-") + "," + (col.joinEnd || "-") + " radius " + col.joinR
                            + " holder " + (col.holder ? col.reserve : 0) + " sections " + sb.sections.join(","))
                    }
                    onRestRectChanged: logGeom()
                    onWidthChanged: logGeom()
                    onHeightChanged: if (sb.horiz) logGeom()
                    onOriginChanged: if (sb.horiz) logGeom()
                    Component.onCompleted: {
                        // (K183: the side holders this window was placed after)
                        if (sb.horiz) col.madeSides = col.sidesKey
                        if (sb.traceLog) console.log("sb-trace " + Date.now() + " " + sb.side + " window made")
                        say(visible)
                    }
                    // (a kept window that goes was said down when it was unmapped)
                    Component.onDestruction: say(false)
                    // Under (or beside) a ruled bar, the span of the bar's edge the column and its fillets cover, for the bar to
                    // leave its rule out there (SidebarGeom) — on every frame the column shows, sliding or at rest, so the
                    // moving column reads as it does at rest (I278: the rule ran through it while it moved).
                    // (under a motion form the column stands at rest from the start: the rule is left out only once
                    // the form has brought the column there, `covers`)
                    readonly property bool opens: !col.gate && col.p > 0 && shapeRect.width > 0 && sbRun.covers
                    // Row 521: one opening per bar the column meets — the bar at its start (top), the one at its end
                    // (bottom) and a docked bar on its own side — each `[edge, from, to]` along that bar's edge.
                    readonly property string openingsKey: {
                        if (!opens || !shape.ruled) return ""
                        // (the window's place across the edge, and along it, on the output)
                        var ox = sb.horiz ? origin.y : (sb.side === "left" ? 0 : col.sw - width)
                        var oa = sb.horiz ? origin.x : offTop
                        var out = []
                        // (session 38, the user: "the contact angles also look really bad … weird bits sticking over"): each
                        // opening also says where its fillets' circles are — the centre along the edge and the radius, at
                        // its `from` end and at its `to` end (null: no fillet there) — so the neighbour turns the fillet's
                        // tail in its rule's row on the fillet's own circle, not on one centred at the cut)
                        function at(xc) { return ox + realX(xc, xc) }
                        function across(edge, reach, f) {
                            var a = ox + realX(rx0 - reach, rx1)
                            // (the inner side's fillet: the `from` end unless the frame is mirrored onto the window)
                            var c = f > 0.5 ? Math.round(at(rx0 - f)) : null
                            out.push([edge, Math.round(a), Math.round(a + col.colW + reach),
                                      sb.mirror ? null : c, sb.mirror ? c : null, sb.mirror ? 0 : f, sb.mirror ? f : 0])
                        }
                        // (A join with the frame's band opens the band's rule the same way: Frame.qml, FramePieces.)
                        // (the fillets at their rest size: a form grows the drawn ones over its last frames, and an
                        // opening that followed them had the bar redraw its rule on each of those frames, B90)
                        // (session 38: the cut starts where each fillet starts — its tail, the last pixels of its line that lie in
                        // the rule's own row where this window cannot draw, is drawn there by the neighbour on the fillet's own
                        // circle, from the `fillets` below; a rule that ran on under it, `ruleReach`, lay twice with it)
                        var nT = col.joinStart === "edge" ? 0 : col.aR, nB = col.joinEnd === "edge" ? 0 : col.aR
                        var nO = col.outerNeck ? col.aR : 0
                        if (col.joinStart === "bar:" + col.startEdge || col.joinStart === "frame") {
                            var fT = shape.restTi(nT)
                            across(col.startEdge, fT, fT)
                        }
                        if (col.joinEnd === "bar:" + col.endEdge || col.joinEnd === "frame") {
                            var fB = shape.restBi(nB)
                            across(col.endEdge, fB, fB)
                        }
                        if (col.sideBar || (win.openO && ShellLayout.bandOf(col.out, sb.side) > 0)) {
                            var fO0 = shape.restOt(nO), fO1 = shape.restOb(nO)
                            out.push([sb.side, Math.round(oa + y0 - fO0), Math.round(oa + y1 + fO1),
                                      fO0 > 0.5 ? Math.round(oa + y0 - fO0) : null, fO1 > 0.5 ? Math.round(oa + y1 + fO1) : null, fO0, fO1])
                        }
                        return JSON.stringify(out)
                    }
                    onOpeningsKeyChanged: {
                        SidebarGeom.clear(outName, sb.side)
                        var list = openingsKey !== "" ? JSON.parse(openingsKey) : []
                        for (var i = 0; i < list.length; i++)
                            SidebarGeom.set(outName, sb.side, list[i][0], list[i][1], list[i][2],
                                            { cFrom: list[i][3], cTo: list[i][4], rFrom: list[i][5], rTo: list[i][6] })
                        if (sb.geometryLog) console.log("sidebar-opening " + sb.side + " " + (list.length > 0
                            ? list.map(function (o) { return o[0] + ":" + o[1] + "," + o[2] }).join(" ") : "none"))
                    }
                    // The slide starts on the window's first presented frame (as the Stage's), so it is never skipped.
                    Connections {
                        target: shapeRect.Window.window
                        function onFrameSwapped() {
                            if (!col.gate) return
                            // (and on the first frame that has the column's content: it is made off the frame, below,
                            // so the slide has nothing left to build while it moves)
                            if (colLoader.status === Loader.Loading) return
                            col.gate = false
                            gateWait.stop()
                            if (col.wanted) col.toward(1)
                        }
                    }
                    // (a content that never comes must not hold the column back)
                    Timer {
                        id: gateWait
                        interval: 600
                        running: col.gate
                        onTriggered: { if (!col.gate) return; col.gate = false; if (col.wanted) col.toward(1) }
                    }

                    // The column's body in window coordinates: the input region, the blur, what counts as inside.
                    Item {
                        id: shapeRect
                        readonly property rect r: win.wrect(win.shX0, win.shX1, win.y0, Math.max(win.y0, win.y1))
                        x: r.x
                        y: r.y
                        width: r.width
                        height: r.height
                        HoverHandler { id: shapeHover; onHoveredChanged: col.pointerIn = hovered || gripHover.hovered }
                    }
                    // The column's input: all of it, but the 2 px on the screen's edge while it came out on hover (the
                    // shared strip keeps the pointer there: EdgeReveal, row 524).
                    Item {
                        id: inputRect
                        readonly property int cut: reveal.cutFor(col.inset)
                        x: shapeRect.x + (sb.side === "left" ? cut : 0)
                        y: shapeRect.y + (sb.side === "top" ? cut : 0)
                        width: Math.max(0, shapeRect.width - (sb.horiz ? 0 : cut))
                        height: Math.max(0, shapeRect.height - (sb.horiz ? cut : 0))
                    }
                    // While a toggle holds it open: the usable area takes clicks (the catcher; the bars keep theirs).
                    Item {
                        id: catchArea
                        x: win.catcher ? col.zoneOf("left") - (sb.horiz ? win.origin.x : 0) : 0
                        y: win.catcher ? col.zoneOf("top") - (sb.horiz ? win.origin.y : win.offTop) : 0
                        width: win.catcher ? Math.max(0, win.width - col.zoneOf("left") - col.zoneOf("right")) : 0
                        height: win.catcher ? Math.max(0, col.sh - col.zoneOf("top") - col.zoneOf("bottom")) : 0
                    }
                    MouseArea {
                        anchors.fill: parent
                        enabled: win.catcher && col.wanted
                        acceptedButtons: Qt.AllButtons
                        onPressed: ev => {
                            if (ev.x >= shapeRect.x - 4 && ev.x < shapeRect.x + shapeRect.width + 4 && ev.y >= shapeRect.y
                                && ev.y < shapeRect.y + shapeRect.height) {
                                ev.accepted = false
                                return
                            }
                            if (sb.geometryLog) console.log("sidebar-outside " + sb.side + " " + Math.round(ev.x) + "," + Math.round(ev.y))
                            Store.act("sidebar.close")
                        }
                    }

                    // K83 (row 656): the column's form host — a sheet form captures `sheetSrc` (the column's fill, its
                    // material and its content; the shadows stay out of it, × `sheetShadow`), hinged on the screen's edge.
                    FormHost {
                        id: sbHost
                        anchors.fill: parent
                        surface: "sidebar"
                        edge: sb.side
                        direction: sbRun.dir
                        drawsSolid: true
                        aligned: true
                        progress: sbRun.sheet ? sbRun.p : 1
                        visible: !sbRun.sheet || sbRun.p > 0 || sbRun.pending
                        run: sbRun
                        primeReady: colLoader.status !== Loader.Loading
                        source: bodySrc
                    // K83 (W59.9a): a shape form draws the column (and its shadows) through its mask while it moves.
                    ShapeLayer {
                        anchors.fill: parent
                        run: sbRun
                        edge: sb.side
                    // Everything the column draws, cut where it meets its neighbours.
                    Item {
                        id: clipper
                        readonly property rect r: win.wrect(0, win.clipX1, win.clipY0, Math.max(win.clipY0, win.clipY1))
                        x: r.x
                        y: r.y
                        width: r.width
                        height: r.height
                        clip: true

                        // The slide (session 27, measured on a real session): everything the column draws rides in one item,
                        // moved as a whole. The column's geometry — its shape, content, regions for input and blur, what its
                        // neighbours are told — is its place at rest for as long as the window is there; only this
                        // translation follows the spring. Before, every tick of the slide went through all of that (about
                        // 45 ms a tick: the value changed 8 times in an opening on 144 Hz).
                        LayerBox {
                            id: slider
                            width: clipper.width
                            height: clipper.height
                            transform: Translate { x: sb.horiz ? 0 : sb.dirSign * col.off; y: sb.horiz ? sb.dirSign * col.off : 0 }
                            opacity: col.fade
                            layered: col.fade > 0 && col.fade < 1

                            // The column's shadows, in the window's frame (outside what a sheet form captures), at the body's
                            // rest rect: they fall the way the light says on every side (K67, row 421). K183: cut where the
                            // canonical start, end and outer side lie on screen.
                            Item {
                                x: -clipper.x
                                y: -clipper.y
                                width: win.width
                                height: win.height
                                opacity: sbHost.sheetShadow
                                SoftShadow {
                                    visible: col.floating && shape.shown && !win.flyouts
                                    x: shapeRect.x
                                    y: shapeRect.y
                                    width: shapeRect.width
                                    height: shapeRect.height
                                    radius: col.floatR
                                }
                                // W57 (K78): the column's elevation, cut where it joins the band, a bar or the screen's edge.
                                Elevation {
                                    visible: shape.shown && !win.flyouts
                                    x: shapeRect.x
                                    y: shapeRect.y
                                    width: shapeRect.width
                                    height: shapeRect.height
                                    radius: col.floating ? col.floatR : col.joinR
                                    level: 2
                                    sheet: true
                                    cutTop: sb.horiz ? sb.side === "top" && win.openO : win.openT
                                    cutBottom: sb.horiz ? sb.side === "bottom" && win.openO : win.openB
                                    cutLeft: sb.horiz ? win.openT : sb.side === "left" && win.openO
                                    cutRight: sb.horiz ? win.openB : sb.side === "right" && win.openO
                                }
                            }
                            // W59.9a: the column as drawn, window-aligned (a sheet form's layers then keep its material
                            // registered with the output): SheetRest takes it into one layer while a sheet form runs, and
                            // the form captures its body's box (`bodySrc`).
                            Item {
                                id: sheetSrc
                                x: -clipper.x
                                y: -clipper.y
                                width: win.width
                                height: win.height
                            // The shape and its relief mask, in the canonical frame.
                            Item {
                                id: box
                                x: 0
                                y: 0
                                width: win.boxW
                                height: win.alongLen
                                transform: [Translate { x: win.slideX }, Matrix4x4 { matrix: win.canon }]
                                ColumnShape {
                                    id: shape
                                    // (drawn as nothing under flyouts: `shown` keeps its geometry for the content and the input)
                                    opacity: win.flyouts ? 0 : 1
                                    anchors.fill: parent
                                    // (the shape stands in its place at rest and is moved as a whole — `slideX` on its box, its
                                    // wash and its relief — while the column slides: a path that changed every frame was
                                    // tessellated again every frame, 13 ms of each frame on a real session; only the
                                    // overshoot past rest still widens it)
                                    x0: win.rx0 - col.overPx
                                    x1: win.rx1
                                    y0: win.y0
                                    y1: win.y1
                                    openT: win.openT
                                    openB: win.openB
                                    openO: win.openO
                                    // A join with the screen's edge is flush, without a fillet; a bar or the band: the
                                    // layout's radius (0 = connected, a straight join).
                                    neckT: col.joinStart === "edge" ? 0 : col.aR * sbHost.sheetFillets
                                    neckB: col.joinEnd === "edge" ? 0 : col.aR * sbHost.sheetFillets
                                    neckO: col.outerNeck ? col.aR * sbHost.sheetFillets : 0
                                    squareOuter: !col.floating
                                    // K74: a joined column's free corners are corners of the window cut into the sheet: the
                                    // layout's one radius, as its fillets (0 = connected, straight)
                                    radius: col.floating ? col.floatR : col.joinR
                                    flipX: sb.side === "left"
                                    // K183: the canonical frame turned to the top or the bottom edge (the hard shadow still
                                    // falls the screen's way)
                                    turn: sb.side === "top" ? 1 : sb.side === "bottom" ? 2 : 0
                                    // Where the neighbour rules its edge (line chrome; floating keycap groups draw no strip).
                                    ruled: !col.floating && Theme.frameOutline
                                    chrome: col.floating
                                    // Joined, the column takes its neighbour's colour (one sheet); a free column the panel's.
                                    fill: sbHost.solid(col.floating ? Theme.panel : Theme.surfaceAlpha)
                                }
                                // The shape's fill as a mask for its relief (I168): drawn only into `shapeMask`'s texture, which
                                // is redrawn when the path changes (while the column moves) and never at rest.
                                Shape {
                                    id: maskShape
                                    visible: reliefBox.masked
                                    anchors.fill: parent
                                    preferredRendererType: Shape.CurveRenderer
                                    ShapePath {
                                        strokeWidth: -1
                                        strokeColor: "transparent"
                                        fillColor: "white"
                                        PathSvg { path: reliefBox.masked ? shape.fillPath : "" }
                                    }
                                }
                            }
                            // I460 prototype: the wash over the column's fill, clipped to its shape, under the content.
                            Item {
                                z: 0
                                visible: Theme.washOn && shape.shown
                                x: box.x
                                y: box.y
                                width: win.boxW
                                height: win.alongLen
                                transform: [Translate { x: win.slideX }, Matrix4x4 { matrix: win.canon }]
                                Loader {
                                    anchors.fill: parent
                                    active: parent.visible
                                    sourceComponent: Wash { anchors.fill: parent; mask: shapeMask; fill: Qt.alpha(shape.fill, 1); strength: shape.fill.a }
                                }
                            }
                            // K59, K61: the column's material, clipped to the shape's fill (fillets included), under the
                            // content (over it with `texture.text`); carried with the column.
                            Item {
                                id: reliefBox
                                readonly property bool on: Theme.texShell && shape.shown
                                // The shape's mask is made for the relief or the wash (I460).
                                readonly property bool masked: (Theme.texShell || Theme.washOn) && shape.shown
                                readonly property point carry: win.shapeCarry
                                z: Theme.texText ? 2 : 0
                                visible: on
                                x: box.x
                                y: box.y
                                width: win.boxW
                                height: win.alongLen
                                transform: [Translate { x: win.slideX }, Matrix4x4 { matrix: win.canon }]
                                Loader {
                                    anchors.fill: parent
                                    active: reliefBox.on
                                    sourceComponent: Relief {
                                        anchors.fill: parent
                                        mask: shapeMask
                                        // (not `win.…` here: Relief has a `win` of its own)
                                        carry: reliefBox.carry
                                    }
                                }
                            }

                            // The content rides with the column. The column's one keyboard focus holder: Esc backs out of a
                            // page first, then closes (a toggled column) or lets go (a hover one).
                            FocusScope {
                                id: content
                                // I503: all text written in on opening, under `theme.typography.fx.scope = all` (components/TextSpawnAll.qml).
                                TextSpawnAll { root: content; shown: col.wanted }
                                z: 1
                                x: shapeRect.x + Theme.pad
                                y: shapeRect.y + Theme.pad
                                width: shapeRect.width - 2 * Theme.pad
                                height: shapeRect.height - 2 * Theme.pad
                                focus: true
                                onActiveFocusChanged: col.focusHeld = activeFocus
                                Keys.onPressed: event => {
                                    var ctrl = (event.modifiers & Qt.ControlModifier) !== 0
                                    if (ctrl && !sb.horiz && (event.key === Qt.Key_Left || event.key === Qt.Key_Right)) {
                                        // The inner edge moves: left widens a right column, right widens a left one.
                                        var widen = (event.key === Qt.Key_Left) === (sb.side === "right")
                                        col.nudge(widen ? 1 : -1)
                                        event.accepted = true
                                        return
                                    }
                                    // K183: up deepens a bottom sidebar, down a top one.
                                    if (ctrl && sb.horiz && (event.key === Qt.Key_Up || event.key === Qt.Key_Down)) {
                                        col.nudge((event.key === Qt.Key_Up) === (sb.side === "bottom") ? 1 : -1)
                                        event.accepted = true
                                        return
                                    }
                                    if (event.key !== Qt.Key_Escape) return
                                    if (!(colLoader.item && colLoader.item.back && colLoader.item.back())) {
                                        if (col.toggledHere) Store.act("sidebar.close")
                                        else if (reveal.revealed) reveal.revealed = false
                                    }
                                    event.accepted = true
                                }
                                // A toggled column takes the keyboard; one that came out on hover or is pinned waits for a
                                // click (a pointer resting on the edge must not take the app's focus). K171: the keys go to
                                // the first section that names a `focusTarget` (the notes' editor, the AI's prompt …), else
                                // to the column; each time it is toggled out, not only the first (the column is kept made).
                                function targetIn(it, depth) {
                                    if (!it || depth > 14 || it.visible === false) return null
                                    // (only a section that says so: other items use the name for their own rows)
                                    if (it.takesKeys === true) return it.focusTarget
                                    var kids = it.children || []
                                    for (var i = 0; i < kids.length; i++) {
                                        var t = targetIn(kids[i], depth + 1)
                                        if (t) return t
                                    }
                                    return null
                                }
                                property int keyTries: 0
                                function takeKeys() {
                                    if (!col.toggledHere) return
                                    var t = targetIn(colLoader.item, 0)
                                    if (t) { t.forceActiveFocus(); return }
                                    content.forceActiveFocus()
                                    // A section made asynchronously may name its field a moment later.
                                    if (keyTries < 4) { keyTries++; keyRetry.restart() }
                                }
                                Timer { id: keyRetry; interval: 120; onTriggered: content.takeKeys() }
                                Connections {
                                    target: col
                                    function onToggledHereChanged() { if (col.toggledHere) { content.keyTries = 0; Qt.callLater(content.takeKeys) } }
                                }
                                Component.onCompleted: if (col.toggledHere) Qt.callLater(takeKeys)
                                Accessible.role: Accessible.Pane
                                Accessible.name: I18n.tr("sidebar.a11y." + sb.side)

                                // The pin (K84): in the header's row when the header tops a one-column sidebar, in the tab row
                                // with pages (session 30, I500), else in a row of its own at the top, in the outer corner.
                                readonly property bool pinInHeader: sb.mode === "pages"
                                    || sb.sections.length > 0 && sb.sections[0] === "header"
                                SidebarPin {
                                    id: pinBtn
                                    visible: !content.pinInHeader
                                    sidebarSide: sb.side
                                    // B47: this column's output (the pin reads and writes its slot).
                                    outName: col.out
                                    anchors.top: parent.top
                                    x: sb.side !== "left" ? parent.width - width : 0
                                }
                                Loader {
                                    id: colLoader
                                    anchors { fill: parent; topMargin: content.pinInHeader ? 0 : pinBtn.height + Theme.xs }
                                    focus: true
                                    // Made between frames, before the column moves (session 27, measured on a real session:
                                    // made in one go it held the first frame of the slide for 70 to 85 ms).
                                    // Only where the slide opens the column: its gate waits for the content. A motion form
                                    // takes a picture of the column as it starts, so there the content must be in it (made off the
                                    // frame it came in late, after the form: the user, "spawns way later").
                                    asynchronous: !sbRun.formed
                                    sourceComponent: sb.mode === "pages" ? pagesC : stackC
                                }
                            }
                            }
                            // W59.9a: while a sheet form warps the column, the rest of it (the join's fillets, sized by the
                            // landing, and anything beside the body) × the landing, and the body's box the form captures —
                            // hinged on the screen's edge, square where it meets its neighbours, so p = 1 is the rest frame.
                            SheetRest {
                                id: sbRest
                                x: -clipper.x
                                y: -clipper.y
                                width: win.width
                                height: win.height
                                on: sbHost.sheetSolid
                                draw: sheetSrc
                                body: Qt.rect(Math.round(shapeRect.x), Math.round(shapeRect.y), Math.round(shapeRect.width),
                                    Math.round(shapeRect.height))
                                hingeY: -1e6
                                k: sbHost.sheetFillets
                                kEdge: sbHost.sheetShadow
                            }
                            Item {
                                id: bodySrc
                                x: sbRest.body.x - clipper.x
                                y: sbRest.body.y - clipper.y
                                width: sbRest.body.width
                                height: sbRest.body.height
                                clip: true
                                SheetRest.Body { rest: sbRest }
                            }
                        }
                    }
                    }
                    }
                    // Parked outside the window, as TileSheet's copies: a texture provider needs its paint node.
                    StillCopy {
                        id: shapeMask
                        x: -100000
                        width: win.boxW
                        height: win.alongLen
                        sourceItem: reliefBox.masked ? maskShape : null
                        hideSource: true
                    }
                    Connections {
                        target: reliefBox.masked ? shape : null
                        function onFillPathChanged() { shapeMask.scheduleUpdate() }
                    }

                    // The resize grip (point 12): 8 px along the inner edge, half over the column.
                    Item {
                        id: grip
                        readonly property bool inert: sb.widthForcedBy !== ""
                        x: sb.horiz ? shapeRect.x : (sb.side === "right" ? shapeRect.x : shapeRect.x + shapeRect.width) - 4
                        y: sb.horiz ? (sb.side === "bottom" ? shapeRect.y : shapeRect.y + shapeRect.height) - 4 : shapeRect.y
                        width: sb.horiz ? shapeRect.width : 8
                        height: sb.horiz ? 8 : shapeRect.height
                        visible: col.wanted
                        Accessible.role: Accessible.Grip
                        Accessible.name: I18n.tr("sidebar.a11y.grip")
                        Accessible.description: inert ? I18n.tr("sidebar.resize.forced").replace("{by}", sb.widthForcedBy)
                            : I18n.tr("sidebar.resize.hint").replace("{w}", col.colW)
                        // The edge lights while the pointer is on it or it is dragged (where the grip is, not colour alone:
                        // the cursor says it too).
                        Rectangle {
                            visible: !grip.inert && (gripHover.hovered || drag.pressed)
                            x: sb.horiz ? 0 : 3
                            y: sb.horiz ? 3 : 0
                            width: sb.horiz ? parent.width : 2
                            height: sb.horiz ? 2 : parent.height
                            radius: 1
                            color: Theme.accent
                            opacity: drag.pressed ? 0.9 : 0.55
                        }
                        HoverHandler { id: gripHover; onHoveredChanged: col.pointerIn = hovered || shapeHover.hovered }
                        MouseArea {
                            id: drag
                            anchors.fill: parent
                            enabled: !grip.inert
                            cursorShape: sb.horiz ? Qt.SplitVCursor : Qt.SplitHCursor
                            preventStealing: true
                            property real startX: 0
                            property int startW: 0
                            // Where the pointer is across the edge, on the output (K183: a top or bottom sidebar's window
                            // grows as the drag starts; the output does not move).
                            function at(ev) {
                                var p = mapToItem(null, ev.x, ev.y)
                                return sb.horiz ? win.origin.y + p.y : p.x
                            }
                            onPressed: ev => {
                                startX = at(ev)
                                startW = col.colW
                                col.resizing = true
                                col.liveW = startW
                            }
                            onPositionChanged: ev => {
                                if (!pressed) return
                                var dx = at(ev) - startX
                                if (Math.abs(dx) >= 2) moved = true
                                if (moved) col.liveW = col.clampW(startW + (sb.side === "right" || sb.side === "bottom" ? -dx : dx))
                            }
                            // A press that did not move (one half of a double click) writes nothing.
                            property bool moved: false
                            onReleased: {
                                col.resizing = false
                                if (sb.geometryLog) console.log("sidebar-grip release moved=" + moved + " w=" + col.liveW)
                                if (moved && !resetting) col.writeWidth(col.liveW)
                                else if (!resetting) col.liveW = -1
                                moved = false
                                resetting = false
                            }
                            onCanceled: { col.resizing = false; col.liveW = -1; moved = false; resetting = false }
                            property bool resetting: false
                            onDoubleClicked: { resetting = true; col.resizing = false; col.resetWidth() }
                        }
                    }
                }
            }
        }
    }
}
