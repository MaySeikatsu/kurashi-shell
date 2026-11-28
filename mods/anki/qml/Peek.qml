import QtQuick
import qs.core
import qs.kit
import "Anki.js" as A

// The Anki peek (W101, docs/ux/anki.md "peek:anki"): the cards due in Anki's three colours, reviewed today, the streak
// line, the decks that have cards due (up to four), and where Anki is ("Anki runs hidden, started by the shell · synced
// 12 min ago"; closed: the counts' age). The Stage draws it on hover or focus of the glance (K35); it watches only while
// it shows (Ma).
Item {
    id: pk
    required property var store
    required property var theme
    required property var i18n

    Watch { doc: "mod.anki"; active: pk.visible }
    readonly property var d: Store.docs["mod.anki"] || ({})
    readonly property var anki: d.anki || ({})
    readonly property var due: d.due || ({})
    property real now: Date.now()
    onVisibleChanged: if (visible) now = Date.now()
    function tr(k) { return I18n.tr(k) }

    implicitWidth: Math.max(300, Theme.fs * 24)
    implicitHeight: col.implicitHeight

    Column {
        id: col
        width: pk.implicitWidth
        spacing: Theme.gap
        Row {
            spacing: Theme.pad
            Text {
                text: (pk.due.total || 0) > 0 ? A.fill(pk.tr("mod-anki.ui.due"), { n: pk.due.total }) : pk.tr("mod-anki.ui.nothing_due")
                color: Theme.fg
                font.pixelSize: Theme.fs
                font.weight: Theme.wMedium
                font.family: Theme.fam(text, Theme.families)
            }
            Counts { visible: (pk.due.total || 0) > 0; counts: pk.due; size: Theme.fsLabel; anchors.verticalCenter: parent.verticalCenter }
        }
        Text {
            text: A.fill(pk.tr("mod-anki.ui.today"), { n: (pk.d.today || {}).reviewed || 0 })
            color: Theme.dim
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
        }
        Streak { width: parent.width; doc: pk.d }
        Repeater {
            model: (pk.d.decks || []).filter(function (x) { return x.new + x.learn + x.review > 0 }).slice(0, 4)
            Item {
                required property var modelData
                width: col.width
                height: Theme.fs + Theme.xs * 2
                Text {
                    x: modelData.depth * Theme.pad
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - x - cts.width - Theme.gap
                    elide: Text.ElideRight
                    text: modelData.short
                    color: Theme.fg
                    font.pixelSize: Theme.fsLabel
                    font.family: Theme.fam(text, Theme.families)
                }
                Counts { id: cts; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; counts: modelData; size: Theme.fsCaption }
            }
        }
        Text {
            width: parent.width
            wrapMode: Text.Wrap
            text: pk.anki.state === "ready"
                ? pk.tr("mod-anki.ui.where." + (pk.anki.by || "user") + (pk.anki.by === "shell" ? "." + (pk.anki.window || "hidden") : ""))
                  + ((pk.d.sync || {}).at_ms ? " · " + A.fill(pk.tr("mod-anki.ui.synced"), { age: A.ago(pk.d.sync.at_ms, pk.now, pk.tr) }) : "")
                : pk.tr("mod-anki.state." + (pk.anki.state || "closed"))
                  + (pk.due.at_ms ? " · " + A.fill(pk.tr("mod-anki.ui.counts_from"), { age: A.ago(pk.due.at_ms, pk.now, pk.tr) }) : "")
            color: Theme.dim
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
        }
    }
}
