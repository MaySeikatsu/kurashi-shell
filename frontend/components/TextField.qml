import QtQuick
import "../core"

// TextField (qs.kit, I629, I631): the one-line text field a mod's view types into, in the look's field form
// (`[decor] field.form`: a box on the surface with its outline, `filled` — the container's tone, no outline — or
// `underline`, the line a field stands on, FieldLine) and the look's caret. A caption over it (`label`, optional), a
// placeholder while it is empty, `bad` for a refused value (the error role), `secret` hides what is typed (a key) and
// keeps it out of a copy. Return or Enter is `accepted`, Ctrl+Return `acceptedHard` ("add and stay"); with `downKey`
// Down is the field's too, `downPressed` (a list under it), else it goes on to the view; `edited(text)` follows every
// keystroke. `input` is the TextInput, for focus. Tab reaches it; a screen reader hears an editable text with `a11y`
// (else the label, else the placeholder) as its name. A view sets its width (240 px by default).
Item {
    id: f
    property string label: ""
    property alias text: input.text
    property string placeholder: ""
    property string a11y: label !== "" ? label : placeholder
    property bool secret: false
    property bool bad: false
    property bool downKey: false
    readonly property alias input: input
    signal accepted()
    signal acceptedHard()
    signal downPressed()
    signal edited(string text)
    function clear() { input.text = "" }
    function focusField() { input.forceActiveFocus() }
    implicitWidth: 240
    implicitHeight: box.y + box.height

    readonly property string form: Theme.decor("field.form", "box")
    readonly property bool underline: form === "underline"
    readonly property bool filled: form === "filled"

    Text {
        id: caption
        visible: f.label !== ""
        text: f.label
        color: Theme.dim
        font.pixelSize: Theme.fsCaption
        font.family: Theme.fam(text, Theme.families)
    }
    Rectangle {
        id: box
        y: f.label !== "" ? caption.height + 2 : 0
        width: f.width
        height: Math.max(Theme.controlH, input.implicitHeight + 8)
        radius: Theme.keycap ? Theme.rFull : Theme.rSm
        color: f.underline ? "transparent" : (f.filled ? Theme.containerHigh : Theme.surface)
        border.width: f.underline || f.filled ? 0 : (input.activeFocus || f.bad ? Math.max(1, Theme.outlineW) : 1)
        border.color: f.bad ? Theme.error : (input.activeFocus ? Theme.focusRing : Theme.outline)
        FieldLine {
            visible: f.underline
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
            focused: input.activeFocus
            error: f.bad
        }
        TextInput {
            id: input
            anchors.fill: parent
            anchors.leftMargin: Theme.pad
            anchors.rightMargin: Theme.pad
            verticalAlignment: TextInput.AlignVCenter
            color: Theme.fg
            selectionColor: Theme.selected
            selectedTextColor: Theme.fgOnSelected
            font.pixelSize: Theme.fs
            font.family: Theme.fam(text, Theme.families)
            echoMode: f.secret ? TextInput.Password : TextInput.Normal
            // The look's caret (`field.caret`, `field.blink`: a terminal's block that stops blinking), else Qt's bar.
            cursorDelegate: Theme.decor("field.caret", "bar") !== "bar" || Theme.decor("field.blink", -1) >= 0 ? lookCaret : null
            Component { id: lookCaret; Caret { ground: f.underline ? Theme.surface : box.color } }
            clip: true
            activeFocusOnTab: true
            selectByMouse: true
            Accessible.role: Accessible.EditableText
            Accessible.name: f.a11y
            Accessible.passwordEdit: f.secret
            Keys.onReturnPressed: event => event.modifiers & Qt.ControlModifier ? f.acceptedHard() : f.accepted()
            Keys.onEnterPressed: event => event.modifiers & Qt.ControlModifier ? f.acceptedHard() : f.accepted()
            onTextEdited: f.edited(text)
            Keys.onDownPressed: event => { if (f.downKey) f.downPressed(); else event.accepted = false }
        }
        Text {
            text: f.placeholder
            // (a field that has the focus when its card opens still says what it is for; W118)
            visible: input.text === "" && input.preeditText === ""
            color: Theme.dim
            font.pixelSize: Theme.fs
            font.family: Theme.fam(text, Theme.families)
            elide: Text.ElideRight
            x: Theme.pad
            width: parent.width - 2 * Theme.pad
            anchors.verticalCenter: parent.verticalCenter
        }
    }
}
