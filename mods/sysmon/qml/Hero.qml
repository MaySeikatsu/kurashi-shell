import QtQuick
import qs.core
import qs.kit
import "format.js" as F

// The verdict (W111, docs/ux/sysmon.md "The panel"): the job's answer as the card's one loud thing — "All calm" with a quiet
// check, "Busy: CPU 92%" in the warning colour, "CPU critical for 2 min" in the error colour — and, in trouble, the culprit:
// its app's icon, the process and its app, what it uses, and End (SIGTERM) and Force quit (SIGKILL) right there, each
// asked first (Confirm). A culprit the list may not end (the shell's own, another user's) says why instead of offering it.
// Shared by the panel and the Island's expanded face.
Column {
    id: h
    // `verdict` of format.js, the headline's words, the line under them, and the trouble ({kind, since, value, culprit}).
    property string verdict: "fine"
    property string title: ""
    property string detail: ""
    property var trouble: null
    // The refusal of the last End, as an i18n key ("" when it worked or none was sent).
    property string refusal: ""
    property string pending: ""   // "term" | "kill" while the question is open
    spacing: Theme.gap

    readonly property var culprit: trouble && trouble.culprit ? trouble.culprit : null
    readonly property color ink: verdict === "trouble" ? Theme.error : verdict === "busy" ? Theme.warning
        : verdict === "fine" ? Theme.tertiary : Theme.dim
    readonly property string mark: verdict === "trouble" ? "error" : verdict === "busy" ? "warning"
        : verdict === "paused" ? "pause_circle" : verdict === "fine" ? "check_circle" : "help"

    function send(kind) {
        var c = h.culprit
        if (!c) return
        // The culprit is a program of an app (all its processes that run it): ended as one, each still the process the scan saw.
        Store.act("sysmon.app.end", { app: c.app, program: c.program, signal: kind === "kill" ? "kill" : "term" },
            function (done, err) {
                h.pending = ""
                h.refusal = err ? (err.msg || "sysmon.error.failed") : ""
            })
    }

    Row {
        width: h.width
        spacing: Theme.pad
        Rectangle {
            id: badge
            width: 40
            height: 40
            radius: width / 2
            color: Qt.alpha(h.ink, 0.16)
            Icon {
                anchors.centerIn: parent
                name: h.mark
                glyph: h.verdict === "fine" ? "✓" : "!"
                size: 24
                filled: true
                color: h.ink
            }
        }
        Column {
            width: h.width - badge.width - Theme.pad
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2
            Label {
                width: parent.width
                wrapMode: Text.Wrap
                text: h.title
                font.pixelSize: Theme.fsTitle
                font.weight: Theme.wMedium
                font.features: { "tnum": 1 }
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            Label {
                visible: text !== ""
                width: parent.width
                wrapMode: Text.Wrap
                dim: true
                font.pixelSize: Theme.fsCaption
                text: h.detail
            }
        }
    }

    // The culprit, with its End.
    Item {
        visible: h.culprit !== null
        width: h.width
        height: visible ? cul.implicitHeight + 2 * Theme.gap : 0
        Rectangle {
            anchors.fill: parent
            radius: Theme.rSm
            color: Qt.alpha(Theme.error, 0.08)
            border.width: 1
            border.color: Qt.alpha(Theme.error, 0.35)
        }
        Column {
            id: cul
            x: Theme.gap
            y: Theme.gap
            width: parent.width - 2 * Theme.gap
            spacing: Theme.gap
            Row {
                width: parent.width
                spacing: Theme.gap
                AppIcon {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 28
                    height: 28
                    appId: h.culprit ? h.culprit.app_id : ""
                }
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - 28 - Theme.gap
                    Label {
                        width: parent.width
                        elide: Text.ElideRight
                        font.weight: Theme.wBold
                        text: h.culprit ? h.culprit.name : ""
                        Accessible.name: h.culprit ? F.fill(I18n.tr("sysmon.hero.culprit_a11y"), {
                            name: F.culpritName(h.culprit), cpu: F.pct(h.culprit.cpu), mem: F.pct(h.culprit.mem) }) : ""
                    }
                    Label {
                        width: parent.width
                        elide: Text.ElideRight
                        dim: true
                        font.pixelSize: Theme.fsCaption
                        font.features: { "tnum": 1 }
                        text: !h.culprit ? "" : F.fill(I18n.tr("sysmon.hero.culprit_line"), {
                            app: h.culprit.app_name || h.culprit.name, n: h.culprit.n || 1,
                            cpu: F.pct(h.culprit.cpu), mem: F.pct(h.culprit.mem) })
                    }
                }
            }
            Row {
                visible: h.culprit !== null && h.culprit.can_end === true && h.pending === ""
                spacing: Theme.gap
                Button {
                    label: F.fill(I18n.tr("sysmon.hero.end"), { name: h.culprit ? F.name(h.culprit.name, 20) : "" })
                    icon: "close"
                    primary: true
                    onClicked: { h.refusal = ""; h.pending = "term" }
                }
                Button {
                    label: I18n.tr("sysmon.panel.force")
                    onClicked: { h.refusal = ""; h.pending = "kill" }
                }
            }
            Confirm {
                visible: h.pending !== ""
                width: parent.width
                question: !h.culprit ? "" : (h.culprit.n || 1) > 1
                    ? F.fill(I18n.tr(h.pending === "kill" ? "sysmon.apps.confirm_force" : "sysmon.apps.confirm_end"), { name: h.culprit.name, n: h.culprit.n })
                    : F.fill(I18n.tr(h.pending === "kill" ? "sysmon.panel.confirm_force" : "sysmon.panel.confirm_end"), { name: h.culprit.name })
                yes: I18n.tr(h.pending === "kill" ? "sysmon.panel.force" : "sysmon.panel.end")
                onAnswered: h.send(h.pending)
                onCancelled: h.pending = ""
            }
            Note {
                visible: h.culprit !== null && h.culprit.can_end !== true && !!h.culprit.end_reason
                text: h.culprit && h.culprit.end_reason ? I18n.tr(h.culprit.end_reason) : ""
            }
            Note {
                visible: h.refusal !== ""
                error: true
                text: h.refusal !== "" ? I18n.tr(h.refusal) : ""
            }
        }
    }
}
