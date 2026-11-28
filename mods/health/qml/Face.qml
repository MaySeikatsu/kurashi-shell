import QtQuick
import qs.core
import qs.components
import "Health.js" as H

// The Island's compact face of the health mod (W100; the daemon raises it, `jobs.rs` `update_face`: a breath 80, a break
// due 70, the morning brief 60, a walk or the wind-down 50, else live heart rate when it shows). One line, the most
// pressing first: the breath (a small orb that grows and shrinks with it, the phase in words; the face itself breathes a
// little wider and narrower), a break due (the signal in words), the brief (good morning and last night's score), the
// walk, the wind-down, else the heart beating with its number and the last minute's trace. Its expanded view is
// FaceExpanded.qml. It reads the documents only while it shows (Ma); hidden figures read "•••".
Item {
    // Handed in by ModLoader (K26 loader contract; K24 faces get the same props).
    required property var store
    required property var theme
    required property var i18n
    id: face

    Watch { doc: "mod.health.live"; active: face.visible }
    readonly property var lv: Store.docs["mod.health.live"] || ({})
    readonly property bool hidden: !!(lv.privacy && lv.privacy.hidden)
    readonly property string mode: H.faceMode(lv)
    readonly property var live: lv.live || ({})
    function tr(k) { return I18n.tr(k) }

    readonly property string line: {
        var b = lv.brk || {}, br = lv.brief || {}, wa = lv.walk || {}, wd = lv.winddown || {}
        if (mode === "breath") return orb.word
        if (mode === "break") return H.fill(tr("mod-health.ui.face.break." + (b.signal || "stress")), { minutes: b.minutes || 0 })
        if (mode === "brief") return br.sleep && !hidden ? H.fill(tr("mod-health.ui.face.brief"), { score: br.sleep.score }) : tr("mod-health.ui.face.brief.plain")
        if (mode === "walk") return H.fill(tr("mod-health.ui.face.walk"), { steps: hidden ? "•••" : H.group(wa.steps || 0, Qt.locale()) })
        if (mode === "winddown") return H.fill(tr("mod-health.ui.face.winddown"), { lead: wd.lead_min || 0 })
        if (live.state === "on") return hidden ? "•••" : String(live.hr)
        return live.state === "off" || !live.state ? "" : tr("mod-health.ui.live.state." + live.state)
    }

    implicitWidth: row.implicitWidth + (mode === "breath" ? Math.round(orb.fill * Theme.pad) : 0)
    implicitHeight: row.implicitHeight
    Accessible.role: Accessible.StaticText
    Accessible.name: tr("mod-health.ui.name") + ", " + (mode === "live" && live.state === "on" && !hidden ? live.hr + " " + tr("mod-health.ui.unit.bpm") : line)

    Row {
        id: row
        anchors.centerIn: parent
        spacing: face.theme.gap
        Orb {
            id: orb
            visible: face.mode === "breath"
            anchors.verticalCenter: parent.verticalCenter
            size: Math.max(16, face.theme.fs + 4)
            counting: false
            breath: face.lv.breath || ({})
        }
        Pulse {
            visible: face.mode === "live"
            anchors.verticalCenter: parent.verticalCenter
            size: face.theme.fs + 2
            bpm: face.live.state === "on" ? face.live.hr : 0
            beating: face.live.state === "on" && !face.hidden
            color: face.live.state === "on" ? face.theme.dataColor(4) : face.theme.dim
        }
        Icon {
            visible: face.mode !== "breath" && face.mode !== "live"
            anchors.verticalCenter: parent.verticalCenter
            name: face.mode === "break" ? "self_improvement" : face.mode === "brief" ? "wb_twilight"
                : face.mode === "walk" ? "directions_walk" : "bedtime"
            glyph: "·"
            size: face.theme.fs + 2
            color: face.mode === "break" ? face.theme.dataColor(3) : face.theme.dataColor(1)
        }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            visible: text !== ""
            text: face.line
            color: face.theme.fg
            font.pixelSize: face.theme.fsLabel
            font.features: ({ "tnum": 1 })
            font.family: face.theme.fam(text, face.theme.families)
        }
        Spark {
            visible: face.mode === "live" && face.live.state === "on" && !face.hidden
            anchors.verticalCenter: parent.verticalCenter
            width: face.theme.fs * 3
            height: face.theme.fs
            values: visible ? (face.live.beats || []).slice(-30) : []
            stroke: face.theme.dataColor(4)
            lineW: 1.25
        }
    }
}
