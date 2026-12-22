import QtQuick
import qs.core
import qs.kit

// Bar widget of the tasks mod (docs/ux/tasks.md, Design): a checklist icon, and the open count next to it (under it on a
// side bar) when `mods.tasks.bar_count` is on. A click (Return, Enter, Space) opens the panel. A file that cannot be read
// shows "!" in place of the count, and the accessible name says why. Visible = subscribed (Ma).
ModWidget {
    id: w
    glance: row

    property bool live: visible
    Watch { doc: "mod.tasks"; active: w.live }

    readonly property var d: Store.docs["mod.tasks"] || ({})
    readonly property bool loaded: Store.docs["mod.tasks"] !== undefined && d.state !== undefined
    readonly property bool failed: d.state === "error"
    readonly property var cfg: (Store.docs["config"] && Store.docs["config"].values) || ({})
    readonly property bool showCount: cfg["mods.tasks.bar_count"] !== undefined && cfg["mods.tasks.bar_count"].value === true
    readonly property int open: d.open || 0
    readonly property string countText: !loaded ? "" : failed ? "!" : String(open)

    function fill(s, vars) {
        return String(s).replace(/\{(\w+)\}/g, function (m, k) { return vars[k] !== undefined ? String(vars[k]) : m })
    }
    function openPanel() { Store.act("mod.panel.open", { id: "tasks", panel: "tasks" }) }

    // B48 (docs/ux/bar-fit.md, the widget's fit): compact — a crowded bar — the checklist alone; the count stays the
    // accessible name. The widths from metrics (a hidden text is not laid out).
    readonly property bool countOn: w.showCount && w.countText !== ""
    TextMetrics { id: countM; text: w.countText; font: count.font }
    readonly property real compactWidth: checkIcon.implicitWidth + Theme.gap * 2
    readonly property real fullWidth: compactWidth + (countOn ? Theme.xs + Math.ceil(countM.advanceWidth) : 0)
    onActivated: w.openPanel()
    Accessible.name: !loaded ? I18n.tr("mod-tasks.loading")
        : failed ? I18n.tr(d.reason || "mod-tasks.error.read")
        : fill(I18n.tr("mod-tasks.a11y.widget"), { n: open })

    GlanceRow {
        id: row
        vertical: w.vertical
        Icon { id: checkIcon; name: "checklist"; glyph: "☑"; color: w.failed ? Theme.error : Theme.fg }
        GlanceText {
            id: count
            visible: w.countOn && !w.compact
            text: w.countText
            color: w.failed ? Theme.error : Theme.fg
        }
    }
}
