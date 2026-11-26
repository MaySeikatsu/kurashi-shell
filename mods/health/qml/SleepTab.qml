import QtQuick
import qs.core
import qs.components
import "Health.js" as H

// The panel's Sleep (W100): last night's score and time asleep, the hypnogram, the time in each stage, the week's scores,
// the body overnight (resting heart rate, Pulse Ox, breathing), HRV against its usual range over 28 days, and the notes.
Column {
    id: s
    required property var pane
    readonly property var sl: pane.d.sleep || null
    readonly property var hrv: pane.d.hrv || null
    width: parent ? parent.width : 400
    spacing: Theme.pad + Theme.xs
    function tr(k) { return I18n.tr(k) }

    Text {
        visible: s.sl === null
        width: parent.width
        wrapMode: Text.Wrap
        text: s.tr("mod-health.ui.no_sleep")
        color: Theme.dim
        font.pixelSize: Theme.fs
        font.family: Theme.fam(text, Theme.families)
    }

    // ---- The night in one line: the score, its word, how long, from when to when.
    Row {
        visible: s.sl !== null
        spacing: Theme.pad
        Fig {
            id: score
            text: s.sl ? String(s.sl.score) : ""
            Accessible.role: Accessible.StaticText
            Accessible.name: s.sl ? H.fill(s.tr("mod-health.ui.sleep.a11y"), { score: s.sl.score, band: s.tr("mod-health.band.sleep." + s.sl.band),
                time: H.dur(s.sl.asleep_min, s.tr), from: H.hhmm(s.sl.start_ms), to: H.hhmm(s.sl.end_ms) }) : ""
            size: Theme.fsDisplay + 8
        }
        Column {
            anchors.verticalCenter: score.verticalCenter
            spacing: 2
            Row {
                spacing: Theme.xs
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 8; height: 8; radius: 4
                    color: Theme.dataColor(1)
                }
                Text {
                    text: s.sl ? s.tr("mod-health.band.sleep." + s.sl.band) : ""
                    color: Theme.fg
                    font.pixelSize: Theme.fsLabel
                    font.weight: Theme.wMedium
                    font.family: Theme.fam(text, Theme.families)
                }
            }
            Small {
                text: s.sl ? H.fill(s.tr("mod-health.ui.sleep.line"), { time: H.dur(s.sl.asleep_min, s.tr), from: H.hhmm(s.sl.start_ms), to: H.hhmm(s.sl.end_ms) }) : ""
                tnum: true
            }
        }
    }

    Hypnogram {
        visible: s.sl !== null
        width: parent.width
        stages: s.sl ? s.sl.stages : []
        startMs: s.sl ? s.sl.start_ms : 0
        endMs: s.sl ? s.sl.end_ms : 0
        Accessible.role: Accessible.Graphic
        Accessible.name: s.sl ? H.fill(s.tr("mod-health.ui.stages.a11y"), {
            deep: H.dur(s.sl.totals.deep, s.tr), light: H.dur(s.sl.totals.light, s.tr), rem: H.dur(s.sl.totals.rem, s.tr), awake: H.dur(s.sl.totals.awake, s.tr) }) : ""
    }

    // ---- Time in each stage.
    Row {
        visible: s.sl !== null
        width: parent.width
        spacing: Theme.pad
        Repeater {
            model: ["deep", "light", "rem", "awake"]
            Column {
                required property var modelData
                readonly property real mins: s.sl && s.sl.totals ? (s.sl.totals[modelData] || 0) : 0
                readonly property real all: s.sl ? Math.max(1, s.sl.totals.deep + s.sl.totals.light + s.sl.totals.rem + s.sl.totals.awake) : 1
                width: Math.floor((s.width - 3 * Theme.pad) / 4)
                spacing: 2
                Row {
                    spacing: Theme.xs
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 8; height: 8; radius: 2
                        color: modelData === "awake" ? Theme.dataColor(3) : modelData === "rem" ? Theme.dataColor(2)
                            : modelData === "light" ? Qt.alpha(Theme.dataColor(1), 0.6) : Theme.dataColor(1)
                    }
                    Small {
                        text: s.tr("mod-health.ui.stage." + modelData)
                    }
                }
                Fig {
                    text: H.dur(mins, s.tr)
                }
                Small {
                    text: Math.round(100 * mins / all) + " %"
                    tnum: true
                }
            }
        }
    }

    // ---- The week's nights: a bar per night, last night in full.
    Column {
        visible: s.sl !== null && (s.sl.week || []).length > 0
        width: parent.width
        spacing: Theme.gap
        Heading { text: s.tr("mod-health.ui.sleep.week") }
        Row {
            id: weekRow
            width: parent.width
            spacing: Theme.gap
            readonly property real barW: Math.floor((width - 6 * spacing) / 7)
            readonly property real barH: Math.max(40, Theme.fs * 3.5)
            Repeater {
                model: s.sl ? s.sl.week : []
                Column {
                    required property var modelData
                    required property int index
                    readonly property bool last: index === 6
                    readonly property bool has: modelData !== null && modelData !== undefined
                    width: weekRow.barW
                    spacing: 2
                    Accessible.role: Accessible.StaticText
                    Accessible.name: dayText.text + " " + (has ? modelData : s.tr("mod-health.ui.no_data"))
                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: parent.has ? String(parent.modelData) : "—"
                        color: parent.last ? Theme.fg : Theme.dim
                        font.pixelSize: Theme.fsCaption
                        font.features: ({ "tnum": 1 })
                        font.family: Theme.fam(text, Theme.families)
                    }
                    Item {
                        width: parent.width
                        height: weekRow.barH
                        Rectangle {
                            anchors.bottom: parent.bottom
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: Math.min(parent.width, 18)
                            height: parent.parent.has ? Math.max(2, parent.height * parent.parent.modelData / 100) : 1
                            radius: 2
                            color: parent.parent.has ? (parent.parent.last ? Theme.dataColor(1) : Qt.alpha(Theme.dataColor(1), 0.45)) : Theme.outline
                        }
                    }
                    Small {
                        id: dayText
                        anchors.horizontalCenter: parent.horizontalCenter
                        // The week ends today: the night before today is the last bar.
                        text: s.tr("clock.weekday." + ((H.weekdayOf((s.pane.d.today || {}).date || "") + 7 - (6 - index)) % 7 + 1))
                    }
                }
            }
        }
    }

    // ---- The body overnight.
    Row {
        visible: s.sl !== null
        width: parent.width
        spacing: Theme.pad
        Repeater {
            model: ["resting_hr", "spo2", "respiration"]
            Figure {
                required property var modelData
                width: Math.floor((s.width - 2 * Theme.pad) / 3)
                metric: modelData
                m: s.pane.figure(modelData)
                now: s.pane.now
            }
        }
    }

    // ---- HRV: last night against the usual range, 28 nights.
    Column {
        visible: s.hrv !== null
        width: parent.width
        spacing: Theme.gap
        Heading {
            text: s.tr("mod-health.metric.hrv")
            aside: s.hrv ? s.tr("mod-health.hrv." + s.hrv.status) : ""
        }
        Row {
            spacing: Theme.pad
            Fig {
                text: s.hrv ? String(s.hrv.last) : ""
                size: Theme.fsDisplay
            }
            Small {
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 3
                text: s.hrv ? H.fill(s.tr("mod-health.ui.hrv.line"), { week: s.hrv.week, low: s.hrv.low, high: s.hrv.high }) : ""
                tnum: true
            }
        }
        Spark {
            width: parent.width
            height: Math.max(40, Theme.fs * 3)
            values: s.hrv ? s.hrv.series : []
            band: s.hrv ? [s.hrv.low, s.hrv.high] : null
            stroke: Theme.dataColor(1)
            markLast: true
            dots: true
            Accessible.role: Accessible.Graphic
            Accessible.name: s.hrv ? H.fill(s.tr("mod-health.ui.hrv.a11y"), { v: s.hrv.last, low: s.hrv.low, high: s.hrv.high,
                status: s.tr("mod-health.hrv." + s.hrv.status) }) : ""
        }
    }

    Column {
        visible: s.sl !== null && (s.sl.notes || []).length > 0
        width: parent.width
        spacing: Theme.gap
        Heading { text: s.tr("mod-health.ui.notes.night") }
        Notes { width: parent.width; notes: s.sl ? s.sl.notes : []; ink: Theme.dataColor(1) }
    }
}
