import QtQuick
import Quickshell
import qs.core

// An app's name as the shell names it (W104): its desktop entry's, else the app id's last part, capitalised (as the
// daemon's own words say it); `?` is a window without an app id.
QtObject {
    property string app: ""
    readonly property var entry: app !== "" && app !== "?" ? DesktopEntries.heuristicLookup(app) : null
    readonly property string name: {
        if (app === "?") return I18n.tr("mod-screentime.ui.unnamed")
        if (entry && entry.name) return entry.name
        var last = app.split(".").pop().replace(/[-_]/g, " ")
        return last.charAt(0).toUpperCase() + last.slice(1)
    }
}
