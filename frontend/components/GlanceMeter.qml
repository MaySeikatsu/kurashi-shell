import QtQuick
import "../core"

// GlanceMeter (qs.kit, W118): a hairline under a glance's figure for its share of a scale (a heart rate, the day's
// limit). It hangs under the text it is put in and takes no room, so the figure stays on the bar's line.
Rectangle {
    id: gm
    property real share: 0
    property color ink: Theme.accent
    y: (parent ? parent.height : 0) - 1
    width: parent ? parent.width : 0
    height: 2
    radius: 1
    color: Qt.alpha(Theme.outline, 0.5)
    Rectangle {
        width: gm.share > 0 ? Math.max(2, parent.width * Math.min(1, gm.share)) : 0
        height: 2
        radius: 1
        color: gm.ink
    }
}
