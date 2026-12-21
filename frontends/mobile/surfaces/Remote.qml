import QtQuick
import Quickshell
import Quickshell.Io
import "../core"
import "../state"

// `qs -p <folder> ipc call mobile <function>`: what the daemon has no action for yet (docs/CONTRACT-CHANGE.md 901), and what
// the tests read. Nothing here says a word the user typed.
Item {
    IpcHandler {
        target: "mobile"
        function tasks(): void { Nav.toggleTasks() }
        function home(): void { Nav.home() }
        function page(name: string): void { Nav.deckPage = name }
        function state(): string {
            var up = {}
            for (var i = 0; i < Nav.sheets.length; i++) up[Nav.sheets[i].name] = Math.round(Nav.sheets[i].value * 100) / 100
            return JSON.stringify({ roles: Screens.roles, screens: Screens.list.map(function (s) { return [s.name, s.width, s.height, s.dpr, s.density, Screens.classOf(s.width, s.height)] }),
                sheets: up, shadePage: Nav.shadePage, controlPage: Nav.controlPage, deckPage: Nav.deckPage, query: Nav.drawerQuery.length,
                keys: Touch.keys, connected: Store.connected, docs: Object.keys(Store.wanted).filter(function (d) { return Store.wanted[d] > 0 }).sort() })
        }
        // The press areas under 44 px of what is on screen, by surface.
        function small(): string {
            var out = {}
            for (var n in Register.items) { var l = Touch.small(Register.items[n]); if (l.length > 0) out[n] = l }
            return JSON.stringify(out)
        }
        function focus(): string {
            var out = []
            for (var n in Register.items) Touch.each(Register.items[n], function (it) { if (it.activeFocus) out.push([n, it.Accessible.name]) })
            return JSON.stringify(out)
        }
    }
}
