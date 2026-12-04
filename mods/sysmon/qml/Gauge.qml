import QtQuick
import qs.core
import qs.kit
import "format.js" as F

// One stat as a gauge (W111, docs/ux/sysmon.md "Design"): the kit's Ring filled to the stat's share, in the level's colour
// (calm, warning, error), with the stat's icon in the middle — swapped for an exclamation mark at the critical level, so the
// level is never colour alone — or, at the panel's and the desk's size, the figure itself. No scale (a missing sensor):
// the empty track and a dash. Repaints only when its share or level changes (the summary's interval).
Item {
    id: g
    property string stat: "cpu"
    // 0..1, or -1 when the stat has no value.
    property real share: -1
    property string level: "normal"
    // The figure in the middle ("" draws the icon instead).
    property string figure: ""
    property real line: Math.max(2, Math.round(width / 9))
    property bool dimmed: false
    implicitWidth: Theme.iconSize + 4
    implicitHeight: implicitWidth

    readonly property color ink: g.dimmed ? Theme.dim : F.ink(Theme, g.level)

    Ring {
        anchors.fill: parent
        share: Math.max(0, g.share)
        stroke: g.ink
        track: g.share < 0 ? Theme.dim : Theme.outline
        trackAlpha: g.share < 0 ? 0.25 : 0.35
        lineWidth: g.line
        cap: "round"
    }
    Icon {
        visible: g.figure === ""
        anchors.centerIn: parent
        name: g.level === "critical" ? "priority_high" : F.icon(g.stat)
        glyph: g.level === "critical" ? "!" : F.glyph(g.stat)
        size: Math.max(8, Math.round(g.width * 0.56))
        filled: true
        color: g.level === "normal" ? Theme.fg : g.ink
    }
    Label {
        visible: g.figure !== ""
        anchors.centerIn: parent
        text: g.figure
        font.pixelSize: Math.max(Theme.fsCaption, Math.round(g.width * 0.26))
        font.weight: g.level === "normal" ? Theme.wMedium : Theme.wBold
        font.features: { "tnum": 1 }
        color: g.level === "critical" ? Theme.error : Theme.fg
    }
}
