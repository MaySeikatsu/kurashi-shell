import QtQuick
import qs.core
import qs.kit
import "Auto.js" as A

// The log (W105, docs/ux/automations.md "The log", Shōjiki): every run, newest first — when, which rule, what started it,
// how it ended, and each step with its answer or the error the action gave. Clear empties it. `keys` is Clear (K171).
Column {
    id: lg
    required property var panel
    readonly property var log: panel.d.log || []
    readonly property Item keys: clear
    spacing: Theme.gap
    function tr(k) { return I18n.tr(k) }
    function cause(c) {
        if (!c) return ""
        if (c.kind === "change" && c.by && c.by.length) return A.put(tr("mod-automations-ui.cause.by"), { rules: c.by.join(" → ") })
        if (c.kind === "change") return A.put(tr("mod-automations-ui.cause.change"), { doc: c.doc || "" })
        return tr("mod-automations-ui.cause." + c.kind)
    }

    Row {
        spacing: Theme.gap
        Button {
            id: clear
            icon: "delete_sweep"
            label: lg.tr("mod-automations-ui.log.clear")
            enabled: lg.log.length > 0
            onClicked: lg.panel.act("automations.clear_log")
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            dim: true
            font.pixelSize: Theme.fsCaption
            text: (lg.panel.d.following || []).length
                ? A.put(lg.tr("mod-automations-ui.log.following"), { docs: lg.panel.d.following.join(", ") })
                : lg.tr("mod-automations-ui.log.following_none")
        }
    }
    Label {
        visible: lg.log.length === 0
        width: lg.width
        wrapMode: Text.Wrap
        dim: true
        text: lg.tr("mod-automations-ui.log.empty")
    }
    Repeater {
        model: lg.log.slice(0, 50)
        delegate: Column {
            required property var modelData
            readonly property var e: modelData
            readonly property bool bad: ["failed", "loop", "held", "inert"].indexOf(e.outcome) >= 0
            width: lg.width
            spacing: 2
            Label {
                width: parent.width
                wrapMode: Text.Wrap
                font.pixelSize: Theme.fsLabel
                color: parent.bad ? Theme.warning : Theme.fg
                text: A.put(lg.tr("mod-automations-ui.log.line"), {
                    name: e.name || e.rule,
                    outcome: lg.tr("mod-automations-ui.outcome." + e.outcome),
                    kind: lg.tr("mod-automations-ui.kind." + e.kind),
                    ago: A.since(e.at_ms, lg.panel.now, lg.tr)
                })
            }
            Label {
                width: parent.width
                wrapMode: Text.Wrap
                dim: true
                font.pixelSize: Theme.fsCaption
                text: lg.cause(e.cause) + (e.detail ? " · " + A.put(lg.tr(String(e.detail).split(":")[0]), { what: String(e.detail).split(":").slice(1).join(":") }) : "")
            }
            Repeater {
                model: e.steps || []
                delegate: Label {
                    required property var modelData
                    width: lg.width
                    wrapMode: Text.WrapAnywhere
                    font.pixelSize: Theme.fsCaption
                    color: modelData.ok ? Theme.dim : Theme.error
                    text: (modelData.ok ? "✓ " : "✗ ") + modelData.text + (modelData.error ? " — " + lg.tr(modelData.error) : "")
                }
            }
        }
    }
}
