pragma Singleton
import QtQuick
import Quickshell
import "roles.js" as Roles

// The screens and what each is for (docs/ux/mobile.md): `main` (apps open there), `companion` (the lower screen of a
// pair, null when single). Read from the compositor's outputs, as the desktop shell reads its screens; the user's word
// comes from the environment until the daemon has the setting (docs/CONTRACT-CHANGE.md 898, 899).
Singleton {
    id: root
    readonly property var env: Roles.parseScreens(Quickshell.env("KURASHI_MOBILE_SCREENS"))
    readonly property string insetText: Quickshell.env("KURASHI_MOBILE_INSETS") || ""
    readonly property var list: {
        var out = [], s = Quickshell.screens
        for (var i = 0; i < s.length; i++)
            out.push({ name: s[i].name, x: s[i].x, y: s[i].y, width: s[i].width, height: s[i].height,
                       dpr: s[i].devicePixelRatio, density: s[i].physicalPixelDensity })
        return out
    }
    property var roles: ({ main: "", companion: "" })
    // (the names only: a turned output is the same screen)
    signal rolesMoved()
    onListChanged: work()
    Component.onCompleted: work()
    function work() {
        var r = Roles.rolesOf(list, env, roles.main)
        if (r.main === roles.main && r.companion === roles.companion) return
        var had = roles.main !== "" || roles.companion !== ""
        roles = r
        if (had) rolesMoved()
    }
    function byName(name) {
        var s = Quickshell.screens
        for (var i = 0; i < s.length; i++) if (s[i].name === name) return s[i]
        return null
    }
    readonly property var main: { var l = list; return byName(roles.main) }
    readonly property var companion: { var l = list; return byName(roles.companion) }
    readonly property bool pair: main !== null && companion !== null
    // Where the shell's panels open: the lower screen of a pair, else the one screen.
    readonly property var panel: companion !== null ? companion : main
    function roleOf(name) { return name === roles.main ? "main" : name === roles.companion ? "companion" : "extra" }
    function classOf(w, h) { return Roles.classOf(w, h) }
    function insetsOf(name) { return Roles.insetsOf(insetText, name) }
}
