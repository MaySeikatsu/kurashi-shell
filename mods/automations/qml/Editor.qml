import QtQuick
import qs.core
import qs.kit
import "Auto.js" as A

// The rule editor (W105, docs/ux/automations.md "The editor"): a name, When, Only if, Do, When it ends, Ask first —
// each built from pickers over what exists — and under every part its text form as the config holds it (the daemon's
// `automations.preview` prints and checks the draft; the first problem is shown at its part). Save, Test it, Delete
// (asks), Cancel (Esc). `keys` is the name field (K171).
Column {
    id: ed
    required property var panel
    readonly property var draft: panel.draft
    readonly property var cat: panel.ed
    readonly property Item keys: nameLine.input
    property var preview: null
    property bool confirmDelete: false
    property string error: ""
    spacing: Theme.pad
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

    // ---- name
    Column {
        width: ed.width
        spacing: 2
        Label { text: ed.tr("mod-automations-ui.editor.name"); dim: true; font.pixelSize: Theme.fsCaption }
        Line {
            id: nameLine
            width: ed.width
            text: ed.draft.name
            hint: ed.tr("mod-automations-ui.editor.name_hint")
            a11y: ed.tr("mod-automations-ui.editor.name")
            onEdited: t => { ed.draft.name = t; ed.changed(false) }
            onDone: saveBtn.press()
        }
    }

    Part {
        host: ed
        field: "when"
        title: ed.tr("mod-automations-ui.editor.when")
        help: ed.tr("mod-automations-ui.editor.when_help")
    }
    Part {
        host: ed
        field: "only_if"
        title: ed.tr("mod-automations-ui.editor.only_if")
        help: ed.tr("mod-automations-ui.editor.only_if_help")
    }
    StepPart {
        host: ed
        field: "then"
        title: ed.tr("mod-automations-ui.editor.then")
        help: ed.tr("mod-automations-ui.editor.then_help")
    }
    StepPart {
        host: ed
        field: "else"
        title: ed.tr("mod-automations-ui.editor.else")
        help: ed.tr("mod-automations-ui.editor.else_help")
    }

    // ---- Ask first: on and inert, with the reason, when a step always asks (Shōjiki).
    Row {
        spacing: Theme.gap
        Button {
            id: askBtn
            label: ed.tr("mod-automations-ui.editor.ask")
            icon: (ed.draft.ask || ed.draft.ask_forced) ? "check_box" : "check_box_outline_blank"
            enabled: !ed.draft.ask_forced
            Accessible.name: label + ": " + ed.tr((ed.draft.ask || ed.draft.ask_forced) ? "mod-automations-ui.on" : "mod-automations-ui.off")
            onClicked: { ed.draft.ask = !ed.draft.ask; ed.changed(true) }
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            width: ed.width - askBtn.width - Theme.gap
            wrapMode: Text.Wrap
            dim: true
            font.pixelSize: Theme.fsCaption
            text: ed.draft.ask_forced ? ed.tr("mod-automations-ui.editor.ask_forced") : ed.tr("mod-automations-ui.editor.ask_help")
        }
    }

    Label {
        visible: ed.error !== ""
        width: ed.width
        wrapMode: Text.Wrap
        color: Theme.error
        text: ed.error
    }
    Row {
        spacing: Theme.gap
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

    // A fact list (When, Only if): all or any, the rows, Add; a part that mixes and with or is edited as its text.
    component Part: Column {
        id: part
        required property Item host
        required property string field
        required property string title
        required property string help
        readonly property var value: host.draft[field]
        readonly property bool asText: typeof value === "string"
        width: host.width
        spacing: Theme.xs
        Label { text: part.title; font.pixelSize: Theme.fsLabel }
        Label { text: part.help; dim: true; font.pixelSize: Theme.fsCaption; width: part.width; wrapMode: Text.Wrap }
        Line {
            visible: part.asText
            width: part.width
            text: part.asText ? part.value : ""
            a11y: part.title
            bad: host.problemAt(part.field) !== ""
            onEdited: t => { host.draft[part.field] = t; host.changed(false) }
        }
        Button {
            visible: !part.asText && (part.value.facts || []).length > 1
            label: host.tr(part.value.join === "or" ? "mod-automations-ui.join.any" : "mod-automations-ui.join.all")
            icon: "swap_horiz"
            onClicked: { part.value.join = part.value.join === "or" ? "and" : "or"; host.changed(true) }
        }
        Repeater {
            model: part.asText ? 0 : (part.value.facts || []).length
            delegate: Block {
                required property int index
                width: part.width
                implicitHeight: row.implicitHeight + 2 * Theme.gap
                FactRow {
                    id: row
                    x: Theme.gap
                    y: Theme.gap
                    width: parent.width - 2 * Theme.gap
                    fact: part.value.facts[index]
                    ed: host.cat
                    onChanged: s => host.changed(s)
                    onRemoved: { part.value.facts.splice(index, 1); host.changed(true) }
                }
            }
        }
        Button {
            visible: !part.asText
            label: host.tr("mod-automations-ui.editor.add_fact")
            icon: "add"
            onClicked: { part.value.facts.push(A.freshFact("app")); host.changed(true) }
        }
        Words { host: part.host; field: part.field }
    }

    // A step list (Do, When it ends): the rows in order, Add.
    component StepPart: Column {
        id: sp
        required property Item host
        required property string field
        required property string title
        required property string help
        readonly property var list: host.draft[field] || []
        width: host.width
        spacing: Theme.xs
        Label { text: sp.title; font.pixelSize: Theme.fsLabel }
        Label { text: sp.help; dim: true; font.pixelSize: Theme.fsCaption; width: sp.width; wrapMode: Text.Wrap }
        Repeater {
            model: sp.list.length
            delegate: Block {
                required property int index
                width: sp.width
                implicitHeight: srow.implicitHeight + 2 * Theme.gap
                StepRow {
                    id: srow
                    x: Theme.gap
                    y: Theme.gap
                    width: parent.width - 2 * Theme.gap
                    step: sp.list[index]
                    ed: host.cat
                    first: index === 0
                    last: index === sp.list.length - 1
                    onChanged: s => host.changed(s)
                    onRemoved: { sp.list.splice(index, 1); host.changed(true) }
                    onMoved: by => {
                        var to = index + by
                        var it = sp.list.splice(index, 1)[0]
                        sp.list.splice(to, 0, it)
                        host.changed(true)
                    }
                }
            }
        }
        Button {
            label: host.tr("mod-automations-ui.editor.add_step")
            icon: "add"
            onClicked: {
                if (!host.draft[sp.field]) host.draft[sp.field] = []
                host.draft[sp.field].push(A.freshStep("act"))
                host.changed(true)
            }
        }
        Words { host: sp.host; field: sp.field }
    }

    // Under a part: its text form as the config holds it, or the problem the daemon found in it.
    component Words: Label {
        required property Item host
        required property string field
        readonly property string bad: host.problemAt(field)
        width: host.width
        wrapMode: Text.WrapAnywhere
        font.pixelSize: Theme.fsCaption
        color: bad !== "" ? Theme.error : Theme.dim
        text: bad !== "" ? bad : (host.texts[field] ? host.tr("mod-automations-ui.editor.as_text") + " " + host.texts[field] : "")
        visible: text !== ""
    }
}
