import QtQuick
import qs.core
import qs.components
import ".."
import "../Anki.js" as A

// The Anki card on the desk (W101, K46; docs/ux/anki.md "desk:anki"): the cards due with Anki's three counts, the
// streak line and the last twelve weeks as a strip of days. The desk has no keyboard (K43): a click starts a review in
// the panel. Nothing known yet (Anki never read): the card takes no room. Visible = the desk is shown (Ma).
Item {
    required property var store
    required property var theme
    required property var i18n
    id: dc

    Watch { doc: "mod.anki" }
    readonly property var d: Store.docs["mod.anki"] || ({})
    readonly property var due: d.due || ({})
    readonly property bool shows: d.available === true && due.at_ms > 0
    function tr(k) { return I18n.tr(k) }

    width: parent ? parent.width : 300
    visible: shows
    implicitHeight: shows ? card.height : 0
    height: implicitHeight

    DeskCard {
        id: card
        width: dc.width
        MouseArea {
            width: parent.width
            height: body.implicitHeight
            cursorShape: Qt.PointingHandCursor
            onClicked: Store.act("anki.review", {}, function () {})
        }
        Column {
            id: body
            width: parent.width
            spacing: Theme.gap + 2
            Item {
                width: parent.width
                height: title.implicitHeight
                Text {
                    id: title
                    text: dc.tr("mod-anki.ui.name")
                    color: Theme.fg
                    font.pixelSize: Theme.fsLabel
                    font.weight: Theme.wMedium
                }
                Text {
                    anchors.right: parent.right
                    anchors.baseline: title.baseline
                    text: (dc.d.anki || {}).state === "ready" ? A.fill(dc.tr("mod-anki.ui.today"), { n: (dc.d.today || {}).reviewed || 0 })
                        : dc.tr("mod-anki.state." + ((dc.d.anki || {}).state || "closed"))
                    color: Theme.dim
                    font.pixelSize: Theme.fsCaption
                    font.family: Theme.fam(text, Theme.families)
                }
            }
            Row {
                spacing: Theme.pad
                Text {
                    text: String(dc.due.total || 0)
                    color: (dc.due.total || 0) > 0 ? Theme.fg : Theme.dim
                    font.pixelSize: Theme.fsDisplay
                    font.weight: Theme.wMedium
                    font.features: ({ "tnum": 1 })
                }
                Counts { anchors.verticalCenter: parent.verticalCenter; counts: dc.due; size: Theme.fsLabel }
            }
            Streak { width: parent.width; doc: dc.d; heat: true; weeks: 12 }
        }
    }
}
