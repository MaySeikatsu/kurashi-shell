import QtQuick
import qs.core
import qs.kit
import "Auto.js" as A

// The rule list (W105, docs/ux/automations.md "Rules"), the way Shortcuts lists automations: each rule as its sentence
// ("When Steam is open, only if Discord is not open, do: open Discord"), its name, its state — with the reason when it
// cannot run (Shōjiki) — and its last run under it, its on/off switch at the end. A row is one control: a click or Return
// opens it in the editor, Space switches it, T runs it now, Up and Down walk the list. No rules yet: the presets as cards
// to tap, each adding its rule switched off and asking first. `keys` is the first row, else the first preset (K171).
Column {
    id: rl
    required property var panel
    readonly property var d: panel.d
    readonly property var rules: d.rules || []
    // Re-read when the rows or the presets are made (`itemAt` alone would not tell; `count` moves before the item is
    // there when the rules are known as the panel is made — the bar's glance follows the same document —, so the adds
    // are counted: session 38).
    property int rowsMade: 0
    property int presetsMade: 0
    // (rows made while the panel itself is made are added before the handlers below listen)
    // (and `itemAt` answers only a turn later there: read again then)
    function recount() { rl.rowsMade = 0; rl.presetsMade = 0; rl.rowsMade = rows.count; rl.presetsMade = presetRep.count }
    Component.onCompleted: { rl.recount(); Qt.callLater(rl.recount) }
    readonly property Item keys: rules.length > 0 ? (rowsMade > 0 && rows.itemAt(0) || newBtn)
        : (presetsMade > 0 && presetRep.itemAt(0) || newBtn)
    spacing: Theme.gap
    function tr(k) { return I18n.tr(k) }
    function stateWords(r) {
        var s = tr("mod-automations-ui.state." + r.state)
        if (r.reason && ["ready", "off", "paused"].indexOf(r.state) < 0)
            s = s + " — " + A.put(tr(r.reason), { what: r.detail || "" })
        return s
    }
    function focusRow(list, i) {
        var it = list.itemAt(i)
        if (it) it.forceActiveFocus()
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

    // ---- The rules.
    Repeater {
        id: rows
        model: rl.rules
        onItemAdded: rl.rowsMade = rows.count
        onItemRemoved: rl.rowsMade = rows.count
        delegate: Block {
            id: row
            required property var modelData
            required property int index
            readonly property var r: modelData
            readonly property bool trouble: ["inert", "held", "waiting"].indexOf(r.state) >= 0
            width: rl.width
            implicitHeight: Math.max(col.implicitHeight, 40) + 2 * Theme.pad
            activeFocusOnTab: true
            opacity: r.enabled ? 1 : 0.72
            Accessible.role: Accessible.Button
            Accessible.name: sentence.text.replace(/<[^>]+>/g, "") + ". " + status.text
            Keys.onReturnPressed: rl.panel.edit(r)
            Keys.onEnterPressed: rl.panel.edit(r)
            Keys.onSpacePressed: rl.panel.act("automations.toggle", { rule: r.id })
            Keys.onDownPressed: rl.focusRow(rows, index + 1)
            Keys.onUpPressed: index > 0 ? rl.focusRow(rows, index - 1) : newBtn.forceActiveFocus()
            Keys.onPressed: event => { if (event.key === Qt.Key_T) { rl.panel.act("automations.run", { rule: r.id }); event.accepted = true } }
            MouseArea {
                anchors.fill: parent
                onClicked: rl.panel.edit(row.r)
            }
            FocusRing { anchors.fill: parent; shown: row.activeFocus; corner: Theme.rLg }
            Column {
                id: col
                x: Theme.pad
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 2 * Theme.pad - ends.width - Theme.gap
                spacing: 2
                Label {
                    id: sentence
                    width: col.width
                    wrapMode: Text.Wrap
                    textFormat: Text.StyledText
                    text: A.sentence(row.r.parts || {}, rl.tr, rl.d.labels)
                }
                Label {
                    id: status
                    width: col.width
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fsCaption
                    color: row.trouble && row.r.state !== "waiting" ? Theme.warning : Theme.dim
                    text: {
                        var parts = []
                        if (row.r.name) parts.push(row.r.name)
                        parts.push(rl.stateWords(row.r))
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
                id: ends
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
                // The switch: a track with its knob, on in the accent.
                Rectangle {
                    id: sw
                    readonly property bool on: row.r.enabled === true
                    anchors.verticalCenter: parent.verticalCenter
                    width: 44
                    height: 24
                    radius: Math.min(Theme.rFull, height / 2)
                    color: on ? Theme.accent : Theme.containerHigh
                    border.width: 1
                    border.color: on ? Theme.accent : Theme.outline
                    activeFocusOnTab: true
                    Accessible.role: Accessible.CheckBox
                    Accessible.checkable: true
                    Accessible.checked: on
                    Accessible.name: A.put(rl.tr(on ? "mod-automations-ui.rules.switch_off" : "mod-automations-ui.rules.switch_on"), { name: row.r.name || row.r.id })
                    Keys.onSpacePressed: rl.panel.act("automations.toggle", { rule: row.r.id })
                    Keys.onReturnPressed: rl.panel.act("automations.toggle", { rule: row.r.id })
                    Rectangle {
                        width: 18
                        height: 18
                        radius: 9
                        anchors.verticalCenter: parent.verticalCenter
                        x: sw.on ? sw.width - width - 3 : 3
                        color: sw.on ? Theme.fgOnSelected : Theme.dim
                    }
                    MouseArea {
                        anchors.fill: parent
                        onClicked: rl.panel.act("automations.toggle", { rule: row.r.id })
                    }
                    FocusRing { anchors.fill: parent; shown: sw.activeFocus; corner: sw.radius }
                }
            }
        }
    }

    // ---- No rules yet: the presets as cards to tap.
    Label {
        visible: rl.rules.length === 0
        width: rl.width
        wrapMode: Text.Wrap
        dim: true
        text: rl.tr("mod-automations-ui.rules.empty")
    }
    Flow {
        visible: rl.rules.length === 0
        width: rl.width
        spacing: Theme.gap
        Repeater {
            id: presetRep
            onItemAdded: rl.presetsMade = presetRep.count
            onItemRemoved: rl.presetsMade = presetRep.count
            model: rl.rules.length === 0 ? (rl.d.presets || []) : []
            delegate: Block {
                id: card
                required property var modelData
                required property int index
                width: (rl.width - 2 * Theme.gap) / 3
                implicitHeight: pcol.implicitHeight + 2 * Theme.pad + Theme.xs
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: A.put(rl.tr("mod-automations-ui.rules.add_preset_a11y"), { name: rl.tr(modelData.name) })
                function add() { rl.panel.act("automations.preset", { preset: modelData.id }) }
                Keys.onReturnPressed: add()
                Keys.onEnterPressed: add()
                Keys.onSpacePressed: add()
                Keys.onRightPressed: rl.focusRow(presetRep, index + 1)
                Keys.onLeftPressed: rl.focusRow(presetRep, index - 1)
                MouseArea { anchors.fill: parent; onClicked: card.add() }
                FocusRing { anchors.fill: parent; shown: card.activeFocus; corner: Theme.rLg }
                Column {
                    id: pcol
                    x: Theme.pad
                    y: Theme.pad
                    width: parent.width - 2 * Theme.pad
                    spacing: Theme.xs
                    Row {
                        spacing: Theme.xs
                        Icon { name: card.modelData.icon || "bolt"; anchors.verticalCenter: parent.verticalCenter }
                        Label { text: rl.tr(card.modelData.name); font.pixelSize: Theme.fsLabel; anchors.verticalCenter: parent.verticalCenter }
                    }
                    Label {
                        width: pcol.width
                        wrapMode: Text.Wrap
                        textFormat: Text.StyledText
                        font.pixelSize: Theme.fsCaption
                        text: A.sentence(card.modelData.parts || {}, rl.tr, rl.d.labels)
                    }
                    Label {
                        width: pcol.width
                        wrapMode: Text.Wrap
                        dim: true
                        font.pixelSize: Theme.fsCaption
                        text: rl.tr(card.modelData.name + ".help")
                    }
                    Label {
                        color: Theme.accent
                        font.pixelSize: Theme.fsCaption
                        text: "+ " + rl.tr("mod-automations-ui.rules.add_preset")
                    }
                }
            }
        }
    }

    // ---- The rules your settings make (K180, `runtime.automatic`; session 38): the shell runs them itself, they are
    // listed here beside yours, marked as made by their setting, and changed there (the button opens its row).
    Watch { doc: "runtime.automatic"; active: rl.visible }
    readonly property var made: ((Store.docs["runtime.automatic"] || {}).rules || []).filter(function (r) { return r.on === true })
    function said(w) { return w ? A.put(I18n.tr(w.key), w.args || {}) : "" }
    function madeSentence(r) {
        var does = r.then ? [rl.said(r.then)] : (r.steps || []).map(rl.said)
        var s = rl.said(r.when) + ", " + does.join(", ")
        if (r.until) s += " " + rl.said(r.until)
        if (r.unless) s += " (" + rl.said(r.unless) + ")"
        return s
    }
    Label {
        visible: rl.made.length > 0
        topPadding: Theme.gap
        text: I18n.tr("automatic.title")
        font.pixelSize: Theme.fsLabel
        font.weight: Theme.wMedium
    }
    Repeater {
        model: rl.made
        delegate: Block {
            id: mrow
            required property var modelData
            readonly property var r: modelData
            width: rl.width
            implicitHeight: Math.max(mcol.implicitHeight, 40) + 2 * Theme.pad
            Accessible.role: Accessible.StaticText
            Accessible.name: msentence.text + ". " + mstatus.text
            Icon {
                id: micon
                x: Theme.pad
                anchors.verticalCenter: parent.verticalCenter
                name: mrow.r.icon || "settings"
                glyph: "⚙"
                color: mrow.r.holding ? Theme.accent : Theme.dim
            }
            Column {
                id: mcol
                anchors.left: micon.right
                anchors.leftMargin: Theme.gap
                anchors.right: mlink.left
                anchors.rightMargin: Theme.gap
                anchors.verticalCenter: parent.verticalCenter
                spacing: 2
                Label {
                    id: msentence
                    width: mcol.width
                    wrapMode: Text.Wrap
                    text: rl.madeSentence(mrow.r)
                }
                Label {
                    id: mstatus
                    width: mcol.width
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fsCaption
                    color: Theme.dim
                    text: {
                        var parts = [A.put(I18n.tr("automatic.made_by"), {
                            setting: I18n.tr("automatic.rule." + mrow.r.id) + " › " + I18n.tr("config." + mrow.r.setting + ".label") })]
                        if (mrow.r.holding) parts.push(I18n.tr("automatic.holding"))
                        return parts.join(" · ")
                    }
                }
            }
            // Made by a setting: no switch of its own here — its setting is where it changes.
            Button {
                id: mlink
                anchors { right: parent.right; rightMargin: Theme.pad; verticalCenter: parent.verticalCenter }
                icon: "settings"
                label: I18n.tr("automatic.edit")
                onClicked: Store.act("ui.close", {}, function () { Store.act("settings.open", { key: mrow.r.setting }) })
            }
        }
    }
}
