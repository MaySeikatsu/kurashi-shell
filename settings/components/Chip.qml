import QtQuick
import "../core"

// Small pill label. Purely presentational. `plain`: the words alone, for what is only worth a glance (W117).
Rectangle {
    id: c
    property string text: ""
    property color fg: Theme.dim
    property color bg: Theme.surface
    property color edge: Theme.outline
    property bool plain: false

    implicitWidth: t.implicitWidth + (plain ? 0 : Theme.gap * 1.5)
    implicitHeight: t.implicitHeight + 4
    radius: Theme.rFull
    color: plain ? "transparent" : bg
    border.width: plain ? 0 : 1
    border.color: edge

    Label {
        id: t
        anchors.centerIn: parent
        color: c.fg
        font.pixelSize: Theme.fs - 2
        text: c.text
    }
}
