import QtQuick
import "../core"

// Pill (qs.kit, I631): a pill to pick one of a few — a deck, a note type, a tab of a row (Tabs) — its words, lit while
// chosen (`on`), with a count beside them (`count`, -1: none; above 0 in a data colour). Tab reaches it, Return, Enter or
// Space picks it; Left and Right are the row's (its owner moves the focus). A screen reader hears a radio button with its
// state (a tab row makes it a page tab). `toggle` (W110: the clock card's day-mark switches) makes it an on/off chip: a
// screen reader hears a check box, `on` its state.
Item {
    id: p
    property string text: ""
    property bool on: false
    property int count: -1
    property bool toggle: false
    signal picked()
    implicitWidth: row.implicitWidth + 2 * Theme.pad
    implicitHeight: Math.round(Theme.controlH * 0.85)
    activeFocusOnTab: true
    Accessible.role: p.toggle ? Accessible.CheckBox : Accessible.RadioButton
    Accessible.name: p.count >= 0 ? p.text + ", " + p.count : p.text
    Accessible.checked: p.on
    Accessible.selected: p.on
    Keys.onReturnPressed: p.picked()
    Keys.onEnterPressed: p.picked()
    Keys.onSpacePressed: p.picked()

    Rectangle {
        anchors.fill: parent
        radius: Math.min(Theme.rFull, height / 2)
        color: p.on ? Qt.alpha(Theme.accent, 0.18) : hover.hovered ? Qt.alpha(Theme.fg, 0.06) : "transparent"
        border.width: 1
        border.color: p.on ? Theme.accent : Qt.alpha(Theme.outline, 0.9)
    }
    Row {
        id: row
        anchors.centerIn: parent
        spacing: Theme.xs + 2
        Text {
            id: words
            text: p.text
            color: p.on ? Theme.fg : Theme.dim
            font.pixelSize: Theme.fsLabel
            font.weight: p.on ? Theme.wMedium : Theme.wRegular
            font.family: Theme.fam(text, Theme.families)
        }
        Text {
            visible: p.count >= 0
            text: String(p.count)
            color: p.count > 0 ? Theme.dataColor(2) : Theme.dim
            font.pixelSize: Theme.fsCaption
            font.features: ({ "tnum": 1 })
            anchors.baseline: words.baseline
        }
    }
    FocusRing { anchors.fill: parent; anchors.margins: -2; shown: p.activeFocus; corner: Math.min(Theme.rFull, height / 2) }
    HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
    TapHandler { onTapped: p.picked() }
}
