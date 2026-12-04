import QtQuick
import qs.core
import "Timer.js" as T

// The Pomodoro's cycle, drawn (W103, docs/ux/time-and-weather.md "Pomodoro, designed"): one segment per phase — focus ·
// break · focus · … · long break — each as wide as its minutes, the done ones filled (focus in the accent, breaks in the
// tertiary colour), the current one filling with its elapsed share, the ones to come as a faint track. Without a timer it
// previews the cycle the settings make. Its accessible name says the round.
Item {
    id: cy
    // `pomodoro.*` of the document (focus_ms, short_ms, long_ms, rounds) and the pomodoro in it (or null).
    property var cycle: ({})
    property var timer: null
    // The current segment's elapsed share (0..1), from the caller's clock.
    property real progress: 0
    property real gap: 3
    implicitHeight: 8

    readonly property var segs: T.segments(cycle)
    readonly property int at: T.segmentIndex(timer)
    readonly property real totalMs: {
        var s = 0
        for (var i = 0; i < segs.length; i++) s += segs[i].ms
        return Math.max(1, s)
    }
    readonly property real room: Math.max(0, width - gap * (segs.length - 1))

    Accessible.role: Accessible.ProgressBar
    Accessible.name: timer !== null && timer.round
        ? I18n.tr("mod-timer.panel.round").replace("{n}", timer.round).replace("{rounds}", timer.rounds || cycle.rounds)
        : I18n.tr("mod-timer.panel.cycle.preview")

    Row {
        spacing: cy.gap
        Repeater {
            model: cy.segs
            Item {
                id: seg
                required property var modelData
                required property int index
                readonly property bool isBreak: modelData.phase !== "focus"
                readonly property color ink: isBreak ? Theme.tertiary : Theme.accent
                readonly property real fillShare: cy.at < 0 ? 0 : index < cy.at ? 1 : index === cy.at ? cy.progress : 0
                width: Math.max(4, cy.room * modelData.ms / cy.totalMs)
                height: cy.height
                Rectangle {
                    anchors.fill: parent
                    radius: Math.min(height / 2, Theme.rSm)
                    color: Qt.alpha(seg.ink, seg.modelData.phase === "long_break" ? 0.28 : 0.18)
                }
                Rectangle {
                    width: parent.width * seg.fillShare
                    height: parent.height
                    radius: Math.min(height / 2, Theme.rSm)
                    color: cy.timer !== null && cy.timer.state === "paused" && seg.index === cy.at ? Theme.dim : seg.ink
                }
            }
        }
    }
}
