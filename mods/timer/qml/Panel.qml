import QtQuick
import qs.core
import qs.components
import "Timer.js" as T

// Panel of the timer mod (K73; W103, docs/ux/time-and-weather.md "Pomodoro, designed"). The Stage card hosts it, a sidebar
// section does (the same file, the width from the parent), and the island's expanded face is it. Top to bottom:
// - the focus card: idle, the intent field ("What are you focusing on?", Enter starts a Pomodoro; the `focusTarget`,
//   K171), the cycle drawn as a preview, Start, a focus block and — with the calendar on — "Focus until <the next event>";
//   running, the large ring with the time in it, the phase and the intent, the cycle with the current phase filling, and
//   pause/resume, +5 min, next phase, stop; "Notifications held" while the focus holds Do not disturb;
// - the countdowns (ring, name, time left, pause or resume, +1 min, stop), the presets, a custom length (mm or mm:ss);
// - the stats: today against the goal, the streak, the week, the intents.
// Every change is an action; a refusal is an i18n key, shown under the title. Space pauses the focused timer. Visible while
// open: the second clock runs only while a timer runs (Ma).
Item {
    // Handed in by ModLoader (K26 loader contract; the core singletons are imported too).
    required property var store
    required property var theme
    required property var i18n
    id: p
    // K171: the intent field takes the keys when a bind or an action opens the panel (type the intent, Return starts).
    readonly property Item focusTarget: intent

    Watch { doc: "mod.timer" }
    // W103: "Focus until <the next event>" (optional `uses = doc:mod.calendar?`: without the calendar the chip is not offered).
    Watch { doc: "mod.calendar"; active: p.visible && p.idleFocus }

    property real fillHeight: 0
    property var placement: null
    property int cardWidth: 400
    width: parent ? parent.width : cardWidth
    implicitHeight: body.implicitHeight

    readonly property var d: Store.docs["mod.timer"] || ({})
    readonly property bool available: d.available === true
    readonly property var timers: d.timers || []
    readonly property var presets: d.presets || []
    readonly property var cycle: d.pomodoro || ({})
    readonly property var session: T.session(timers)
    readonly property bool idleFocus: session === null
    readonly property var countdowns: timers.filter(function (t) { return t.kind === "countdown" })
    readonly property bool anyRunning: T.runningCount(timers) > 0
    // (read when the calendar or the session changes, not on a tick: an idle panel ticks nothing)
    readonly property var nextEvent: idleFocus ? T.nextEvent(Store.docs["mod.calendar"], Date.now(), 15 * 60000, 4 * 3600000) : null

    property string errorKey: ""
    property string fieldError: ""

    Tick { id: clock; wanted: p.visible && p.anyRunning }

    function tr(key) { return I18n.tr(key) }
    function act(name, args, then) {
        Store.act(name, args, function (done, err) {
            p.errorKey = err ? (err.msg || "mod-timer.error.args") : ""
            if (then && !err) then()
        })
    }
    function custom() {
        var args = T.parseLength(field.text)
        if (args === null) {
            p.fieldError = "mod-timer.panel.custom.invalid"
            return
        }
        p.fieldError = ""
        p.act("timer.start", args, function () { field.text = "" })
    }
    function startPomodoro() {
        p.act("timer.pomodoro.start", { label: intent.text.trim() }, function () { intent.text = "" })
    }
    function startFocus(args) {
        args.label = intent.text.trim() || (args.label || "")
        p.act("timer.focus", args, function () { intent.text = "" })
    }
    function phaseName(t) {
        if (t.kind === "focus") return tr("mod-timer.phase.name.focus")
        if (t.phase === "short_break") return tr("mod-timer.phase.name.short")
        if (t.phase === "long_break") return tr("mod-timer.phase.name.long")
        return tr("mod-timer.phase.name.focus")
    }
    function toggle(t) {
        if (t.state === "running") p.act("timer.pause", {id: t.id})
        else if (t.state === "paused") p.act("timer.resume", {id: t.id})
    }
    function inkOf(t) {
        if (!t || t.state === "paused") return p.theme.dim
        return T.isFocus(t) || t.state === "ended" && t.phase === "focus" ? p.theme.accent : p.theme.tertiary
    }

    component Caption: Text {
        color: p.theme.dim
        font.pixelSize: p.theme.fsCaption
        font.family: p.theme.fam(text, p.theme.families)
    }

    Column {
        id: body
        width: p.width
        spacing: p.theme.gap

        Item {
            width: parent.width
            height: Math.max(title.implicitHeight, held.height)
            Text {
                id: title
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                text: p.tr("mod-timer.panel.title")
                color: p.theme.fg
                font.pixelSize: p.theme.fsTitle
                font.weight: p.theme.wMedium
                font.family: p.theme.fam(text, p.theme.families)
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            // W103: the focus holds Do not disturb (the Focus tile names it too).
            Chip {
                id: held
                visible: p.d.quiet === true
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                text: p.tr("mod-timer.panel.quiet")
                fg: p.theme.accent
                Accessible.role: Accessible.StaticText
                Accessible.name: text
            }
        }
        Text {
            visible: p.errorKey !== ""
            width: parent.width
            wrapMode: Text.WordWrap
            text: p.tr(p.errorKey)
            color: p.theme.error
            font.pixelSize: p.theme.fsLabel
            font.family: p.theme.fam(text, p.theme.families)
            Accessible.role: Accessible.AlertMessage
            Accessible.name: text
        }

        // ---- The focus card.
        Block {
            id: focusCard
            width: body.width
            height: focusBody.implicitHeight + 2 * p.theme.pad
            Column {
                id: focusBody
                x: p.theme.pad
                y: p.theme.pad
                width: focusCard.width - 2 * p.theme.pad
                spacing: p.theme.gap

                // Idle: the intent, the cycle to come, the starts.
                Column {
                    visible: p.idleFocus
                    width: parent.width
                    spacing: p.theme.gap
                    Caption { text: p.tr("mod-timer.panel.pomodoro") }
                    Rectangle {
                        width: parent.width
                        height: p.theme.controlH
                        radius: p.theme.keycap ? p.theme.rFull : p.theme.rSm
                        color: p.theme.surface
                        border.width: intent.activeFocus ? Math.max(1, p.theme.outlineW) : 1
                        border.color: intent.activeFocus ? p.theme.focusRing : p.theme.outline
                        TextInput {
                            id: intent
                            anchors.fill: parent
                            anchors.leftMargin: p.theme.pad
                            anchors.rightMargin: p.theme.pad
                            verticalAlignment: TextInput.AlignVCenter
                            clip: true
                            color: p.theme.fg
                            selectionColor: p.theme.selected
                            selectedTextColor: p.theme.fgOnSelected
                            font.pixelSize: p.theme.fs
                            font.family: p.theme.fam(text, p.theme.families)
                            maximumLength: 60
                            Keys.onReturnPressed: p.startPomodoro()
                            Keys.onEnterPressed: p.startPomodoro()
                            Accessible.role: Accessible.EditableText
                            Accessible.name: p.tr("mod-timer.panel.intent")
                        }
                        Text {
                            visible: intent.text === ""
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.leftMargin: p.theme.pad
                            text: p.tr("mod-timer.panel.intent")
                            color: p.theme.dim
                            font.pixelSize: p.theme.fs
                            font.family: p.theme.fam(text, p.theme.families)
                        }
                    }
                    Cycle {
                        width: parent.width
                        cycle: p.cycle
                        timer: null
                    }
                    Text {
                        width: parent.width
                        wrapMode: Text.WordWrap
                        text: T.fill(p.tr("mod-timer.panel.pomodoro.idle"), {focus: Math.round((p.cycle.focus_ms || 0) / 60000), rounds: p.cycle.rounds})
                        color: p.theme.dim
                        font.pixelSize: p.theme.fsLabel
                        font.family: p.theme.fam(text, p.theme.families)
                    }
                    Flow {
                        width: parent.width
                        spacing: p.theme.gap
                        Button {
                            label: p.tr("mod-timer.panel.pomodoro.start")
                            icon: "self_improvement"
                            primary: true
                            onClicked: p.startPomodoro()
                        }
                        Button {
                            label: T.fill(p.tr("mod-timer.panel.focus_for"), {min: 50})
                            icon: "center_focus_strong"
                            onClicked: p.startFocus({minutes: 50})
                        }
                        Button {
                            visible: p.nextEvent !== null
                            label: p.nextEvent === null ? "" : T.fill(p.tr("mod-timer.panel.focus_until"), {
                                title: p.nextEvent.title, time: T.hhmm(p.nextEvent.start_ms)
                            })
                            icon: "event"
                            onClicked: p.startFocus({until_ms: p.nextEvent.start_ms,
                                label: T.fill(p.tr("mod-timer.panel.focus_until.label"), {title: p.nextEvent.title})})
                        }
                    }
                }

                // Running, paused or ended: the ring, the phase and the intent, the cycle, the controls.
                Row {
                    visible: !p.idleFocus
                    width: parent.width
                    spacing: p.theme.pad
                    Item {
                        width: 132
                        height: 132
                        Ring {
                            anchors.fill: parent
                            share: p.session === null ? 0 : p.session.state === "ended" ? 0 : T.share(p.session, clock.now)
                            stroke: p.inkOf(p.session)
                            track: p.theme.outline
                            lineWidth: 6
                        }
                        Column {
                            anchors.centerIn: parent
                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: p.session === null ? "" : p.session.state === "ended" ? "00:00"
                                    : T.clock(T.left(p.session, clock.now))
                                color: p.session !== null && p.session.state === "paused" ? p.theme.dim : p.theme.fg
                                font.pixelSize: p.theme.fsDisplay
                                font.weight: p.theme.wMedium
                                font.features: ({"tnum": 1})
                                font.family: p.theme.fam(text, p.theme.families)
                            }
                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: p.session === null ? "" : p.session.state === "paused" ? p.tr("mod-timer.panel.paused") : p.phaseName(p.session)
                                color: p.inkOf(p.session)
                                font.pixelSize: p.theme.fsCaption
                                font.weight: p.theme.wMedium
                                font.family: p.theme.fam(text, p.theme.families)
                            }
                        }
                        Accessible.role: Accessible.ProgressBar
                        Accessible.name: p.session === null ? "" : T.fill(p.tr("mod-timer.panel.a11y.session"), {
                            phase: p.phaseName(p.session), label: T.nameOf(p.session, ""),
                            time: T.clock(T.left(p.session, clock.now))
                        })
                    }
                    Column {
                        width: parent.width - 132 - parent.spacing
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: p.theme.xs
                        Text {
                            width: parent.width
                            wrapMode: Text.WordWrap
                            maximumLineCount: 2
                            elide: Text.ElideRight
                            text: p.session === null ? "" : T.nameOf(p.session, p.session.kind === "focus" ? p.tr("mod-timer.name.focus") : p.tr("mod-timer.name.pomodoro"))
                            color: p.theme.fg
                            font.pixelSize: p.theme.fsTitle
                            font.family: p.theme.fam(text, p.theme.families)
                        }
                        Text {
                            visible: p.session !== null && p.session.kind === "pomodoro"
                            text: p.session === null ? "" : T.fill(p.tr("mod-timer.panel.round"), {n: p.session.round, rounds: p.session.rounds})
                            color: p.theme.dim
                            font.pixelSize: p.theme.fsLabel
                            font.family: p.theme.fam(text, p.theme.families)
                        }
                        Text {
                            text: p.session === null ? ""
                                : p.session.state === "ended" ? p.tr("mod-timer.panel.ended")
                                : p.session.state === "running" ? T.fill(p.tr("mod-timer.panel.ends"), {time: T.hhmm(p.session.ends_at_ms)})
                                : ""
                            visible: text !== ""
                            color: p.session !== null && p.session.state === "ended" ? p.theme.accent : p.theme.dim
                            font.pixelSize: p.theme.fsLabel
                            font.family: p.theme.fam(text, p.theme.families)
                        }
                    }
                }
                Cycle {
                    visible: p.session !== null && p.session.kind === "pomodoro"
                    width: parent.width
                    cycle: p.cycle
                    timer: p.session
                    progress: T.elapsed(p.session, clock.now)
                }
                Flow {
                    visible: !p.idleFocus
                    width: parent.width
                    spacing: p.theme.gap
                    Button {
                        visible: p.session !== null && p.session.state !== "ended"
                        icon: p.session !== null && p.session.state === "paused" ? "play_arrow" : "pause"
                        label: p.session !== null && p.session.state === "paused" ? p.tr("mod-timer.panel.resume") : p.tr("mod-timer.panel.pause")
                        primary: p.session !== null && p.session.state === "paused"
                        onClicked: p.toggle(p.session)
                    }
                    Button {
                        visible: p.session !== null && T.isFocus(p.session) && p.session.state !== "ended"
                        label: p.tr("mod-timer.panel.add5")
                        onClicked: p.act("timer.add", {id: p.session.id, minutes: 5})
                    }
                    Button {
                        visible: p.session !== null && p.session.kind === "pomodoro"
                        icon: "skip_next"
                        label: p.session !== null && p.session.phase !== "focus" && p.session.state !== "ended" ? p.tr("mod-timer.panel.skip_break") : p.tr("mod-timer.panel.skip")
                        primary: p.session !== null && p.session.state === "ended"
                        onClicked: p.act("timer.skip", {id: p.session.id})
                    }
                    Button {
                        visible: p.session !== null
                        icon: "stop"
                        label: p.tr("mod-timer.panel.stop")
                        onClicked: p.act("timer.stop", {id: p.session.id})
                    }
                }
            }
        }

        // ---- The countdowns.
        Caption {
            text: p.tr("mod-timer.panel.running")
        }
        Repeater {
            model: p.countdowns
            delegate: Block {
                id: row
                required property var modelData
                readonly property var t: modelData
                readonly property bool ended: t.state === "ended"
                width: body.width
                height: rowBody.implicitHeight + 2 * p.theme.gap
                activeFocusOnTab: true
                Accessible.role: Accessible.ListItem
                Accessible.name: T.fill(p.tr("mod-timer.panel.a11y.timer"), {
                    label: T.nameOf(t, p.tr("mod-timer.name.timer")),
                    state: ended ? p.tr("mod-timer.panel.ended") : (t.state === "paused" ? p.tr("mod-timer.panel.paused") : ""),
                    time: ended ? "" : T.clock(T.left(t, clock.now))
                })
                Keys.onSpacePressed: p.toggle(row.t)

                Ring {
                    id: ringOf
                    x: p.theme.gap
                    anchors.verticalCenter: parent.verticalCenter
                    width: 22
                    height: 22
                    share: T.share(row.t, clock.now)
                    stroke: row.t.state === "paused" ? p.theme.dim : p.theme.secondary
                    track: p.theme.outline
                }
                Row {
                    id: rowBody
                    x: ringOf.x + ringOf.width + p.theme.gap
                    y: p.theme.gap
                    width: row.width - x - p.theme.gap
                    spacing: p.theme.gap
                    Column {
                        width: rowBody.width - buttons.width - rowBody.spacing
                        anchors.verticalCenter: parent.verticalCenter
                        Text {
                            width: parent.width
                            elide: Text.ElideRight
                            text: T.nameOf(row.t, p.tr("mod-timer.name.timer"))
                            color: p.theme.fg
                            font.pixelSize: p.theme.fs
                            font.family: p.theme.fam(text, p.theme.families)
                        }
                        Text {
                            width: parent.width
                            elide: Text.ElideRight
                            text: row.ended ? p.tr("mod-timer.panel.ended_at").replace("{time}", T.hhmm(row.t.ended_at_ms))
                                : row.t.state === "paused" ? T.clock(row.t.remaining_ms) + " · " + p.tr("mod-timer.panel.paused")
                                : p.tr("mod-timer.panel.left").replace("{time}", T.clock(T.left(row.t, clock.now)))
                                  + " · " + T.fill(p.tr("mod-timer.panel.ends"), {time: T.hhmm(row.t.ends_at_ms)})
                            color: row.ended ? p.theme.accent : p.theme.dim
                            font.pixelSize: p.theme.fsLabel
                            font.features: ({"tnum": 1})
                            font.family: p.theme.fam(text, p.theme.families)
                        }
                    }
                    Row {
                        id: buttons
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: p.theme.xs
                        IconButton {
                            visible: !row.ended
                            icon: row.t.state === "paused" ? "play_arrow" : "pause"
                            a11y: row.t.state === "paused" ? p.tr("mod-timer.panel.resume") : p.tr("mod-timer.panel.pause")
                            onClicked: p.toggle(row.t)
                        }
                        Button {
                            label: p.tr("mod-timer.panel.add")
                            onClicked: p.act("timer.add", {id: row.t.id, minutes: 1})
                        }
                        IconButton {
                            icon: "stop"
                            a11y: p.tr("mod-timer.panel.stop")
                            onClicked: p.act("timer.stop", {id: row.t.id})
                        }
                    }
                }
            }
        }
        Caption {
            visible: p.countdowns.length === 0 && p.available
            width: parent.width
            wrapMode: Text.WordWrap
            text: p.tr("mod-timer.panel.empty")
        }
        Flow {
            width: parent.width
            spacing: p.theme.gap
            Repeater {
                model: p.presets
                delegate: Button {
                    required property var modelData
                    label: T.fill(p.tr("mod-timer.panel.preset"), {min: modelData})
                    onClicked: p.act("timer.start", {minutes: modelData})
                }
            }
        }
        Row {
            width: parent.width
            spacing: p.theme.gap
            Rectangle {
                id: field
                property alias text: input.text
                width: parent.width - startButton.width - p.theme.gap
                height: p.theme.controlH
                radius: p.theme.keycap ? p.theme.rFull : p.theme.rSm
                color: p.theme.surface
                border.width: input.activeFocus ? Math.max(1, p.theme.outlineW) : 1
                border.color: input.activeFocus ? p.theme.focusRing : p.theme.outline
                TextInput {
                    id: input
                    anchors.fill: parent
                    anchors.leftMargin: p.theme.pad
                    anchors.rightMargin: p.theme.pad
                    verticalAlignment: TextInput.AlignVCenter
                    clip: true
                    color: p.theme.fg
                    selectionColor: p.theme.selected
                    selectedTextColor: p.theme.fgOnSelected
                    font.pixelSize: p.theme.fs
                    font.family: p.theme.fam(text, p.theme.families)
                    maximumLength: 8
                    Keys.onReturnPressed: p.custom()
                    Keys.onEnterPressed: p.custom()
                    Accessible.role: Accessible.EditableText
                    Accessible.name: p.tr("mod-timer.panel.custom")
                }
                Text {
                    visible: input.text === "" && !input.activeFocus
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left
                    anchors.leftMargin: p.theme.pad
                    text: p.tr("mod-timer.panel.custom.placeholder")
                    color: p.theme.dim
                    font.pixelSize: p.theme.fs
                    font.family: p.theme.fam(text, p.theme.families)
                }
            }
            Button {
                id: startButton
                label: p.tr("mod-timer.panel.custom.start")
                onClicked: p.custom()
            }
        }
        Text {
            visible: p.fieldError !== ""
            width: parent.width
            wrapMode: Text.WordWrap
            text: p.tr(p.fieldError)
            color: p.theme.error
            font.pixelSize: p.theme.fsLabel
            font.family: p.theme.fam(text, p.theme.families)
        }

        // ---- The stats.
        Caption {
            text: p.tr("mod-timer.stats.title")
        }
        Stats {
            width: body.width
            stats: p.d.stats || ({})
        }
    }
}
