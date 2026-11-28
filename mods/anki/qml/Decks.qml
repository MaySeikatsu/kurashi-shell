import QtQuick
import qs.core
import qs.kit
import "Anki.js" as A

// The Decks tab (W101, docs/ux/anki.md): each deck with Anki's three counts, sub-decks indented under their parent, the
// deck the reviews take marked; Return or a click reviews that deck. Under them the streak and half a year of days.
// Up and Down move along the list. Empty collection: "No decks yet" and the way to Add.
Column {
    id: dk
    property var doc: ({})
    readonly property var decks: (doc.decks || []).filter(function (d) { return d.name !== "Default" || d.cards > 0 })
    spacing: Theme.pad
    function tr(k) { return I18n.tr(k) }
    function review(name) { Store.act("anki.review", { deck: name }, function () {}) }

    Text {
        visible: dk.decks.length === 0
        width: dk.width
        wrapMode: Text.Wrap
        text: dk.tr("mod-anki.ui.no_decks")
        color: Theme.dim
        font.pixelSize: Theme.fs
        font.family: Theme.fam(text, Theme.families)
    }
    Column {
        width: dk.width
        spacing: 1
        Repeater {
            id: list
            model: dk.decks
            Item {
                id: row
                required property var modelData
                required property int index
                readonly property int due: modelData.new + modelData.learn + modelData.review
                width: dk.width
                height: Math.round(Theme.controlH * 0.95)
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: modelData.name + ", " + A.fill(dk.tr("mod-anki.ui.due"), { n: due })
                Keys.onReturnPressed: dk.review(modelData.name)
                Keys.onEnterPressed: dk.review(modelData.name)
                Keys.onSpacePressed: dk.review(modelData.name)
                Keys.onDownPressed: { var n = list.itemAt(index + 1); if (n) n.forceActiveFocus() }
                Keys.onUpPressed: { var n = list.itemAt(index - 1); if (n) n.forceActiveFocus() }
                Rectangle {
                    anchors.fill: parent
                    radius: Theme.rSm
                    color: area.containsMouse || row.activeFocus ? Qt.alpha(Theme.fg, 0.06) : "transparent"
                }
                Text {
                    x: Theme.gap + row.modelData.depth * Theme.pad * 1.5
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - x - counts.width - Theme.pad * 2
                    elide: Text.ElideRight
                    text: row.modelData.short
                    color: row.due > 0 ? Theme.fg : Theme.dim
                    font.pixelSize: Theme.fs
                    font.weight: dk.doc.deck === row.modelData.name ? Theme.wMedium : Theme.wRegular
                    font.family: Theme.fam(text, Theme.families)
                }
                Counts {
                    id: counts
                    anchors.right: parent.right
                    anchors.rightMargin: Theme.gap
                    anchors.verticalCenter: parent.verticalCenter
                    counts: row.modelData
                    size: Theme.fsLabel
                }
                FocusRing { anchors.fill: parent; shown: row.activeFocus; corner: Theme.rSm }
                MouseArea {
                    id: area
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: dk.review(row.modelData.name)
                }
            }
        }
    }
    Streak { width: dk.width; doc: dk.doc; heat: true }
}
