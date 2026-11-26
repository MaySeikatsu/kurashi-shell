import QtQuick
import qs.core
import "Health.js" as H

// The daemon's notes as sentences (W100; `{k, a}` each: the key translated, its values filled). Each line hangs from a
// short rule in the figure's colour, so the words read as part of the instrument and not as a list of warnings.
Column {
    id: ns
    property var notes: []
    property color ink: Theme.dataColor(1)
    spacing: Theme.xs
    Repeater {
        model: ns.notes || []
        Item {
            required property var modelData
            width: ns.width
            height: line.implicitHeight
            Rectangle {
                y: Math.round(line.font.pixelSize * 0.6)
                width: Theme.gap
                height: 2
                radius: 1
                color: ns.ink
            }
            Text {
                id: line
                x: Theme.gap + Theme.xs + 2
                width: parent.width - x
                wrapMode: Text.Wrap
                text: H.note(modelData, I18n.tr)
                color: Theme.fg
                font.pixelSize: Theme.fsLabel
                font.family: Theme.fam(text, Theme.families)
            }
        }
    }
}
