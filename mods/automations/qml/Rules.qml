import QtQuick
import qs.core
import qs.kit
import "Auto.js" as A

// The rule list (W105, docs/ux/automations.md "Rules"): each rule's switch, its name, When and Do in words, its state
// with the reason when it cannot run (Shōjiki), its last run; Edit, Test it, Resume for a held one. No rules: the
// presets, each with Add. `keys` is the first control (K171).
Column {
    id: rl
    required property var panel
    readonly property var d: panel.d
    readonly property var rules: d.rules || []
    readonly property Item keys: rules.length > 0 ? (rows.itemAt(0) ? rows.itemAt(0).first : newBtn) : (presets.itemAt(0) ? presets.itemAt(0).add : newBtn)
    spacing: Theme.gap
    function tr(k) { return I18n.tr(k) }
    function stateWords(r) {
        var s = tr("mod-automations-ui.state." + r.state)
        if (r.reason && r.state !== "ready" && r.state !== "off" && r.state !== "paused") {
            var why = A.put(tr(r.reason), { what: r.detail || "" })
            s = s + " — " + why
        }
        return s
    }

    Row {
        spacing: Theme.gap
        Button {
            id: newBtn
            primary: true
            icon: "add"
            label: rl.tr("mod-automations-ui.rules.new")
            onClicked: rl.panel.edit(null)
        }
    }

    // ---- No rules yet: the presets as the call to action.
    Column {
        visible: rl.rules.length === 0
        width: rl.width
        spacing: Theme.gap
        Label {
            width: rl.width
            wrapMode: Text.Wrap
            text: rl.tr("mod-automations-ui.rules.empty")
        }
        Repeater {
            id: presets
            model: rl.rules.length === 0 ? (rl.d.presets || []) : []
            delegate: Block {
                required property var modelData
                readonly property Item add: addBtn
                width: rl.width
                implicitHeight: pcol.implicitHeight + 2 * Theme.pad
                Column {
                    id: pcol
                    x: Theme.pad
                    y: Theme.pad
                    width: parent.width - 2 * Theme.pad - addBtn.width - Theme.gap
                    spacing: 2
                    Label { text: rl.tr(modelData.name); font.pixelSize: Theme.fsLabel }
                    Label {
                        width: pcol.width
                        wrapMode: Text.Wrap
                        dim: true
                        font.pixelSize: Theme.fsCaption
                        text: rl.tr(modelData.name + ".help")
                    }
                }
                Button {
                    id: addBtn
                    anchors { right: parent.right; rightMargin: Theme.pad; verticalCenter: parent.verticalCenter }
                    icon: "add"
                    label: rl.tr("mod-automations-ui.rules.add_preset")
                    Accessible.name: label + ": " + rl.tr(modelData.name)
                    onClicked: rl.panel.act("automations.preset", { preset: modelData.id })
                }
            }
        }
    }

    // ---- The rules.
    Repeater {
        id: rows
        model: rl.rules
        delegate: Block {
            id: row
            required property var modelData
            required property int index
            readonly property Item first: toggle
            readonly property var r: modelData
            readonly property bool trouble: r.state === "inert" || r.state === "held" || r.state === "waiting"
            width: rl.width
            implicitHeight: Math.max(col.implicitHeight, btns.implicitHeight) + 2 * Theme.pad
            IconButton {
                id: toggle
                x: Theme.pad
                anchors.verticalCenter: parent.verticalCenter
                icon: row.r.enabled ? "toggle_on" : "toggle_off"
                glyph: row.r.enabled ? "●" : "○"
                lit: row.r.enabled
                a11y: A.put(rl.tr(row.r.enabled ? "mod-automations-ui.rules.switch_off" : "mod-automations-ui.rules.switch_on"), { name: row.r.name || row.r.id })
                onClicked: rl.panel.act("automations.toggle", { rule: row.r.id })
                Keys.onDownPressed: if (rows.itemAt(row.index + 1)) rows.itemAt(row.index + 1).first.forceActiveFocus()
                Keys.onUpPressed: if (rows.itemAt(row.index - 1)) rows.itemAt(row.index - 1).first.forceActiveFocus()
                Keys.onSpacePressed: clicked()
            }
            Column {
                id: col
                anchors { left: toggle.right; leftMargin: Theme.gap; verticalCenter: parent.verticalCenter }
                width: parent.width - toggle.width - btns.width - 3 * Theme.gap - Theme.pad
                spacing: 2
                Label {
                    width: col.width
                    elide: Text.ElideRight
                    font.pixelSize: Theme.fsLabel
                    text: row.r.name || row.r.id
                }
                Label {
                    width: col.width
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fsCaption
                    text: A.put(rl.tr("mod-automations-ui.rules.summary"), {
                        when: A.facts((row.r.parts || {}).when, (row.r.text || {}).when, rl.tr),
                        then: A.steps((row.r.parts || {}).then, rl.tr, (rl.panel.ed || {}).catalogue)
                    })
                }
                Label {
                    width: col.width
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fsCaption
                    color: row.trouble ? (row.r.state === "waiting" ? Theme.dim : Theme.warning) : Theme.dim
                    text: {
                        var parts = [rl.stateWords(row.r)]
                        if (row.r.ask || row.r.ask_forced) parts.push(rl.tr("mod-automations-ui.rules.asks"))
                        if (row.r.last) parts.push(A.put(rl.tr("mod-automations-ui.rules.last"), {
                            outcome: rl.tr("mod-automations-ui.outcome." + row.r.last.outcome),
                            ago: A.since(row.r.last.at_ms, rl.panel.now, rl.tr) }))
                        if (row.r.today > 0) parts.push(A.put(rl.tr("mod-automations-ui.rules.today"), { n: row.r.today }))
                        return parts.join(" · ")
                    }
                }
            }
            Row {
                id: btns
                anchors { right: parent.right; rightMargin: Theme.pad; verticalCenter: parent.verticalCenter }
                spacing: Theme.xs
                Button {
                    visible: row.r.state === "held"
                    label: rl.tr("mod-automations-ui.rules.resume")
                    onClicked: rl.panel.act("automations.resume", { rule: row.r.id })
                }
                IconButton {
                    icon: "play_arrow"
                    glyph: "▶"
                    enabled: !(row.r.problems || []).length
                    a11y: A.put(rl.tr("mod-automations-ui.rules.test"), { name: row.r.name || row.r.id })
                    onClicked: rl.panel.act("automations.run", { rule: row.r.id })
                }
                IconButton {
                    icon: "edit"
                    glyph: "✎"
                    a11y: A.put(rl.tr("mod-automations-ui.rules.edit"), { name: row.r.name || row.r.id })
                    onClicked: rl.panel.edit(row.r)
                }
            }
        }
    }
}
