import QtQuick
import qs.core

// The health views' one-line text field (the week's question, Garmin's key): the look's surface and outline, the focus
// ring's colour while it has the keyboard, a placeholder while it is empty. `secret` hides what is typed (the key) and
// keeps it out of the clipboard's copy. Return or Enter is `accepted`.
Rectangle {
    id: f
    property alias text: input.text
    property string placeholder: ""
    property string a11y: ""
    property bool secret: false
    signal accepted()
    function clear() { input.text = "" }
    function focusField() { input.forceActiveFocus() }

    height: Theme.controlH
    radius: Theme.keycap ? Theme.rFull : Theme.rSm
    color: Theme.surface
    border.width: input.activeFocus ? Math.max(1, Theme.outlineW) : 1
    border.color: input.activeFocus ? Theme.focusRing : Theme.outline
    TextInput {
        id: input
        x: Theme.pad
        width: parent.width - 2 * Theme.pad
        height: parent.height
        verticalAlignment: TextInput.AlignVCenter
        font.pixelSize: Theme.fs
        font.family: Theme.fam(text, Theme.families)
        color: Theme.fg
        selectionColor: Theme.selected
        selectedTextColor: Theme.fgOnSelected
        echoMode: f.secret ? TextInput.Password : TextInput.Normal
        clip: true
        activeFocusOnTab: true
        Keys.onReturnPressed: f.accepted()
        Keys.onEnterPressed: f.accepted()
        Accessible.role: Accessible.EditableText
        Accessible.name: f.a11y
        Accessible.passwordEdit: f.secret
    }
    Text {
        visible: input.text === "" && !input.activeFocus
        anchors.verticalCenter: parent.verticalCenter
        anchors.left: parent.left
        anchors.leftMargin: Theme.pad
        width: parent.width - 2 * Theme.pad
        elide: Text.ElideRight
        text: f.placeholder
        color: Theme.dim
        font.pixelSize: Theme.fs
        font.family: Theme.fam(text, Theme.families)
    }
}
