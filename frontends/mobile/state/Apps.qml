pragma Singleton
import QtQuick
import Quickshell
import "../core"
import "."
import "../components/bar/appicon.js" as AppIcons

// The apps Home shows: the favourites (`dock.pinned`, shared with the desktop's dock until the daemon has a list of its
// own, CONTRACT-CHANGE 898), else the most used ones the launcher answers with.
Singleton {
    id: apps
    readonly property var cfg: ((Store.docs["config"] || ({})).values || ({}))["dock.pinned"] || null
    readonly property var pinned: cfg && Array.isArray(cfg.value) ? cfg.value : []
    readonly property bool favourites: pinned.length > 0
    // Why the list cannot be changed now ("" when it can): a layer that holds it, or the dock's own switch.
    readonly property string locked: !cfg ? I18n.tr("mobile.error.offline")
        : cfg.forced_by ? I18n.tr("island.quick.forced").replace("{by}", String(cfg.forced_by))
        : cfg.reason ? words(cfg.reason) : ""
    function words(k) { var t = I18n.tr(String(k)); return t !== String(k) ? t : I18n.tr("mobile.home.locked") }

    property var used: []
    property bool asked: false
    function askUsed() {
        if (!Store.connected) return
        asked = true
        Store.query("launcher", "", function (rows, err) {
            if (err) return
            apps.used = rows.filter(function (r) { return r.kind === "app" })
            apps.askPaths()
        })
    }
    onUsedChanged: learn(used)
    // The pictures and the names (in the shell's language) the daemon found, by app id. A favourite that is not among the most used is asked for by its name, one
    // after the other (the launcher answers only the newest question).
    property var paths: ({})
    property var names: ({})
    property var tried: ({})
    function learn(rows) {
        var p = null, n = null
        for (var i = 0; i < rows.length; i++) {
            if (rows[i].kind === "app" && names[rows[i].id] !== rows[i].name) {
                if (n === null) n = Object.assign({}, names)
                n[rows[i].id] = rows[i].name
            }
            if (rows[i].kind === "app" && rows[i].icon_path && paths[rows[i].id] !== rows[i].icon_path) {
                if (p === null) p = Object.assign({}, paths)
                p[rows[i].id] = rows[i].icon_path
            }
        }
        if (p !== null) paths = p
        if (n !== null) names = n
    }
    onPinnedChanged: if (asked) askPaths()
    function askPaths() {
        for (var i = 0; i < pinned.length; i++) {
            var id = pinned[i], e = entry(id)
            if (paths[id] || tried[id] || !e) continue
            tried[id] = true
            Store.query("launcher", e.name, function (rows, err) { if (!err) apps.learn(rows); apps.askPaths() })
            return
        }
    }
    // The desktop entries fill in after the start: what was looked up is looked up again then.
    property int rev: 0
    Connections { target: DesktopEntries; function onApplicationsChanged() { apps.rev++ } }
    function entry(id) { return id ? AppIcons.entryFor(DesktopEntries, id) : null }
    // An app's name from a window's app id.
    function nameOf(appId) { var r = rev, e = entry(appId); return e ? names[e.id] || e.name : String(appId || "") || I18n.tr("tasks.peek.untitled") }
    readonly property var home: {
        var r = rev
        if (!favourites) return used.map(function (x) { return { id: x.id, name: x.name } })
        return pinned.map(function (id) {
            var e = apps.entry(id)
            return { id: id, name: apps.names[id] || (e ? e.name : id) }
        })
    }
    function isPinned(id) { return pinned.indexOf(id) >= 0 }
    function write(list, cb) {
        Store.apply([{ set: "dock.pinned", value: list }], function (errors) {
            if (!cb) return
            if (!errors || errors.length === 0) { cb(""); return }
            var c = String(errors[0].code || "")
            cb(c === "disconnected" ? I18n.tr("mobile.error.offline") : apps.words(c))
        })
    }
    // (the first favourite keeps what Home showed until then, so nothing vanishes from under the thumb)
    function add(id, cb) { if (!isPinned(id)) write(pinned.concat([id]), cb) }
    function remove(id, cb) { write(pinned.filter(function (x) { return x !== id }), cb) }
}
