import QtQuick
import qs.core
import qs.kit
import "Auto.js" as A

// The rule editor (W105, docs/ux/automations.md "The editor"), in the large card (K164) the panel asks for while it is
// open. On top the rule as one sentence — "When Steam is open, only if Discord is not open, do: open Discord on
// HDMI-A-1" — and its name. Under it the four parts as cards, When and Only if on the left, Do and When it ends on the
// right (one column when the card is narrow): each headed by its word and what it says now, its rows built from
// pickers over what exists, and its text form small at the bottom (the daemon's `automations.preview` prints and checks
// the draft; a problem is shown at its part). Ask first, then Save, Test it, Delete (asks), Cancel (Esc). The page
// scrolls only when a rule is long. `keys` is the name field (K171).
Item {
    id: ed
    required property var panel
    property real fillHeight: 0
    readonly property var draft: panel.draft
    readonly property var cat: panel.ed
    readonly property Item keys: nameLine.input
    property var preview: null
    property bool confirmDelete: false
    property string error: ""
    readonly property bool wide: width >= 820
    readonly property real colW: wide ? (width - Theme.pad - 12) / 2 : width - 12
    implicitHeight: fillHeight > 0 ? fillHeight : page.implicitHeight
    function tr(k) { return I18n.tr(k) }
    function payload() {
        return { id: draft.id, name: draft.name, enabled: draft.enabled, ask: draft.ask,
                 when: draft.when, only_if: draft.only_if, then: draft.then, else: draft.else }
    }
    // A structural change (a pick, a row added, moved or removed) hands the panel a fresh copy of the draft, so every
    // row reads it anew; a typed value edits it in place and keeps the field's keys. Every change asks the daemon for
    // the text forms again.
    function changed(structural) {
        if (structural) ed.panel.draft = A.copy(ed.panel.draft)
        ed.error = ""
        check.restart()
    }
    Timer {
        id: check
        interval: 250
        onTriggered: ed.panel.act("automations.preview", { rule: ed.payload() }, function (m, e) {
            ed.preview = m && m.data ? m.data : null
        })
    }
    Component.onCompleted: check.restart()
    readonly property var problem: preview && preview.ok === false ? preview.problem : null
    readonly property var texts: preview && preview.ok ? preview.text : ({})
    function problemAt(field) {
        return problem && problem.field === field ? A.put(tr(problem.key), { at: problem.at }) : ""
    }
    // A control that takes the keys is scrolled into view.
    function reveal(item) {
        if (!item || flick.contentHeight <= flick.height) return
        var y = item.mapToItem(page, 0, 0).y
        if (y < flick.contentY) flick.contentY = Math.max(0, y - Theme.pad)
        else if (y + item.height > flick.contentY + flick.height)
            flick.contentY = Math.min(flick.contentHeight - flick.height, y + item.height - flick.height + Theme.pad)
    }
    Connections {
        target: ed.Window.window
        function onActiveFocusItemChanged() {
            var it = ed.Window.window ? ed.Window.window.activeFocusItem : null
            for (var p = it; p; p = p.parent) if (p === page) { ed.reveal(it); return }
        }
    }

    Flickable {
        id: flick
        anchors.fill: parent
        contentWidth: width
        contentHeight: page.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height

        Column {
            id: page
            width: flick.width
            spacing: Theme.pad

            // ---- The rule as a sentence, and its name.
            Block {
                width: page.width
                implicitHeight: head.implicitHeight + 2 * Theme.pad
                Column {
                    id: head
                    x: Theme.pad
                    y: Theme.pad
                    width: parent.width - 2 * Theme.pad
                    spacing: Theme.gap
                    Label {
                        width: head.width
                        wrapMode: Text.Wrap
                        textFormat: Text.StyledText
                        font.pixelSize: Theme.fsLabel
                        lineHeight: 1.15
                        text: A.sentence(ed.draft, ed.tr, ed.cat.catalogue || ed.panel.d.labels)
                        Accessible.role: Accessible.StaticText
                        Accessible.name: text.replace(/<[^>]+>/g, "")
                    }
                    // The name, Ask first and the rule's buttons on one line where it fits.
                    Flow {
                        width: head.width
                        spacing: Theme.gap
                        Label { height: Theme.controlH; verticalAlignment: Text.AlignVCenter; dim: true; text: ed.tr("mod-automations-ui.editor.name") }
                        Line {
                            id: nameLine
                            width: Math.min(head.width - 80, 300)
                            text: ed.draft.name
                            hint: ed.tr("mod-automations-ui.editor.name_hint")
                            a11y: ed.tr("mod-automations-ui.editor.name")
                            onEdited: t => { ed.draft.name = t; ed.changed(false) }
                            onDone: saveBtn.press()
                        }
                        // Ask first: on and inert, with the reason, when a step always asks (Shōjiki).
                        Button {
                            id: askBtn
                            label: ed.tr("mod-automations-ui.editor.ask")
                            icon: (ed.draft.ask || ed.draft.ask_forced) ? "check_box" : "check_box_outline_blank"
                            enabled: !ed.draft.ask_forced
                            Accessible.name: label + ": " + ed.tr((ed.draft.ask || ed.draft.ask_forced) ? "mod-automations-ui.on" : "mod-automations-ui.off")
                            Accessible.description: helpLine.text
                            onClicked: { ed.draft.ask = !ed.draft.ask; ed.changed(true) }
                        }
                        Item { width: Theme.pad; height: 1 }
                        Button {
                            id: saveBtn
                            primary: true
                            label: ed.tr("mod-automations-ui.editor.save")
                            icon: "save"
                            enabled: !ed.problem
                            onClicked: ed.panel.act("automations.save", { rule: ed.payload() }, function (m, e) {
                                if (e) ed.error = ed.tr(e.msg || "mod-automations.error.write")
                                else ed.panel.back()
                            })
                        }
                        Button {
                            label: ed.tr("mod-automations-ui.editor.test")
                            icon: "play_arrow"
                            visible: ed.draft.id !== ""
                            onClicked: ed.panel.act("automations.run", { rule: ed.draft.id }, function (m, e) {
                                ed.error = e ? ed.tr(e.msg || "mod-automations.error.not_running") : ed.tr("mod-automations-ui.editor.tested")
                            })
                        }
                        Button {
                            label: ed.confirmDelete ? ed.tr("mod-automations-ui.editor.delete_sure") : ed.tr("mod-automations-ui.editor.delete")
                            icon: "delete"
                            visible: ed.draft.id !== ""
                            onClicked: {
                                if (!ed.confirmDelete) { ed.confirmDelete = true; return }
                                ed.panel.act("automations.delete", { rule: ed.draft.id }, function () { ed.panel.back() })
                            }
                        }
                        Button {
                            label: ed.tr("mod-automations-ui.editor.cancel")
                            onClicked: ed.panel.back()
                        }
                    }
                    // What Ask first does — or why it is on and cannot be switched off — and a refusal of the last try.
                    Label {
                        id: helpLine
                        visible: ed.draft.ask_forced === true
                        width: head.width
                        wrapMode: Text.Wrap
                        dim: !ed.draft.ask_forced
                        color: ed.draft.ask_forced ? Theme.warning : Theme.dim
                        font.pixelSize: Theme.fsCaption
                        text: ed.draft.ask_forced ? ed.tr("mod-automations-ui.editor.ask_forced") : ed.tr("mod-automations-ui.editor.ask_help")
                    }
                    Label {
                        visible: ed.error !== ""
                        width: head.width
                        wrapMode: Text.Wrap
                        color: Theme.error
                        text: ed.error
                    }
                }
            }

            // ---- The four parts: two columns when there is room.
            Flow {
                width: page.width
                spacing: Theme.pad
                Column {
                    width: ed.colW
                    spacing: Theme.pad
                    Part { host: ed; field: "when"; icon: "bolt" }
                    Part { host: ed; field: "only_if"; icon: "filter_alt" }
                }
                Column {
                    width: ed.colW
                    spacing: Theme.pad
                    StepPart { host: ed; field: "then"; icon: "play_arrow" }
                    StepPart { host: ed; field: "else"; icon: "undo" }
                }
            }
        }
    }
    ScrollEdge { view: flick }

    // A part's card: its icon and word ("When"), what it says now in words, the help line, the rows, Add, and the
    // text form small at the bottom.
    component Shell: Block {
        id: card
        required property Item host
        required property string field
        required property string icon
        readonly property string words: {
            var v = host.draft[field]
            if (field === "then" || field === "else") return A.steps(v, host.tr, host.cat.catalogue || host.panel.d.labels)
            return A.partWords(v, host.tr)
        }
        default property alias rows: body.data
        // The part's Add, at the end of its heading (an IconButton: the card stays short enough to read whole).
        property string addLabel: ""
        property bool canAdd: true
        signal add()
        width: host.colW
        implicitHeight: col.implicitHeight + 2 * Theme.pad + Theme.xs
        Column {
            id: col
            x: Theme.pad
            y: Theme.pad
            width: card.width - 2 * Theme.pad
            spacing: Theme.xs
            Row {
                width: col.width
                spacing: Theme.gap
                Icon { id: glyph; name: card.icon; anchors.verticalCenter: parent.verticalCenter }
                Label {
                    width: col.width - glyph.width - addBtn.width - 2 * Theme.gap
                    anchors.verticalCenter: parent.verticalCenter
                    wrapMode: Text.Wrap
                    textFormat: Text.StyledText
                    font.pixelSize: Theme.fsLabel
                    text: "<b>" + A.esc(card.host.tr("mod-automations-ui.editor." + card.field)) + "</b>"
                        + (card.words !== "" ? "  " + A.esc(card.words) : "")
                }
                IconButton {
                    id: addBtn
                    anchors.verticalCenter: parent.verticalCenter
                    visible: card.canAdd
                    icon: "add"
                    glyph: "+"
                    a11y: card.addLabel
                    onClicked: card.add()
                }
            }
            // What the part is for, while it is empty (a filled part says it in its own words above).
            Label {
                visible: card.words === ""
                width: col.width
                wrapMode: Text.Wrap
                dim: true
                font.pixelSize: Theme.fsCaption
                text: card.host.tr("mod-automations-ui.editor." + card.field + "_help")
            }
            Column {
                id: body
                width: col.width
                spacing: Theme.xs
            }
            Label {
                readonly property string bad: card.host.problemAt(card.field)
                width: col.width
                wrapMode: Text.WrapAnywhere
                font.pixelSize: Theme.fsCaption
                // A part that does not read yet is said in the dim ink: Save is inert until it reads (Shōjiki, not an alarm).
                color: bad !== "" ? Theme.warning : Theme.dim
                opacity: bad !== "" ? 1 : 0.8
                text: bad !== "" ? bad : (card.host.texts[card.field] ? card.host.tr("mod-automations-ui.editor.as_text") + " " + card.host.texts[card.field] : "")
                visible: text !== ""
            }
        }
    }

    // When, Only if: all or any, the facts, Add; a part that mixes and with or is edited as its text.
    component Part: Shell {
        id: part
        readonly property var value: host.draft[field]
        readonly property bool asText: typeof value === "string"
        canAdd: !asText
        addLabel: host.tr("mod-automations-ui.editor.add_fact")
        onAdd: { part.value.facts.push(A.freshFact("app")); part.host.changed(true) }
        Line {
            visible: part.asText
            width: parent ? parent.width : 0
            text: part.asText ? part.value : ""
            a11y: part.host.tr("mod-automations-ui.editor." + part.field)
            bad: part.host.problemAt(part.field) !== ""
            onEdited: t => { part.host.draft[part.field] = t; part.host.changed(false) }
        }
        Button {
            visible: !part.asText && (part.value.facts || []).length > 1
            label: part.host.tr(part.value.join === "or" ? "mod-automations-ui.join.any" : "mod-automations-ui.join.all")
            icon: "swap_horiz"
            onClicked: { part.value.join = part.value.join === "or" ? "and" : "or"; part.host.changed(true) }
        }
        Repeater {
            model: part.asText ? 0 : (part.value.facts || []).length
            delegate: FactRow {
                required property int index
                width: parent ? parent.width : 0
                fact: part.value.facts[index]
                ed: part.host.cat
                onChanged: s => part.host.changed(s)
                onRemoved: { part.value.facts.splice(index, 1); part.host.changed(true) }
            }
        }
    }

    // Do, When it ends: the steps in order, Add.
    component StepPart: Shell {
        id: sp
        readonly property var list: host.draft[field] || []
        addLabel: host.tr("mod-automations-ui.editor.add_step")
        onAdd: {
            if (!sp.host.draft[sp.field]) sp.host.draft[sp.field] = []
            sp.host.draft[sp.field].push(A.freshStep("act"))
            sp.host.changed(true)
        }
        Repeater {
            model: sp.list.length
            delegate: StepRow {
                required property int index
                width: parent ? parent.width : 0
                step: sp.list[index]
                ed: sp.host.cat
                first: index === 0
                last: index === sp.list.length - 1
                onChanged: s => sp.host.changed(s)
                onRemoved: { sp.list.splice(index, 1); sp.host.changed(true) }
                onMoved: by => {
                    var it = sp.list.splice(index, 1)[0]
                    sp.list.splice(index + by, 0, it)
                    sp.host.changed(true)
                }
            }
        }
    }
}
