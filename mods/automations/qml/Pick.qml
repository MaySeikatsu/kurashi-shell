import QtQuick
import QtQuick.Controls as C
import qs.core
import qs.kit
import "Auto.js" as A

// A choice from what exists (W105, docs/ux/automations.md "The editor": nothing typed that can be picked), opened as a
// popup over the whole card (Overlay, as Settings' Select does), above the control when there is no room under it.
// Return, Space, Down or a click opens it; the filter line takes the keys at once, Down walks into the list, Up and Down
// move, Return picks, Esc closes and gives the keys back to the control. `free`: what is typed can be used as it is
// (an app id the shell has not seen a window of yet). Options are `{value, label, sub?, enabled?, reason?}`; one that
// cannot be picked stays in the list, inert, with its reason.
Item {
    id: pk
    property var options: []
    property var value: ""
    property string a11y: ""
    property string empty: ""
    property bool free: false
    property string filter: ""
    signal picked(var value)
    implicitWidth: Math.max(120, head.implicitWidth)
    implicitHeight: head.implicitHeight

    readonly property var current: options.filter(function (o) { return o.value === pk.value })[0]
    readonly property bool hasValue: pk.value !== "" && pk.value !== undefined && pk.value !== null
    readonly property var shown: {
        var f = pk.filter.trim().toLowerCase()
        var list = f === "" ? pk.options : pk.options.filter(function (o) {
            return String(o.label).toLowerCase().indexOf(f) >= 0 || String(o.value).toLowerCase().indexOf(f) >= 0
        })
        if (pk.free && f !== "" && !pk.options.some(function (o) { return String(o.value).toLowerCase() === f }))
            list = [{ value: pk.filter.trim(), label: A.put(I18n.tr("mod-automations-ui.pick.use"), { text: pk.filter.trim() }), typed: true }].concat(list)
        return list.slice(0, 80)
    }
    readonly property bool filters: pk.free || pk.options.length > 8
    function open() {
        pk.filter = ""
        pop.open()
    }
    function choose(o) {
        if (!o || o.enabled === false) return
        pop.close()
        pk.picked(o.value)
    }

    Button {
        id: head
        width: pk.width
        label: pk.current ? pk.current.label : (pk.hasValue ? String(pk.value) : pk.empty)
        icon: pop.visible ? "expand_less" : "expand_more"
        Accessible.role: Accessible.ComboBox
        Accessible.name: pk.a11y + ": " + label
        onClicked: pop.visible ? pop.close() : pk.open()
        Keys.onDownPressed: pk.open()
    }

    C.Popup {
        id: pop
        parent: head
        y: {
            var win = C.Overlay.overlay
            var h = Math.min(pk.shown.length * (Theme.controlH + 2), 300) + (pk.filters ? Theme.controlH + Theme.xs : 0) + 12
            if (!win) return head.height + 2
            var top = head.mapToItem(win, 0, 0).y
            return top + head.height + 2 + h > win.height && top - 2 - h >= 0 ? -2 - h : head.height + 2
        }
        width: Math.max(head.width, 260)
        padding: 6
        modal: false
        dim: false
        focus: true
        closePolicy: C.Popup.CloseOnEscape | C.Popup.CloseOnPressOutsideParent
        onOpened: (pk.filters ? find : list).forceActiveFocus()
        onClosed: head.forceActiveFocus()
        background: Rectangle {
            color: Theme.containerHigh
            radius: Theme.rSm
            border.width: 1
            border.color: Theme.outline
        }
        contentItem: Column {
            spacing: Theme.xs
            Rectangle {
                visible: pk.filters
                width: parent.width
                height: Theme.controlH
                radius: Theme.rSm
                color: Theme.surface
                border.width: find.activeFocus ? 2 : 1
                border.color: find.activeFocus ? Theme.focusRing : Theme.outline
                TextInput {
                    id: find
                    anchors { fill: parent; leftMargin: Theme.pad; rightMargin: Theme.pad }
                    verticalAlignment: TextInput.AlignVCenter
                    text: pk.filter
                    onTextEdited: { pk.filter = text; list.currentIndex = 0 }
                    clip: true
                    color: Theme.fg
                    font.pixelSize: Theme.fs
                    font.family: Theme.fam(text, Theme.families)
                    Accessible.role: Accessible.EditableText
                    Accessible.name: I18n.tr(pk.free ? "mod-automations-ui.pick.filter_free" : "mod-automations-ui.pick.filter")
                    Keys.onDownPressed: { list.currentIndex = 0; list.forceActiveFocus() }
                    Keys.onReturnPressed: pk.choose(pk.shown[Math.max(0, list.currentIndex)])
                    Keys.onEnterPressed: pk.choose(pk.shown[Math.max(0, list.currentIndex)])
                }
                Label {
                    anchors { left: parent.left; leftMargin: Theme.pad; verticalCenter: parent.verticalCenter }
                    visible: find.text === ""
                    dim: true
                    text: I18n.tr(pk.free ? "mod-automations-ui.pick.filter_free" : "mod-automations-ui.pick.filter")
                }
            }
            ListView {
                id: list
                width: parent.width
                height: Math.min(contentHeight, 300)
                clip: true
                model: pk.shown
                keyNavigationEnabled: false
                boundsBehavior: Flickable.StopAtBounds
                Keys.onDownPressed: if (currentIndex < count - 1) currentIndex++
                Keys.onUpPressed: { if (currentIndex > 0) currentIndex--; else if (pk.filters) find.forceActiveFocus() }
                Keys.onReturnPressed: pk.choose(pk.shown[currentIndex])
                Keys.onEnterPressed: pk.choose(pk.shown[currentIndex])
                Keys.onSpacePressed: pk.choose(pk.shown[currentIndex])
                Accessible.role: Accessible.List
                Accessible.name: pk.a11y
                delegate: Rectangle {
                    id: row
                    required property var modelData
                    required property int index
                    readonly property bool lit: index === list.currentIndex
                    width: list.width
                    height: Math.max(Theme.controlH, words.implicitHeight + Theme.xs)
                    radius: Theme.rSm
                    color: lit && (list.activeFocus || find.activeFocus) ? Theme.container : "transparent"
                    opacity: modelData.enabled === false ? 0.5 : 1
                    Accessible.role: Accessible.ListItem
                    Accessible.name: String(modelData.label) + (modelData.sub ? ", " + modelData.sub : "")
                    Column {
                        id: words
                        anchors { left: parent.left; right: parent.right; leftMargin: Theme.pad; rightMargin: Theme.pad; verticalCenter: parent.verticalCenter }
                        Label {
                            width: parent.width
                            elide: Text.ElideRight
                            font.bold: row.modelData.value === pk.value
                            text: row.modelData.label
                        }
                        Label {
                            visible: text !== ""
                            width: parent.width
                            elide: Text.ElideRight
                            dim: true
                            font.pixelSize: Theme.fsCaption
                            text: row.modelData.enabled === false && row.modelData.reason ? I18n.tr(row.modelData.reason) : (row.modelData.sub || "")
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        hoverEnabled: true
                        onEntered: list.currentIndex = row.index
                        onClicked: pk.choose(row.modelData)
                    }
                }
            }
            Label {
                visible: pk.shown.length === 0
                dim: true
                font.pixelSize: Theme.fsCaption
                text: I18n.tr("mod-automations-ui.pick.none")
            }
        }
    }
}
