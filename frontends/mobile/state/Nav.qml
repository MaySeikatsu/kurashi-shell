pragma Singleton
import QtQuick
import Quickshell
import "../core"
import "../core/mods.js" as Mods
import "."

// What is open and where, and the ways between Home, the apps and the panels. The daemon owns what it knows
// (`runtime.ui` names the open panel; opening and closing are its actions): this maps it to the mobile surfaces. Only
// Tasks and the Deck's page are the view's own, until `runtime.ui` has a place for them (docs/CONTRACT-CHANGE.md 901).
Singleton {
    id: nav
    readonly property var ui: Store.docs["runtime.ui"] || ({})
    readonly property var ws: Store.docs["svc.workspaces"] || ({})

    readonly property SheetState shade: SheetState {
        name: "shade"
        onAsk: open => nav.tell(open ? (nav.shadePage === "notices" ? "notifications.center" : "quick.toggle") : "ui.close", {}, nav.shade)
        onUpChanged: if (!up) nav.controlPage = ""
    }
    readonly property SheetState drawer: SheetState {
        name: "drawer"
        onAsk: open => nav.tell(open ? "launcher.toggle" : "ui.close", {}, nav.drawer)
        onUpChanged: if (!up) { nav.drawerKeys = false; nav.drawerQuery = "" }
    }
    readonly property SheetState session: SheetState {
        name: "session"
        onAsk: open => nav.tell(open ? "session.menu" : "ui.close", {}, nav.session)
    }
    readonly property SheetState card: SheetState {
        name: "card"
        onAsk: open => { if (!open) nav.tell("ui.close", {}, nav.card) }
        onUpChanged: if (!up) nav.cardPanel = ""
    }
    readonly property SheetState tasks: SheetState {
        name: "tasks"
        onAsk: open => { nav.tasksOpen = open; nav.sync() }
    }
    readonly property var sheets: [shade, drawer, session, card, tasks]
    readonly property bool anyUp: shade.up || drawer.up || session.up || card.up || tasks.up
    readonly property bool anyOpen: shade.target || drawer.target || session.target || card.target || tasks.target

    property string shadePage: "tiles"      // what the shade opens at: "tiles" | "notices"
    property bool drawerKeys: false         // the drawer opens with its keyboard (its field was pressed)
    property string drawerQuery: ""         // the drawer's words (kept through a turn of the screen)
    property string firstText: ""           // what was typed on Home, for the drawer's field
    property string controlPage: ""         // the control whose page is open
    property string cardPanel: ""           // the panel the card shows, kept while it closes
    property string cardFace: ""
    property bool tasksOpen: false
    property string deckPage: "apps"
    property bool deckDimmed: false         // the lower screen rests: a dark clock, its status bar with it
    property bool deckHolds: false          // the Deck's page stands for the daemon's open panel

    function tell(action, args, sheet) {
        Store.act(action, args, function (done, err) { if (err && sheet) sheet.refused() })
    }
    // A daemon's refusal as a line of text: its own key when it has one, never raw.
    function errorText(err) {
        var k = err && err.msg ? String(err.msg) : "", t = k === "" ? "" : I18n.tr(k)
        if (t !== "" && t !== k) return t
        return I18n.tr(k === "disconnected" ? "mobile.error.offline" : "mobile.error.failed")
    }

    onUiChanged: sync()
    // The screen first, then the word: a sheet's window is made on the right output at once.
    function set(sheet, want) {
        if (want && !sheet.want && !sheet.byHand) sheet.screen = Screens.panel
        if (sheet.want !== want) sheet.want = want
    }
    function sync() {
        var p = String(ui.panel || ""), side = String(ui.sidebar || "")
        var notes = p === "notifications" || side === "left", open = p === "quick" || side === "right" || notes
        if (open) {
            if (!shade.want) shadePage = notes ? "notices" : "tiles"
            else if (notes !== (shadePage === "notices") && p !== "") shadePage = notes ? "notices" : "tiles"
            if (!shade.want && !shade.byHand && deckOn) { deckPage = notes ? "notices" : "controls"; deckHolds = true }
        } else deckHolds = false
        set(shade, open && !deckHolds)
        set(drawer, ui.launcher === true)
        set(session, p === "session")
        var ref = Mods.panelOf(p)
        var c = p === "island" || p === "tray" || ref !== null
        if (c) { cardPanel = p; cardFace = String(ui.face || "") }
        set(card, c)
        if (tasksOpen && (open || c || p === "session" || ui.launcher === true) && !tasks.pulling) tasksOpen = false
        set(tasks, tasksOpen)
        // The look's own editor stands on the desktop's stage: here it is a page of Settings.
        if (p.indexOf("appearance") === 0) {
            Store.act("ui.close", {}, function () { Store.act("settings.open", { page: "appearance" }) })
        }
    }

    // The Deck's page, by a tab, a swipe or a key. The daemon's panel it stood for is closed then.
    function showPage(name) {
        deckPage = name
        if (deckHolds && ((name !== "controls" && name !== "notices") || (name === "notices") !== (shadePage === "notices"))) Store.act("ui.close")
        if (name !== "controls") controlPage = ""
    }

    // ---- opening and closing ----
    function openShade(page) { shadePage = page || "tiles"; if (!shade.up) shade.screen = Screens.panel; shade.send(true) }
    function openDrawer(withKeys) { drawerKeys = withKeys === true; if (!drawer.up) drawer.screen = Screens.panel; drawer.send(true) }
    function openSession() { Store.act("session.menu") }
    function openTasks() {
        if (deckOn) { closeAll(); deckPage = "tasks"; return }
        if (ui.panel || ui.launcher || ui.sidebar) Store.act("ui.close")
        if (!tasks.up) tasks.screen = Screens.panel
        tasksOpen = true
        sync()
    }
    function toggleTasks() { if (tasks.target) closeAll(); else openTasks() }
    function closeAll() {
        tasksOpen = false
        if (ui.panel || ui.launcher || ui.sidebar || shade.target || drawer.target || session.target || card.target) {
            for (var i = 0; i < sheets.length; i++) if (sheets[i] !== tasks && sheets[i].target) sheets[i].asking = 0
            Store.act("ui.close", {}, function (done, err) { for (var j = 0; j < sheets.length; j++) sheets[j].refused() })
        }
        sync()
    }

    // ---- the screens ----
    function windowsOn(name) { return (ws.tasks || ({}))[name] || [] }
    function awake(name) { return windowsOn(name).length === 0 }
    readonly property bool deckOn: Screens.pair && awake(Screens.roles.companion)
    onDeckOnChanged: if (!deckOn && deckHolds) Store.act("ui.close")
    // The screen the gesture bar acts on: a pair's lower one while an app is there, else main.
    function appScreen(name) { return Screens.pair && awake(name) ? Screens.roles.main : name }

    // Home is the output's empty workspace. niri always has one; sway makes one when it is asked for a new number.
    function goHome(name, then) {
        var outs = ws.outputs || ({}), l = outs[name] || [], done = function (d, err) { if (then) then(err) }
        if (awake(name) && l.some(function (x) { return x.focused })) { if (then) then(null); return }
        for (var i = l.length - 1; i >= 0; i--)
            if (l[i].occupied === false) { Store.act("workspace.focus", { id: l[i].id }, done); return }
        var top = 0
        for (var o in outs) for (var j = 0; j < outs[o].length; j++) top = Math.max(top, Number(outs[o][j].idx) || 0)
        var make = function () { Store.act("workspace.focus", { idx: top + 1 }, done) }
        // (a new number opens on the focused output)
        if (l.length > 0 && Screens.pair) Store.act("workspace.focus", { id: l[l.length - 1].id }, make)
        else make()
    }
    function home(name) {
        if (anyOpen) closeAll()
        goHome(name || Screens.roles.main || Screens.roles.companion)
    }
    // An app opens on main's empty workspace; `cb(text)` gets the refusal, "" when it started.
    function launch(id, name, cb) {
        goHome(name || Screens.roles.main || Screens.roles.companion, function (err) {
            if (err) { if (cb) cb(errorText(err)); return }
            Store.act("launcher.launch", { id: id }, function (done, e) {
                if (cb) cb(e ? errorText(e) : "")
                if (!e) closeAll()
            })
        })
    }
    function windowOf(name) {
        var l = windowsOn(name)
        for (var i = 0; i < l.length; i++) if (l[i].focused) return l[i]
        return l.length > 0 ? l[0] : null
    }
    // The previous (-1) or next (1) window of that screen; it does not wrap round.
    function sideways(name, dir) {
        var all = (ws.windows || []).filter(function (x) { return x.output === name })
        if (all.length === 0) return false
        var cur = windowOf(name), at = -1
        for (var i = 0; i < all.length; i++) if (cur && all[i].id === cur.id) at = i
        var to = at < 0 ? (dir < 0 ? all.length - 1 : 0) : at + dir
        if (to < 0 || to >= all.length) return false
        Store.act("window.focus", { id: all[to].id })
        return true
    }
    function focusWindow(id, cb) {
        Store.act("window.focus", { id: id }, function (done, err) { if (cb) cb(err ? errorText(err) : ""); if (!err) closeAll() })
    }
    function otherScreen(name) {
        return !Screens.pair ? "" : name === Screens.roles.main ? Screens.roles.companion : Screens.roles.main
    }
    function moveToOther(id, from, cb) {
        var l = (ws.outputs || ({}))[otherScreen(from)] || [], to = null
        for (var i = 0; i < l.length; i++) if (l[i].occupied === false) to = l[i]
        if (to === null && l.length > 0) to = l[l.length - 1]
        if (to === null) { if (cb) cb(I18n.tr("mobile.error.failed")); return }
        Store.act("window.move", { id: id, workspace: to.id }, function (done, err) { if (cb) cb(err ? errorText(err) : "") })
    }
    // A screen came or went: the open panels close, then the roles are what they are.
    Connections {
        target: Screens
        function onRolesMoved() { nav.closeAll(); nav.deckPage = "apps" }
    }
}
