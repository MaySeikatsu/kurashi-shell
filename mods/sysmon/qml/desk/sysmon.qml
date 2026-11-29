import QtQuick
import qs.core
import qs.kit
import qs.components
import "../format.js" as F
import ".."

// The machine on the desk (`desk:sysmon`, W111 / I228; docs/ux/sysmon.md "The desk card"): the verdict in one line, the
// gauges of CPU, memory and temperature (and the GPU while it is awake) with their figures, and — busy or in trouble — the
// app that uses the most, with the trouble's colour. It samples at the monitor's interval only while the desk is shown
// (its ModLoader is gated on that, Ma); the desk takes no keys (K43): a click opens the panel. Height 0 while there are no
// figures (MODS.md, desk cards: nothing to say, nothing drawn).
Item {
    id: dc
    // ModLoader hands these in (K26); the card reads the core singletons instead.
    required property var i18n
    required property var theme
    required property var store

    Watch { doc: "mod.sysmon" }

    readonly property var s: Store.docs["mod.sysmon"]
    readonly property bool wanted: s !== undefined && s.loading !== true && s.available === true
    readonly property string verdict: F.verdict(s)
    readonly property var gpu: F.gpu(s)
    readonly property var which: gpu && gpu.state === "awake" && F.has(gpu.util) ? ["cpu", "mem", "temp", "gpu"] : ["cpu", "mem", "temp"]

    function stat(w) {
        if (w === "gpu") return { share: dc.gpu.util / 100, level: "normal", text: F.pct(dc.gpu.util) }
        return F.stat(dc.s, w)
    }

    implicitHeight: wanted ? card.height : 0
    width: parent ? parent.width : 300

    DeskCard {
        id: card
        width: dc.width
        visible: dc.wanted

        Column {
            width: parent.width
            spacing: Theme.pad
            opacity: dc.s && dc.s.paused === true ? Theme.staleOpacity : 1
            Row {
                width: parent.width
                spacing: Theme.gap
                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    name: dc.verdict === "trouble" ? "error" : dc.verdict === "busy" ? "warning" : dc.verdict === "paused" ? "pause_circle" : "check"
                    glyph: dc.verdict === "fine" ? "✓" : "!"
                    filled: true
                    color: dc.verdict === "trouble" ? Theme.error : dc.verdict === "busy" ? Theme.warning : dc.verdict === "fine" ? Theme.tertiary : Theme.dim
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - Theme.iconSize - Theme.gap
                    elide: Text.ElideRight
                    font.weight: Theme.wMedium
                    font.features: { "tnum": 1 }
                    text: F.headline(dc.s, I18n.tr)
                }
            }
            Row {
                id: gauges
                width: parent.width
                readonly property real colW: width / dc.which.length
                Repeater {
                    model: dc.wanted ? dc.which : []
                    delegate: Column {
                        id: gcell
                        required property string modelData
                        readonly property var st: dc.stat(modelData)
                        width: gauges.colW
                        spacing: Theme.xs
                        Gauge {
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: 52
                            height: 52
                            stat: gcell.modelData
                            share: gcell.st.share
                            level: gcell.st.level
                            figure: gcell.st.text
                            line: 4
                        }
                        Label {
                            width: parent.width
                            horizontalAlignment: Text.AlignHCenter
                            dim: true
                            font.pixelSize: Theme.fsCaption
                            text: I18n.tr("sysmon.panel." + gcell.modelData)
                        }
                    }
                }
            }
            // Busy or in trouble: who.
            Label {
                width: parent.width
                visible: text !== ""
                dim: true
                elide: Text.ElideRight
                font.pixelSize: Theme.fsCaption
                text: dc.verdict === "trouble" && dc.s.trouble.culprit
                    ? F.fill(I18n.tr("sysmon.desk.culprit"), { name: F.culpritName(dc.s.trouble.culprit) })
                    : ""
            }
        }

        // Under nothing clickable: the whole card opens the panel.
        MouseArea {
            anchors.fill: parent
            onClicked: Store.act("mod.panel.open", { id: "sysmon", panel: "sysmon" }, function () {})
            cursorShape: Qt.PointingHandCursor
        }
    }
}
