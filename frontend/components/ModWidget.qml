import QtQuick
import "../core"

// ModWidget (qs.kit, I680): the base of a mod's bar glance. What every glance declares — the loader's `store`, `theme`
// and `i18n` (K26), the bar's `compact` and `vertical` (B48) — and how it is pressed: one focus stop that a screen reader
// hears as a button, and a click, Return, Enter or Space emit `activated(modifiers)` (Shift for a second action). The
// widget sets its name and look; the focus ring and the pointer are here.
//   ModWidget { id: w; glance: row; Accessible.name: …; onActivated: mods => … ; GlanceRow { id: row; vertical: w.vertical; … } }
// W118 (I688): `glance` names the row the widget is as large as (a widget that sets its own size leaves it out); one with
// a middle click or a wheel says so (`takesMiddle`, `takesWheel`) and hears `middleClicked` and `notched(up)`, one a
// wheel notch, whatever steps a touchpad sends. Keys of the widget's own stand over the pointer area with a `z` above 10.
Item {
    id: mw
    // Handed in by ModLoader (K26 loader contract).
    required property var store
    required property var theme
    required property var i18n
    // Set by the bar (B48): a crowded bar's short form, and a side bar's column.
    property bool compact: false
    property bool vertical: false
    property Item glance: null
    property bool takesMiddle: false
    property bool takesWheel: false
    signal activated(int modifiers)
    signal middleClicked()
    signal notched(bool up)
    implicitWidth: vertical ? Theme.barH : glance ? glance.implicitWidth + 2 * Theme.gap : Theme.barH
    implicitHeight: !vertical ? Theme.controlH : glance ? glance.implicitHeight + Theme.gap : Theme.barH
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Keys.onPressed: e => {
        if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) {
            mw.activated(e.modifiers)
            e.accepted = true
        }
    }
    FocusRing { z: 10; anchors.fill: parent; shown: mw.activeFocus; corner: Theme.rSm }
    // Left clicks (and the middle one, asked for): a right click passes to the bar (the module menu).
    MouseArea {
        z: 10
        property real turned: 0
        anchors.fill: parent
        acceptedButtons: mw.takesMiddle ? Qt.LeftButton | Qt.MiddleButton : Qt.LeftButton
        cursorShape: Qt.PointingHandCursor
        onClicked: m => { if (m.button === Qt.MiddleButton) mw.middleClicked(); else mw.activated(m.modifiers) }
        onWheel: e => {
            if (!mw.takesWheel) { e.accepted = false; return }
            turned += e.angleDelta.y
            if (Math.abs(turned) < 120) return
            mw.notched(turned > 0)
            turned = 0
        }
    }
}
