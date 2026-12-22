import QtQuick
import qs.core
import qs.components
import ".."
import "../Anki.js" as A

// The Anki card on the desk (W101, K46; docs/ux/anki.md "desk:anki"): the cards due with Anki's three counts, the
// streak line and the last weeks, as many as fit, as a strip of days. The desk has no keyboard (K43): a click starts a review in
// the panel. Nothing known yet (Anki never read): the card takes no room. Visible = the desk is shown (Ma).
Item {
    id: dc
    required property var store
    required property var theme
    required property var i18n
    readonly property var d: Store.docs["mod.anki"] || ({})
    readonly property var due: d.due || ({})
    readonly property var anki: d.anki || ({})
    readonly property bool shows: d.available === true && due.at_ms > 0
    width: parent ? parent.width : 300
    visible: shows
    implicitHeight: shows ? card.height : 0
    height: implicitHeight
    Watch { doc: "mod.anki" }

    DeskCard {
        id: card
        width: dc.width
        title: I18n.tr("mod-anki.ui.name")
        aside: dc.anki.state === "ready" ? A.fill(I18n.tr("mod-anki.ui.today"), { n: (dc.d.today || {}).reviewed || 0 })
            : I18n.tr("mod-anki.state." + (dc.anki.state || "closed"))
        opens: true
        onOpened: Store.act("anki.review", {}, function () {})
        Column {
            width: parent.width
            spacing: Theme.gap + 2
            Row {
                spacing: Theme.pad
                Label {
                    font.pixelSize: Theme.fsDisplay
                    font.weight: Theme.wMedium
                    font.features: ({ "tnum": 1 })
                    color: (dc.due.total || 0) > 0 ? Theme.fg : Theme.dim
                    text: String(dc.due.total || 0)
                }
                Counts { anchors.verticalCenter: parent.verticalCenter; counts: dc.due; size: Theme.fsLabel }
            }
            Streak { width: parent.width; doc: dc.d; heat: true; weeks: Math.max(12, Math.floor((width + 2) / 14)) }
        }
    }
}
