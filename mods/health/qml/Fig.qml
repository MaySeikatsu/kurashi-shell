import QtQuick
import qs.core

// A figure in the health views (W100): the ink, medium weight, digits of even width (tabular numbers), at `size`.
Text {
    property int size: Theme.fsLabel
    color: Theme.fg
    font.pixelSize: size
    font.weight: Theme.wMedium
    font.features: ({ "tnum": 1 })
    font.family: Theme.fam(text, Theme.families)
}
