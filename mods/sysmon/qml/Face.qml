import QtQuick
import qs.core
import qs.kit
import qs.components.faces
import "format.js" as F

// The Island's face for a sustained trouble (W111, docs/ux/sysmon.md "The Island"): the kind's gauge at the error colour,
// the reading ("CPU 97%"), the culprit ("stress") and how long it has lasted ("2 min"). The daemon raises it only after the
// level stayed critical for the sustain window, and takes it back when it recovers (hysteresis: no flapping). A side bar's
// pill is a column: the gauge over the reading. It reads `mod.sysmon.trouble` (10 s cadence, plus every change the
// summary sees), so the face itself starts no 2 s sampling (Ma).
FaceBase {
    // Handed in by ModLoader (K26 loader contract; the core singletons are imported too).
    required property var store
    required property var theme
    required property var i18n
    id: f
    current: true

    Watch { doc: "mod.sysmon.trouble"; active: f.live }
    readonly property var r: Store.docs["mod.sysmon.trouble"] || ({})
    readonly property var t: r.trouble || null
    readonly property string reading: t ? (t.kind === "temp" ? F.temp(t.value) : F.pct(t.value)) : ""
    readonly property string who: t && t.culprit ? F.name(t.culprit.name, 18) : ""

    wantW: row.implicitWidth
    wantH: col.implicitHeight
    Accessible.role: Accessible.StaticText
    Accessible.name: t ? F.fill(I18n.tr("sysmon.face.a11y"), {
        kind: I18n.tr("sysmon.face.kind." + t.kind), value: f.reading, time: F.since(t.since, I18n.tr),
        name: t.culprit ? F.culpritName(t.culprit) : I18n.tr("sysmon.face.no_culprit") }) : ""

    Row {
        id: row
        visible: !f.vertical
        anchors.centerIn: parent
        spacing: Theme.gap
        Gauge {
            anchors.verticalCenter: parent.verticalCenter
            width: Theme.iconSize + 2
            height: width
            stat: f.t ? f.t.kind : "cpu"
            share: f.t && F.has(f.t.value) ? Math.min(1, f.t.value / 100) : -1
            level: "critical"
            line: 2.5
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            text: f.t ? I18n.tr("sysmon.bar." + f.t.kind) + " " + f.reading : ""
            font.weight: Theme.wBold
            font.features: { "tnum": 1 }
            color: Theme.error
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            visible: f.who !== ""
            text: f.who
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            visible: !!f.t
            dim: true
            font.features: { "tnum": 1 }
            text: f.t ? F.since(f.t.since, I18n.tr) : ""
        }
    }
    Column {
        id: col
        visible: f.vertical
        anchors.centerIn: parent
        spacing: 2
        Gauge {
            anchors.horizontalCenter: parent.horizontalCenter
            width: Theme.iconSize + 2
            height: width
            stat: f.t ? f.t.kind : "cpu"
            share: f.t && F.has(f.t.value) ? Math.min(1, f.t.value / 100) : -1
            level: "critical"
            line: 2.5
        }
        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            text: f.reading
            font.pixelSize: Theme.fsCaption
            font.weight: Theme.wBold
            font.features: { "tnum": 1 }
            color: Theme.error
        }
    }
}
