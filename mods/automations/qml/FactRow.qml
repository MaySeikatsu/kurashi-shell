import QtQuick
import qs.core
import qs.kit
import "Auto.js" as A

// One fact of When or Only if (W105, docs/ux/automations.md "Facts"): its kind picked from the editor's catalogue, its
// value from what exists now (the apps with a window, the screens, the paired devices, the Wi-Fi you are on), `not`,
// and remove. It edits `fact` in place and says `changed(structural)`: a new kind re-draws the row, a typed value
// does not (so a field keeps the keys).
Column {
    id: fr
    required property var fact
    required property var ed
    signal changed(bool structural)
    signal removed()
    spacing: Theme.xs
    function tr(k) { return I18n.tr(k) }
    readonly property var kinds: (ed.facts || []).map(function (f) {
        return { value: f.kind, label: fr.tr("mod-automations-ui.fact." + f.kind) }
    })
    readonly property var spec: (ed.facts || []).filter(function (f) { return f.kind === fr.fact.kind })[0] || { shape: "value", picks: "" }
    readonly property var picks: {
        var src = ((ed.options || {})[spec.picks]) || []
        var list = src.map(function (v) { return { value: v, label: spec.picks === "phases" ? fr.tr("mod-automations-ui.phase." + v) : v } })
        if (fact.value !== undefined && fact.value !== "" && src.indexOf(fact.value) < 0) list.push({ value: fact.value, label: String(fact.value) })
        return list
    }
    readonly property var opChoices: (ed.ops || ["=", "!=", "<", ">", "<=", ">="]).map(function (o) { return { value: o, label: o } })
    function set(key, v, structural) { fr.fact[key] = v; fr.changed(!!structural) }

    Row {
        spacing: Theme.gap
        Pick {
            width: 200
            options: fr.kinds
            value: fr.fact.kind
            a11y: fr.tr("mod-automations-ui.editor.fact_kind")
            onPicked: v => {
                var fresh = A.freshFact(v)
                Object.keys(fr.fact).forEach(function (k) { delete fr.fact[k] })
                Object.keys(fresh).forEach(function (k) { fr.fact[k] = fresh[k] })
                fr.changed(true)
            }
        }
        Button {
            label: fr.tr("mod-automations-ui.editor.not")
            primary: fr.fact.not === true
            Accessible.name: fr.tr("mod-automations-ui.editor.not_a11y") + (fr.fact.not ? ": " + fr.tr("mod-automations-ui.on") : "")
            onClicked: fr.set("not", !fr.fact.not, true)
        }
        IconButton {
            icon: "close"
            glyph: "×"
            a11y: fr.tr("mod-automations-ui.editor.remove_fact")
            onClicked: fr.removed()
        }
    }
    // The value, by the kind's shape.
    Loader {
        width: fr.width
        sourceComponent: ({ value: valueC, count: countC, time: timeC, days: daysC, months: daysC, doc: docC })[fr.spec.shape] || null
    }
    Component {
        id: valueC
        Column {
            spacing: Theme.xs
            Pick {
                width: fr.width
                visible: fr.picks.length > 0
                options: fr.picks
                value: fr.fact.value
                empty: fr.tr("mod-automations-ui.pick.choose")
                a11y: fr.tr("mod-automations-ui.fact." + fr.fact.kind)
                onPicked: v => fr.set("value", v, true)
            }
            Line {
                visible: fr.spec.picks !== "phases"
                // Typed only when the value is not one of the picks (then the pick above says it).
                text: (((fr.ed.options || {})[fr.spec.picks]) || []).indexOf(fr.fact.value) >= 0 ? "" : (fr.fact.value || "")
                hint: fr.tr("mod-automations-ui.editor.value_hint." + (fr.spec.picks || "value"))
                onEdited: t => fr.set("value", t, false)
            }
        }
    }
    Component {
        id: countC
        Row {
            spacing: Theme.gap
            Pick {
                width: 90
                options: fr.opChoices
                value: fr.fact.op
                a11y: fr.tr("mod-automations-ui.editor.compare")
                onPicked: v => fr.set("op", v, true)
            }
            Line {
                wide: false
                text: String(fr.fact.n)
                a11y: fr.tr("mod-automations-ui.fact." + fr.fact.kind)
                bad: isNaN(Number(text))
                onEdited: t => fr.set("n", Number(t), false)
            }
        }
    }
    Component {
        id: timeC
        Row {
            spacing: Theme.gap
            Line {
                wide: false
                text: fr.fact.from || ""
                hint: "22:00"
                a11y: fr.tr("mod-automations-ui.editor.from")
                bad: !/^\d{1,2}:\d{2}$/.test(text)
                onEdited: t => fr.set("from", t, false)
            }
            Label { anchors.verticalCenter: parent.verticalCenter; text: "–"; dim: true }
            Line {
                wide: false
                text: fr.fact.to || ""
                hint: fr.tr("mod-automations-ui.editor.to_hint")
                a11y: fr.tr("mod-automations-ui.editor.to")
                onEdited: t => fr.set("to", t, false)
            }
        }
    }
    Component {
        id: daysC
        Flow {
            spacing: Theme.xs
            Repeater {
                model: fr.fact.kind === "weekday" ? A.DAYS : A.MONTHS
                delegate: Button {
                    required property string modelData
                    required property int index
                    readonly property bool on: (fr.fact.days || []).indexOf(index + 1) >= 0
                    label: fr.tr("mod-automations-ui.short." + modelData)
                    primary: on
                    Accessible.name: label + (on ? ": " + fr.tr("mod-automations-ui.on") : "")
                    onClicked: {
                        var d = (fr.fact.days || []).slice()
                        var i = d.indexOf(index + 1)
                        if (i >= 0) d.splice(i, 1); else d.push(index + 1)
                        d.sort(function (a, b) { return a - b })
                        fr.set("days", d, true)
                    }
                }
            }
        }
    }
    Component {
        id: docC
        Column {
            spacing: Theme.xs
            Pick {
                width: fr.width
                options: ((fr.ed.options || {}).docs || []).map(function (d) { return { value: d, label: d } })
                value: fr.fact.doc
                a11y: fr.tr("mod-automations-ui.editor.document")
                onPicked: v => fr.set("doc", v, true)
            }
            Row {
                spacing: Theme.gap
                Line {
                    text: fr.fact.path || ""
                    hint: fr.tr("mod-automations-ui.editor.path_hint")
                    onEdited: t => fr.set("path", t, false)
                }
                Pick {
                    width: 90
                    options: [{ value: "", label: fr.tr("mod-automations-ui.editor.is_set") }].concat(fr.opChoices)
                    value: fr.fact.op || ""
                    a11y: fr.tr("mod-automations-ui.editor.compare")
                    onPicked: v => fr.set("op", v, true)
                }
                Line {
                    visible: (fr.fact.op || "") !== ""
                    text: fr.fact.value === undefined ? "" : String(fr.fact.value)
                    hint: fr.tr("mod-automations-ui.editor.value_hint.value")
                    onEdited: t => fr.set("value", A.typed(t), false)
                }
            }
        }
    }
}
