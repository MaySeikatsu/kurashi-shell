import QtQuick
import Quickshell
import Quickshell.Io
import "core"
import "components"
import "pages"

// Settings app (K2): a separate, on-demand process; `qs -p settings`. Pages are generated from the daemon's
// `schema.settings` document (rule 3); this file lays out the chrome. `settings.window` (K63) picks the host: `window`, a
// normal xdg toplevel the compositor places and tiles, or `sheet`, a layer surface the app draws over the focused output
// (components/SheetHost.qml). The app's content is one item (`win`) that either host holds; switching the key while open
// moves that same item into the other host, so the page, the scroll position, the search and an open preview stay. No
// host maps before the config has arrived (a sheet must not flash up as a window first); without a daemon the window
// comes after a moment, with the disconnected veil. The process ends when the window closes or the sheet is dismissed.
// `KURASHI_SETTINGS_KEY=<key> qs -p settings` opens that setting's row at start; a running app takes the same link
// through `qs -p settings ipc call settings jump <key>`; `kurashi settings <key>` and the daemon action `settings.open
// {key}` do either for you (K32). A page link (I40, K65) works the same way: `KURASHI_SETTINGS_PAGE=<page>` at start,
// `ipc call settings page <page>` while open, `settings.open {page}` for either; `<page>` is a schema page id (`keys`) or
// `mod:<id>` for a mod's page.
ShellRoot {
    id: root
    ColorBlend {}
    readonly property bool configIn: Store.config.values !== undefined
    property bool waited: false
    Timer {
        interval: 1500
        running: !root.configIn && !root.waited
        onTriggered: root.waited = true
    }
    // The user's own host: "" until the config is in (or the daemon did not answer in time); then the key's value, live.
    readonly property string userHost: root.configIn ? (Store.valueOf("settings.window") === "sheet" ? "sheet" : "window")
        : (root.waited ? "window" : "")
    // W77 (K146; docs/ux/settings.md "In a sidebar"): a third host, `dock`, over a sidebar section's well while
    // `runtime.settings.dock` is there. A process the daemon started for the dock (`KURASHI_SETTINGS_DOCK=1`) has no window
    // of its own until one is asked for (`settings.open`, the dock's "Open in a window"); it ends a minute after the dock
    // went, so a slide or a scroll of the sidebar (each withdraws the dock for a moment) never restarts it.
    readonly property bool forDock: Quickshell.env("KURASHI_SETTINGS_DOCK") === "1"
    property bool userOpen: !forDock
    // The dock's "Show here" while the window holds the content (the window's own "Show here" clears it).
    property bool preferDock: false
    readonly property var dock: Store.runtime && Store.runtime.dock ? Store.runtime.dock : null
    // A dock that moves to another output is made anew there (a layer surface keeps the output it was mapped on).
    readonly property string dockOutput: dock ? String(dock.output) : ""
    // K171: the dock's sidebar was toggled out by a bind or an action (`runtime.ui.sidebar`, not pinned): the dock takes the
    // keyboard. Its side is the half of the output the dock stands in (the document names the rect, not the sidebar).
    Watch { doc: "runtime.ui"; active: root.dock !== null }
    readonly property bool dockKeys: {
        if (!root.dock || root.host !== "dock") return false
        var ui = Store.docs["runtime.ui"] || ({})
        if (typeof ui.sidebar !== "string" || ui.sidebar === "") return false
        if (typeof ui.sidebar_output === "string" && ui.sidebar_output !== root.dockOutput) return false
        if (Store.valueOf("sidebar." + ui.sidebar + ".visibility", root.dockOutput) === "always") return false
        var scr = null
        for (var i = 0; i < Quickshell.screens.length; i++) if (Quickshell.screens[i].name === root.dockOutput) scr = Quickshell.screens[i]
        if (!scr) return false
        var side = Number(root.dock.x) + Number(root.dock.width) / 2 < scr.width / 2 ? "left" : "right"
        return side === ui.sidebar
    }
    property bool dockMoving: false
    property string dockMadeOn: ""
    onDockOutputChanged: if (dockOutput !== "" && dockHost && dockMadeOn !== dockOutput) {
        dockMoving = true
        Qt.callLater(function () { root.dockMoving = false })
    }
    // Where the content is: the dock when only it is asked for (or it was asked to show here), else the user's host.
    readonly property string host: root.dock && (!root.userOpen || root.preferDock) ? "dock"
        : (root.userOpen ? root.userHost : "")
    onHostChanged: { if (host === "") Changes.putBack(); rehost() }
    function showUser(): void { root.userOpen = true; root.preferDock = false }
    // The user's window or sheet closed: the content goes to the dock when there is one, else the app ends.
    function closeUser(): void {
        if (root.dock) { root.userOpen = false; root.preferDock = false }
        else root.quit()
    }
    Timer {
        interval: 60000
        running: !root.userOpen && !root.dock && (Store.runtime !== null || root.waited)
        onTriggered: root.quit()
    }

    // Closing ends an open preview: the value it started from comes back, as Esc would do.
    property var sheetHost: null
    property var dockHost: null
    property Item windowSlot: null
    function slotFor(h: string): Item {
        if (h === "window") return root.windowSlot
        if (h === "sheet") return root.sheetHost ? root.sheetHost.slot : null
        if (h === "dock") return root.dockHost ? root.dockHost.slot : null
        return null
    }
    function rehost(): void {
        const s = root.slotFor(root.host)
        if (s && win.parent !== s) root.adopt(s)
    }
    function quit(): void { Changes.putBack(); Qt.quit() }
    // A host takes the content: the item moves into it with its state; the keyboard focus goes where it was (else to the
    // list, where typing starts a search).
    // The relief is made anew in each host (Theme.hosted): a Relief reads its layer window once it is in one, and a moved
    // item would keep the window it left (its tiles, place and output).
    function adopt(slot: Item): void {
        const had = win.Window.activeFocusItem
        Theme.hosted = false
        win.parent = slot
        Qt.callLater(function () {
            Theme.hosted = true
            // K171 (W102): a Settings that opens takes the keyboard on its list, where typing starts a search at once (the
            // first key goes into the search field). Not the field itself: its blinking caret would draw frames while Settings
            // stands still (Ma; the dock and sheet suites count them).
            if (had && root.inside(had)) had.forceActiveFocus()
            else keys.forceActiveFocus()
        })
    }
    // The sheet's (or the dock's) corners, which the content draws itself (header, sidebar, ground); square in a window.
    readonly property real cornerR: root.host === "sheet" && root.sheetHost ? root.sheetHost.radius
        : (root.host === "dock" && root.dockHost ? root.dockHost.radius : 0)
    function release(slot: Item): void { if (win.parent === slot) win.parent = null }
    function inside(item: Item): bool {
        for (var it = item; it; it = it.parent) if (it === win) return true
        return false
    }

    LazyLoader {
        active: root.userOpen && root.userHost === "window"
        FloatingWindow {
            // (the change of colour as a cross-fade, as in the shell's windows: components/ColorFade.qml)
            ColorFade {}
            title: I18n.tr("settings.ui.title")
            implicitWidth: 1040
            implicitHeight: 740
            minimumSize: Qt.size(640, 420)
            color: Theme.surface
            // I460: the chrome's wash over the window's ground (a sheet of its own from the window's corner, as the relief).
            Loader {
                anchors.fill: parent
                z: -1
                active: Theme.washOn
                sourceComponent: Wash { fill: Theme.surface }
            }
            // The material (K63): a window is not on the shell's continuous sheet (it has no place on the output the
            // shell knows), so its relief is a sheet of its own from its top-left corner (Light.originOf gives a window
            // without layer anchors the origin 0,0). One tile set for every Relief in it; the pointer lamp over it.
            property var tileSheet: windowTiles.item
            Loader {
                id: windowTiles
                active: Theme.texShell && Theme.texTilePx > 0
                sourceComponent: TileSheet {}
            }
            LightSense {}
            Component.onCompleted: { root.windowSlot = contentItem; root.rehost() }
            Component.onDestruction: { if (root.windowSlot === contentItem) root.windowSlot = null; root.release(contentItem) }
            // W77: the content is in the sidebar's dock; the window says so and can take it back.
            ElsewhereNote {
                anchors.fill: parent
                z: 10
                visible: root.host === "dock"
                text: I18n.tr("settings.dock.in_sidebar")
                onShowHere: root.preferDock = false
            }
            // The reveal starts on the first frame shown, as the sheet's opening (never half over before it is on screen).
            property bool revealGate: true
            Connections {
                target: contentItem.Window.window
                function onFrameSwapped() { if (revealGate) { revealGate = false; windowReveal.to = 1 } }
            }
            // Closed by the compositor or the user; a re-host to the sheet (the key changed first) does not end the app,
            // and with a dock the content goes there (W77).
            onVisibleChanged: if (!visible && root.userOpen && root.userHost === "window") root.closeUser()
        }
    }
    LazyLoader {
        active: root.userOpen && root.userHost === "sheet"
        SheetHost {
            id: sheet
            Component.onCompleted: { root.sheetHost = sheet; root.rehost() }
            Component.onDestruction: { if (root.sheetHost === sheet) root.sheetHost = null; root.release(sheet.slot) }
            onDismissed: root.closeUser()
        }
    }
    // W77 (K146): the dock over a sidebar section's well, while `runtime.settings.dock` is there.
    LazyLoader {
        active: root.dock !== null && !root.dockMoving
        DockHost {
            id: dockWin
            place: root.dock
            takeKeys: root.dockKeys
            Component.onCompleted: { root.dockHost = dockWin; root.dockMadeOn = root.dockOutput; root.rehost() }
            Component.onDestruction: { if (root.dockHost === dockWin) root.dockHost = null; root.release(dockWin.slot) }
            // The window (or sheet) holds the content: the dock says so; "Show here" moves it (a sheet, modal over the
            // whole output, closes instead of staying empty).
            ElsewhereNote {
                anchors.fill: parent
                z: 10
                radius: dockWin.radius
                visible: root.host !== "dock" && root.host !== ""
                text: I18n.tr("settings.dock.in_window")
                onShowHere: {
                    if (root.userHost === "sheet") root.userOpen = false
                    else root.preferDock = true
                }
            }
        }
    }

    // The content both hosts show (one instance; it has no window until a host adopts it).
    // Window mode (session 17, docs/ux/settings.md "Opening"): the compositor maps and animates the toplevel itself; inside
    // it the content arrives as on the sheet — fading in and sliding its last 12 px on the profile's motion (Glide). The
    // sheet does this for its own slot, so here only while the window hosts.
    Glide { id: windowReveal; to: 0 }
    readonly property real revealP: host === "window" ? Math.max(0, Math.min(1, windowReveal.value)) : 1

    Item {
        id: win
        anchors.fill: parent
        opacity: root.revealP
        transform: Translate { y: 12 * (1 - root.revealP) }
        readonly property bool sheet: root.host === "sheet"
        readonly property bool docked: root.host === "dock"
        // W77: narrow (a sidebar's dock, a narrow window): the search across the header, the pages in a drawer.
        readonly property bool compact: width > 0 && width < 720
        // The sidebar's width: as wide as its longest page name needs (I644: Japanese names were cut), 220 to 300 px.
        FontMetrics { id: navFm; font.family: Theme.fam(win.navNames.join(""), Theme.families); font.pixelSize: Theme.fs; font.weight: Theme.wBold }
        readonly property var navNames: navItems.filter(x => x.heading !== true).map(x => x.mod ? navName(x) : I18n.pageTitle(x.id, x.label))
        readonly property int navW: {
            let w = 0
            for (const n of navNames) w = Math.max(w, navFm.advanceWidth(n))
            // (the block's margins and inner gap, the icon's column, the row's end with a mod's dot)
            return Math.max(220, Math.min(300, Math.ceil(w) + 4 * Theme.gap + 2 * Theme.pad + 28 + 8))
        }
        property bool navShown: false
        onCompactChanged: navShown = false
        // Frames the host window has drawn (the settings test's idle check: none while open and still, Ma).
        property int frames: 0
        Connections {
            target: win.Window.window
            function onFrameSwapped() { win.frames++ }
        }
        // Esc that no control took (a field, a dropdown, a preview's put back take theirs first): the pages' drawer closes
        // first; then the sheet is dismissed, and a dock closes its sidebar (as the sidebar's own Esc); the window is
        // unchanged.
        Keys.onEscapePressed: event => {
            if (win.compact && win.navShown) { win.navShown = false; keys.forceActiveFocus() }
            else if (win.sheet) win.dismiss()
            else if (win.docked) { Changes.putBack(); Store.act("sidebar.close", {}) }
            else event.accepted = false
        }
        function dismiss(): void {
            Changes.putBack()
            if (root.sheetHost) root.sheetHost.close()
            else root.closeUser()
        }

        Shortcut {
            sequence: "Ctrl+F"
            onActivated: search.focusInput()
        }

        // "" = first schema page; "@changed", "@mods" and "@profiles" = the Changed view, the Mods and the profiles pages;
        // "@modnew" = the Mod Editor (W94), reached from the Mods page and listed under it.
        property string page: ""
        property string query: ""
        // I597: what the search field holds. The query follows it once the typing pauses, so a key press never waits for
        // the results to be made; anything else that sets the query (a jump, a link, the test) sets both at once.
        property string typed: ""
        function applyTyped(): void { typeTimer.stop(); if (win.query !== win.typed) win.query = win.typed }
        Timer { id: typeTimer; interval: 90; onTriggered: win.applyTyped() }
        property bool advanced: false
        property string output: ""
        readonly property var pages: Store.schema.pages || []
        readonly property string current: page !== "" ? page : (pages.length ? pages[0].id : "")
        readonly property bool searching: query.trim() !== ""
        readonly property bool special: current === "@changed" || current === "@mods" || current === "@profiles" || current === "@modnew"
        // The sidebar: the core pages keep their order, and each mod's page sits among them by name, before the first core
        // page that sorts after it (K25). Then Changed, Mods and Profiles. `mod` is a mod's id, "" otherwise.
        // A page's name in the nav: a mod's from its own strings (`mods.<id>.name`, I244), else the label it came with.
        function navName(x: var): string {
            if (x.mod !== undefined && x.mod !== "" && I18n.has("mods." + x.mod + ".name")) return I18n.tr("mods." + x.mod + ".name")
            return I18n.tr(x.label)
        }
        // W102 (docs/ux/settings-rework.md §3): the core pages under their groups' headings, in the schema's order (its
        // catalogue: `groups`, each page's `group`); then the Mods group — Manage mods, then each mod's page by name (a
        // page may name a group of its own one day: it then stands there); then Changed and Profiles. A heading is
        // `{heading: true}`: shown, never a tab stop or a page. `icon` is the page's (the catalogue's, a mod's manifest's).
        readonly property var navItems: {
            var strings = I18n.strings   // re-evaluated when the strings arrive
            var mods = Store.mods && Store.mods.mods ? Store.mods.mods : []
            var modIcon = function (id) {
                for (var i = 0; i < mods.length; i++) if (mods[i].id === id && mods[i].icon) return mods[i].icon
                return "extension"
            }
            var entryOf = function (x) {
                var mod = x.mod !== undefined ? x.mod : ""
                return { id: x.id, label: x.label, mod: mod, icon: mod !== "" ? modIcon(mod) : (x.icon || ""),
                         group: x.group || (mod !== "" ? "mods" : "") }
            }
            var nameOf = function (x) { return win.navName(x) }
            var groups = (Store.schema.groups || []).concat([{ id: "mods", label: "settings.group.mods" }])
            var entries = win.pages.map(entryOf)
            var out = []
            groups.forEach(function (g) {
                var inG = entries.filter(function (e) { return e.group === g.id })
                if (g.id === "mods") {
                    inG.sort(function (a, b) { return nameOf(a).localeCompare(nameOf(b)) })
                    inG.unshift({ id: "@mods", label: "settings.ui.mods_manage", mod: "", icon: "extension", group: "mods" })
                }
                if (!inG.length) return
                out.push({ id: "#" + g.id, label: g.label, mod: "", icon: "", heading: true })
                out = out.concat(inG)
            })
            // (a page no group names: after the groups, never lost)
            entries.forEach(function (e) {
                if (!groups.some(function (g) { return g.id === e.group })) out.push(e)
            })
            return out.concat([{ id: "@changed", label: "settings.ui.changed", mod: "", icon: "history" },
                               { id: "@profiles", label: "settings.ui.profiles", mod: "", icon: "person" }])
        }
        readonly property int changedCount: Store.changedEntries().length

        // A search hit was chosen (Enter, or a breadcrumb): leave the search, open the row's page (an advanced row needs the
        // advanced view) and bring the row into view. From the keyboard the focus goes to the row's control as well.
        function jump(pageId: string, row: var, byKeyboard: bool): void {
            // (W102: an Advanced row opens its own card's Advanced rows, not every page's)
            if (row.advanced && !win.advanced) settingsPages.revealAdvanced(row.key)
            win.query = ""
            win.page = pageId
            settingsPages.reveal(row.key, byKeyboard)
        }
        function jumpFirst(): void {
            win.applyTyped()
            if (!win.searching) return
            const h = settingsPages.firstHit()
            if (h) win.jump(h.pageId, h.row, true)
        }
        // A deep link: the row, on its page, in view. Unknown keys open nothing.
        function openKey(key: string): void {
            const h = Store.rowOf(key)
            if (h) win.jump(h.pageId, h.row, false)
        }
        // A page link (I40): `mod:<id>` names a mod's page (`mods.<id>` in the schema), anything else a page id. The page
        // opens at its top, out of a search; unknown pages open nothing (the daemon refuses them first).
        function pageIdOf(link: string): string {
            if (link === "mods.new") return "@modnew"
            if (link === "mods") return "@mods"
            const id = link.indexOf("mod:") === 0 ? "mods." + link.slice(4) : link
            return win.pages.some(function (x) { return x.id === id }) ? id : ""
        }
        function openPage(link: string): bool {
            const id = win.pageIdOf(link)
            if (id === "") return false
            win.query = ""
            win.page = id
            settingsPages.solo = ""
            settingsPages.pinKey = ""
            settingsPages.contentY = 0
            return true
        }
        // Leaving a page, searching or closing ends a preview (Changes): it is put back. A query the app cleared (a jump, a
        // page change) clears the field too, even while the field has the focus (its text follows the query only then).
        // I479: whether the open page's sections are listed in the sidebar: by its arrow, or while one section is shown
        // alone. Not remembered: every page starts closed.
        property bool navOpen: false
        onPageChanged: { Changes.putBack(); navOpen = false }
        onQueryChanged: {
            if (!typeTimer.running && typed !== query) typed = query
            if (query !== "") Changes.putBack()
            else search.clear()
        }

        // A deep link given at start is opened once the schema has arrived and a host holds the content (the row's place is
        // only known once the page is laid out at the host's size).
        property bool startKeyDone: false
        readonly property string startKey: Quickshell.env("KURASHI_SETTINGS_KEY") || ""
        function openStartKey(): void {
            if (!win.startKeyDone && win.startKey !== "" && win.parent !== null && win.width > 0
                    && Store.rowOf(win.startKey)) {
                win.startKeyDone = true
                win.openKey(win.startKey)
            }
        }
        // The same for a page link given at start (a key, if both were given, wins: it names a page too).
        property bool startPageDone: false
        readonly property string startPage: Quickshell.env("KURASHI_SETTINGS_PAGE") || ""
        function openStartPage(): void {
            if (!win.startPageDone && win.startKey === "" && win.startPage !== "" && win.parent !== null && win.width > 0
                    && win.pageIdOf(win.startPage) !== "") {
                win.startPageDone = true
                win.openPage(win.startPage)
            }
        }
        onParentChanged: { openStartKey(); openStartPage() }
        onWidthChanged: { openStartKey(); openStartPage() }
        Connections {
            target: Store
            function onSchemaChanged() { win.openStartKey(); win.openStartPage() }
        }

        // Test/automation hook: `qs -p settings ipc call settings <fn> ...`. Goes through the same paths as the controls
        // (Store, Changes, page selection), so it exercises the real UI.
        IpcHandler {
            target: "settings"
            function goto(id: string): void { win.page = id; win.query = "" }
            function find(q: string): void { win.query = q }
            // I597: how many hits a search shows and how many it found ("30/214").
            function searchCount(): string { return Object.keys(settingsPages.shownHits).length + "/" + settingsPages.hitCount }
            function set(key: string, json: string): void {
                Store.setValue(key, JSON.parse(json), win.output)
            }
            function output(name: string): void { win.output = name }
            // The page on screen: its id ("bar", "appearance", "@changed", …).
            function current(): string { return win.current }
            // Settings as a sheet (K63): the host in use — for the sheet its rectangle on the output, as
            // "sheet x,y WxH on <output> WxH" —, the page's scroll position, and the frames drawn so far (idle check).
            function host(): string {
                // W77: the dock as "dock <x>,<y> WxH on <output>" (the window's size as mapped).
                const d = root.dockHost
                if (root.host === "dock" && d) {
                    const p = d.place || {}
                    return "dock " + p.x + "," + p.y + " " + Math.round(d.width) + "x"
                        + Math.round(d.height) + " on " + (d.screen ? d.screen.name : "?")
                }
                const h = root.sheetHost
                if (!h) return root.host
                const f = h.frame
                return "sheet " + f.x + "," + f.y + " " + f.width + "x" + f.height + " on "
                    + (h.screen ? h.screen.name : "?") + " " + h.width + "x" + h.height
            }
            // The height the window needs to show the open page whole (settings/shots.sh).
            function pageHeight(): int { return Math.ceil(win.height - settingsPages.height + settingsPages.contentHeight) }
            function scrollY(): string { return "" + Math.round(settingsPages.contentY) }
            function scroll(y: int): void { settingsPages.pinKey = ""; settingsPages.contentY = y }
            function frames(): string { return "" + win.frames }
            // Start-up state for the deep link test: the key the environment named, and whether it was opened.
            function dbg(): string {
                return "startKey=" + win.startKey + ",done=" + win.startKeyDone + ",schemaPages=" + win.pages.length
                    + ",rowOf=" + (Store.rowOf(win.startKey) ? "yes" : "no")
                    + ",startPage=" + win.startPage + ",pageDone=" + win.startPageDone
            }
            function advanced(on: bool): void { win.advanced = on }
            function preview(name: string): void { win.page = "@profiles"; profiles.select(name) }
            // (the daemon's `settings.open` asks these of a running app: each shows the user's own host, W77 — a process
            // that runs only for a sidebar's dock has none yet)
            function jump(key: string): void { root.showUser(); win.openKey(key) }
            // A page link (I40): `keys`, `mod:<id>`; the daemon's `settings.open {page}` calls it on a running window.
            function page(link: string): void { root.showUser(); win.openPage(link) }
            function open(): string { root.showUser(); if (!root.inside(win.Window.activeFocusItem)) keys.forceActiveFocus(); return win.current }
            // W77 tests: whether the user's host is open, the dock's "Show here" asked for, and the drawer of a narrow host.
            function userOpen(): string { return root.userOpen ? "true" : "false" }
            function showHere(): void { if (root.host === "dock") root.preferDock = false; else if (root.dock) root.preferDock = true }
            function compact(): string { return win.compact ? (win.navShown ? "drawer" : "true") : "false" }
            function drawer(on: bool): void { win.navShown = on && win.compact }
            function query(): string { return win.query }
            function mod(id: string, on: bool): void { modsPage.setEnabled(id, on) }
            // I593: the switch's own path (asks before a mod with a program goes on), the mod it asks about, the answer.
            function modWish(id: string, on: bool): void { modsPage.wish(id, on) }
            function modAsking(): string { return modsPage.asking }
            function modAnswer(yes: bool): void { modsPage.answer(yes) }
            // I592: what a switched-on mod waits for, empty when nothing.
            function modWaits(id: string): string { const m = Store.modEntry(id); return m && m.state !== "invalid" ? modsPage.waits(m) : "" }
            function modLoad(id: string): void { modsPage.load(id) }
            function modUnload(id: string): void { modsPage.unload(id) }
            // Mod Editor test (W94): the page's state as JSON, "none" while it is not shown.
            function modNew(): string { return modNewPage.item ? modNewPage.item.state() : "none" }
            // The Mods page's check of a mod (W94): its report as JSON, {"error": text}, or "none" before a Check.
            function modCheck(id: string): string { const c = modsPage.checks[id]; return c ? JSON.stringify(c.report || { error: c.error }) : "none" }
            // Mod pages test (K25): the sidebar's entries in order, as ids; the core pages keep theirs.
            function navOrder(): string { return win.navItems.filter(function (x) { return !x.heading }).map(function (x) { return x.id }).join(",") }
            // W102: the sidebar's group headings in order (`look,shell,system,mods`).
            function navGroups(): string { return win.navItems.filter(function (x) { return x.heading }).map(function (x) { return x.id.slice(1) }).join(",") }
            // W102: a card's "More settings" line (`<page>.<section>`), as a click; and what the open page's Open button does.
            function moreSettings(id: string): string { const l = settingsPages.findNamed(settingsPages.contentItem, "more:" + id); if (!l) return "none"; l.activated(); return l.text }
            function pageOpen(): string { const b = settingsPages.findNamed(settingsPages.contentItem, "page-open"); if (!b || !b.visible) return "none"; settingsPages.openSurface(); return b.label }
            function pageOpenError(): string { return settingsPages.openError }
            // Dropdown test (I9): opens the dropdown of a row on this page, as Enter does on its focus.
            function openChoice(key: string): void { settingsPages.openControl(key) }
            // Mods test (B8): the refusal line a row shows, empty when none is shown.
            function modRefusal(id: string): string { return modsPage.failures[id] ? modsPage.failures[id].text : "" }
            // Mods test (B8): requests the daemon has not answered yet (a mod's enable is answered once it runs).
            function unanswered(): int { return Object.keys(Store.pending).length }
            // Keyboard test: the control that has keyboard focus: its objectName, else its accessible name.
            function focused(): string {
                const f = keys.Window.activeFocusItem
                if (!f) return "(none)"
                return f.objectName || f.Accessible.name || ("(" + f.toString() + ")")
            }
            // Keyboard test: put focus back on the list, where Tab starts walking the window.
            function focusList(): void { keys.forceActiveFocus() }
            // History test (K27): the Undo/Redo state the header shows, and the same click as Undo's.
            function undoState(): string {
                return "undo=" + (Store.canUndo ? "on" : "off") + ",redo=" + (Store.redoShown ? "on" : "off")
            }
            function undo(): void { Store.undo() }
            // Profiles test: the names the Profiles page lists now.
            function profileNames(): string { return profiles.profiles.map(function (x) { return x.name }).join(",") }
            // Preview test (UX brief, settings 3): the open preview as "key=value" ("none" when there is none), and the same
            // Enter and Esc as the buttons.
            function previewState(): string {
                const s = Changes.session
                return s === null ? "none" : (s.key + "=" + JSON.stringify(s.shown))
            }
            function keep(): void { Changes.keep() }
            function putBack(): void { Changes.putBack() }
            // Changed view test: how many settings differ from the defaults.
            function changed(): string { return "" + win.changedCount }
            // Invalid input (UX brief, States): the refusal a row shows under its control, "" when none.
            function rowError(key: string): string { return Store.rowErrors[key] || "" }
            // Held-back values (I64 (3)): the user value a forced layer keeps out of effect, as JSON, or "none".
            function held(key: string): string { const h = Store.heldUserOf(key, ""); return h ? JSON.stringify(h.value) : "none" }
            // Section cards (K48 (5)): the cards the page shows, as "page.section", in order.
            function sections(): string { return settingsPages.cardNames().join(",") }
            // I464: the sidebar's sections of the open page: show one alone ("" = all), the one in view, the one shown alone.
            function showSection(id: string): void { settingsPages.showSection(id) }
            function sectionInView(): string { return settingsPages.sectionId }
            function soloSection(): string { return settingsPages.solo }
            // I479 tests: the sidebar's sections listed or not, the push against a section's end, the list's scroll.
            function navOpen(): string { return win.navOpen ? "true" : "false" }
            function sectionPush(): string { return String(Math.round(settingsPages.push)) }
            function navScroll(): string { return Math.round(navFlick.contentY) + "/" + Math.round(Math.max(0, navFlick.contentHeight - navFlick.height)) }
            // Theme export (K49): each app the status under the row lists, as name:state (written, included, missing,
            // error), "none" while the document is not there; and the copy result of an app ("copied", "error", "none").
            function exportState(): string {
                const d = Store.docs["svc.theme_export"]
                if (!d || !Array.isArray(d.targets)) return "none"
                return d.targets.map(function (t) {
                    return t.name + ":" + (t.error ? "error" : !t.include ? "written" : (t.include.present ? "included" : "missing"))
                }).join(",")
            }
            function exportCopied(name: string): string { return settingsPages.copyState(name) }
            // Keys (K64): the binds file as `state:include` (written:missing, written:included, managed, foreign,
            // unsupported, off, error; "none" before the document), one shortcut row as JSON (recording, a pending
            // Replace "combo>key", the notice, whether the compositor's shortcuts are inhibited, the lines under it), a
            // bind's state as the daemon says it, and the include line's copy result.
            function keysState(): string {
                const d = Store.docs["svc.keys"]
                if (!d || !d.state) return "none"
                return d.state + (d.state === "written" ? ":" + (d.include && d.include.present ? "included" : "missing") : "")
            }
            function keysRow(key: string): string { return settingsPages.keysRow(key) }
            function keyBind(key: string): string {
                const d = Store.docs["svc.keys"]
                const b = d && Array.isArray(d.binds) ? d.binds.find(function (x) { return x.key === key }) : null
                return b ? b.state + (b.config ? ":" + b.config : "") : "none"
            }
            function keysCopied(): string { return settingsPages.keysCopied() }
            // Appearance (W29, K53): a card picked (JSON value; a style or a look by its action), the category chips of a
            // row and the open one, a chip opened, the "differs from the style" line and its Reset, and a scroll to a
            // named item (a block, "block:<key>"; the line, "differs").
            function pick(key: string, json: string): void { settingsPages.pick(key, JSON.parse(json)) }
            function categories(key: string): string { return settingsPages.categories(key) }
            function openCategory(key: string): string { return settingsPages.openCategory(key) }
            function category(key: string, id: string): void { settingsPages.openCategoryOf(key, id) }
            function differs(): string { return settingsPages.differs() }
            function resetToStyle(): void { settingsPages.resetToStyle() }
            function scrollTo(name: string): void { settingsPages.scrollTo(name) }
            function appearance(): string { return JSON.stringify(Store.theme.appearance || null) }
            // The output picker's names (I241: no "*" alias), the edge Settings › Layout shows, and whether an item named so is on
            // the page (the layout screen's strips, radio and selectors).
            function outputs(): string { return Store.outputNames().join(",") }
            function layoutEdge(): string { return settingsPages.layoutEdge }
            function present(name: string): string { return settingsPages.present(name) ? "yes" : "no" }
            // Settings › Motion's preview stage (W59.6b, `stage <cmd> <arg>`): `state` (JSON), `toggle <class>`, `play <class> <open|close>`,
            // `at <class> <p>` (held at p of an opening), `release`, `speed <1|0.5|0.25>`, `compare <1|0>`, `rest`, `card`, `rect`
            // (the card's rect in the window). "none" off the page.
            function stage(cmd: string, arg: string): string {
                const pv = settingsPages.motionPreview()
                if (!pv) return "none"
                const a = arg.split(" ")
                if (cmd === "toggle") pv.toggle(a[0])
                else if (cmd === "play") pv.play(a[0], a[1] || "open")
                else if (cmd === "at") { pv.select(a[0]); pv.scrubTo(Number(a[1])) }
                else if (cmd === "release") pv.letGo(0)
                else if (cmd === "compare") pv.compare(a[0] === "1")
                else if (cmd === "rest") pv.rest()
                else if (cmd === "card") return JSON.stringify(pv.cardRect())
                else if (cmd === "rect") return JSON.stringify(pv.stageRect())
                return pv.state()
            }
        }

        // The material (K63; K59, K61): the shell's own Relief (linked from frontend/), under each opaque surface's content —
        // the ground first, then the header, the output strip, the sidebar and the section cards (SectionCard) each on
        // their fill — or, when the material runs through text and icons (`texture.text`), one layer over all of it
        // (`textRelief` below). The sheet's corners are the content's own (`root.cornerR`): the host does not clip it, since
        // an offscreen clip would move the relief off the shell's sheet.
        Loader {
            anchors.fill: parent
            active: Theme.surfaceRelief
            sourceComponent: Relief { radius: root.cornerR }
        }

        Column {
            id: keys
            anchors.fill: parent
            opacity: Store.live ? 1 : Theme.staleOpacity
            // Typing on the list starts a search (Ctrl+F does the same from anywhere).
            focus: true
            Keys.onPressed: event => {
                const printable = event.text.length === 1 && event.text >= " " && event.text !== "\x7f"
                if (printable && (event.modifiers & ~Qt.ShiftModifier) === 0) {
                    win.query += event.text
                    search.focusInput()
                    event.accepted = true
                }
            }

            // --- header ------------------------------------------------------------------------
            Rectangle {
                id: header
                width: parent.width
                // (W77, narrow: a second row under the search for Undo, Redo, Advanced and the notice)
                height: win.compact ? 52 + 40 : 52
                color: Theme.container
                topLeftRadius: root.cornerR
                topRightRadius: root.cornerR
                // I460: the wash on the header, as on every ground of Settings.
                Loader {
                    anchors.fill: parent
                    active: Theme.washOn
                    sourceComponent: Wash { topLeftRadius: root.cornerR; topRightRadius: root.cornerR; fill: Theme.container }
                }
                Loader {
                    anchors.fill: parent
                    active: Theme.surfaceRelief
                    sourceComponent: Relief { topLeftRadius: root.cornerR; topRightRadius: root.cornerR }
                }
                // The sheet has no title bar: its own close button sits at the header's end (UX brief: Esc, the backdrop
                // or this button).
                // W77: in the sidebar's dock, the key at the header's end opens Settings in its own window (the sidebar's
                // close takes the dock away; Esc closes the sidebar).
                Button {
                    id: popOutButton
                    objectName: "dock-pop-out"
                    visible: win.docked
                    anchors.right: parent.right
                    anchors.rightMargin: Theme.pad
                    y: (52 - height) / 2
                    width: height
                    label: Theme.iconFamily !== "" ? "" : "⧉"
                    accessibleName: I18n.tr("settings.dock.pop_out")
                    onClicked: root.showUser()
                    Icon {
                        visible: Theme.iconFamily !== ""
                        anchors.centerIn: parent
                        name: "open_in_new"
                        size: Theme.fs + 4
                        color: Theme.fg
                    }
                }
                Button {
                    id: closeButton
                    objectName: "sheet-close"
                    visible: win.sheet
                    anchors.right: parent.right
                    anchors.rightMargin: Theme.pad
                    y: (52 - height) / 2
                    width: height
                    label: Theme.iconFamily !== "" ? "" : "✕"
                    accessibleName: I18n.tr("settings.sheet.close")
                    onClicked: win.dismiss()
                    Label {
                        visible: Theme.iconFamily !== ""
                        anchors.centerIn: parent
                        font.family: Theme.iconFamily
                        font.pixelSize: Theme.fs + 6
                        text: "close"
                    }
                }
                Row {
                    id: headRow
                    x: Theme.pad
                    y: Theme.pad
                    width: parent.width - Theme.pad - (win.sheet || win.docked ? closeButton.width + 2 * Theme.pad : Theme.pad)
                    height: 52 - 2 * Theme.pad
                    spacing: Theme.gap
                    // W77, narrow: the pages' drawer (the navigation is not beside the page there).
                    Button {
                        id: pagesButton
                        objectName: "pages-drawer"
                        visible: win.compact
                        anchors.verticalCenter: parent.verticalCenter
                        width: height
                        label: Theme.iconFamily !== "" ? "" : "☰"
                        accessibleName: I18n.tr("settings.ui.pages")
                        primary: win.navShown
                        onClicked: win.navShown = !win.navShown
                        Icon {
                            visible: Theme.iconFamily !== ""
                            anchors.centerIn: parent
                            name: "menu"
                            size: Theme.fs + 4
                            color: win.navShown ? Theme.fgOnAccent : Theme.fg
                        }
                    }
                    Label {
                        visible: !win.compact
                        anchors.verticalCenter: parent.verticalCenter
                        font.pixelSize: Theme.fsTitle
                        text: I18n.tr("settings.ui.title")
                    }
                    TextField {
                        id: search
                        anchors.verticalCenter: parent.verticalCenter
                        width: win.compact ? Math.max(120, headRow.width - pagesButton.width - Theme.gap) : 260
                        label: I18n.tr("settings.ui.search")
                        value: win.typed
                        placeholder: I18n.tr("settings.ui.search")
                        // An emptied field ends the search at once; text waits for the pause (I597).
                        onTyping: t => { win.typed = t; if (t.trim() === "") win.applyTyped(); else typeTimer.restart() }
                        onSubmitted: win.jumpFirst()
                        escapeTaken: win.query !== "" || win.typed !== ""
                        onEscaped: { win.typed = ""; win.applyTyped(); search.clear(); keys.forceActiveFocus() }
                    }
                }
                    // Undo, Redo, Advanced and the notice: after the search, or on a second row under it when narrow.
                    Row {
                        id: tools
                        x: win.compact ? Theme.pad : headRow.x + search.x + search.width + Theme.gap
                        y: win.compact ? 52 - Theme.pad / 2 + (40 - height) / 2 : (52 - height) / 2
                        width: Math.max(0, (win.compact ? header.width - Theme.pad : headRow.x + headRow.width) - x)
                        height: Theme.controlH
                        spacing: Theme.gap
                    // Undo and redo are on while the daemon's config.history says there is something to take back. Redo
                    // stays off after a preview was put back: its step is the cancelled preview (Changes).
                    Button {
                        anchors.verticalCenter: parent.verticalCenter
                        label: I18n.tr("settings.ui.undo")
                        enabled: Store.live && Store.canUndo
                        onClicked: Store.undo()
                    }
                    Button {
                        anchors.verticalCenter: parent.verticalCenter
                        label: I18n.tr("settings.ui.redo")
                        enabled: Store.live && Store.redoShown
                        onClicked: Store.redo()
                    }
                    Row {
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: Theme.gap
                        Label {
                            height: Theme.controlH
                            verticalAlignment: Text.AlignVCenter
                            text: I18n.tr("settings.ui.advanced")
                        }
                        Item {
                            width: 40
                            height: Theme.controlH
                            Toggle {
                                anchors.verticalCenter: parent.verticalCenter
                                label: I18n.tr("settings.ui.advanced")
                                checked: win.advanced
                                onToggled: v => win.advanced = v
                            }
                        }
                    }
                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.max(0, parent.width - x - Theme.pad)
                        elide: Text.ElideRight
                        color: Store.notice !== "" || !Store.live ? Theme.error : Theme.dim
                        text: !Store.live ? I18n.tr("settings.ui.disconnected") : Store.notice
                    }
                    }
            }

            Item {
                id: bodyRow
                width: parent.width
                height: parent.height - header.height

                // --- sidebar -----------------------------------------------------------------
                // Framed as the section cards are (session 17, docs/ux/settings.md): inset by the gap, the card radius,
                // the chrome's outline (a hairline where it has none) and its hard shadow along the shadow vector.
                // W77, narrow: no room beside the page — the same block is a drawer over it (the pages key, Esc or a page
                // picked closes it; a click beside it too).
                Item {
                    width: win.compact ? 0 : win.navW
                    height: parent.height
                    z: 1
                    MouseArea {
                        visible: win.compact && win.navShown
                        width: bodyRow.width
                        height: parent.height
                        onClicked: win.navShown = false
                        Rectangle { anchors.fill: parent; color: Theme.scrim; opacity: 0.5 }
                    }
                    RoundBox {
                        visible: (Theme.sinkX !== 0 || Theme.sinkY !== 0) && navFace.visible
                        x: navFace.x + Theme.sinkX
                        y: navFace.y + Theme.sinkY
                        width: navFace.width
                        height: navFace.height
                        radius: navFace.radius
                        color: Theme.line
                    }
                    RoundBox {
                    id: navFace
                    visible: !win.compact || win.navShown
                    x: Theme.gap
                    y: Theme.gap
                    width: win.compact ? Math.min(240, bodyRow.width - 3 * Theme.gap) : parent.width - 2 * Theme.gap
                    // (a click on the drawer's free part never reaches the page under it)
                    MouseArea { anchors.fill: parent; enabled: win.compact }
                    height: parent.height - 2 * Theme.gap - Theme.shadowDy
                    radius: Theme.rLg
                    color: Theme.container
                    surface: true
                    border.width: Theme.edgeTorn ? 0 : (Theme.outlineW > 0 ? Theme.outlineW : 1)
                    border.color: Theme.outlineW > 0 ? Theme.line : Theme.containerHigh
                    Loader {
                        anchors.fill: parent
                        anchors.margins: navFace.border.width
                        active: Theme.surfaceRelief
                        sourceComponent: Relief { radius: Math.max(0, navFace.radius - navFace.border.width) }
                    }
                    // I479 (the user: "it's not possible to scroll it and that makes it impossible to reach some options"):
                    // the list scrolls (wheel, touchpad; the keyboard brings the focused entry into view), with a thin bar
                    // while there is more than fits.
                    Flickable {
                        id: navFlick
                        objectName: "navFlick"
                        anchors.fill: parent
                        anchors.margins: Theme.gap
                        clip: true
                        contentWidth: width
                        contentHeight: navCol.implicitHeight
                        boundsBehavior: Flickable.StopAtBounds
                        KineticWheel { view: navFlick }
                        FocusFollow { view: navFlick }
                        Rectangle {
                            parent: navFlick
                            visible: navFlick.contentHeight > navFlick.height + 1
                            x: navFlick.width - 3
                            y: navFlick.height * navFlick.contentY / Math.max(1, navFlick.contentHeight)
                            width: 3
                            height: Math.max(24, navFlick.height * navFlick.height / Math.max(1, navFlick.contentHeight))
                            radius: 1.5
                            color: Theme.dim
                            opacity: 0.45
                        }
                    Column {
                        id: navCol
                        width: navFlick.width
                        spacing: 2
                        Repeater {
                            model: win.navItems
                            delegate: Column {
                                id: navEntry
                                required property var modelData
                                required property int index
                                width: parent.width
                                spacing: 2
                                // A separator before the views that are not pages (Changed, Mods, Profiles).
                                Item {
                                    visible: navEntry.modelData.id === "@changed"
                                    width: parent.width
                                    height: visible ? Theme.gap + 1 : 0
                                    Rectangle {
                                        anchors.bottom: parent.bottom
                                        width: parent.width
                                        height: 1
                                        color: Theme.containerHigh
                                    }
                                }
                                // W102: a group's heading (Look, Shell, System, Mods): words, not a tab stop.
                                Text {
                                    visible: navEntry.modelData.heading === true
                                    objectName: "group:" + navEntry.modelData.id.slice(1)
                                    width: parent.width
                                    // (from the type, not from implicitHeight: an elided Text's follows its height, a loop)
                                    height: visible ? Math.ceil(Theme.fsCaption * 1.5) + 2 + (navEntry.index > 0 ? Theme.gap : 0) : 0
                                    verticalAlignment: Text.AlignBottom
                                    leftPadding: Theme.pad
                                    bottomPadding: 2
                                    renderType: Theme.pixelType ? Text.NativeRendering : Text.QtRendering
                                    elide: Text.ElideRight
                                    color: Theme.dim
                                    font.family: Theme.fam(text, Theme.families)
                                    font.pixelSize: Theme.fsCaption
                                    font.weight: Theme.wBold
                                    font.capitalization: Font.AllUppercase
                                    font.letterSpacing: 0.6
                                    text: I18n.tr(navEntry.modelData.label)
                                    Accessible.role: Accessible.Heading
                                    Accessible.name: text
                                }
                                RoundBox {
                                    id: entry
                                    visible: navEntry.modelData.heading !== true
                                    readonly property bool on: !win.searching && navEntry.modelData.id === (win.current === "@modnew" ? "@mods" : win.current)
                                    // A mod's page (K25) shows its state: a filled dot = on, a hollow ring = loaded, off.
                                    // The shape carries it; the colour (color.status.*) only repeats it.
                                    readonly property bool isMod: navEntry.modelData.mod !== ""
                                    readonly property bool modOn: isMod && Store.modOn(navEntry.modelData.mod)
                                    readonly property string shownName: isMod ? win.navName(navEntry.modelData)
                                        : navEntry.modelData.id === "@changed" ? I18n.fmt("settings.ui.changed_count", { n: win.changedCount })
                                        : I18n.pageTitle(navEntry.modelData.id, navEntry.modelData.label)
                                    function open(): void { win.page = navEntry.modelData.id; win.query = ""; settingsPages.showSection(""); win.navShown = false }
                                    width: parent.width
                                    height: Theme.controlH + 4
                                    // Concentric with the window's corner across the column's margin (I269: the user's
                                    // "left bar of the menu"); a pill at most.
                                    radius: Math.min(height / 2, Theme.nested(Theme.rLg, Theme.gap))
                                    // The tonal plate of the open page (I51); keycap chrome outlines it.
                                    color: on ? Theme.selected : (navHover.hovered ? Theme.containerHigh : "transparent")
                                    border.width: on && Theme.outlineW > 0 ? Theme.outlineW : 0
                                    border.color: Theme.line
                                    HoverHandler { id: navHover }
                                    // A Material Symbols icon per page: the schema catalogue's, a mod's manifest's (W102, I573).
                                    readonly property string icon: navEntry.modelData.icon || ""
                                    activeFocusOnTab: true
                                    Keys.onReturnPressed: event => { entry.open(); event.accepted = true }
                                    Keys.onEnterPressed: event => { entry.open(); event.accepted = true }
                                    Keys.onSpacePressed: event => { entry.open(); event.accepted = true }
                                    // I479: Right lists the open page's sections, Left folds them away (as a tree's arrow keys).
                                    Keys.onRightPressed: event => { if (entry.on && entry.hasSubs) win.navOpen = true; event.accepted = entry.on }
                                    Keys.onLeftPressed: event => { if (entry.on) { win.navOpen = false; settingsPages.showSection("") } event.accepted = entry.on }
                                    readonly property bool hasSubs: on && !win.special && navEntry.modelData.mod === "" && settingsPages.navSections.length > 1
                                    Accessible.role: Accessible.PageTab
                                    Accessible.name: isMod
                                        ? I18n.fmt("settings.ui.mod_nav", { name: shownName, state: I18n.tr(modOn ? "settings.ui.on" : "settings.ui.off") })
                                        : shownName
                                    // The selected page is a tonal pill with a bold label, so the choice is not colour alone.
                                    Label {
                                        id: navIcon
                                        visible: Theme.iconFamily !== "" && entry.icon !== ""
                                        x: Theme.pad
                                        anchors.verticalCenter: parent.verticalCenter
                                        font.family: Theme.iconFamily
                                        font.pixelSize: Theme.fs + 6
                                        font.variableAxes: ({ "FILL": entry.on ? 1 : 0 })
                                        color: entry.on ? Theme.fgOnSelected : Theme.dim
                                        text: entry.icon
                                    }
                                    // A mod's state (K25), at the row's end since W102 (I573: its icon stands in front): a filled
                                    // dot = on, a ring = loaded, off. The shape carries it; the colour only repeats it. Without the
                                    // icon font it stands in front, as before.
                                    Rectangle {
                                        id: modDot
                                        objectName: "moddot:" + navEntry.modelData.mod
                                        visible: entry.isMod
                                        x: navIcon.visible ? parent.width - Theme.pad - width - (fold.visible ? fold.width : 0) : Theme.pad
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: navIcon.visible ? 8 : 10
                                        height: width
                                        radius: width / 2
                                        color: entry.modOn ? Theme.statusOn : "transparent"
                                        border.width: navIcon.visible ? 1.5 : 2
                                        border.color: entry.modOn ? Theme.statusOn : Theme.statusOff
                                    }
                                    Label {
                                        x: navIcon.visible ? Theme.pad + 28 : (entry.isMod ? Theme.pad + 18 : Theme.pad)
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: parent.width - x - Theme.pad - (entry.isMod && navIcon.visible ? modDot.width + Theme.gap : 0)
                                        elide: Text.ElideRight
                                        color: entry.on ? Theme.fgOnSelected : Theme.dim
                                        font.weight: entry.on ? Theme.wBold : Theme.wMedium
                                        text: entry.shownName
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: entry.open()
                                    }
                                    // The arrow: lists the page's sections under it, or folds them away (I479).
                                    Item {
                                        id: fold
                                        objectName: "fold:" + navEntry.modelData.id
                                        visible: entry.hasSubs
                                        width: 26
                                        height: parent.height
                                        anchors.right: parent.right
                                        Text {
                                            anchors.centerIn: parent
                                            renderType: Theme.pixelType ? Text.NativeRendering : Text.QtRendering
                                            color: Theme.fgOnSelected
                                            font.family: Theme.iconFamily !== "" ? Theme.iconFamily : Theme.fam("▾", Theme.families)
                                            font.pixelSize: Theme.fs + 4
                                            text: Theme.iconFamily !== "" ? (subs.shown ? "expand_less" : "expand_more") : (subs.shown ? "▴" : "▾")
                                        }
                                        TapHandler {
                                            onTapped: {
                                                if (subs.shown) { win.navOpen = false; settingsPages.showSection("") }
                                                else win.navOpen = true
                                            }
                                        }
                                    }
                                    FocusRing {
                                        anchors.fill: parent
                                        shown: entry.activeFocus
                                        corner: entry.radius
                                    }
                                }
                                // I464 (docs/ux/settings-sections.md): the open page's sections, under it. The one in view
                                // is marked; a click shows that section alone, a click on the page shows all of it again.
                                Column {
                                    id: subs
                                    // (listed by the arrow, or while one of them is shown alone: I479)
                                    readonly property bool shown: entry.on && !win.special && navEntry.modelData.mod === ""
                                        && (win.navOpen || settingsPages.solo !== "")
                                    // (a page of one section has nothing to choose between)
                                    readonly property var list: shown && settingsPages.navSections.length > 1 ? settingsPages.navSections : []
                                    visible: list.length > 0
                                    width: parent.width
                                    spacing: 0
                                    Repeater {
                                        model: subs.list
                                        delegate: Item {
                                            id: sub
                                            required property var modelData
                                            readonly property bool here: settingsPages.sectionId === modelData.id
                                            objectName: "sub:" + modelData.id
                                            width: subs.width
                                            height: Theme.controlH - 6
                                            activeFocusOnTab: true
                                            Accessible.role: Accessible.PageTab
                                            Accessible.name: modelData.title
                                            function open(): void { settingsPages.showSection(modelData.id); win.navShown = false }
                                            Keys.onReturnPressed: event => { sub.open(); event.accepted = true }
                                            Keys.onEnterPressed: event => { sub.open(); event.accepted = true }
                                            Keys.onSpacePressed: event => { sub.open(); event.accepted = true }
                                            HoverHandler { id: subHover }
                                            Rectangle {
                                                anchors.fill: parent
                                                anchors.leftMargin: Theme.pad + 8
                                                radius: Theme.rSm
                                                color: subHover.hovered ? Theme.containerHigh : "transparent"
                                            }
                                            // The mark of the section in view: a short bar, and a bolder name (not colour alone).
                                            Rectangle {
                                                x: Theme.pad + 12
                                                anchors.verticalCenter: parent.verticalCenter
                                                width: 3
                                                height: sub.here ? parent.height - 10 : 0
                                                radius: 1.5
                                                color: Theme.accent
                                            }
                                            Text {
                                                renderType: Theme.pixelType ? Text.NativeRendering : Text.QtRendering
                                                x: Theme.pad + 24
                                                anchors.verticalCenter: parent.verticalCenter
                                                width: parent.width - x - Theme.pad
                                                elide: Text.ElideRight
                                                color: sub.here ? Theme.fg : Theme.dim
                                                font.weight: sub.here ? Theme.wBold : Theme.wRegular
                                                font.pixelSize: Theme.fsCaption + 1
                                                font.family: Theme.fam(text, Theme.families)
                                                text: sub.modelData.title
                                            }
                                            MouseArea { anchors.fill: parent; onClicked: sub.open() }
                                            FocusRing { anchors.fill: parent; anchors.leftMargin: Theme.pad + 8; shown: sub.activeFocus; corner: Theme.rSm }
                                        }
                                    }
                                }
                            }
                        }
                        // K151 (session 33): which kurashi this is — the daemon's version (the `daemon` document), at the end of the pages.
                        Text {
                            width: parent.width
                            topPadding: Theme.pad
                            leftPadding: Theme.gap
                            renderType: Theme.pixelType ? Text.NativeRendering : Text.QtRendering
                            color: Theme.dim
                            font.pixelSize: Theme.fsCaption
                            font.family: Theme.fam(text, Theme.families)
                            readonly property var d: Store.docs["daemon"] || ({})
                            visible: !!d.version
                        Component.onCompleted: Store.watch("daemon")
                        Component.onDestruction: Store.unwatch("daemon")
                            text: I18n.tr("settings.ui.version").replace("{v}", String(d.version || ""))
                            Accessible.role: Accessible.StaticText
                            Accessible.name: text
                        }
                    }
                    ScrollEdge { view: navFlick }
                    }
                }
                }

                // --- content -----------------------------------------------------------------
                Item {
                    x: win.compact ? 0 : win.navW
                    width: parent.width - (win.compact ? 0 : win.navW)
                    height: parent.height
                    // --- output picker: over the pages that have per-output rows (W117; it stood over every page) ---
                    Item {
                        id: outputStrip
                        visible: settingsPages.visible && settingsPages.perOutput && Store.outputNames().length > 0
                        width: parent.width
                        height: visible ? Theme.controlH + Theme.gap : 0
                        // (narrow: the outputs run off the end rather than over the page)
                        clip: win.compact
                        Row {
                            x: Theme.pad
                            y: Theme.gap
                            spacing: Theme.gap
                            Label {
                                anchors.verticalCenter: parent.verticalCenter
                                dim: true
                                text: I18n.tr("settings.ui.output")
                            }
                            Segmented {
                                anchors.verticalCenter: parent.verticalCenter
                                choices: [{ value: "", label: "settings.ui.all_outputs" }].concat(
                                    Store.outputNames().map(function (n) { return { value: n, label: n } }))
                                current: win.output
                                onPicked: v => win.output = v
                                onPreviewed: v => win.output = v
                                cancellable: false
                            }
                        }
                    }
                    SettingsPages {
                        id: settingsPages
                        anchors.fill: parent
                        anchors.topMargin: outputStrip.height
                        visible: win.searching || !win.special
                        pageId: win.current
                        query: win.query
                        showAdvanced: win.advanced
                        output: win.output
                        onJumpRequested: (targetPage, row, byKeyboard) => win.jump(targetPage, row, byKeyboard)
                        onPageRequested: id => win.page = id
                        // W102: what a page opened is on screen; a sheet steps aside (it is modal over it).
                        onSurfaceOpened: if (root.host === "sheet") root.closeUser()
                    }
                    ChangedPage {
                        id: changedPage
                        anchors.fill: parent
                        visible: !win.searching && win.current === "@changed"
                        onJumpRequested: (targetPage, row) => win.jump(targetPage, row, false)
                    }
                    ModsPage {
                        id: modsPage
                        anchors.fill: parent
                        visible: !win.searching && win.current === "@mods"
                        onNewRequested: win.page = "@modnew"
                    }
                    // Nothing while it is not the page (its budget, docs/ux/mod-editor.md): each visit starts fresh.
                    Loader {
                        id: modNewPage
                        anchors.fill: parent
                        active: win.current === "@modnew"
                        visible: !win.searching
                        sourceComponent: ModEditorPage {
                            onLeave: { win.page = "@mods"; modsPage.focusNew() }
                            onPageRequested: link => win.openPage(link)
                        }
                    }
                    ProfilesPage {
                        id: profiles
                        anchors.fill: parent
                        visible: !win.searching && win.current === "@profiles"
                    }
                    // Session 32 (the user: the scroll edges' blur "should apply to all scroll views"): each page's cut
                    // edge blends out as the shell's lists do (K142; a page that fits draws as it is).
                    ScrollEdge { view: settingsPages; startInset: settingsPages.stickyOn ? settingsPages.stickyH + Theme.gap : 0 }
                    ScrollEdge { view: changedPage }
                    ScrollEdge { view: modsPage }
                    ScrollEdge { view: modNewPage.item }
                    ScrollEdge { view: profiles }
                }
            }
        }
        // `texture.text`: the relief lies over everything Settings draws, text and icons included, as the shell's blocks
        // do in that mode (the surfaces' own reliefs are off then).
        Loader {
            anchors.fill: parent
            active: Theme.textRelief
            sourceComponent: Relief { radius: root.cornerR }
        }
    }
}
