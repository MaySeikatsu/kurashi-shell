import QtQuick
import qs.core
import qs.kit
import "Anki.js" as A

// The Anki glance (W101, docs/ux/anki.md "widget:anki"): the cards mark and the cards due in the review deck, the
// streak beside it with a flame (`glance_streak`), a small dot while a review runs. Anki closed: the last count known,
// dimmed, and its accessible name says from when; not installed or refusing: the mark alone in the dim ink. A click
// (Return, Enter, Space) starts a review in the panel — Anki is started when the settings allow. Compact: the count
// alone. Vertical (a side bar): mark over number. It watches `mod.anki` only while it shows (Ma).
ModWidget {
    id: w
    glance: row
    Watch { doc: "mod.anki"; active: w.visible }
    readonly property var d: Store.docs["mod.anki"] || ({})
    readonly property var anki: d.anki || ({})
    readonly property bool ready: anki.state === "ready"
    readonly property var due: d.due || ({})
    readonly property bool known: due.at_ms > 0
    readonly property int total: due.total || 0
    readonly property var streak: d.streak || ({})
    readonly property bool showStreak: !w.compact && (d.glance || {}).streak === true && (streak.days || 0) > 0
    function tr(k) { return I18n.tr(k) }
    // A click opens the reviewer, or puts the open panel away (as every module's glance does).
    readonly property bool open: (Store.docs["runtime.ui"] || {}).panel === "mod:anki:anki"
    function primary() {
        if (w.open) Store.act("mod.panel.open", { id: "anki", panel: "anki" }, function () {})
        else Store.act("anki.review", {}, function () {})
    }

    // The bar's fit (K112): one width whatever the room.
    readonly property real fullWidth: Theme.gap * 2 + row.implicitWidth
    readonly property real compactWidth: fullWidth
    onActivated: w.primary()
    Accessible.name: {
        var parts = [w.tr("mod-anki.ui.name")]
        if (w.known) parts.push(A.fill(w.tr("mod-anki.ui.due"), { n: w.total }))
        if (!w.ready) parts.push(w.tr("mod-anki.state." + (w.anki.state || "closed")))
        if (w.showStreak) parts.push(A.fill(w.tr(w.streak.today ? "mod-anki.ui.streak.on" : "mod-anki.ui.streak.keep"), { n: w.streak.days }))
        if (d.reviewing) parts.push(w.tr("mod-anki.ui.reviewing"))
        return parts.join(", ")
    }
    readonly property color ink: w.ready && w.total > 0 ? Theme.fg : Theme.dim

    GlanceRow {
        id: row
        vertical: w.vertical
        Icon { name: "style"; glyph: "▤"; color: w.d.reviewing ? Theme.accent : w.ink }
        GlanceText {
            visible: w.known
            text: String(w.total)
            color: w.ink
            opacity: w.ready ? 1 : Theme.staleOpacity
        }
        // The streak: a flame (lit once today's cards are done) and its days.
        Icon {
            visible: w.showStreak && !w.vertical
            name: "local_fire_department"
            glyph: "✦"
            size: Theme.iconSize - 3
            color: w.streak.today ? Theme.dataColor(3) : Theme.dim
        }
        GlanceText {
            visible: w.showStreak && !w.vertical
            text: String(w.streak.days || 0)
            color: w.streak.today ? Theme.fg : Theme.dim
        }
    }
}
