import QtQuick
import qs.core

// The desk's card (K43): a Block with the panel's padding, the surface fill and the surfaces' hairline, the shape of the
// shell's own cards (Desktop.qml) and of a mod's `desk:<name>` (qs.kit, W118). Children go into the padded body; the
// card's height follows them. `title` is the card's name as a Caption, `aside` a few quiet words at its end (how fresh,
// how many; `asideInk` the error colour when they say what went wrong). `opens`: a click anywhere the body does not take
// itself is `opened()` — the way to the panel (the desk has no keyboard focus).
Block {
    id: card
    default property alias body: inner.data
    property string title: ""
    property string aside: ""
    property color asideInk: Theme.dim
    property bool opens: false
    signal opened()
    height: inner.y + inner.childrenRect.height + Theme.pad + 2 * inset + Theme.shadowDy
    implicitHeight: height
    radius: Theme.rWidget
    fill: Theme.surfaceAlpha
    flatBorder: Theme.surfaceHair
    MouseArea {
        anchors.fill: parent
        enabled: card.opens
        cursorShape: card.opens ? Qt.PointingHandCursor : Qt.ArrowCursor
        onClicked: card.opened()
    }
    Item {
        id: head
        // (by its words, not `visible`: a card of height 0 is hidden, and a height read from it would then stay 0)
        readonly property bool on: card.title !== ""
        visible: on
        x: Theme.pad
        y: Theme.pad
        width: parent.width - 2 * Theme.pad
        height: on ? name.implicitHeight : 0
        Caption {
            id: name
            width: Math.min(implicitWidth, parent.width - (card.aside !== "" ? Math.min(side.implicitWidth, parent.width / 2) + Theme.gap : 0))
            text: card.title
        }
        Label {
            id: side
            visible: text !== ""
            anchors.right: parent.right
            anchors.baseline: name.baseline
            width: Math.min(implicitWidth, parent.width - name.width - Theme.gap)
            elide: Text.ElideRight
            color: card.asideInk
            font.pixelSize: Theme.fsCaption
            font.features: ({ "tnum": 1 })
            text: card.aside
        }
    }
    Item {
        id: inner
        x: Theme.pad
        y: Theme.pad + (head.on ? head.height + Theme.gap : 0)
        width: parent.width - 2 * Theme.pad
        height: childrenRect.height
    }
}
