pragma Singleton
import QtQuick
import Quickshell
import "../core"
import "."

// What an app's menu offers, on Home, in the drawer and on the Deck.
Singleton {
    // A task card's.
    function task(win, say) {
        var out = [{ icon: "open_in_new", glyph: "▸", text: I18n.tr("mobile.app.open"), run: function () { Nav.focusWindow(win.id, say) } }]
        if (Screens.pair)
            out.push({ icon: "swap_vert", glyph: "⇅", text: I18n.tr("mobile.tasks.move"), run: function () { Nav.moveToOther(win.id, win.output, say) } })
        out.push({ icon: "close", glyph: "✕", text: I18n.tr("mobile.close"), run: function () { Store.act("window.close", { id: win.id }, function (d, e) { if (e) say(Nav.errorText(e)) }) } })
        return out
    }
    function entries(app, output, say) {
        var out = [{ icon: "open_in_new", glyph: "▸", text: I18n.tr("mobile.app.open"), run: function () { Nav.launch(app.id, "", say) } }]
        if (Screens.pair)
            out.push({ icon: "splitscreen_bottom", glyph: "▾", text: I18n.tr("mobile.app.open_here"), run: function () { Nav.launch(app.id, Screens.roles.companion, say) } })
        var on = Apps.isPinned(app.id)
        out.push({ icon: on ? "remove" : "add", glyph: on ? "−" : "+", text: I18n.tr(on ? "mobile.app.remove" : "mobile.app.add"),
                   why: Apps.locked, run: function () { if (on) Apps.remove(app.id, say); else Apps.add(app.id, say) } })
        return out
    }
}
