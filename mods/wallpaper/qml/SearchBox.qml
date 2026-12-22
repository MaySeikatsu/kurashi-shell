import QtQuick
import qs.core
import qs.components

// The pickers' search field (the library's and Wallhaven's): the kit's TextField, Escape clearing it first (a second
// Escape goes on to the host: the card or the menu closes). `liveMs` > 0 sends `edited` that long after the last key (the
// library filters while typing); Return sends `submitted` (Wallhaven searches), Down `down`.
Item {
    id: box
    property alias text: field.text
    readonly property alias input: field.input
    property alias placeholder: field.placeholder
    property int liveMs: 0
    property int maxLength: 200
    signal edited(string text)
    signal submitted(string text)
    signal down()
    signal cleared()

    implicitWidth: 240
    height: field.implicitHeight
    Keys.onEscapePressed: event => {
        if (box.text === "") { event.accepted = false; return }
        field.clear()
        live.stop()
        box.edited("")
        box.cleared()
    }
    TextField {
        id: field
        width: box.width
        downKey: true
        input.maximumLength: box.maxLength
        onEdited: if (box.liveMs > 0) live.restart()
        onAccepted: box.submitted(field.text)
        onDownPressed: box.down()
    }
    Timer {
        id: live
        interval: Math.max(1, box.liveMs)
        onTriggered: box.edited(field.text)
    }
}
