import QtQuick
import qs.core
import qs.kit

// A choice from what exists (W105, docs/ux/automations.md "The editor": nothing typed that can be picked). A button
// with the value in words; Return, Space or a click opens the list under it, Up and Down walk it, Return picks, Esc
// closes. Options are `{value, label, sub?, enabled?, reason?}`: one that cannot be picked is drawn inert with its
// reason. With more than a dozen, a filter line comes first and takes the keys.
Column {
    id: pk
    property var options: []
    property var value: ""
    property string a11y: ""
    property string empty: ""
    property bool open: false
    property string filter: ""
    signal picked(var value)
    spacing: Theme.xs

    readonly property var current: options.filter(function (o) { return o.value === pk.value })[0]
    readonly property var shown: {
        var f = pk.filter.toLowerCase()
        if (f === "") return pk.options
        return pk.options.filter(function (o) {
            return String(o.label).toLowerCase().indexOf(f) >= 0 || String(o.value).toLowerCase().indexOf(f) >= 0
        })
    }
    function choose(o) {
        if (o.enabled === false) return
        pk.open = false
        pk.filter = ""
        pk.picked(o.value)
        head.forceActiveFocus()
    }

    Button {
        id: head
        label: pk.current ? pk.current.label : (pk.value !== "" && pk.value !== undefined ? String(pk.value) : pk.empty)
        icon: pk.open ? "expand_less" : "expand_more"
        Accessible.name: pk.a11y + ": " + label
        onClicked: {
            pk.open = !pk.open
            if (pk.open) Qt.callLater(function () { (pk.options.length > 12 ? find : (list.itemAt(0) || head)).forceActiveFocus() })
        }
        Keys.onDownPressed: { pk.open = true; Qt.callLater(function () { if (list.itemAt(0)) list.itemAt(0).forceActiveFocus() }) }
    }
    Rectangle {
        visible: pk.open && pk.options.length > 12
        width: Math.min(pk.width, 320)
        height: Theme.controlH
        radius: Theme.rSm
        color: Theme.surface
        border.width: 1
        border.color: find.activeFocus ? Theme.focusRing : Theme.outline
        TextInput {
            id: find
            anchors { fill: parent; leftMargin: Theme.pad; rightMargin: Theme.pad }
            verticalAlignment: TextInput.AlignVCenter
            text: pk.filter
            onTextEdited: pk.filter = text
            font.family: Theme.fam(text, Theme.families)
            color: Theme.fg
            font.pixelSize: Theme.fs
            clip: true
            Accessible.role: Accessible.EditableText
            Accessible.name: I18n.tr("mod-automations-ui.pick.filter")
            Keys.onDownPressed: if (list.itemAt(0)) list.itemAt(0).forceActiveFocus()
            Keys.onEscapePressed: { pk.open = false; head.forceActiveFocus() }
            Keys.onReturnPressed: if (pk.shown.length > 0) pk.choose(pk.shown[0])
        }
    }
    Flow {
        visible: pk.open
        width: pk.width
        spacing: Theme.xs
        Repeater {
            id: list
            model: pk.open ? pk.shown.slice(0, 60) : []
            delegate: Button {
                required property var modelData
                required property int index
                label: modelData.label + (modelData.enabled === false && modelData.reason ? " — " + I18n.tr(modelData.reason) : "")
                primary: modelData.value === pk.value
                enabled: modelData.enabled !== false
                Accessible.name: label + (modelData.sub ? ", " + modelData.sub : "")
                onClicked: pk.choose(modelData)
                Keys.onEscapePressed: { pk.open = false; head.forceActiveFocus() }
                Keys.onRightPressed: if (list.itemAt(index + 1)) list.itemAt(index + 1).forceActiveFocus()
                Keys.onDownPressed: if (list.itemAt(index + 1)) list.itemAt(index + 1).forceActiveFocus()
                Keys.onLeftPressed: (list.itemAt(index - 1) || head).forceActiveFocus()
                Keys.onUpPressed: (list.itemAt(index - 1) || head).forceActiveFocus()
            }
        }
    }
    Label {
        visible: pk.open && pk.shown.length === 0
        dim: true
        font.pixelSize: Theme.fsCaption
        text: I18n.tr("mod-automations-ui.pick.none")
    }
}
