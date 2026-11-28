import QtQuick
import qs.core
import qs.kit
import "Auto.js" as A

// One step of Do or When it ends (W105, docs/ux/automations.md "Steps"): an action of the catalogue (grouped by its mod,
// a filter over the long list; one the daemon never lets a rule run drawn inert with the reason), its arguments as the
// action declares them; "Open an app" with the app and the screen; "Wait". Up, down and remove. Edits `step` in place.
Column {
    id: sr
    required property var step
    required property var ed
    required property bool first
    required property bool last
    signal changed(bool structural)
    signal removed()
    signal moved(int by)
    spacing: Theme.xs
    function tr(k) { return I18n.tr(k) }
    readonly property var catalogue: ed.catalogue || []
    readonly property var decl: catalogue.filter(function (a) { return a.id === sr.step.action })[0]
    readonly property var actions: catalogue
        .filter(function (a) { return a.id.indexOf("automations.") !== 0 || a.id === "automations.run" })
        .map(function (a) {
            return { value: a.id, label: sr.tr(a.label) !== a.label ? sr.tr(a.label) : a.id,
                     sub: a.id + (a.mod ? " · " + a.mod : ""), enabled: a.class !== "never",
                     reason: a.class === "never" ? "mod-automations.reason.never" : "" }
        })
    // The arguments to ask for: the declared ones, else the names an undeclared action lists.
    readonly property var argRows: {
        if (!decl) return []
        if (decl.schema) return decl.schema
        // An undeclared core action: the names its display form lists, and the ones the step already sets.
        var names = A.argNames(decl.args)
        Object.keys(sr.step.args || {}).forEach(function (k) { if (names.indexOf(k) < 0) names.push(k) })
        return names.map(function (n) { return { name: n, type: typeof (sr.step.args || {})[n] === "boolean" ? "bool" : "string", optional: true } })
    }
    function setArg(name, v) {
        if (!sr.step.args) sr.step.args = {}
        if (v === "" || v === undefined) delete sr.step.args[name]
        else sr.step.args[name] = v
        sr.changed(false)
    }

    // The step on one line where it fits: what kind, the action (or the app and its screen, or the seconds), move, remove.
    Flow {
        width: sr.width
        spacing: Theme.xs
        Pick {
            width: Math.max(130, implicitWidth)
            options: ["act", "launch", "wait"].map(function (k) { return { value: k, label: sr.tr("mod-automations-ui.step." + k) } })
            value: sr.step.kind
            a11y: sr.tr("mod-automations-ui.editor.step_kind")
            onPicked: v => {
                var fresh = A.freshStep(v)
                Object.keys(sr.step).forEach(function (k) { delete sr.step[k] })
                Object.keys(fresh).forEach(function (k) { sr.step[k] = fresh[k] })
                sr.changed(true)
            }
        }
        Loader {
            sourceComponent: sr.step.kind === "wait" ? waitC : sr.step.kind === "launch" ? launchC : actPickC
        }
        IconButton { icon: "arrow_upward"; glyph: "↑"; visible: !(sr.first && sr.last); enabled: !sr.first; a11y: sr.tr("mod-automations-ui.editor.up"); onClicked: sr.moved(-1) }
        IconButton { icon: "arrow_downward"; glyph: "↓"; visible: !(sr.first && sr.last); enabled: !sr.last; a11y: sr.tr("mod-automations-ui.editor.down"); onClicked: sr.moved(1) }
        IconButton { icon: "close"; glyph: "×"; a11y: sr.tr("mod-automations-ui.editor.remove_step"); onClicked: sr.removed() }
    }
    // Under it, an action's arguments as it declares them.
    Loader {
        width: sr.width
        active: sr.step.kind === "act" && !!sr.decl
        sourceComponent: actC
    }
    Component {
        id: actPickC
        Pick {
            implicitWidth: Math.min(sr.width - 130 - 3 * 32 - 4 * Theme.xs, 280)
            options: sr.actions
            value: sr.step.action
            empty: sr.tr("mod-automations-ui.pick.action")
            a11y: sr.tr("mod-automations-ui.step.act")
            onPicked: v => { sr.step.action = v; sr.step.args = {}; sr.changed(true) }
        }
    }
    Component {
        id: actC
        Column {
            spacing: Theme.xs
            Label {
                visible: !!sr.decl && sr.decl.class === "ask"
                width: sr.width
                wrapMode: Text.Wrap
                color: Theme.warning
                font.pixelSize: Theme.fsCaption
                text: sr.tr("mod-automations-ui.editor.asks_always")
            }
            Repeater {
                model: sr.argRows
                delegate: Row {
                    required property var modelData
                    spacing: Theme.gap
                    readonly property var cur: (sr.step.args || {})[modelData.name]
                    Label {
                        width: 120
                        anchors.verticalCenter: parent.verticalCenter
                        elide: Text.ElideRight
                        text: modelData.name + (modelData.optional || modelData.default !== undefined ? "" : " *")
                    }
                    Loader {
                        sourceComponent: modelData.type === "bool" ? boolC : (modelData.type === "enum" || modelData.type === "output") ? enumC : textC
                        property var arg: modelData
                        property var cur: parent.cur
                    }
                }
            }
        }
    }
    Component {
        id: boolC
        Row {
            id: br
            readonly property var arg: parent ? parent.arg : ({})
            readonly property var cur: parent ? parent.cur : undefined
            spacing: Theme.xs
            Repeater {
                model: [true, false]
                delegate: Button {
                    required property bool modelData
                    label: sr.tr(modelData ? "mod-automations-ui.on" : "mod-automations-ui.off")
                    primary: br.cur === modelData
                    onClicked: sr.setArg(br.arg.name, modelData)
                }
            }
        }
    }
    Component {
        id: enumC
        Pick {
            readonly property var arg: parent ? parent.arg : ({})
            readonly property var cur: parent ? parent.cur : undefined
            implicitWidth: 200
            options: (arg.type === "output" ? ((sr.ed.options || {}).outputs || []) : (arg.choices || [])).map(function (c) { return { value: c, label: c } })
            value: cur === undefined ? "" : cur
            empty: arg.default !== undefined ? String(arg.default) : sr.tr("mod-automations-ui.pick.choose")
            a11y: arg.name
            onPicked: v => sr.setArg(arg.name, v)
        }
    }
    Component {
        id: textC
        Line {
            readonly property var arg: parent ? parent.arg : ({})
            readonly property var cur: parent ? parent.cur : undefined
            text: cur === undefined ? "" : (typeof cur === "string" ? cur : JSON.stringify(cur))
            hint: arg.default !== undefined ? String(arg.default) : arg.name
            a11y: arg.name
            // A declared string stays words; anything else reads as JSON would (true, 3, words).
            onEdited: t => sr.setArg(arg.name, arg.type === "string" && sr.decl && sr.decl.schema ? t : A.typed(t))
        }
    }
    Component {
        id: launchC
        Row {
            spacing: Theme.xs
            Pick {
                width: 170
                free: true
                options: ((sr.ed.options || {}).launch || []).map(function (a) { return { value: a.id, label: a.name, sub: a.id } })
                value: sr.step.app
                empty: sr.tr("mod-automations-ui.pick.app")
                a11y: sr.tr("mod-automations-ui.step.launch")
                onPicked: v => { sr.step.app = v; sr.changed(true) }
            }
            Pick {
                width: 130
                options: [{ value: "", label: sr.tr("mod-automations-ui.editor.where_it_opens") }]
                    .concat(((sr.ed.options || {}).outputs || []).map(function (o) { return { value: o, label: o } }))
                value: sr.step.on || ""
                a11y: sr.tr("mod-automations-ui.editor.screen")
                onPicked: v => { if (v === "") delete sr.step.on; else sr.step.on = v; sr.changed(true) }
            }
        }
    }
    Component {
        id: waitC
        Row {
            spacing: Theme.gap
            Line {
                wide: false
                text: String(sr.step.secs)
                a11y: sr.tr("mod-automations-ui.step.wait")
                bad: !(Number(text) >= 1 && Number(text) <= 600)
                onEdited: t => { sr.step.secs = Number(t); sr.changed(false) }
            }
            Label { anchors.verticalCenter: parent.verticalCenter; dim: true; text: sr.tr("mod-automations-ui.editor.seconds") }
        }
    }
}
