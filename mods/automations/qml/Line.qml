import QtQuick
import qs.core
import qs.kit

// A line the user types in the Automations editor (W105): a rule's name, a time, a number, an argument — the kit's
// TextField (I631). `hint` shows while it is empty, `bad` marks a refused value, `edited(text)` follows every keystroke
// and `done()` Return. Small: `wide` false sizes it to a time or a number.
TextField {
    id: ln
    property string hint: ""
    property bool wide: true
    signal done()
    placeholder: hint
    implicitWidth: wide ? 240 : 84
    onAccepted: ln.done()
}
