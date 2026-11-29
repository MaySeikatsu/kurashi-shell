import QtQuick
import qs.core
import qs.kit

// A line of text for the Anki views (W101): the kit's field (TextField, I631) — a field's name over it (`label`), `bad`
// for a refused value (a duplicate), Return `accepted`, Ctrl+Return `acceptedHard` (Add's "add and stay"), Down
// `downPressed` (Browse's list under it) — and under it, while it holds the keys, the field in Anki's notation (`猫[ねこ]`)
// as it will read (`preview`: the `mod.anki` document, or null for none). `input` is the TextInput, for focus.
Column {
    id: f
    property alias label: field.label
    property alias text: field.text
    property alias placeholder: field.placeholder
    property alias a11y: field.a11y
    property alias bad: field.bad
    property var preview: null
    readonly property alias input: field.input
    signal accepted()
    signal acceptedHard()
    signal downPressed()
    spacing: 2

    TextField {
        id: field
        width: f.width
        downKey: true
        onAccepted: f.accepted()
        onAcceptedHard: f.acceptedHard()
        onDownPressed: f.downPressed()
    }
    RubyPreview {
        doc: f.preview || ({})
        text: field.text
        active: f.preview !== null && field.input.activeFocus
        width: f.width
    }
}
