import QtQuick
import qs.core
import qs.components
import ".."
import "../Timer.js" as T

// The timer card on the desk (K73; W103, docs/ux/time-and-weather.md "Pomodoro, designed"): the focus — a Pomodoro or a
// focus block — large, its ring with the time in it, the phase and the intent, the cycle filling; else the nearest
// countdown; with nothing running, a focus to start and the presets. Under it, today against the goal and the week. The
// desk has no keyboard focus (K43): the card is clicked, and a click on a running timer opens the panel. Visible = the desk
// is shown (Ma); the clock runs only while a timer runs.
Item {
    // Handed in by ModLoader (K26 loader contract).
    required property var store
    required property var theme
    required property var i18n
    id: dc

    Watch { doc: "mod.timer" }

    readonly property var d: Store.docs["mod.timer"] || ({})
    readonly property var timers: d.timers || []
    readonly property var presets: d.presets || []
    readonly property var session: T.session(timers)
    // The timer the card speaks for: the focus while one is on, else the nearest countdown. (`focus` is final on Item.)
    readonly property var lead: session !== null ? session : T.nearest(timers)
    readonly property bool shown: lead !== null && lead !== undefined
    readonly property bool anyRunning: T.runningCount(timers) > 0

    Tick { id: clock; wanted: dc.visible && dc.anyRunning }

    width: parent ? parent.width : 300
    implicitHeight: card.height

    function tr(key) { return I18n.tr(key) }
    function phaseName(t) {
        if (t.kind === "countdown") return T.nameOf(t, dc.tr("mod-timer.name.timer"))
        if (t.kind === "focus" || t.phase === "focus") return dc.tr("mod-timer.phase.name.focus")
        return t.phase === "short_break" ? dc.tr("mod-timer.phase.name.short") : dc.tr("mod-timer.phase.name.long")
    }
    readonly property color ink: !shown || lead.state === "paused" ? Theme.dim
        : T.isFocus(lead) ? Theme.accent : lead.kind === "pomodoro" ? Theme.tertiary : Theme.secondary

    Block {
        id: card
        width: dc.width
        height: body.implicitHeight + 2 * Theme.pad + Theme.shadowDy
        radius: Theme.rWidget
        fill: Theme.surfaceAlpha
        flatBorder: Theme.outline

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            enabled: dc.shown
            onClicked: Store.act("mod.panel.open", { id: "timer", panel: "timer" }, function () {})
        }

        Column {
            id: body
            x: Theme.pad
            y: Theme.pad
            width: card.width - 2 * Theme.pad
            spacing: Theme.gap

            Label {
                width: parent.width
                text: dc.tr("mod-timer.desk.title")
                dim: true
                font.pixelSize: Theme.fsCaption
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }

            Row {
                visible: dc.shown
                width: parent.width
                spacing: Theme.pad
                Item {
                    id: ringBox
                    width: dc.session !== null ? 112 : 72
                    height: width
                    Ring {
                        anchors.fill: parent
                        share: dc.lead === null || dc.lead.state === "ended" ? 0 : T.share(dc.lead, clock.now)
                        stroke: dc.ink
                        track: Theme.outline
                        lineWidth: dc.session !== null ? 6 : 4
                    }
                    Label {
                        anchors.centerIn: parent
                        text: dc.lead === null ? "" : dc.lead.state === "ended" ? "00:00"
                            : dc.lead.state === "paused" ? T.clock(dc.lead.remaining_ms) : T.clock(T.left(dc.lead, clock.now))
                        color: dc.lead !== null && dc.lead.state === "ended" ? Theme.accent : Theme.fg
                        font.pixelSize: dc.session !== null ? Theme.fsDisplay : Theme.fsTitle
                        font.weight: Theme.wMedium
                        font.features: ({"tnum": 1})
                    }
                }
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - ringBox.width - parent.spacing
                    spacing: Theme.xs
                    Label {
                        width: parent.width
                        elide: Text.ElideRight
                        text: dc.lead === null ? "" : dc.lead.state === "paused" ? dc.tr("mod-timer.panel.paused") : dc.phaseName(dc.lead)
                        color: dc.ink
                        font.pixelSize: Theme.fsLabel
                        font.weight: Theme.wMedium
                    }
                    Label {
                        visible: dc.session !== null
                        width: parent.width
                        wrapMode: Text.WordWrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                        text: dc.session === null ? "" : T.nameOf(dc.session, "")
                    }
                    Label {
                        visible: dc.session !== null && dc.session.kind === "pomodoro"
                        dim: true
                        font.pixelSize: Theme.fsCaption
                        text: dc.session === null ? "" : T.fill(dc.tr("mod-timer.panel.round"), {n: dc.session.round, rounds: dc.session.rounds})
                    }
                }
            }
            Cycle {
                visible: dc.session !== null && dc.session.kind === "pomodoro"
                width: parent.width
                cycle: dc.d.pomodoro || ({})
                timer: dc.session
                progress: T.elapsed(dc.session, clock.now)
            }

            Flow {
                visible: !dc.shown
                width: parent.width
                spacing: Theme.gap
                Button {
                    label: dc.tr("mod-timer.desk.focus")
                    icon: "self_improvement"
                    primary: true
                    onClicked: Store.act("timer.pomodoro.start", {}, function () {})
                }
                Repeater {
                    model: dc.presets
                    delegate: Button {
                        required property var modelData
                        label: T.fill(dc.tr("mod-timer.panel.preset"), {min: modelData})
                        onClicked: Store.act("timer.start", { minutes: modelData }, function () {})
                    }
                }
            }

            Stats {
                width: parent.width
                compact: true
                stats: dc.d.stats || ({})
            }
        }
    }
}
