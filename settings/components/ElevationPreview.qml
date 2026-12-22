import QtQuick
import "../core"

// Under Elevation (W57, K78, docs/ux/shadows.md "Elevation"): a card of the look in effect lifted by the elevation in
// effect — the daemon's `elevation.*` tokens through the shell's own Elevation (level 3, a card), so it shows the mode,
// the strength and the direction (away from the light under follow) as they are, and nothing under off (Shōjiki: the
// line beside it says why). Decorative: the rows carry the values, so it is left out of the accessibility tree. Static:
// it changes only with the theme.
Flow {
    id: ep
    objectName: "elevation-preview"
    readonly property real room: ep.parent ? ep.parent.width : 420
    // (a narrow window has the words under the picture)
    readonly property bool wide: ep.room >= 400
    width: ep.room - 8
    spacing: Theme.pad
    Accessible.ignored: true
    Item {
        width: 160 + 2 * 48
        height: 72 + 2 * 48
        Rectangle {
            anchors.fill: parent
            radius: Theme.rLg
            color: Theme.containerHigh
        }
        Item {
            id: card
            x: 48
            y: 48
            width: 160
            height: 72
            Elevation { anchors.fill: parent; radius: Theme.rLg; level: 3 }
            Rectangle {
                anchors.fill: parent
                radius: Theme.rLg
                color: Theme.panel
                border.width: Theme.outlineW > 0 ? Theme.outlineW : 1
                border.color: Theme.outlineW > 0 ? Theme.line : Theme.containerHigh
            }
        }
    }
    Label {
        width: ep.wide ? ep.width - 256 - ep.spacing : ep.width
        // (centred on the picture by its padding: a height that follows implicitHeight loops)
        topPadding: ep.wide ? Math.max(0, (72 + 2 * 48 - contentHeight) / 2) : 0
        wrapMode: Text.WordWrap
        dim: true
        font.pixelSize: Theme.fs - 1
        text: I18n.tr("settings.elevation." + (Theme.tok("elevation.mode", "off")))
    }
}
