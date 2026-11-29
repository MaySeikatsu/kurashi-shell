import QtQuick
import qs.core

// What asks to be acted on (W111): the trouble's culprit in the hero, the launcher's `> kill` question over the apps — a
// faint error tint and hairline under its body, the one box the monitor draws (everything else stands on the card's ground).
// The body's children go into the padded inner column; its height follows them.
Item {
    id: a
    default property alias body: inner.data
    height: inner.childrenRect.height + 2 * Theme.gap
    Rectangle {
        anchors.fill: parent
        radius: Theme.rSm
        color: Qt.alpha(Theme.error, 0.08)
        border.width: 1
        border.color: Qt.alpha(Theme.error, 0.35)
    }
    Column {
        id: inner
        x: Theme.gap
        y: Theme.gap
        width: a.width - 2 * Theme.gap
        spacing: Theme.gap
    }
}
