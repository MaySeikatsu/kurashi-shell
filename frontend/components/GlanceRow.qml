import QtQuick
import "../core"

// GlanceRow (qs.kit, W118): a glance's parts — its mark, then its figure — beside each other in a bar and one over the
// other in a side bar (`vertical`), centred on each other. Hidden parts take no room. A ModWidget that names it
// (`glance: row`) takes its size from it.
Grid {
    property bool vertical: false
    anchors.centerIn: parent
    rows: vertical ? -1 : 1
    columns: vertical ? 1 : -1
    flow: vertical ? Grid.LeftToRight : Grid.TopToBottom
    spacing: vertical ? 1 : Theme.xs
    horizontalItemAlignment: Grid.AlignHCenter
    verticalItemAlignment: Grid.AlignVCenter
}
