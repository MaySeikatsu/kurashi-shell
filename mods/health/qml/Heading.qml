import QtQuick
import qs.core

// A section's name in the health views (W100): small, spaced, dim, with an optional figure at its end (a count, a range,
// "n = 41 vs 49"). No rule above it: the sections are set apart by space, the instrument's own hairlines do the rest.
Item {
    id: hd
    property string text: ""
    property string aside: ""
    width: parent ? parent.width : 300
    implicitHeight: Math.max(name.implicitHeight, side.implicitHeight) + 2
    Accessible.role: Accessible.Heading
    Accessible.name: text + (aside !== "" ? ", " + aside : "")
    Text {
        id: name
        text: hd.text
        color: Theme.dim
        font.pixelSize: Theme.fsCaption
        font.weight: Theme.wMedium
        font.letterSpacing: 0.6
        font.capitalization: Font.AllUppercase
        font.family: Theme.fam(text, Theme.families)
        elide: Text.ElideRight
        width: Math.min(implicitWidth, hd.width - side.implicitWidth - Theme.gap)
    }
    Small {
        id: side
        anchors.right: parent.right
        anchors.baseline: name.baseline
        text: hd.aside
        tnum: true
    }
}
