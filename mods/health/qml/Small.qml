import QtQuick
import qs.core

// The health views' small print (W100): a caption in the dim ink, in the look's face; `tnum` sets its digits in even
// widths, so a column of times or figures stands straight. One place for the many labels, ranges and ages.
Text {
    property bool tnum: false
    color: Theme.dim
    font.pixelSize: Theme.fsCaption
    font.features: tnum ? ({ "tnum": 1 }) : ({})
    font.family: Theme.fam(text, Theme.families)
}
