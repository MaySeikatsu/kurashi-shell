import QtQuick
import qs.core
import qs.components
import "Health.js" as H

// The expanded view of the health face (W100; K24, K72 `island-face:health:expanded`). What the face spoke for, in full:
// the breath (the orb at its size, the round, the heart rate it began with and now; Stop), a break due (the signal in
// words, the next free time when the calendar has one; Breathe · Pause 5 min · Later · Not today), the morning brief
// (last night, HRV, Body Battery, the weather, the first event, a note; Esc or Dismiss sends it away for the day), a
// walk, the wind-down. Under it, always, live heart rate with its switch and the way to the panel. Esc dismisses the brief
// and closes the card.
FocusScope {
    // Handed in by ModLoader (K26 loader contract; K24 faces get the same props).
    required property var store
    required property var theme
    required property var i18n
    id: fx

    Watch { doc: "mod.health.live"; active: fx.visible }
    Watch { doc: "mod.health"; active: fx.visible }
    Watch { doc: "mods"; active: fx.visible }
    readonly property var lv: Store.docs["mod.health.live"] || ({})
    readonly property var d: Store.docs["mod.health"] || ({})
    readonly property bool hidden: !!(lv.privacy && lv.privacy.hidden)
    readonly property string mode: H.faceMode(lv)
    readonly property var b: lv.brk || ({})
    readonly property var br: lv.brief || ({})
    readonly property var wa: lv.walk || ({})
    readonly property var wd: lv.winddown || ({})
    // The timer mod is on: the pause and the walk can start one (the manifest `uses action:timer.start?`).
    readonly property bool timerOn: ((Store.docs["mods"] || {}).mods || []).some(function (m) { return m.id === "timer" && m.state === "enabled" })
    property string errorKey: ""
    width: parent ? parent.width : 400
    implicitHeight: col.implicitHeight

    function tr(k) { return I18n.tr(k) }
    function act(name, args, then) {
        Store.act(name, args || {}, function (done, err) {
            fx.errorKey = err ? (err.msg || "mod-health.error.args") : ""
            if (then && !err) then()
        })
    }
    // Esc: the brief goes for the day (it comes once); any card closes.
    Keys.onEscapePressed: event => {
        if (fx.mode === "brief") fx.act("health.brief.dismiss")
        Store.act("ui.close", {}, function () {})
        event.accepted = true
    }
    Component.onCompleted: fx.forceActiveFocus()

    component Title: Text {
        width: col.width
        wrapMode: Text.Wrap
        color: Theme.fg
        font.pixelSize: Theme.fsTitle
        font.weight: Theme.wMedium
        font.family: Theme.fam(text, Theme.families)
    }
    component Line: Text {
        width: col.width
        wrapMode: Text.Wrap
        color: Theme.dim
        font.pixelSize: Theme.fsLabel
        font.features: ({ "tnum": 1 })
        font.family: Theme.fam(text, Theme.families)
    }

    Column {
        id: col
        width: fx.width
        spacing: Theme.pad

        // ---- The breath.
        Column {
            visible: fx.mode === "breath"
            width: parent.width
            spacing: Theme.gap
            Orb {
                id: bigOrb
                anchors.horizontalCenter: parent.horizontalCenter
                size: Math.min(180, Math.round(col.width * 0.45))
                breath: fx.lv.breath || ({})
            }
            Line {
                horizontalAlignment: Text.AlignHCenter
                readonly property var bt: fx.lv.breath || ({})
                text: H.fill(fx.tr("mod-health.ui.breath.round"), { n: bigOrb.phase.round || 1, of: bt.rounds || 1 })
                    + ((bt.hr_from && (fx.lv.live || {}).state === "on" && !fx.hidden) ? "  ·  " + H.fill(fx.tr("mod-health.ui.breath.hr"), { from: bt.hr_from, to: fx.lv.live.hr }) : "")
            }
            Button {
                anchors.horizontalCenter: parent.horizontalCenter
                label: fx.tr("mod-health.action.breath_stop")
                onClicked: fx.act("health.breath.stop")
            }
        }

        // ---- A break due.
        Column {
            visible: fx.mode === "break"
            width: parent.width
            spacing: Theme.gap
            Title { text: fx.tr("mod-health.notice.break_stress.title") }
            Line {
                color: Theme.fg
                text: H.fill(fx.tr("mod-health.ui.break." + (fx.b.signal || "stress")), { minutes: fx.b.minutes || 0, value: fx.hidden ? "•••" : (fx.b.value || 0), resting: fx.b.resting || 0 })
            }
            Line {
                visible: !!fx.b.next_free_ms
                text: fx.b.next_free_ms ? H.fill(fx.tr("mod-health.ui.break.next_free"), { time: H.hhmm(fx.b.next_free_ms) }) : ""
            }
            Flow {
                width: parent.width
                spacing: Theme.gap
                Button { label: fx.tr("mod-health.notice.break_stress.breathe"); primary: true; onClicked: fx.act("health.breath.start", { pattern: "even", rounds: 6 }) }
                Button {
                    visible: fx.timerOn
                    label: fx.tr("mod-health.notice.break_stress.pause")
                    onClicked: fx.act("timer.start", { minutes: 5, label: fx.tr("mod-health.timer.break") }, function () { fx.act("health.break.dismiss") })
                }
                Button { label: fx.tr("mod-health.notice.break_stress.later"); onClicked: fx.act("health.break.snooze", { minutes: 60 }) }
                Button { label: fx.tr("mod-health.notice.break_stress.off"); onClicked: fx.act("health.break.off") }
            }
            Line { text: fx.tr("mod-health.ui.not_medical") }
        }

        // ---- The morning brief.
        Column {
            visible: fx.mode === "brief"
            width: parent.width
            spacing: Theme.gap
            Title { text: fx.tr("mod-health.ui.brief.title") }
            Grid {
                id: briefGrid
                width: parent.width
                columns: col.width >= 520 ? 2 : 1
                columnSpacing: Theme.pad
                rowSpacing: Theme.gap
                Repeater {
                    model: [
                        { id: "sleep", icon: "bedtime", show: !!fx.br.sleep, k: "mod-health.ui.brief.sleep",
                          a: fx.br.sleep ? { score: fx.br.sleep.score, band: fx.tr("mod-health.band.sleep." + fx.br.sleep.band), time: H.dur(fx.br.sleep.asleep_min, fx.tr) } : {} },
                        { id: "hrv", icon: "monitor_heart", show: !!fx.br.hrv, k: "mod-health.ui.brief.hrv",
                          a: fx.br.hrv ? { v: fx.br.hrv.last, status: fx.tr("mod-health.hrv." + fx.br.hrv.status) } : {} },
                        { id: "battery", icon: "battery_charging_full", show: !!fx.br.battery, k: "mod-health.ui.brief.battery",
                          a: fx.br.battery ? { v: fx.br.battery.v, band: fx.tr("mod-health.band.battery." + fx.br.battery.band) } : {} },
                        { id: "weather", icon: "partly_cloudy_day", show: !!fx.br.weather, k: "mod-health.ui.brief.weather",
                          a: fx.br.weather ? { temp: Math.round(fx.br.weather.temp), unit: fx.br.weather.units === "imperial" ? "°F" : "°C",
                                                 what: fx.tr("mod-weather.condition." + fx.br.weather.code) } : {} },
                        { id: "event", icon: "event", show: !!fx.br.event, k: "mod-health.ui.brief.event",
                          a: fx.br.event ? { title: fx.br.event.title, time: H.hhmm(fx.br.event.start_ms) } : {} }
                    ].filter(function (x) { return x.show })
                    Row {
                        required property var modelData
                        width: Math.floor((col.width - (briefGrid.columns - 1) * Theme.pad) / briefGrid.columns)
                        spacing: Theme.gap
                        Icon {
                            anchors.verticalCenter: parent.verticalCenter
                            name: modelData.icon
                            glyph: "·"
                            size: Theme.fs + 2
                            color: Theme.dataColor(modelData.id === "battery" ? 2 : modelData.id === "weather" || modelData.id === "event" ? 3 : 1)
                        }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - Theme.fs - 2 - Theme.gap
                            elide: Text.ElideRight
                            text: fx.hidden && modelData.id !== "weather" && modelData.id !== "event" ? "•••" : H.fill(fx.tr(modelData.k), modelData.a)
                            color: Theme.fg
                            font.pixelSize: Theme.fsLabel
                            font.features: ({ "tnum": 1 })
                            font.family: Theme.fam(text, Theme.families)
                        }
                    }
                }
            }
            Notes { visible: !!fx.br.note && !fx.hidden; width: parent.width; notes: fx.br.note ? [fx.br.note] : []; ink: Theme.dataColor(1) }
            Row {
                spacing: Theme.gap
                Button { label: fx.tr("mod-health.ui.brief.dismiss"); primary: true; onClicked: fx.act("health.brief.dismiss") }
                Button { label: fx.tr("mod-health.ui.open"); onClicked: Store.act("health.show", { tab: "today" }, function () {}) }
            }
        }

        // ---- A walk.
        Column {
            visible: fx.mode === "walk"
            width: parent.width
            spacing: Theme.gap
            Title { text: fx.tr("mod-health.notice.walk.title") }
            Line {
                color: Theme.fg
                text: fx.wa.dry_until_min !== undefined && fx.wa.dry_until_min !== null
                    ? H.fill(fx.tr("mod-health.ui.walk.dry"), { until: H.minHm(fx.wa.dry_until_min), steps: H.group(fx.wa.steps || 0, Qt.locale()) })
                    : H.fill(fx.tr("mod-health.ui.walk.plain"), { steps: H.group(fx.wa.steps || 0, Qt.locale()) })
            }
            Row {
                spacing: Theme.gap
                Button {
                    visible: fx.timerOn
                    primary: true
                    label: fx.tr("mod-health.notice.walk.go")
                    onClicked: fx.act("timer.start", { minutes: 15, label: fx.tr("mod-health.timer.walk") }, function () { fx.act("health.walk.dismiss") })
                }
                Button { label: fx.tr("mod-health.notice.walk.dismiss"); onClicked: fx.act("health.walk.dismiss") }
            }
        }

        // ---- The wind-down.
        Column {
            visible: fx.mode === "winddown"
            width: parent.width
            spacing: Theme.gap
            Title { text: H.fill(fx.tr("mod-health.notice.winddown.title"), { lead: fx.wd.lead_min || 0 }) }
            Line { color: Theme.fg; text: H.fill(fx.tr("mod-health.notice.winddown.body"), { bedtime: fx.wd.bedtime || "" }) }
            Row {
                spacing: Theme.gap
                Button {
                    visible: fx.wd.warm_light !== true
                    primary: true
                    label: fx.tr("mod-health.notice.winddown.warm")
                    onClicked: fx.act("nightlight.toggle", { on: true }, function () { fx.act("health.winddown.dismiss") })
                }
                Button { label: fx.tr("mod-health.notice.winddown.dismiss"); onClicked: fx.act("health.winddown.dismiss") }
            }
        }

        // ---- Always: live heart rate, the last breath's difference, and the way to the panel.
        Rectangle { visible: fx.mode !== "live"; width: parent.width; height: 1; color: Qt.alpha(Theme.outline, 0.5) }
        Line {
            readonly property var last: (fx.lv.breath || {}).last || null
            visible: fx.mode !== "breath" && last !== null && !!last.hr_from && !!last.hr_to && !fx.hidden
            color: Theme.fg
            text: last && last.hr_from && last.hr_to ? H.fill(fx.tr("mod-health.ui.breath.after"), { from: last.hr_from, to: last.hr_to }) : ""
        }
        LiveRow { width: parent.width; live: fx.lv.live || ({}); hidden: fx.hidden }
        Row {
            visible: fx.mode === "live"
            spacing: Theme.gap
            Button { label: fx.tr("mod-health.ui.open"); onClicked: Store.act("health.show", { tab: "today" }, function () {}) }
            Button { label: fx.tr("mod-health.action.breath"); onClicked: fx.act("health.breath.start", { pattern: "even", rounds: 6 }) }
        }
        Text {
            visible: fx.errorKey !== ""
            width: parent.width
            wrapMode: Text.Wrap
            text: fx.tr(fx.errorKey)
            color: Theme.error
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
        }
    }
}
