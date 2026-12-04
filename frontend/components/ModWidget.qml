import QtQuick
import "../core"

// ModWidget (qs.kit, I680): the base of a mod's bar glance. What every glance declares — the loader's `store`, `theme`
// and `i18n` (K26), the bar's `compact` and `vertical` (B48) — and how it is pressed: one focus stop that a screen reader
// hears as a button, and a click, Return, Enter or Space emit `activated(modifiers)` (Shift for a second action). The
// widget sets its own size, name and look; the focus ring and the pointer are here.
//   ModWidget { id: w; implicitWidth: …; Accessible.name: …; onActivated: mods => … ; Row { … } }
Item {
    id: mw
    // Handed in by ModLoader (K26 loader contract).
    required property var store
    required property var theme
    required property var i18n
    // Set by the bar (B48): a crowded bar's short form, and a side bar's column.
    property bool compact: false
    property bool vertical: false
    signal activated(int modifiers)
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Keys.onPressed: e => {
        if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) {
            mw.activated(e.modifiers)
            e.accepted = true
        }
    }
    FocusRing { z: 10; anchors.fill: parent; shown: mw.activeFocus; corner: Theme.rSm }
    // Left clicks only: a right click passes to the bar (the module menu).
    MouseArea {
        z: 10
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton
        cursorShape: Qt.PointingHandCursor
        onClicked: m => mw.activated(m.modifiers)
    }
}
