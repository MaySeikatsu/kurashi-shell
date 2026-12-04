import QtQuick
import qs.core
import qs.components
import ".."
import "../Anki.js" as A

// The Anki card on the desk (W101, K46; docs/ux/anki.md "desk:anki"): the cards due with Anki's three counts, the
// streak line and the last twelve weeks as a strip of days. The desk has no keyboard (K43): a click starts a review in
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
        Column {
            width: parent.width
            spacing: Theme.gap + 2
            Row {
                width: parent.width
                spacing: Theme.gap
                Text {
                    id: name
                    font.pixelSize: Theme.fsLabel
                    font.weight: Theme.wMedium
                    color: Theme.fg
                    text: I18n.tr("mod-anki.ui.name")
                }
                Text {
                    width: parent.width - name.width - Theme.gap
                    horizontalAlignment: Text.AlignRight
                    elide: Text.ElideLeft
                    font.pixelSize: Theme.fsCaption
                    font.family: Theme.fam(text, Theme.families)
                    color: Theme.dim
                    text: dc.anki.state === "ready" ? A.fill(I18n.tr("mod-anki.ui.today"), { n: (dc.d.today || {}).reviewed || 0 })
                        : I18n.tr("mod-anki.state." + (dc.anki.state || "closed"))
                }
            }
            Row {
                spacing: Theme.pad
                Text {
                    font.pixelSize: Theme.fsDisplay
                    font.weight: Theme.wMedium
                    font.features: ({ "tnum": 1 })
                    color: (dc.due.total || 0) > 0 ? Theme.fg : Theme.dim
                    text: String(dc.due.total || 0)
                }
                Counts { anchors.verticalCenter: parent.verticalCenter; counts: dc.due; size: Theme.fsLabel }
            }
            Streak { width: parent.width; doc: dc.d; heat: true; weeks: 12 }
        }
        TapHandler { onTapped: Store.act("anki.review", {}, function () {}) }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
    }
}
