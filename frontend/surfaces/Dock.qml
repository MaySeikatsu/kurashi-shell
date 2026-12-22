import QtQuick
import QtQuick.Shapes
import Quickshell
import Quickshell.Wayland
import "../core"
import "../components"
import "../components/sidebar"
import "../components/island"
import "../components/decor"
import "../components/motion"
import "../components/bar/appicon.js" as AppIcons

// The app dock (K51, docs/ux/dock.md) of one output: pinned apps (`dock.pinned`, desktop ids) then the running ones
// grouped by app id, at `dock.edge`, while `dock.enabled` is on for this output. A pure view: the windows come from
// `svc.workspaces.windows`, every press is an action (`window.focus`, `window.close`, `launcher.launch`) or one config
// write (`dock.pinned`). Copied where others solved it: the click rule (none → launch, focused → next, else focus) and
// the four-dot cap from DMS `Modules/Dock/DockAppButton.qml`; the hover truth (one "pointer inside" from every part,
// timers that re-check when they fire) from Noctalia `Modules/Dock/Dock.qml`; "shown while the desk is empty" from ii
// `modules/ii/dock/Dock.qml`; the 4 px edge window with a 2 px zone from our web dock (K40).
// Ma: no surface while off; hidden = the edge window only (the dock window unmapped); nothing animates idle — the
// slide and the hover magnify run only on a change, timers only while the pointer is on the dock or its edge.
// W36 (I137): an urgent window's app hops once, then keeps a mark; pinned tiles reorder by drag (one `dock.pinned`
// write on the drop); the reveal waits 500 ms on an edge another output touches (the pointer crosses it on its way).
Scope {
    id: dk
    required property var modelData

    BarConfig { id: cfg; screen: dk.modelData }
    readonly property bool wanted: cfg.valueOf("dock.enabled", false) === true

    LazyLoader {
        active: dk.wanted
        Scope {
            id: dock
            readonly property var scr: dk.modelData
            readonly property string outName: scr ? scr.name : ""
            // K71 (W44): where the dock stands and how it meets its edge, from `runtime.layout` (`dock`: edge, draw, visibility,
            // inset, joins, radius; `edges.<edge>.holder` / `.reserve`), never re-derived here (rule 1).
            Watch { doc: "runtime.layout" }
            readonly property var lay: ShellLayout.of(outName)
            readonly property var ld: lay.dock || ({})
            readonly property string edge: {
                var e = typeof ld.edge === "string" ? ld.edge : cfg.valueOf("dock.edge", "bottom")
                return e === "left" || e === "right" || e === "top" ? e : "bottom"
            }
            // I282: the top edge too — under the top bar, growing out of it (the bottom's mirror).
            readonly property bool atTop: edge === "top"
            readonly property bool horiz: edge === "bottom" || edge === "top"
            // A bar on the dock's edge that slides (hover, empty desktop) publishes how far its edge is from its rest
            // (IslandGeom.lifts, K74): a dock that grows out of it rides that edge, so the two never part (I282).
            readonly property real lift: ld.joins === "bar:" + edge ? Math.max(0, Math.min(edgeGap, IslandGeom.liftOf(outName, edge))) : 0
            readonly property string vis: typeof ld.visibility === "string" ? ld.visibility
                : String(cfg.valueOf("dock.visibility", "empty_desktop"))
            readonly property string draw: typeof ld.draw === "string" ? ld.draw : "floating"
            // Dynamic and connected stand on the band, the bar or the screen edge, joined to it (ColumnShape); floating
            // keeps the block a gap away.
            readonly property bool joined: draw !== "floating"
            readonly property int inset: typeof ld.inset === "number" ? ld.inset : Theme.gap
            readonly property int joinR: joined ? Math.max(0, typeof ld.radius === "number" ? ld.radius : ShellLayout.joinRadius) : 0
            // Dynamic ↔ connected morphs the fillets (the radius grows or goes over `motion.std`), never a jump.
            property real aR: joinR
            Behavior on aR { enabled: Theme.springOn && dock.shownAmt > 0; NumberAnimation { duration: Theme.stdMs; easing.type: Easing.OutCubic } }
            readonly property var edgeDoc: (lay.edges || {})[edge] || ({})
            readonly property bool holder: edgeDoc.holder === "dock"
            readonly property int reserve: holder && typeof edgeDoc.reserve === "number" ? edgeDoc.reserve : 0
            // `hidden`: out while `layout.toggle {target: "dock"}` lists it in runtime.ui.shown (on this output, or on the
            // daemon's "*" when it knows no focused output).
            readonly property var shownList: (Store.docs["runtime.ui"] || {}).shown || []
            readonly property bool toggled: vis === "hidden"
                && (shownList.indexOf("dock@" + outName) >= 0 || shownList.indexOf("dock@*") >= 0)
            // Anything but always shown hides (and reveals on hover, `empty_desktop` on an empty desk too).
            readonly property bool autohide: vis !== "always"
            readonly property bool showRunning: cfg.valueOf("dock.show_running", true) === true
            readonly property var pinnedEntry: cfg.entry("dock.pinned")
            readonly property var pinned: {
                var p = cfg.valueOf("dock.pinned", [])
                return Array.isArray(p) ? p.filter(function (s) { return typeof s === "string" && s !== "" }) : []
            }
            // A forced list cannot be changed here: the menu says by whom (Shōjiki).
            readonly property string pinForcedBy: pinnedEntry && pinnedEntry.forced_by ? String(pinnedEntry.forced_by) : ""
            readonly property int wantIcon: {
                var s = cfg.valueOf("dock.icon_size", 44)
                return typeof s === "number" ? Math.max(24, Math.min(96, Math.round(s))) : 44
            }

            Watch { doc: "svc.workspaces" }
            readonly property var ws: Store.docs["svc.workspaces"] || ({})
            readonly property var windows: Array.isArray(ws.windows) ? ws.windows : []
            // The desk is empty (ii): this output's active workspace holds no window — nothing to cover.
            readonly property bool emptyDesk: {
                var t = ws.tasks
                if (!t) return false
                var l = t[outName] || t["*"]
                return Array.isArray(l) && l.length === 0
            }

            // ---- the apps ----
            // DesktopEntries fills in asynchronously; its change re-runs the grouping.
            property int entriesRev: 0
            Connections {
                target: DesktopEntries
                function onApplicationsChanged() { dock.entriesRev++ }
            }
            function norm(s) { return String(s || "").toLowerCase().replace(/\.desktop$/, "") }
            // key → {key, id, entry, name, pinned, windows}; `keys` is the order, with "|" between pinned and running.
            readonly property var groups: {
                var rev = entriesRev
                var out = {}, order = [], running = []
                for (var i = 0; i < pinned.length; i++) {
                    var id = pinned[i], k = norm(id)
                    if (out[k]) continue
                    var e = DesktopEntries.byId(id) || DesktopEntries.heuristicLookup(id)
                    out[k] = { key: k, id: e ? e.id : id, entry: e, name: e ? e.name : id, appId: id, pinned: true, windows: [] }
                    // Windows find the pin by their entry's id too (a pin found heuristically has another id).
                    if (e && !out[norm(e.id)]) out[norm(e.id)] = out[k]
                    order.push(k)
                }
                for (var j = 0; j < windows.length; j++) {
                    var w = windows[j]
                    var appId = String(w.app_id || "")
                    var en = appId !== "" ? AppIcons.entryFor(DesktopEntries, appId) : null
                    var key = en ? norm(en.id) : (appId !== "" ? norm(appId) : "?" + w.id)
                    var g = out[key] || out[norm(appId)]
                    if (!g) {
                        if (!showRunning) continue
                        g = { key: key, id: en ? en.id : appId, entry: en, name: en ? en.name : (appId || "?"),
                              appId: appId, pinned: false, windows: [] }
                        out[key] = g
                        running.push(key)
                    }
                    g.windows.push(w)
                }
                var keys = order.slice()
                if (order.length > 0 && running.length > 0) keys.push("|")
                keys = keys.concat(running)
                if (keys.length === 0) keys.push("+")      // the empty state: one tile that opens the launcher
                return { map: out, keys: keys }
            }
            // The model changes only when the order does: a focus change must not remake the tiles.
            property var keys: []
            readonly property string keysJson: JSON.stringify(groups.keys)
            onKeysJsonChanged: keys = JSON.parse(keysJson)
            Component.onCompleted: { keys = JSON.parse(keysJson); if (wantShown) everShown = true }

            // The last window seen focused per app: a click brings that one back (GNOME, macOS).
            property var lastFocus: ({})
            onWindowsChanged: {
                for (var i = 0; i < windows.length; i++) if (windows[i].focused) {
                    var en = AppIcons.entryFor(DesktopEntries, String(windows[i].app_id || ""))
                    lastFocus[en ? norm(en.id) : norm(windows[i].app_id)] = windows[i].id
                }
            }

            // ---- actions ----
            function launch(g) {
                if (!g || !g.entry) { flash(g ? g.key : "", I18n.tr("dock.error.no_entry")); return }
                var key = g.key
                Store.act("launcher.launch", { id: g.entry.id }, function (done, err) {
                    if (err) dock.flash(key, I18n.tr("dock.error.launch"))
                })
            }
            // I407: the launcher tile says where the launcher was opened from (the place on the output).
            function noteOpener(it) {
                var win = it.Window.window ? it.QsWindow.window : null
                var o = win ? Light.originOf(win) : Qt.point(0, 0)
                var p = it.mapToItem(null, 0, 0)
                IslandGeom.noteOpener(dk.modelData.name, { x: o.x + p.x, y: o.y + p.y, w: it.width, h: it.height, edge: dock.edge })
            }
            function activate(g) {
                if (!g) return
                if (menuOpen) { menuKey = ""; return }
                if (g.key === "+") { Store.act("launcher.toggle", {}); return }
                var list = g.windows
                if (list.length === 0) { launch(g); return }
                var fi = -1
                for (var i = 0; i < list.length; i++) if (list[i].focused) fi = i
                var target = null
                if (fi >= 0) target = list[(fi + 1) % list.length]
                else {
                    var last = lastFocus[g.key]
                    for (var j = 0; j < list.length; j++) if (list[j].id === last) target = list[j]
                    if (!target) target = list[0]
                }
                Store.act("window.focus", { id: target.id })
            }
            function setPinned(g, pin) {
                var list = pinned.filter(function (p) { return norm(p) !== g.key })
                if (pin) list.push(g.id)
                menuError = ""
                Store.apply([{ set: "dock.pinned", value: list }], function (errors) {
                    if (errors) dock.menuError = I18n.tr("dock.error.write")
                    else dock.menuKey = ""
                })
            }
            // A pinned tile dropped at another pinned place (W36, I137): the list in its new order, one write. The tiles
            // move when the config answers (a refused write changes nothing, Shōjiki).
            function movePin(key, to) {
                var list = pinned.slice()
                var from = -1
                for (var i = 0; i < list.length; i++) if (norm(list[i]) === key) { from = i; break }
                var targetKey = keys[to]
                var at = -1
                for (var j = 0; j < list.length; j++) if (norm(list[j]) === targetKey) { at = j; break }
                if (from < 0 || at < 0 || from === at) return
                var item = list.splice(from, 1)[0]
                list.splice(at, 0, item)
                Store.apply([{ set: "dock.pinned", value: list }], function (errors) {
                    if (errors) dock.flash(key, I18n.tr("dock.error.write"))
                })
                if (geomLog) console.log("dock-reorder " + JSON.stringify(list))
            }
            readonly property bool geomLog: Quickshell.env("KURASHI_DOCK_GEOMETRY") === "1"
            // The pinned tiles are the first keys (up to the rule): a drag stays among them.
            readonly property int pinnedN: {
                var n = 0
                for (var i = 0; i < keys.length; i++) { if (keys[i] === "|" || keys[i] === "+") break; var g = groups.map[keys[i]]; if (!g || !g.pinned) break; n++ }
                return n
            }
            property string dragKey: ""
            property int dragTo: -1
            function closeAll(g) {
                for (var i = 0; i < g.windows.length; i++) Store.act("window.close", { id: g.windows[i].id })
                menuKey = ""
            }

            // A short note on a tile (a failed launch): shown in its tooltip for a while.
            property string noteKey: ""
            property string noteText: ""
            function flash(key, text) { noteKey = key; noteText = text; noteTimer.restart() }
            Timer { id: noteTimer; interval: 2500; onTriggered: { dock.noteKey = ""; dock.noteText = "" } }

            // ---- sizes ----
            readonly property int alongMax: scr ? (horiz ? scr.width : scr.height) - 4 * Theme.gap : 800
            readonly property int bodyPad: Theme.gap
            readonly property int spacing: Theme.xs + 2
            readonly property int sepW: Theme.xs * 2 + 2
            readonly property int dotRoom: 6
            readonly property int tileCount: keys.filter(function (k) { return k !== "|" }).length
            readonly property bool hasSep: keys.indexOf("|") >= 0
            // Tiles shrink to fit the output (min 24 px); past that the list scrolls.
            readonly property int icon: {
                var room = alongMax - 2 * bodyPad - (hasSep ? sepW + spacing : 0)
                var fit = Math.floor(room / Math.max(1, tileCount) - spacing - (horiz ? 0 : Theme.shadowDy))
                return Math.max(24, Math.min(wantIcon, fit))
            }
            // A tile's hard shadow (keycap) falls down: across a bottom dock, along a side one.
            readonly property int tileAlong: horiz ? icon : icon + Theme.shadowDy
            readonly property int cellAcross: horiz ? icon + Theme.shadowDy + dotRoom : icon + dotRoom + 2
            readonly property int listAlong: tileCount * (tileAlong + spacing) - spacing + (hasSep ? sepW + spacing : 0)
            readonly property int bodyAlong: Math.min(alongMax, listAlong + 2 * bodyPad)
            // The body Block: its hard shadow (keycap) adds to its height only.
            readonly property int bodyW: horiz ? bodyAlong : cellAcross + 2 * bodyPad
            readonly property int bodyH: (horiz ? cellAcross + 2 * bodyPad : bodyAlong) + Theme.shadowDy
            readonly property int bodyAcross: horiz ? bodyH : bodyW
            // Room for the soft shadow round the body (and, joined, for the fillets beside it), and the layout's inset from
            // the screen edge (the band, a bar, a gap: K71).
            readonly property int room: Math.max(joinR + 2, Theme.softR > 0 ? Math.ceil(Theme.softR + Math.abs(Theme.softDy)) : 3,
                // W57: room for a floating dock's elevation (its reach at level 2), outside its input region.
                Theme.sheetMode !== "off" ? Math.ceil(30 * Math.max(0.5, Theme.elevationStrength)) : 0)
            readonly property int edgeGap: inset
            readonly property int winW: horiz ? bodyAlong + 2 * room : bodyAcross + room + edgeGap
            readonly property int winH: horiz ? bodyAcross + room + edgeGap : bodyH + 2 * room

            // ---- hover, reveal, hide ----
            // The shared edge strip (K71, EdgeReveal: the dwell, twice as long on an edge another output touches — I137) in
            // `hover`, and in `empty_desktop` while the desk has windows; `hidden` comes out only by `layout.toggle`. It
            // stays out while the pointer is on the dock, its menu is open, or the pointer rests on the edge (the strip's span).
            property bool bodyIn: false
            readonly property bool menuOpen: menuKey !== ""
            readonly property bool hoverOn: vis === "hover" || (vis === "empty_desktop" && !emptyDesk)
            // The dock's span along its edge; the whole edge, unless a sidebar reveals on the same edge (it takes the rest).
            readonly property real edgeLen: scr ? (horiz ? scr.width : scr.height) : 0
            readonly property bool sharesEdge: !horiz && ((lay.sidebars || {})[edge] || {}).visibility === "hover"
            readonly property real spanFrom: sharesEdge ? (edgeLen - bodyAlong) / 2 : 0
            readonly property real spanTo: sharesEdge ? (edgeLen + bodyAlong) / 2 : -1
            EdgeReveal {
                id: reveal
                screen: dock.scr
                edge: dock.edge
                key: "dock"
                enabled: dock.hoverOn && dock.outName !== ""
                from: dock.spanFrom
                to: dock.spanTo
                holdIn: dock.bodyIn || dock.menuOpen
            }
            readonly property bool revealed: reveal.revealed
            readonly property int revealMs: reveal.delayMs
            readonly property bool holdOpen: vis === "always" || (vis === "empty_desktop" && emptyDesk) || toggled || menuOpen
            readonly property bool wantShown: holdOpen || revealed

            // 0 = hidden (the window unmapped), 1 = shown; it moves only on a change: on Caelestia's curves while the motion
            // is timed (K74: it grows out of its edge and overshoots a little; Glide), else on the enter curve.
            // K83 (W59.9a, W64): while a shape form (expand, iris, stamp, outline) or a sheet form (genie, fold, roll,
            // pixelate …) opens or closes the dock it stands at rest and the form draws it (`dRun`: the window's ShapeLayer,
            // or its FormHost `dkHost`); the slide runs underneath, unseen, so a form that ends hands back to where the slide is.
            readonly property bool formDraws: dRun.formed && (dRun.busy || dRun.want)
            readonly property real slideAmt: Theme.timed ? glide.value : easedAmt
            // I390: under `fade` (reduced motion, K83 D1) the dock stands at rest and only its opacity moves, over a fixed short
            // time: the profile's curves are cut there, and a zero-length fade is a cut (I99).
            readonly property bool fades: Theme.motionForm("dock", wantShown ? "open" : "close") === "fade"
            property real fadeAmt: wantShown ? 1 : 0
            Behavior on fadeAmt {
                enabled: dock.fades
                NumberAnimation { duration: 120 }
            }
            readonly property real shownAmt: formDraws ? 1 : (fades ? fadeAmt : slideAmt)
            // The motion starts on the window's first presented frame after it is mapped (as the sidebar's and the Stage's):
            // started with the map, its first frames ran before the compositor showed the window, and the dock came up
            // nearly out already — a jump (I278).
            property bool presented: false
            readonly property bool growing: wantShown && presented
            readonly property Glide glide: Glide { to: dock.growing ? 1 : 0 }
            // The dock's form (K83, `dock`): the shape forms through the window's ShapeLayer, the sheet forms through its
            // FormHost (W64), hinged on the dock's screen edge. In the window's frame (ShapeLayer: along the edge, away from
            // it): the body stands `edgeGap` off its edge and `room` in along it on every side; the origin is a third of the
            // body at its middle, on the edge's line.
            readonly property real formAlong: horiz ? bodyW : bodyH
            readonly property SurfaceForm dRun: SurfaceForm {
                surface: "dock"
                shapes: ["expand", "iris", "stamp", "outline"]
                want: dock.growing
                // (B90: a sheet form and its picture are made before the travel starts, `dkHost.run`)
                warm: true
                // (a slide still in flight keeps its way: a reversal continues it, as the sidebar's; a scrub's held slide
                // is not in flight)
                hold: !formed && (Theme.timed ? dock.glide.running : true) && dock.slideAmt > 0.001 && dock.slideAmt < 0.999
                fromCx: dock.room + dock.formAlong / 2
                fromW: dock.formAlong * 0.3
                fromTop: 0
                fromFoot: dock.edgeGap
                fromR: Theme.rSm
                toCx: dock.room + dock.formAlong / 2
                toW: dock.formAlong
                toTop: dock.edgeGap
                toFoot: dock.edgeGap + dock.bodyAcross
                toR: Theme.rLg
                edgeY: dock.edgeGap
            }
            property real easedAmt: growing ? 1 : 0
            Behavior on easedAmt {
                enabled: Theme.springOn && !Theme.timed
                NumberAnimation { duration: Theme.stdMs; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.enterCurve }
            }

            // ---- menu and tooltip state ----
            property string menuKey: ""
            property string menuError: ""
            property var menuTile: null
            property string tipKey: ""
            property var tipTile: null
            function openMenu(key, tile) {
                tipKey = ""; menuError = ""; menuCurrent = 0; menuTile = tile
                var p = tile.mapToItem(null, 0, 0)
                menuAt = Qt.rect(winOrigin().x + p.x, winOrigin().y + p.y, tile.width, tile.height)
                menuKey = key
            }
            // The tile's box on the output, for the menu: the dock window's place is the compositor's (centred on its
            // edge, in the area the bar leaves), so it is worked out the same way here.
            property rect menuAt: Qt.rect(0, 0, 0, 0)
            // K71: the window ignores zones (it stands at `inset` from the screen edge itself), so it is centred on the
            // whole output; a holder is placed in what the other edges' holders leave (Light counts their zones).
            function winOrigin() {
                var w = scr ? scr.width : 0, h = scr ? scr.height : 0
                var win = winLoader.item
                if (holder && win) return Light.originOf(win)
                if (horiz) return Qt.point((w - winW) / 2, atTop ? 0 : h - winH)
                return Qt.point(edge === "left" ? 0 : w - winW, (h - winH) / 2)
            }
            readonly property var menuGroup: menuKey !== "" ? (groups.map[menuKey] || null) : null
            // The apps with an urgent window (the geometry log's; the tiles read their own).
            readonly property string urgentKeys: {
                var out = []
                for (var i = 0; i < windows.length; i++) if (windows[i].urgent === true) {
                    var en = AppIcons.entryFor(DesktopEntries, String(windows[i].app_id || ""))
                    var k = en ? norm(en.id) : norm(windows[i].app_id)
                    if (out.indexOf(k) < 0) out.push(k)
                }
                return out.join(",")
            }
            // The rows: {text, on (enabled), run}, built from the app the menu is about.
            readonly property var menuRows: {
                var g = menuGroup
                if (!g) return []
                var r = []
                r.push({ text: g.pinned ? I18n.tr("dock.menu.unpin") : I18n.tr("dock.menu.pin"),
                         on: pinForcedBy === "" && g.id !== "", run: function () { dock.setPinned(g, !g.pinned) } })
                r.push({ text: I18n.tr("dock.menu.new_window"), on: !!g.entry,
                         run: function () { dock.menuKey = ""; dock.launch(g) } })
                if (g.windows.length === 1)
                    r.push({ text: I18n.tr("dock.menu.close"), on: true, run: function () { dock.closeAll(g) } })
                else if (g.windows.length > 1)
                    r.push({ text: I18n.tr("dock.menu.close_all").replace("{n}", g.windows.length), on: true,
                             run: function () { dock.closeAll(g) } })
                return r
            }
            property int menuCurrent: 0
            // The menu's keys: Up/Down move, Return/Enter/Space run, Escape closes.
            function menuKeyPress(key) {
                if (!menuOpen) return false
                if (key === Qt.Key_Escape) menuKey = ""
                else if (key === Qt.Key_Up) menuCurrent = Math.max(0, menuCurrent - 1)
                else if (key === Qt.Key_Down) menuCurrent = Math.min(menuRows.length - 1, menuCurrent + 1)
                else if (key === Qt.Key_Return || key === Qt.Key_Enter || key === Qt.Key_Space) {
                    var r = menuRows[menuCurrent]
                    if (r && r.on) r.run()
                } else return false
                return true
            }

            // The dock window: made on the first show and kept (a hidden dock costs no window of its own: the edge strip is
            // shared, EdgeStrips), content-sized, centred on its edge, standing `inset` from the screen edge (K71).
            property bool everShown: false
            onWantShownChanged: if (wantShown) everShown = true
            LazyLoader {
                id: winLoader
                active: dock.everShown
                PanelWindow {
                    // (the change of colour as a cross-fade: components/ColorFade.qml)
                    ColorFade {}
                    id: win
                    screen: dock.scr
                    visible: dock.wantShown || dock.shownAmt > 0
                    onVisibleChanged: if (!visible) dock.presented = false
                    Connections {
                        target: body.Window.window
                        enabled: dock.wantShown && !dock.presented
                        function onFrameSwapped() { dock.presented = true }
                    }
                    anchors.bottom: dock.edge === "bottom"
                    anchors.top: dock.edge === "top"
                    anchors.left: dock.edge === "left"
                    anchors.right: dock.edge === "right"
                    implicitWidth: dock.winW
                    implicitHeight: dock.winH
                    color: "transparent"
                    // K71: only the edge's holder keeps the zone (`edges.<edge>.reserve`); otherwise zones are ignored and
                    // the dock stands at the layout's inset (setting `exclusiveZone` at all would turn the mode to Normal).
                    exclusionMode: dock.holder ? ExclusionMode.Normal : ExclusionMode.Ignore
                    readonly property int sideOpenZone: SidebarGeom.openZone(dock.outName, dock.edge)
                    Binding on exclusiveZone { when: dock.holder; value: Math.max(dock.reserve, win.sideOpenZone); restoreMode: Binding.RestoreNone }
                    readonly property string zoneKey: [dock.outName, dock.edge, dock.holder ? dock.reserve : 0].join("|")
                    onZoneKeyChanged: Light.setZone(win, dock.outName, dock.edge, dock.holder ? dock.reserve : 0)
                    Component.onCompleted: Light.setZone(win, dock.outName, dock.edge, dock.holder ? dock.reserve : 0)
                    Component.onDestruction: { Light.setZone(win, "", dock.edge, 0); SidebarGeom.clear(dock.outName, "dock") }
                    // Joined to its edge's bar, while shown (sliding too: I278), under a chrome that rules the bar's edge: the span of that edge the dock
                    // and its fillets cover, for the bar to leave its rule out there (SidebarGeom, as a sidebar's: row 521), so
                    // the dock's outline runs round its fillets into the rule's ends — one sheet, no line under the dock.
                    readonly property string openingKey: {
                        // (Joined to the frame's band: the band's rule opens the same way, Frame.qml.)
                        if (!dock.joined || !joinedShape.ruled || (dock.ld.joins !== "bar:" + dock.edge && dock.ld.joins !== "frame")
                                || dock.shownAmt <= 0 || !visible || !dock.dRun.covers)
                            return ""
                        // (under a motion form: only once the form has brought the dock there, `covers`; and the
                        // fillets at their rest size, not as the form still grows them — the bar redrew its rule on
                        // every frame of that, B90)
                        var o = dock.winOrigin(), n = dock.aR
                        if (dock.horiz)
                            return [Math.round(o.x + body.x - joinedShape.ruleReach(joinedShape.restTi(n))),
                                    Math.round(o.x + body.x + body.width + joinedShape.ruleReach(joinedShape.restTo(n)))].join(",")
                        return [Math.round(o.y + body.y - joinedShape.ruleReach(joinedShape.restOt(n))),
                                Math.round(o.y + body.y + body.height - Theme.shadowDy + joinedShape.ruleReach(joinedShape.restOb(n)))].join(",")
                    }
                    onOpeningKeyChanged: {
                        SidebarGeom.clear(dock.outName, "dock")
                        if (openingKey === "") return
                        var v = openingKey.split(",")
                        SidebarGeom.set(dock.outName, "dock", dock.edge, Number(v[0]), Number(v[1]))
                    }
                    // K61 carried sheet: how far the dock is from its rest while it slides (its reliefs take their grain
                    // along; 0 at rest).
                    readonly property point sheetCarry: Qt.point(dock.edge === "left" ? -slider.away : (dock.edge === "right" ? slider.away : 0),
                                                                 dock.atTop ? -slider.away - dock.lift : (dock.horiz ? slider.away + dock.lift : 0))
                    // The joined shape's mask for its relief, parked outside the window (a texture provider needs its paint
                    // node), as the sidebar's.
                    StillCopy {
                        id: joinedMask
                        x: -100000
                        width: win.width
                        height: win.height
                        sourceItem: joinedRelief.masked ? joinedMaskShape : null
                        hideSource: true
                    }
                    Connections {
                        target: joinedRelief.masked ? joinedShape : null
                        function onFillPathChanged() { joinedMask.scheduleUpdate() }
                    }
                    // A relief made again by a theme change (texture, sheet) gets a fresh mask: the grab above runs only
                    // when the path changes, and an empty mask hides the material (I298, not reproduced; a guess).
                    Connections {
                        target: joinedRelief
                        function onMaskedChanged() { if (joinedRelief.masked) Qt.callLater(joinedMask.scheduleUpdate) }
                    }
                    WlrLayershell.layer: WlrLayer.Top
                    WlrLayershell.namespace: "kurashi-dock"
                    // K59/row 284: this window's tile pair, shared by the body's and the tiles' reliefs (one pair, not
                    // one per Relief), and the pointer light's sensor.
                    property var tileSheet: tilesLoader.item
                    Loader { id: tilesLoader; active: Theme.texOn && Theme.texTilePx > 0; sourceComponent: TileSheet {} }
                    LightSense {}
                    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
                    // The body's box at rest: a Region on the item would follow the slide's transform only on a resize, and
                    // a dock revealed after it was made hidden kept an input region off the window (measured).
                    // Revealed on hover, the 2 px on the screen's edge stay the shared strip's (EdgeReveal keeps the dock
                    // out while the pointer rests there, row 524).
                    readonly property int edgeCut: reveal.cutFor(dock.edgeGap)
                    mask: Region {
                        x: body.x + (dock.edge === "left" ? win.edgeCut : 0)
                        y: body.y + (dock.atTop ? win.edgeCut - dock.lift : (dock.edge === "bottom" ? dock.lift : 0))
                        width: body.width - (dock.horiz ? 0 : win.edgeCut)
                        height: body.height - (dock.horiz ? win.edgeCut : 0)
                    }
                    // Glass only (Theme.blur): behind the body, rounded as it is drawn — the floating block all round, the
                    // joined body at its free corners (I276). Where the body is drawn (I296): moved by the slide — a Region
                    // on the item follows its transform only on a resize, so it stayed where the dock had hidden and the
                    // dock at rest was not blurred — and cut at the line the joined dock comes out of.
                    readonly property rect blurBox: {
                        var x0 = body.x + sheetCarry.x, y0 = body.y + sheetCarry.y
                        var x1 = x0 + body.width, y1 = y0 + body.height - (dock.joined ? 0 : Theme.shadowDy)
                        // (a joined body reaches its line however it moves: it stretches over an overshoot, I299)
                        var c = clipper.cut, j = dock.joined
                        if (dock.edge === "left") x0 = j ? c : Math.max(x0, c)
                        else if (dock.edge === "right") x1 = j ? width - c : Math.min(x1, width - c)
                        else if (dock.atTop) y0 = j ? c : Math.max(y0, c)
                        else y1 = j ? height - c : Math.min(y1, height - c)
                        return Qt.rect(x0, y0, Math.max(0, x1 - x0), Math.max(0, y1 - y0))
                    }
                    BackgroundEffect.blurRegion: Region {
                        x: win.blurBox.x
                        y: win.blurBox.y
                        // (K83, W59.9a: none while a shape form masks the dock — it would show the body's rect — nor under a
                        // sheet form that has not covered it yet, I694)
                        readonly property bool blurs: Theme.blur && dock.shownAmt > 0 && !dkHost.sheetBlurOff
                            && (!dock.dRun.busy || dock.dRun.sheet)
                        width: blurs ? win.blurBox.width : 0
                        height: blurs ? win.blurBox.height : 0
                        // (joined: the round corner within the sheet's corner shape, Theme.blurCorner)
                        readonly property real capR: Math.min(width, height) / 2
                        topLeftRadius: dock.joined ? Math.min(capR, Theme.blurCorner(joinedShape.sTL)) : Theme.rDock
                        topRightRadius: dock.joined ? Math.min(capR, Theme.blurCorner(joinedShape.sTR)) : Theme.rDock
                        bottomLeftRadius: dock.joined ? Math.min(capR, Theme.blurCorner(joinedShape.sBL)) : Theme.rDock
                        bottomRightRadius: dock.joined ? Math.min(capR, Theme.blurCorner(joinedShape.sBR)) : Theme.rDock
                    }
                    // Test only (frontend/test-dock.sh): the window's size and each tile's box in window coordinates, logged once
                    // the dock stands after a change. Off without the variable.
                    readonly property bool geometryLog: Quickshell.env("KURASHI_DOCK_GEOMETRY") === "1"
                    readonly property string geomKey: geometryLog && dock.shownAmt === 1
                        ? dock.keysJson + "/" + dock.icon + "/" + dock.winW + "x" + dock.winH + "/" + dock.edge + "/" + dock.revealMs + "/" + dock.draw + "/" + dock.inset
                            + "/" + dock.urgentKeys : ""
                    onGeomKeyChanged: if (geomKey !== "") geomTimer.restart()
                    Timer {
                        id: geomTimer
                        interval: 300
                        onTriggered: {
                            var parts = ["dock-geom", dock.outName, "reveal", dock.revealMs, "urgent", dock.urgentKeys || "-",
                                "draw", dock.draw, "vis", dock.vis, "inset", dock.inset, "joins", dock.ld.joins || "-", "holder", dock.reserve,
                                "body", [Math.round(body.x), Math.round(body.y), Math.round(body.width), Math.round(body.height)].join(","),
                                "win", dock.winW, dock.winH]
                            for (var i = 0; i < dock.keys.length; i++) {
                                var it = list.itemAtIndex(i)
                                if (!it || dock.keys[i] === "|") continue
                                var p = it.mapToItem(null, 0, 0)
                                parts.push(dock.keys[i] + "@" + Math.round(p.x) + "," + Math.round(p.y) + "," + dock.icon)
                            }
                            console.log(parts.join(" "))
                        }
                    }


                    // Joined (dynamic, connected): nothing is drawn past the line the dock stands on (the band or a bar is
                    // translucent: an overlap would show), so the dock comes out of it.
                    Item {
                        id: clipper
                        // (the line moves with a sliding bar on the edge: `lift`)
                        readonly property real cut: dock.joined ? dock.edgeGap - dock.lift : 0
                        x: dock.edge === "left" ? cut : 0
                        y: dock.atTop ? cut : 0
                        width: parent.width - (dock.horiz ? 0 : cut)
                        height: parent.height - (dock.horiz ? cut : 0)
                        clip: dock.joined
                    Item {
                        id: slider
                        width: win.width
                        height: win.height
                        x: -clipper.x
                        y: -clipper.y
                        // Slides off its edge by the dock's thickness while hiding (and rides a sliding bar's edge).
                        readonly property real away: dock.fades ? 0 : (1 - dock.shownAmt) * (dock.bodyAcross + dock.edgeGap + dock.room)
                        // How far an overshooting reveal carries the body past its rest (I299): the joined shape's foot
                        // stays on its line meanwhile (the body stretches), so its fillets never lift off the band.
                        readonly property real over: Math.max(0, -away)
                        transform: Translate {
                            x: dock.edge === "left" ? -slider.away : (dock.edge === "right" ? slider.away : 0)
                            y: dock.atTop ? -slider.away - dock.lift : (dock.horiz ? slider.away + dock.lift : 0)
                        }
                        opacity: (Store.live ? 1 : Theme.staleOpacity) * (dock.fades ? dock.fadeAmt : 1)
                        // K83 (W64, the sidebar's pattern, W59.9a): the dock's form host — a sheet form captures `bodySrc`
                        // (the body's box of `sheetSrc`: fill, material, tiles; the elevation stays out of it, × `sheetShadow`),
                        // hinged on the dock's screen edge; genie pours out of a mouth on that edge (`lamp`).
                        FormHost {
                            id: dkHost
                            anchors.fill: parent
                            surface: "dock"
                            edge: dock.edge
                            direction: dock.dRun.dir
                            drawsSolid: true
                            aligned: true
                            progress: dock.dRun.sheet ? dock.dRun.p : 1
                            visible: !dock.dRun.sheet || dock.dRun.p > 0 || dock.dRun.pending
                            run: dock.dRun
                            source: bodySrc
                            origin: dkHost.lamp
                            // The lamp: a third of the body at its middle, on the screen's side of the hinge (between the
                            // body and its screen edge, at least 8 px deep), so the genie's funnel ends in the edge.
                            readonly property rect lamp: {
                                var w = Math.max(32, dock.formAlong * 0.3), d = Math.max(8, dock.edgeGap)
                                var cx = body.x + body.width / 2, cy = body.y + body.height / 2
                                if (dock.edge === "bottom") return Qt.rect(cx - w / 2, body.y + body.height, w, d)
                                if (dock.atTop) return Qt.rect(cx - w / 2, body.y - d, w, d)
                                if (dock.edge === "left") return Qt.rect(body.x - d, cy - w / 2, d, w)
                                return Qt.rect(body.x + body.width, cy - w / 2, d, w)
                            }
                        // K83 (W59.9a): a shape form draws the dock through its mask while it moves (a plain item else).
                        ShapeLayer {
                            anchors.fill: parent
                            run: dock.dRun
                            edge: dock.edge

                        // W57 (K78), I427: the dock's shadow; joined, cut along the edge it stands on (one sheet with the band) —
                        // outside what a sheet form captures, faded out while one warps the body and back in over its landing (W64).
                        Elevation {
                            sheet: true
                            cutBottom: dock.joined && dock.edge === "bottom"
                            cutTop: dock.joined && dock.edge === "top"
                            cutLeft: dock.joined && dock.edge === "left"
                            cutRight: dock.joined && dock.edge === "right"
                            opacity: dkHost.sheetShadow
                            x: body.x
                            y: body.y
                            width: body.width
                            height: body.height
                            radius: Theme.rDock
                            level: 2
                        }
                        // W64: the dock as drawn, window-aligned: SheetRest takes it into one layer while a sheet form runs
                        // (the joined fillets beside the body, × the landing), and the form captures its body's box.
                        Item {
                            id: sheetSrc
                            width: win.width
                            height: win.height

                        // The joined body (K71): flush on its edge, concave fillets of the layout's radius into it (the
                        // island's neck turned to the band; 0 = connected's straight sides), its free corners rounded. In
                        // ColumnShape's frame: a bottom dock is its start side mirrored down, a side dock its outer side.
                        Item {
                            id: joinedBox
                            visible: dock.joined
                            width: win.width
                            height: win.height
                            transform: Scale {
                                xScale: dock.edge === "left" ? -1 : 1
                                yScale: dock.edge === "bottom" ? -1 : 1
                                origin.x: win.width / 2
                                origin.y: win.height / 2
                            }
                            ColumnShape {
                                id: joinedShape
                                anchors.fill: parent
                                visible: dock.joined
                                // Canonical: a bottom dock's edge is the frame's top; a side dock's edge its right side.
                                readonly property real ex0: dock.edge === "left" ? win.width - body.x - body.width : body.x
                                x0: dock.horiz ? body.x : ex0
                                x1: dock.horiz ? body.x + body.width : win.width - dock.edgeGap + slider.over
                                y0: dock.horiz ? dock.edgeGap - slider.over : body.y
                                y1: dock.atTop ? body.y + body.height : (dock.horiz ? win.height - body.y : body.y + body.height - Theme.shadowDy)
                                openT: dock.horiz
                                openO: !dock.horiz
                                // (W64: a sheet form's landing grows the fillets back, as the sidebar's)
                                neckT: dock.aR * dkHost.sheetFillets
                                neckO: dock.aR * dkHost.sheetFillets
                                // K74: the joined dock's corners are corners of the window cut into the sheet: the layout's
                                // one radius, as its fillets (0 = connected, straight)
                                radius: dock.joinR > 0 ? Theme.rDock : 0
                                squareOuter: false
                                flipY: dock.edge === "bottom"
                                flipX: dock.edge === "left"
                                ruled: Theme.frameOutline
                                // (a translucent fill draws solid while a sheet form warps it: the sheet composites it)
                                fill: dkHost.solid(Theme.surfaceAlpha)
                            }
                            // The shape's fill as a mask for its relief (I168, the sidebar's pattern): drawn only into
                            // `joinedMask`'s texture, redrawn when the path changes (the fillets morph) and never at rest.
                            Shape {
                                id: joinedMaskShape
                                visible: joinedRelief.masked
                                anchors.fill: parent
                                preferredRendererType: Shape.CurveRenderer
                                ShapePath {
                                    strokeWidth: -1
                                    strokeColor: "transparent"
                                    fillColor: "white"
                                    PathSvg { path: joinedRelief.masked ? joinedShape.fillPath : "" }
                                }
                            }
                        }
                        // I460 prototype: the wash over the joined dock's fill, clipped to its shape.
                        Item {
                            visible: dock.joined && Theme.washOn && joinedShape.shown
                            width: win.width
                            height: win.height
                            transform: Scale {
                                xScale: dock.edge === "left" ? -1 : 1
                                yScale: dock.edge === "bottom" ? -1 : 1
                                origin.x: win.width / 2
                                origin.y: win.height / 2
                            }
                            Loader {
                                anchors.fill: parent
                                active: parent.visible
                                sourceComponent: Wash {
                                    anchors.fill: parent
                                    mask: joinedMask
                                    fill: Qt.alpha(joinedShape.fill, 1)
                                    strength: joinedShape.fill.a
                                }
                            }
                        }
                        // K59, K61: the joined dock's material, as the floating Block carries it (`texture.shell`): one
                        // relief clipped to the shape's fill, fillets included, in the same frame, under the tiles; it
                        // slides with the dock (the window's `sheetCarry`).
                        Item {
                            id: joinedRelief
                            readonly property bool on: dock.joined && Theme.texShell && joinedShape.shown
                            // The shape's mask is made for the relief or the wash (I460).
                            readonly property bool masked: dock.joined && (Theme.texShell || Theme.washOn) && joinedShape.shown
                            visible: on
                            width: win.width
                            height: win.height
                            transform: Scale {
                                xScale: dock.edge === "left" ? -1 : 1
                                yScale: dock.edge === "bottom" ? -1 : 1
                                origin.x: win.width / 2
                                origin.y: win.height / 2
                            }
                            Loader {
                                anchors.fill: parent
                                active: joinedRelief.on
                                sourceComponent: Relief { anchors.fill: parent; mask: joinedMask }
                            }
                        }

                        Item {
                            id: body
                            x: dock.edge === "left" ? dock.edgeGap : dock.room
                            y: dock.atTop ? dock.edgeGap : dock.room
                            width: dock.bodyW
                            height: dock.bodyH
                            readonly property real inset: 0
                            // (its elevation stands beside `sheetSrc`, outside what a sheet form captures: W64)
                            // W53.4 (contract row 605): the look's dock body (`[slots] dock`: Mac OS X's shelf, macOS 11+'s
                            // floating panel) in place of the block; nothing is made without one.
                            DockGround {
                                id: dockPart
                                anchors.fill: parent
                                visible: !dock.joined
                                edge: dock.edge
                                mirror: list
                                icon: dock.icon
                            }
                            // Floating: the look's block (chrome, shadow, relief), a gap off its edge.
                            Block {
                                anchors.fill: parent
                                visible: !dock.joined && !dockPart.ready
                                radius: Theme.rDock
                                fill: dkHost.solid(Theme.surfaceAlpha)
                                flatBorder: Theme.surfaceHair
                                animate: win.visible && !dock.joined
                            }
                            HoverHandler { onHoveredChanged: dock.bodyIn = hovered }
                            WheelHandler {
                                enabled: list.contentWidth > list.width || list.contentHeight > list.height
                                onWheel: function (ev) {
                                    var d = -(ev.angleDelta.y || ev.angleDelta.x) / 2
                                    if (dock.horiz) list.contentX = Math.max(0, Math.min(list.contentWidth - list.width, list.contentX + d))
                                    else list.contentY = Math.max(0, Math.min(list.contentHeight - list.height, list.contentY + d))
                                }
                            }

                            ListView {
                                id: list
                                x: dock.bodyPad
                                y: dock.bodyPad
                                width: parent.width - 2 * x
                                height: parent.height - 2 * y - Theme.shadowDy
                                orientation: dock.horiz ? ListView.Horizontal : ListView.Vertical
                                spacing: dock.spacing
                                interactive: false
                                clip: contentWidth > width || contentHeight > height
                                model: dock.keys
                                delegate: Item {
                                    id: cell
                                    required property string modelData
                                    readonly property bool isSep: modelData === "|"
                                    readonly property var g: dock.groups.map[modelData]
                                        || (modelData === "+" ? { key: "+", name: I18n.tr("dock.empty.name"), windows: [], pinned: false } : null)
                                    readonly property var wins: g ? g.windows : []
                                    readonly property bool focusedApp: {
                                        for (var i = 0; i < wins.length; i++) if (wins[i].focused) return true
                                        return false
                                    }
                                    readonly property bool urgentApp: {
                                        for (var i = 0; i < wins.length; i++) if (wins[i].urgent === true) return true
                                        return false
                                    }
                                    // The icon chain (W36): the entry's icon, else one named after the app id; else a letter.
                                    readonly property string src: g && modelData !== "+" ? AppIcons.iconSource(Quickshell, g.entry, g.appId || "") : ""
                                    readonly property bool draggable: !isSep && g !== null && g.pinned === true && index < dock.pinnedN
                                        && dock.pinForcedBy === "" && dock.pinnedN > 1
                                    required property int index
                                    // Only a change to urgent hops; reduced motion or a hidden dock: the mark alone.
                                    onUrgentAppChanged: {
                                        if (!urgentApp) { hop.stop(); hopT.x = 0; hopT.y = 0; return }
                                        var moves = Theme.springOn && win.visible
                                        if (moves) hop.restart()
                                        if (dock.geomLog) console.log("dock-urgent " + modelData + " " + (moves ? "hop" : "still"))
                                    }
                                    width: dock.horiz ? (isSep ? dock.sepW : dock.icon) : dock.cellAcross
                                    height: dock.horiz ? dock.cellAcross : (isSep ? dock.sepW : dock.tileAlong)

                                    Accessible.role: isSep ? Accessible.Separator : Accessible.Button
                                    Accessible.name: g ? g.name : ""
                                    Accessible.description: (wins.length > 0 ? I18n.tr("dock.a11y.windows").replace("{n}", wins.length) : "")
                                        + (urgentApp ? " · " + I18n.tr("dock.a11y.urgent") : "")
                                        + (draggable ? " · " + I18n.tr("dock.a11y.reorder") : "")

                                    // The rule between pinned and running apps.
                                    Rectangle {
                                        visible: cell.isSep
                                        anchors.centerIn: parent
                                        width: dock.horiz ? 1 : dock.icon * 0.6
                                        height: dock.horiz ? dock.icon * 0.6 : 1
                                        color: Theme.outline
                                    }

                                    // The drop place while a pinned tile is dragged (a bar before the tile it lands on).
                                    Rectangle {
                                        visible: dock.dragKey !== "" && dock.dragTo === cell.index && dock.dragKey !== cell.modelData
                                        color: Theme.accent
                                        radius: 1.5
                                        x: dock.horiz ? (dock.dragTo < cell.dragFrom ? -dock.spacing / 2 - 1.5 : cell.width + dock.spacing / 2 - 1.5) : 0
                                        y: dock.horiz ? 0 : (dock.dragTo < cell.dragFrom ? -dock.spacing / 2 - 1.5 : cell.height + dock.spacing / 2 - 1.5)
                                        width: dock.horiz ? 3 : cell.width
                                        height: dock.horiz ? dock.icon : 3
                                    }
                                    readonly property int dragFrom: dock.dragKey !== "" ? dock.keys.indexOf(dock.dragKey) : -1
                                    Block {
                                        id: tile
                                        visible: !cell.isSep
                                        x: dock.edge === "left" ? dock.dotRoom : 0
                                        z: tileDrag.active ? 5 : 0
                                        opacity: tileDrag.active ? 0.85 : 1
                                        transform: [
                                            Translate { id: hopT },
                                            Translate {
                                                x: tileDrag.active && dock.horiz ? tileDrag.translation.x : 0
                                                y: tileDrag.active && !dock.horiz ? tileDrag.translation.y : 0
                                            }
                                        ]
                                        width: dock.icon
                                        height: dock.icon + Theme.shadowDy
                                        radius: Math.min(Theme.rLg, dock.icon / 2)
                                        ringScale: 0.5
                                        softScale: 0.35
                                        // K61 (docs/ux/texture.md "Controls"): an opaque tile (focused, hovered, its menu open)
                                        // carries the relief over its picture and glyph; a transparent one sits on the dock's
                                        // body and carries none (a halo). In a window that shares its sheet.
                                        relief: !(Theme.texControls && !Theme.texText && fill.a >= 1
                                            && !!(Window.window && QsWindow.window && QsWindow.window.tileSheet))
                                        pressed: tap.pressed
                                        animate: win.visible
                                        // W53.4: `[decor] dock.tiles = none` — the icons stand straight on the body, as on
                                        // every Dock (the running mark says which is focused).
                                        bare: !dockPart.tiles
                                        fill: cell.focusedApp ? Theme.selected
                                            // The tile whose menu is open stays lit (macOS); the redraw also commits the
                                            // window's keyboard change for the menu (a layer surface's change lands on its
                                            // next commit).
                                            : (hover.hovered || dock.menuKey === cell.modelData ? Theme.containerHigh
                                                : (Theme.groups && Theme.lifted ? Theme.container : "transparent"))
                                        // The hop of an app that asks for attention: up from a bottom dock, inward from a side one.
                                        SequentialAnimation {
                                            id: hop
                                            loops: 3
                                            NumberAnimation { target: hopT; property: dock.horiz ? "y" : "x"; to: dock.horiz ? (dock.atTop ? 10 : -10) : (dock.edge === "left" ? 8 : -8); duration: 140; easing.type: Easing.OutQuad }
                                            NumberAnimation { target: hopT; property: dock.horiz ? "y" : "x"; to: 0; duration: 180; easing.type: Easing.InQuad }
                                        }
                                        Image {
                                            id: img
                                            anchors.centerIn: parent
                                            width: Math.round(dock.icon * 0.72)
                                            height: width
                                            source: cell.src
                                            sourceSize: Qt.size(96, 96)
                                            asynchronous: true
                                            visible: cell.src !== "" && status === Image.Ready
                                            // Session 26: the app icons' tint (`theme.colors.app_icons`).
                                            layer.enabled: Theme.iconTint !== "original"
                                            layer.effect: IconTint { mode: Theme.iconTint }
                                            scale: hover.hovered && Theme.springOn ? 1.15 : 1
                                            Behavior on scale {
                                                enabled: Theme.springOn && win.visible
                                                SpringAnimation { spring: Theme.spring; damping: Theme.damping }
                                            }
                                        }
                                        // The picture's relief on a transparent tile: a parked, non-live copy of the picture is the mask
                                        // (row 285). A filled tile carries its relief over the picture instead (see `relief`).
                                        Loader {
                                            active: Theme.texControls && img.visible && tile.relief && !(Theme.texText && tile.fill.a >= 1)
                                                && !!(Window.window && QsWindow.window && QsWindow.window.tileSheet)
                                            x: img.x; y: img.y; width: img.width; height: img.height
                                            sourceComponent: Item {
                                                anchors.fill: parent
                                                StillCopy {
                                                    id: pictureMask
                                                    width: parent.width
                                                    height: parent.height
                                                    sourceItem: img
                                                    x: -100000
                                                    y: -100000
                                                    readonly property var key: [img.status, img.source, img.width, img.height]
                                                    onKeyChanged: scheduleUpdate()
                                                    Component.onCompleted: scheduleUpdate()
                                                }
                                                Relief { anchors.fill: parent; radius: 0; mask: pictureMask }
                                            }
                                        }
                                        // No icon (no desktop entry, or the theme lacks it): the app's first letter; the
                                        // empty state's tile shows the launcher symbol.
                                        Icon {
                                            anchors.centerIn: parent
                                            visible: !img.visible && cell.modelData === "+"
                                            name: "apps"
                                            glyph: "+"
                                            size: Math.round(dock.icon * 0.5)
                                        }
                                        // A window without an app id: a generic window symbol (never a "?").
                                        Icon {
                                            anchors.centerIn: parent
                                            visible: !img.visible && cell.g !== null && cell.modelData.charAt(0) === "?"
                                            name: "web_asset"
                                            glyph: "▢"
                                            color: cell.focusedApp ? Theme.fgOnSelected : Theme.fg
                                            size: Math.round(dock.icon * 0.5)
                                        }
                                        Text {
                                            renderType: Theme.pixelType ? Text.NativeRendering : Text.QtRendering
                                            antialiasing: !Theme.pixelType
                                            font.hintingPreference: Theme.pixelType ? Font.PreferFullHinting : Font.PreferDefaultHinting
                                            anchors.centerIn: parent
                                            visible: !img.visible && cell.modelData !== "+" && cell.modelData.charAt(0) !== "?"
                                            color: cell.focusedApp ? Theme.fgOnSelected : Theme.fg
                                            font.pixelSize: Math.round(dock.icon * 0.42)
                                            font.weight: Theme.wBold
                                            font.family: Theme.fam(text, Theme.families)
                                            text: cell.g ? AppIcons.letterOf(cell.g.entry, cell.g.appId || cell.g.name) : ""
                                        }
                                        // The relief over the picture and the glyph, when the tile carries it (see `relief`).
                                        Loader {
                                            active: !tile.relief
                                            anchors.fill: parent
                                            sourceComponent: Relief { anchors.fill: parent; radius: Math.max(0, Math.min(tile.radius, tile.face.height / 2) - tile.inset) }
                                        }
                                    }
                                    // Urgent: a steady dot in the tile's corner after the hop (its place says it, not only its
                                    // colour); over the tile's face (not in it, so nothing inside the face covers it), hopping with it.
                                    Rectangle {
                                        visible: cell.urgentApp
                                        z: 6
                                        width: Math.max(10, Math.round(dock.icon * 0.26))
                                        height: width
                                        radius: width / 2
                                        x: tile.x + tile.width - width - 1 + hopT.x
                                        y: tile.y + 1 + hopT.y
                                        color: Theme.warning
                                        border.width: 2
                                        border.color: Theme.surface
                                    }
                                    // One dot per window (max four, DMS), toward the screen edge; the focused one wider and
                                    // in the accent, so focus is not colour alone.
                                    // W53.4: `[decor] dock.indicator` — `dot`: one per running app (macOS 11+), `triangle`:
                                    // Mac OS X's ▲ pointing at the app, in the text's ink.
                                    Item {
                                        visible: !cell.isSep && cell.wins.length > 0 && dockPart.indicator !== "dots"
                                        readonly property bool tri: dockPart.indicator === "triangle"
                                        width: tri ? 7 : 4
                                        height: tri ? 5 : 4
                                        x: dock.horiz ? (cell.width - width) / 2 : (dock.edge === "left" ? 0 : dock.icon + 2)
                                        y: dock.horiz ? dock.icon + Theme.shadowDy + (dock.atTop ? 0 : 1) : (dock.icon - height) / 2
                                        rotation: dock.horiz ? (dock.atTop ? 180 : 0) : (dock.edge === "left" ? 90 : -90)
                                        Rectangle {
                                            visible: !parent.tri
                                            anchors.fill: parent
                                            radius: width / 2
                                            color: Qt.alpha(Theme.fg, cell.focusedApp ? 0.85 : 0.6)
                                        }
                                        Shape {
                                            visible: parent.tri
                                            anchors.fill: parent
                                            preferredRendererType: Shape.CurveRenderer
                                            ShapePath {
                                                strokeColor: "transparent"
                                                fillColor: Theme.fg
                                                startX: 3.5; startY: 0
                                                PathLine { x: 7; y: 5 }
                                                PathLine { x: 0; y: 5 }
                                                PathLine { x: 3.5; y: 0 }
                                            }
                                        }
                                    }
                                    Grid {
                                        visible: !cell.isSep && cell.wins.length > 0 && dockPart.indicator === "dots"
                                        rows: dock.horiz ? 1 : Math.min(4, cell.wins.length)
                                        columns: dock.horiz ? Math.min(4, cell.wins.length) : 1
                                        spacing: 3
                                        x: dock.horiz ? (cell.width - width) / 2 : (dock.edge === "left" ? 0 : dock.icon + 2)
                                        y: dock.horiz ? dock.icon + Theme.shadowDy + 2 : (dock.icon - height) / 2
                                        Repeater {
                                            model: Math.min(4, cell.wins.length)
                                            delegate: Rectangle {
                                                required property int index
                                                readonly property bool lit: cell.wins[index] !== undefined && cell.wins[index].focused === true
                                                width: dock.horiz ? (lit ? 10 : 4) : 4
                                                height: dock.horiz ? 4 : (lit ? 10 : 4)
                                                radius: 2
                                                color: lit ? Theme.accent : Theme.dim
                                            }
                                        }
                                    }

                                    HoverHandler {
                                        id: hover
                                        enabled: !cell.isSep
                                        // (a tile is a button: the pointing hand, the style's own where it brings one — I328)
                                        cursorShape: Qt.PointingHandCursor
                                        onHoveredChanged: {
                                            if (hovered) { dock.tipTile = tile; dock.tipKey = cell.modelData }
                                            else if (dock.tipKey === cell.modelData) dock.tipKey = ""
                                        }
                                    }
                                    TapHandler {
                                        id: tap
                                        enabled: !cell.isSep
                                        acceptedButtons: Qt.LeftButton
                                        onTapped: {
                                            if (cell.g && cell.g.key === "+") dock.noteOpener(tile)
                                            dock.activate(cell.g)
                                        }
                                    }
                                    // Drag a pinned tile along the dock to reorder the pins (DMS); only among the pins.
                                    DragHandler {
                                        id: tileDrag
                                        enabled: cell.draggable
                                        target: null
                                        acceptedButtons: Qt.LeftButton
                                        xAxis.enabled: dock.horiz
                                        yAxis.enabled: !dock.horiz
                                        onActiveChanged: {
                                            if (active) { dock.tipKey = ""; dock.dragKey = cell.modelData; dock.dragTo = cell.index; return }
                                            var to = dock.dragTo, key = dock.dragKey
                                            dock.dragKey = ""; dock.dragTo = -1
                                            if (to >= 0 && to !== cell.index) dock.movePin(key, to)
                                        }
                                        onTranslationChanged: {
                                            if (!active) return
                                            var step = dock.tileAlong + dock.spacing
                                            var d = dock.horiz ? translation.x : translation.y
                                            dock.dragTo = Math.max(0, Math.min(dock.pinnedN - 1, cell.index + Math.round(d / step)))
                                        }
                                    }
                                    TapHandler {
                                        enabled: !cell.isSep && cell.g !== null && cell.modelData !== "+"
                                        acceptedButtons: Qt.MiddleButton
                                        onTapped: dock.launch(cell.g)
                                    }
                                    TapHandler {
                                        enabled: !cell.isSep && cell.g !== null && cell.modelData !== "+"
                                        acceptedButtons: Qt.RightButton
                                        onTapped: dock.openMenu(cell.modelData, tile)
                                    }
                                }
                            }
                            ScrollEdge { view: list }
                        }
                        }
                        // W64: while a sheet form warps the body, the rest of the dock (the joined fillets, sized by the
                        // landing, and what the block casts beside its box) × the landing, and the body's box the form
                        // captures — square on its edge, so p = 1 is the rest frame with nothing changing at the swap.
                        SheetRest {
                            id: dkRest
                            width: win.width
                            height: win.height
                            on: dkHost.sheetSolid
                            draw: sheetSrc
                            body: Qt.rect(Math.round(body.x), Math.round(body.y), Math.round(body.width), Math.round(body.height))
                            hingeY: -1e6
                            k: dkHost.sheetFillets
                            kEdge: dkHost.sheetShadow
                        }
                        Item {
                            id: bodySrc
                            x: dkRest.body.x
                            y: dkRest.body.y
                            width: dkRest.body.width
                            height: dkRest.body.height
                            clip: true
                            SheetRest.Body { rest: dkRest }
                        }
                        }
                        }
                    }
                    }

                    // The tooltip: the app's name over its tile after a short rest; click-through, made only while shown.
                    Timer {
                        id: tipTimer
                        interval: 400
                        running: dock.tipKey !== "" && !dock.menuOpen
                        onTriggered: tipLoader.active = true
                    }
                    Connections {
                        target: dock
                        function onTipKeyChanged() { if (dock.tipKey === "") tipLoader.active = false }
                        function onMenuKeyChanged() { if (dock.menuKey !== "") tipLoader.active = false }
                    }
                    LazyLoader {
                        id: tipLoader
                        active: false
                        PopupWindow {
                            id: tip
                            readonly property var g: dock.groups.map[dock.tipKey]
                            readonly property string text: dock.noteKey === dock.tipKey && dock.noteText !== "" ? dock.noteText
                                : (dock.tipKey === "+" ? I18n.tr("dock.empty.hint") : (g ? g.name : ""))
                            anchor.item: dock.tipTile
                            anchor.edges: dock.edge === "bottom" ? Edges.Top : dock.atTop ? Edges.Bottom : (dock.edge === "left" ? Edges.Right : Edges.Left)
                            anchor.gravity: dock.edge === "bottom" ? Edges.Top : dock.atTop ? Edges.Bottom : (dock.edge === "left" ? Edges.Right : Edges.Left)
                            anchor.margins.top: dock.edge === "bottom" ? -6 : 0
                            anchor.margins.bottom: dock.atTop ? -6 : 0
                            anchor.margins.left: dock.edge === "right" ? -6 : 0
                            anchor.margins.right: dock.edge === "left" ? -6 : 0
                            visible: text !== "" && dock.tipTile !== null
                            implicitWidth: tipBox.width
                            implicitHeight: tipBox.height
                            color: "transparent"
                            mask: Region {}
                            // Glass: the tooltip is the dock's sheet, blurred as it is (I296).
                            BackgroundEffect.blurRegion: Region { item: Theme.blur ? tipBox : null; radius: Theme.rSm }
                            // The look's tooltip (W53, row 591): its fill and ink, or its part under the text.
                            TooltipStyle { id: tipStyle }
                            RoundBox {
                                id: tipBox
                                width: tipText.implicitWidth + 2 * Theme.gap
                                height: tipText.implicitHeight + Theme.gap
                                radius: Theme.rSm
                                // The dock's own sheet and material (I277)
                                color: tipStyle.has ? "transparent" : tipStyle.fill(Theme.surfaceAlpha)
                                border.width: tipStyle.has ? 0 : 1
                                border.color: Theme.outline
                                Loader {
                                    anchors.fill: parent
                                    anchors.margins: 1
                                    active: Theme.texShell && !tipStyle.has
                                    sourceComponent: Relief { anchors.fill: parent; radius: Math.max(0, tipBox.radius - 1) }
                                }
                                Loader {
                                    anchors.fill: parent
                                    active: tipStyle.has
                                    source: active ? tipStyle.part : ""
                                    onLoaded: {
                                        item.title = Qt.binding(function () { return tip.text })
                                        item.tailSide = dock.edge === "bottom" ? "bottom" : dock.atTop ? "top"
                                            : (dock.edge === "left" ? "left" : "right")
                                    }
                                }
                                Text {
                                    id: tipText
                                    renderType: Theme.pixelType ? Text.NativeRendering : Text.QtRendering
                                    antialiasing: !Theme.pixelType
                                    font.hintingPreference: Theme.pixelType ? Font.PreferFullHinting : Font.PreferDefaultHinting
                                    anchors.centerIn: parent
                                    text: tip.text
                                    color: tipStyle.ink(Theme.fg)
                                    font.pixelSize: Theme.fsCaption
                                    font.family: Theme.fam(text, Theme.families)
                                }
                            }
                        }
                    }

                    // The menu (right click; DMS `DockContextMenuBase.qml`): an overlay over the whole output while it is open,
                    // so a click anywhere outside closes it and the keyboard reaches it (a popup of a layer surface without
                    // keyboard gets none, measured). Made on open, gone on close.
                    LazyLoader {
                        active: dock.menuOpen
                        PanelWindow {
                            id: menu
                            readonly property var g: dock.menuGroup
                            screen: dock.scr
                            anchors { top: true; bottom: true; left: true; right: true }
                            exclusionMode: ExclusionMode.Ignore
                            color: "transparent"
                            WlrLayershell.layer: WlrLayer.Overlay
                            WlrLayershell.namespace: "kurashi-dock-menu"
                            WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
                            // Glass: behind the menu's block, without its shadow (I296).
                            BackgroundEffect.blurRegion: Region {
                                x: Theme.blur ? menuBody.x : 0
                                y: menuBody.y
                                width: Theme.blur ? menuBody.width : 0
                                height: Theme.blur ? menuBody.height - Theme.shadowDy : 0
                                radius: Theme.rLg
                            }
                            MouseArea {
                                anchors.fill: parent
                                acceptedButtons: Qt.AllButtons
                                // A press outside the menu closes it; one on the menu goes to its rows.
                                onPressed: function (ev) {
                                    var inside = ev.x >= menuBody.x && ev.x < menuBody.x + menuBody.width
                                        && ev.y >= menuBody.y && ev.y < menuBody.y + menuBody.height
                                    if (inside) ev.accepted = false
                                    else dock.menuKey = ""
                                }
                            }
                            Item {
                                anchors.fill: parent
                                focus: true
                                Keys.onPressed: function (ev) { ev.accepted = dock.menuKeyPress(ev.key) }
                            }
                            MenuStyle { id: menuStyle }
                            Block {
                                id: menuBody
                                readonly property rect at: dock.menuAt
                                x: dock.horiz ? Math.max(Theme.gap, Math.min(menu.width - width - Theme.gap, at.x + at.width / 2 - width / 2))
                                    : (dock.edge === "left" ? at.x + at.width + Theme.gap : at.x - Theme.gap - width)
                                y: dock.atTop ? at.y + at.height + Theme.gap : dock.horiz ? at.y - Theme.gap - height
                                    : Math.max(Theme.gap, Math.min(menu.height - height - Theme.gap, at.y + at.height / 2 - height / 2))
                                width: Math.max(180, col.implicitWidth + 2 * Theme.gap + 2 * inset)
                                height: col.implicitHeight + 2 * Theme.gap + 2 * inset + Theme.shadowDy
                                radius: Theme.rLg
                                fill: Theme.surfaceAlpha
                                flatBorder: Theme.outline
                                softScale: 0.6
                                Column {
                                    id: col
                                    x: Theme.gap
                                    y: Theme.gap
                                    width: menuBody.width - 2 * Theme.gap - 2 * menuBody.inset
                                    Text {
                                        renderType: Theme.pixelType ? Text.NativeRendering : Text.QtRendering
                                        antialiasing: !Theme.pixelType
                                        font.hintingPreference: Theme.pixelType ? Font.PreferFullHinting : Font.PreferDefaultHinting
                                        width: parent.width
                                        leftPadding: Theme.gap
                                        bottomPadding: Theme.xs
                                        text: menu.g ? menu.g.name : ""
                                        elide: Text.ElideRight
                                        color: Theme.dim
                                        font.pixelSize: Theme.fsCaption
                                        font.weight: Theme.wBold
                                        font.family: Theme.fam(text, Theme.families)
                                    }
                                    Repeater {
                                        model: dock.menuRows
                                        delegate: Rectangle {
                                            id: row
                                            required property var modelData
                                            required property int index
                                            readonly property bool current: (rowHover.hovered || dock.menuCurrent === index) && modelData.on
                                            width: col.width
                                            height: menuStyle.rowH(Theme.controlH)
                                            radius: menuStyle.radius(Theme.rSm)
                                            color: row.current && face.ownHighlight ? Theme.containerHigh : "transparent"
                                            opacity: modelData.on ? 1 : 0.5
                                            Accessible.role: Accessible.MenuItem
                                            Accessible.name: modelData.text
                                            // The look's row face (W53, row 591); the capsule above while the look leaves it.
                                            MenuRowFace {
                                                id: face
                                                anchors.fill: parent
                                                highlighted: row.current
                                                enabled: row.modelData.on
                                                margin: Theme.gap
                                            }
                                            Text {
                                                renderType: Theme.pixelType ? Text.NativeRendering : Text.QtRendering
                                                antialiasing: !Theme.pixelType
                                                font.hintingPreference: Theme.pixelType ? Font.PreferFullHinting : Font.PreferDefaultHinting
                                                anchors.verticalCenter: parent.verticalCenter
                                                x: Theme.gap + menuStyle.lead
                                                text: row.modelData.text
                                                color: face.ink(Theme.fg)
                                                font.pixelSize: Theme.fs
                                                font.family: Theme.fam(text, Theme.families)
                                            }
                                            HoverHandler { id: rowHover; onHoveredChanged: if (hovered) dock.menuCurrent = row.index }
                                            TapHandler { enabled: row.modelData.on; onTapped: row.modelData.run() }
                                        }
                                    }
                                    // Why Pin is inert, or why the write did not take (Shōjiki).
                                    Text {
                                        renderType: Theme.pixelType ? Text.NativeRendering : Text.QtRendering
                                        antialiasing: !Theme.pixelType
                                        font.hintingPreference: Theme.pixelType ? Font.PreferFullHinting : Font.PreferDefaultHinting
                                        visible: text !== ""
                                        width: parent.width
                                        leftPadding: Theme.gap
                                        topPadding: Theme.xs
                                        wrapMode: Text.Wrap
                                        text: dock.menuError !== "" ? dock.menuError
                                            : (dock.pinForcedBy !== "" ? I18n.tr("dock.menu.forced").replace("{by}", dock.pinForcedBy) : "")
                                        color: dock.menuError !== "" ? Theme.error : Theme.dim
                                        font.pixelSize: Theme.fsCaption
                                        font.family: Theme.fam(text, Theme.families)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
