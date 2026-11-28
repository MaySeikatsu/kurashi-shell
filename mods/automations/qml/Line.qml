import QtQuick
import qs.core
import qs.kit

// A line the user types in the Automations editor (W105): a rule's name, a time, a number, an argument. `hint` shows
// while it is empty, `bad` marks a refused value, `edited(text)` follows every keystroke and `done()` Return. Small:
// `wide` false sizes it to a time or a number.
Item {
    id: ln
    property string text: ""
    property string hint: ""
    property string a11y: hint
    property bool bad: false
    property bool wide: true
    readonly property alias input: box
    signal edited(string text)
    signal done()
    implicitWidth: wide ? 240 : 84
    implicitHeight: Math.max(Theme.controlH, box.implicitHeight + 8)

    Rectangle {
        anchors.fill: parent
        color: Theme.surface
        radius: Theme.rSm
        border.color: ln.bad ? Theme.error : (box.activeFocus ? Theme.focusRing : Theme.outline)
        border.width: box.activeFocus || ln.bad ? 2 : 1
    }
    TextInput {
        id: box
        anchors { fill: parent; leftMargin: Theme.pad; rightMargin: Theme.pad }
        text: ln.text
        clip: true
        activeFocusOnTab: true
        selectByMouse: true
        verticalAlignment: TextInput.AlignVCenter
        font.pixelSize: Theme.fs
        color: Theme.fg
        font.family: Theme.fam(text, Theme.families)
        selectionColor: Theme.selected
        Accessible.name: ln.a11y
        Accessible.role: Accessible.EditableText
        onTextEdited: ln.edited(text)
        Keys.onReturnPressed: ln.done()
        Keys.onEnterPressed: ln.done()
    }
    Label {
        anchors { left: parent.left; leftMargin: Theme.pad; verticalCenter: parent.verticalCenter }
        visible: box.text === "" && !box.activeFocus
        dim: true
        elide: Text.ElideRight
        width: parent.width - 2 * Theme.pad
        text: ln.hint
    }
}
