import QtQuick
import Quickshell
import "../core"

// Small pill label. Purely presentational. Keycap chrome (K42): an ink outline on the ring colour; the other chromes take
// their outline (K45). Square under square corners (radius.full 0).
Rectangle {
    id: c
    property string text: ""
    property color fg: Theme.dim
    property color bg: Theme.ringW > 0 ? Theme.ring : Theme.surface
    property color edge: Theme.outlineW > 0 ? Theme.outlineColor : Theme.outline
    // An ink the pill's own ground would swallow (a light ink on a keycap's light ring colour) gives way to the ground's
    // own: WCAG's contrast for a mark, 3:1.
    function lum(k) {
        function part(v) { return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4) }
        return 0.2126 * part(k.r) + 0.7152 * part(k.g) + 0.0722 * part(k.b)
    }
    readonly property bool legible: {
        var a = lum(c.fg), b = lum(c.bg)
        return c.bg.a < 1 || (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05) >= 3
    }
    readonly property color ink: legible ? c.fg : Theme.ringW > 0 && Qt.colorEqual(c.bg, Theme.ring) ? Theme.line
        : Math.abs(lum(Theme.fg) - lum(c.bg)) > Math.abs(lum(Theme.surface) - lum(c.bg)) ? Theme.fg : Theme.surface
    // K61 (docs/ux/texture.md "Controls"): an opaque pill carries the relief over its fill, under its label (over the
    // label while texture.text is on, as Block), in a window that shares its sheet.
    readonly property var qsw: Window.window ? QsWindow.window : null
    readonly property bool ownRelief: Theme.texControls && c.color.a >= 1 && !!(qsw && qsw.tileSheet)

    implicitWidth: t.implicitWidth + Theme.gap * 1.5 + (Theme.ringW > 0 ? 4 : 0)
    implicitHeight: t.implicitHeight + Theme.xs + (Theme.ringW > 0 ? 2 : 0)
    radius: Theme.rFull
    color: bg
    border.width: Theme.outlineW > 0 ? Math.max(1, Theme.outlineW - 0.5) : 1
    border.color: edge

    Loader {
        active: c.ownRelief && !Theme.texText
        anchors.fill: parent
        anchors.margins: c.border.width
        sourceComponent: Relief { anchors.fill: parent; radius: Math.max(0, Math.min(c.radius, c.height / 2) - c.border.width) }
    }
    Text {
        id: t
        renderType: Theme.pixelType ? Text.NativeRendering : Text.QtRendering
        antialiasing: !Theme.pixelType
        font.hintingPreference: Theme.pixelType ? Font.PreferFullHinting : Font.PreferDefaultHinting
        anchors.centerIn: parent
        color: c.ink
        font.pixelSize: Theme.fsCaption
        font.weight: Theme.wMedium
        font.family: Theme.fam(text, Theme.families)
        text: c.text
    }
    Loader {
        active: c.ownRelief && Theme.texText
        anchors.fill: parent
        anchors.margins: c.border.width
        sourceComponent: Relief { anchors.fill: parent; radius: Math.max(0, Math.min(c.radius, c.height / 2) - c.border.width) }
    }
}
