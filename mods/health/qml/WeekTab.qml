import QtQuick
import qs.core
import qs.components
import "Health.js" as H

// The panel's Week (W100, docs/ux/health.md Tier 3 "Your week", "Patterns", "Ask about my week"): the seven days before
// today against the seven before those, figure by figure, each with the direction that is better for it in words and
// colour; stress by weekday; the week's nights; the notes. Then the patterns from the history, always with their counts
// and never as a cause (with too few days, it says how many it still needs). Then the user's own data: ask about the week
// (`health.ask`; a refusal says why, in its own words), export it as CSV or JSON (the file's path is shown), or forget it
// all (asked twice).
Column {
    id: wk
    required property var pane
    readonly property var w: pane.d.week || ({})
    readonly property var pt: pane.d.patterns || ({})
    readonly property var hist: pane.d.history || ({})
    property string askAnswer: ""
    property bool askRefused: false
    property string exportPath: ""
    property bool confirming: false
    width: parent ? parent.width : 400
    spacing: Theme.pad + Theme.xs
    function tr(k) { return I18n.tr(k) }
    function fmt(id, v) {
        if (v === null || v === undefined) return "—"
        if (id === "steps") return H.group(v, Qt.locale())
        if (id === "sleep_hours") return Number(v).toFixed(1)
        return H.num(Math.round(v * 10) / 10)
    }
    function ask() {
        var q = field.text.trim()
        Store.act("health.ask", { text: q }, function (done, err) {
            wk.askRefused = !!err
            wk.askAnswer = err ? (err.msg || "mod-health.ask.no_ai") : "mod-health.ui.ask.sent"
        })
    }
    function exportAs(format) {
        Store.act("health.export", { format: format }, function (done, err) {
            wk.exportPath = err ? "" : ((done && done.data && done.data.path) || "")
            wk.pane.errorKey = err ? (err.msg || "mod-health.error.format") : ""
        })
    }

    Heading {
        text: wk.tr("mod-health.ui.week.title")
        aside: wk.w.from ? H.dateOf(wk.w.from, wk.tr) + " – " + H.dateOf(wk.w.to, wk.tr) : ""
    }

    // ---- Now against before.
    Column {
        width: parent.width
        spacing: 0
        Item {
            width: parent.width
            height: hBefore.implicitHeight + Theme.xs
            Small {
                id: hBefore
                anchors.right: parent.right
                anchors.rightMargin: Math.round(parent.width * 0.3)
                text: wk.tr("mod-health.ui.week.before")
            }
            Small {
                anchors.right: hBefore.left
                anchors.rightMargin: Theme.pad + Theme.xs
                text: wk.tr("mod-health.ui.week.now")
            }
        }
        Repeater {
            model: wk.w.rows || []
            Item {
                id: wr
                required property var modelData
                readonly property bool both: modelData.now !== undefined && modelData.now !== null && modelData.before !== undefined && modelData.before !== null
                readonly property real rel: both && Math.abs(modelData.before) > 1e-6 ? (modelData.now - modelData.before) / modelData.before : 0
                readonly property bool same: !both || Math.abs(rel) < 0.06   // the daemon's own line for its week notes (insights.rs)
                readonly property bool better: !same && ((modelData.better === "up") === (modelData.now > modelData.before))
                width: parent.width
                height: Math.max(Theme.controlH - 4, label.implicitHeight + Theme.gap)
                Accessible.role: Accessible.StaticText
                Accessible.name: label.text + ": " + nowText.text + ", " + wk.tr("mod-health.ui.week.before") + " " + beforeText.text + ", " + verdict.text
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Qt.alpha(Theme.outline, 0.35) }
                Text {
                    id: label
                    anchors.verticalCenter: parent.verticalCenter
                    text: wk.tr("mod-health.ui.what." + wr.modelData.id)
                    color: Theme.fg
                    font.pixelSize: Theme.fsLabel
                    font.family: Theme.fam(text, Theme.families)
                }
                Fig {
                    id: nowText
                    anchors.right: beforeText.left
                    anchors.rightMargin: Theme.pad + Theme.xs
                    anchors.verticalCenter: parent.verticalCenter
                    text: wk.fmt(wr.modelData.id, wr.modelData.now) + (wr.modelData.unit ? " " + wr.modelData.unit : "")
                }
                Text {
                    id: beforeText
                    anchors.right: parent.right
                    anchors.rightMargin: Math.round(parent.width * 0.3)
                    anchors.verticalCenter: parent.verticalCenter
                    text: wk.fmt(wr.modelData.id, wr.modelData.before)
                    color: Theme.dim
                    font.pixelSize: Theme.fsLabel
                    font.features: ({ "tnum": 1 })
                    font.family: Theme.fam(text, Theme.families)
                }
                Row {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: Theme.xs
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: wr.same ? "=" : wr.modelData.now > wr.modelData.before ? "↑" : "↓"
                        color: wr.same ? Theme.dim : wr.better ? Theme.dataColor(2) : Theme.dataColor(3)
                        font.pixelSize: Theme.fsLabel
                        font.family: Theme.fam(text, Theme.families)
                    }
                    Text {
                        id: verdict
                        anchors.verticalCenter: parent.verticalCenter
                        text: wr.same ? wk.tr("mod-health.ui.week.same") : wr.better ? wk.tr("mod-health.ui.week.better") : wk.tr("mod-health.ui.week.worse")
                        color: wr.same ? Theme.dim : wr.better ? Theme.dataColor(2) : Theme.dataColor(3)
                        font.pixelSize: Theme.fsCaption
                        font.family: Theme.fam(text, Theme.families)
                    }
                }
            }
        }
        Small {
            topPadding: Theme.gap
            width: parent.width
            wrapMode: Text.Wrap
            visible: wk.w.km !== undefined
            text: H.fill(wk.tr(wk.w.runs === 1 ? "mod-health.ui.week.runs.one" : "mod-health.ui.week.runs"), { n: wk.w.runs || 0, km: H.num(wk.w.km || 0), before: H.num(wk.w.km_before || 0) })
        }
    }

    // ---- Stress by weekday and the week's nights, side by side.
    Row {
        width: parent.width
        spacing: Theme.pad + Theme.xs
        Column {
            id: byDay
            width: Math.floor((parent.width - parent.spacing) / 2)
            spacing: Theme.xs
            Heading { width: parent.width; text: wk.tr("mod-health.ui.week.stress") }
            Row {
                id: sRow
                width: parent.width
                spacing: Theme.xs
                readonly property real bw: Math.floor((width - 6 * spacing) / 7)
                Repeater {
                    model: wk.w.stress_by_weekday || []
                    Column {
                        required property var modelData
                        required property int index
                        readonly property bool has: modelData !== null && modelData !== undefined
                        width: sRow.bw
                        spacing: 2
                        Accessible.role: Accessible.StaticText
                        Accessible.name: wk.tr("mod-health.ui.weekday." + index) + " " + (has ? modelData : wk.tr("mod-health.ui.no_data"))
                        Item {
                            width: parent.width
                            height: Math.max(36, Theme.fs * 3)
                            Rectangle {
                                anchors.bottom: parent.bottom
                                anchors.horizontalCenter: parent.horizontalCenter
                                width: Math.min(parent.width, 14)
                                height: parent.parent.has ? Math.max(2, parent.height * parent.parent.modelData / 60) : 1
                                radius: 2
                                color: !parent.parent.has ? Theme.outline : parent.parent.modelData <= 25 ? Qt.alpha(Theme.dataColor(1), 0.6)
                                    : parent.parent.modelData <= 50 ? Qt.alpha(Theme.dataColor(3), 0.55) : Theme.dataColor(3)
                            }
                        }
                        Small {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: wk.tr("clock.weekday." + (index + 1))
                        }
                    }
                }
            }
        }
        Column {
            width: parent.width - byDay.width - parent.spacing
            spacing: Theme.xs
            Heading { width: parent.width; text: wk.tr("mod-health.ui.week.nights") }
            Row {
                id: nRow
                width: parent.width
                spacing: Theme.xs
                readonly property real bw: Math.floor((width - 6 * spacing) / 7)
                Repeater {
                    model: wk.w.sleep || []
                    Column {
                        required property var modelData
                        readonly property bool has: modelData.score !== null && modelData.score !== undefined
                        width: nRow.bw
                        spacing: 2
                        Accessible.role: Accessible.StaticText
                        Accessible.name: H.dateOf(modelData.date, wk.tr) + " " + (has ? modelData.score + ", " + modelData.hours + " h" : wk.tr("mod-health.ui.no_data"))
                        Rectangle {
                            width: parent.width
                            height: Math.max(36, Theme.fs * 3) - hoursText.implicitHeight - 2
                            radius: 3
                            color: !parent.has ? Qt.alpha(Theme.outline, 0.3) : Qt.alpha(Theme.dataColor(1), Math.max(0.15, Math.min(1, (parent.modelData.score - 40) / 55)))
                            Text {
                                anchors.centerIn: parent
                                text: parent.parent.has ? String(parent.parent.modelData.score) : "—"
                                color: Theme.fg
                                font.pixelSize: Theme.fsCaption
                                font.features: ({ "tnum": 1 })
                                font.family: Theme.fam(text, Theme.families)
                            }
                        }
                        Small {
                            id: hoursText
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: parent.has ? Number(parent.modelData.hours).toFixed(1) : ""
                            tnum: true
                        }
                        Small {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: wk.tr("clock.weekday." + (H.weekdayOf(parent.modelData.date) + 1))
                        }
                    }
                }
            }
        }
    }

    Notes { visible: (wk.w.notes || []).length > 0; width: parent.width; notes: wk.w.notes || []; ink: Theme.dataColor(3) }

    // ---- Patterns, honestly counted.
    Column {
        width: parent.width
        spacing: Theme.gap
        Heading { text: wk.tr("mod-health.ui.patterns"); aside: H.fill(wk.tr("mod-health.ui.patterns.days"), { n: wk.pt.days || 0 }) }
        Text {
            visible: wk.pt.state === "few_days"
            width: parent.width
            wrapMode: Text.Wrap
            text: H.fill(wk.tr("mod-health.ui.patterns.few"), { need: wk.pt.need || 10, observed: wk.pt.observed || 0 })
            color: Theme.dim
            font.pixelSize: Theme.fsLabel
            font.family: Theme.fam(text, Theme.families)
        }
        Repeater {
            model: wk.pt.state === "ok" ? (wk.pt.items || []) : []
            Item {
                id: pat
                required property var modelData
                width: wk.width
                height: Math.max(pline.implicitHeight, counts.implicitHeight)
                Accessible.role: Accessible.StaticText
                Accessible.name: pline.text + " " + counts.text
                Text {
                    id: pline
                    width: parent.width - counts.width - Theme.pad
                    wrapMode: Text.Wrap
                    text: H.note(pat.modelData, wk.tr)
                    color: Theme.fg
                    font.pixelSize: Theme.fsLabel
                    font.family: Theme.fam(text, Theme.families)
                }
                Small {
                    id: counts
                    anchors.right: parent.right
                    text: H.fill(wk.tr("mod-health.ui.patterns.n"), { na: pat.modelData.a.na, nb: pat.modelData.a.nb })
                    tnum: true
                }
            }
        }
        Small {
            visible: wk.pt.state === "ok"
            width: parent.width
            wrapMode: Text.Wrap
            text: wk.tr("mod-health.ui.patterns.caveat")
        }
    }

    // ---- Ask about my week (the AI mod, a local model only).
    Column {
        width: parent.width
        spacing: Theme.gap
        Heading { text: wk.tr("mod-health.action.ask") }
        Row {
            width: parent.width
            spacing: Theme.gap
            Rectangle {
                width: parent.width - askButton.width - Theme.gap
                height: Theme.controlH
                radius: Theme.keycap ? Theme.rFull : Theme.rSm
                color: Theme.surface
                border.width: field.activeFocus ? Math.max(1, Theme.outlineW) : 1
                border.color: field.activeFocus ? Theme.focusRing : Theme.outline
                TextInput {
                    id: field
                    x: Theme.pad
                    width: parent.width - 2 * Theme.pad
                    height: parent.height
                    verticalAlignment: TextInput.AlignVCenter
                    font.pixelSize: Theme.fs
                    font.family: Theme.fam(text, Theme.families)
                    color: Theme.fg
                    selectionColor: Theme.selected
                    selectedTextColor: Theme.fgOnSelected
                    clip: true
                    activeFocusOnTab: true
                    Keys.onReturnPressed: wk.ask()
                    Keys.onEnterPressed: wk.ask()
                    Accessible.role: Accessible.EditableText
                    Accessible.name: wk.tr("mod-health.action.ask")
                }
                Text {
                    visible: field.text === "" && !field.activeFocus
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left
                    anchors.leftMargin: Theme.pad
                    width: parent.width - 2 * Theme.pad
                    elide: Text.ElideRight
                    text: wk.tr("mod-health.ui.ask.placeholder")
                    color: Theme.dim
                    font.pixelSize: Theme.fs
                    font.family: Theme.fam(text, Theme.families)
                }
            }
            Button {
                id: askButton
                label: wk.tr("mod-health.ui.ask.go")
                onClicked: wk.ask()
            }
        }
        Text {
            visible: wk.askAnswer !== ""
            width: parent.width
            wrapMode: Text.Wrap
            text: wk.tr(wk.askAnswer)
            color: wk.askRefused ? Theme.fg : Theme.dim
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
        }
    }

    // ---- The data is the user's: export, forget.
    Column {
        width: parent.width
        spacing: Theme.gap
        Heading {
            text: wk.tr("mod-health.ui.data")
            aside: wk.hist.days ? H.fill(wk.tr("mod-health.ui.history.short"), { n: wk.hist.days }) : ""
        }
        Flow {
            width: parent.width
            spacing: Theme.gap
            Button { label: wk.tr("mod-health.ui.export.csv"); onClicked: wk.exportAs("csv") }
            Button { label: wk.tr("mod-health.ui.export.json"); onClicked: wk.exportAs("json") }
            Button { visible: !wk.confirming; label: wk.tr("mod-health.ui.forget"); onClicked: wk.confirming = true }
        }
        Small {
            visible: wk.exportPath !== ""
            width: parent.width
            wrapMode: Text.WrapAnywhere
            text: H.fill(wk.tr("mod-health.ui.export.saved"), { path: wk.exportPath })
        }
        Column {
            visible: wk.confirming
            width: parent.width
            spacing: Theme.gap
            Text {
                width: parent.width
                wrapMode: Text.Wrap
                text: H.fill(wk.tr("mod-health.ui.forget.confirm"), { n: wk.hist.days || 0 })
                color: Theme.fg
                font.pixelSize: Theme.fsLabel
                font.family: Theme.fam(text, Theme.families)
            }
            Row {
                spacing: Theme.gap
                Button {
                    label: wk.tr("mod-health.ui.forget.yes")
                    onClicked: Store.act("health.forget", {}, function (done, err) {
                        wk.confirming = false
                        wk.pane.errorKey = err ? (err.msg || "mod-health.ui.state.unknown") : ""
                    })
                }
                Button { label: wk.tr("mod-health.ui.cancel"); onClicked: wk.confirming = false }
            }
        }
    }
}
