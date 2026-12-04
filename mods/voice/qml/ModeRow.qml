import QtQuick
import qs.core
import qs.kit

// The three modes as radio buttons (dictate · command · ask), one place for the Island's card and the panel's Talk tab
// (rule 10). `chosen` is marked; a click says `picked(mode)` and the caller decides what it starts.
Row {
    id: mr
    property string chosen: "dictate"
    property bool busy: false
    property string openWord: ""
    signal picked(string mode)
    function tr(k) { return I18n.tr(k) }
    spacing: Theme.xs
    Repeater {
        model: ["dictate", "command", "ask"]
        delegate: Button {
            required property string modelData
            icon: modelData === "dictate" ? "keyboard_voice" : modelData === "command" ? "record_voice_over" : "voice_chat"
            label: mr.tr("mod-voice.ui.mode." + modelData)
            primary: mr.chosen === modelData
            enabled: !mr.busy
            Accessible.role: Accessible.RadioButton
            Accessible.name: label + (primary && mr.openWord !== "" ? ": " + mr.openWord : "")
            onClicked: mr.picked(modelData)
        }
    }
}
