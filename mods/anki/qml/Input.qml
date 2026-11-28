import QtQuick
import qs.core

// A line of text for the Anki views (W101): a field's name over it (`label`, optional), the look's surface and outline,
// the focus ring's colour while it holds the keys, `bad` for a refused value (a duplicate), a placeholder while empty.
// Return or Enter is `accepted`, Ctrl+Return `acceptedHard` (Add's "add and stay"). `input` is the TextInput, for focus.
Column {
    id: f
    property string label: ""
    property alias text: field.text
    property string placeholder: ""
    property string a11y: label
    property bool bad: false
    property var preview: null
    readonly property alias input: field
    signal accepted()
    signal acceptedHard()
    signal downPressed()
    spacing: 2

    Text {
        visible: f.label !== ""
        text: f.label
        color: Theme.dim
        font.pixelSize: Theme.fsCaption
        font.family: Theme.fam(text, Theme.families)
    }
    Rectangle {
        width: f.width
        height: Math.max(Theme.controlH, field.implicitHeight + 8)
        radius: Theme.rSm
        color: Theme.surface
        border.width: field.activeFocus || f.bad ? Math.max(1, Theme.outlineW) + 0.5 : 1
        border.color: f.bad ? Theme.error : field.activeFocus ? Theme.focusRing : Theme.outline
        TextInput {
            id: field
            anchors.fill: parent
            anchors.leftMargin: Theme.pad
            anchors.rightMargin: Theme.pad
            verticalAlignment: TextInput.AlignVCenter
            color: Theme.fg
            selectionColor: Theme.selected
            selectedTextColor: Theme.fgOnSelected
            font.pixelSize: Theme.fs
            font.family: Theme.fam(text, Theme.families)
            clip: true
            activeFocusOnTab: true
            selectByMouse: true
            Accessible.role: Accessible.EditableText
            Accessible.name: f.a11y
            Keys.onReturnPressed: event => event.modifiers & Qt.ControlModifier ? f.acceptedHard() : f.accepted()
            Keys.onEnterPressed: event => event.modifiers & Qt.ControlModifier ? f.acceptedHard() : f.accepted()
            Keys.onDownPressed: f.downPressed()
        }
        Text {
            text: f.placeholder
            visible: field.text === "" && !field.activeFocus
            color: Theme.dim
            font.pixelSize: Theme.fs
            font.family: Theme.fam(text, Theme.families)
            elide: Text.ElideRight
            x: Theme.pad
            width: parent.width - 2 * Theme.pad
            anchors.verticalCenter: parent.verticalCenter
        }
    }
    // A field in Anki's notation (`猫[ねこ]`) drawn under itself while it holds the keys (Edit, Add): `preview` is the
    // `mod.anki` document, or null for none.
    RubyPreview {
        doc: f.preview || ({})
        text: field.text
        active: f.preview !== null && field.activeFocus
        width: f.width
    }
}
