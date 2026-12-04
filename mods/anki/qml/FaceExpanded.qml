import QtQuick
import qs.core
import qs.kit

// The expanded view of the Anki face (W101; K24, K72 `island-face:anki:expanded`): the reviewer itself, so a review
// goes on from the Island — the same keys as the panel (Space, 1–4, U, R, E, Esc). It takes the keys when it opens.
FocusScope {
    required property var store
    required property var theme
    required property var i18n
    id: fx
    width: parent ? parent.width : 460
    implicitHeight: reviewer.implicitHeight
    readonly property Item focusTarget: reviewer

    Review {
        id: reviewer
        width: fx.width
        compact: true
        focus: true
        base: Theme.fs + 6
    }
    Component.onCompleted: reviewer.forceActiveFocus()
}
