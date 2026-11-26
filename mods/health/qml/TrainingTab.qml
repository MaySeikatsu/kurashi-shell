import QtQuick
import qs.core
import qs.components
import "Health.js" as H

// The panel's Training (W100): VO2 max with its four-week trend, the training status and the recovery, the recent
// activities as a list (Up and Down move through it, a click or Return picks one), and the picked one in full: its route
// drawn as a line in heart-rate zones, its splits as bars, its heart rate along the way, the training effect. The panel
// opens on the activity `health.show {activity}` named.
Column {
    id: tt
    required property var pane
    readonly property var tr0: pane.d.training || null
    readonly property var acts: pane.d.activities || []
    readonly property var zones: pane.d.zones || []
    property string picked: ""
    readonly property string pickedId: picked !== "" ? picked : pane.askedActivity !== "" ? pane.askedActivity : (acts.length ? acts[0].id : "")
    readonly property var act: {
        for (var i = 0; i < acts.length; i++) if (acts[i].id === pickedId) return acts[i]
        return acts.length ? acts[0] : null
    }
    readonly property int pickedIndex: { for (var i = 0; i < acts.length; i++) if (acts[i].id === pickedId) return i; return 0 }
    width: parent ? parent.width : 400
    spacing: Theme.pad + Theme.xs
    function tr(k) { return I18n.tr(k) }
    function zoneOf(bpm) {
        var z = 0
        for (var i = 0; i < 5 && i < zones.length; i++) if (bpm >= zones[i]) z = i + 1
        return z
    }
    function zoneColor(z) { return z <= 0 ? Theme.dim : z === 5 ? Theme.error : Theme.dataColor(z) }
    function km(m) { return (m / 1000).toFixed(m >= 10000 ? 1 : 2) }
    Connections {
        target: tt.pane
        function onAskedActivityChanged() { tt.picked = "" }
    }

    // ---- VO2 max, the status, the recovery.
    Item {
        visible: tt.tr0 !== null
        width: parent.width
        height: Math.max(vo2Col.implicitHeight, statusCol.implicitHeight)
        Column {
            id: vo2Col
            width: Math.floor(parent.width * 0.55)
            spacing: 2
            Heading { width: parent.width; text: tt.tr("mod-health.metric.vo2max") }
            Row {
                spacing: Theme.gap
                Fig {
                    id: vo2
                    text: tt.tr0 && tt.tr0.vo2max ? Number(tt.tr0.vo2max).toFixed(1) : "—"
                    size: Theme.fsDisplay + 4
                }
                Text {
                    anchors.baseline: vo2.baseline
                    visible: !!(tt.tr0 && tt.tr0.vo2max_delta !== undefined && tt.tr0.vo2max_delta !== null)
                    text: visible ? H.fill(tt.tr(tt.tr0.vo2max_delta > 0 ? "mod-health.ui.vo2.up" : tt.tr0.vo2max_delta < 0 ? "mod-health.ui.vo2.down" : "mod-health.ui.vo2.same"),
                        { d: Math.abs(tt.tr0.vo2max_delta).toFixed(1) }) : ""
                    color: tt.tr0 && tt.tr0.vo2max_delta > 0 ? Theme.dataColor(2) : Theme.dim
                    font.pixelSize: Theme.fsCaption
                    font.features: ({ "tnum": 1 })
                    font.family: Theme.fam(text, Theme.families)
                }
            }
            Spark {
                width: parent.width
                height: Math.max(24, Theme.fs * 2)
                values: tt.tr0 ? (tt.tr0.vo2_series || []) : []
                stroke: Theme.dataColor(2)
                markLast: true
                area: true
            }
        }
        Column {
            id: statusCol
            anchors.right: parent.right
            width: parent.width - vo2Col.width - Theme.pad
            spacing: 2
            Heading { width: parent.width; text: tt.tr("mod-health.metric.training_status") }
            Text {
                width: parent.width
                wrapMode: Text.Wrap
                text: tt.tr0 && tt.tr0.status ? tt.tr("mod-health.ui.training." + tt.tr0.status) : "—"
                color: Theme.fg
                font.pixelSize: Theme.fsTitle
                font.weight: Theme.wMedium
                font.family: Theme.fam(text, Theme.families)
            }
            Small {
                width: parent.width
                wrapMode: Text.Wrap
                text: tt.tr0 && tt.tr0.recovery_until_ms ? H.fill(tt.tr("mod-health.ui.recovery"), { when: tt.recoveryText(tt.tr0.recovery_until_ms) })
                    : tt.tr("mod-health.ui.recovered")
            }
        }
    }
    function recoveryText(ms) {
        var d = new Date(ms), n = new Date(tt.pane.now)
        var same = d.getDate() === n.getDate() && d.getMonth() === n.getMonth()
        return same ? H.hhmm(ms) : tt.tr("clock.weekday." + ((d.getDay() + 6) % 7 + 1)) + " " + H.hhmm(ms)
    }

    // ---- The activities.
    Column {
        width: parent.width
        spacing: Theme.gap
        Heading { text: tt.tr("mod-health.ui.activities"); aside: tt.acts.length ? String(tt.acts.length) : "" }
        Text {
            visible: tt.acts.length === 0
            text: tt.tr("mod-health.ui.no_activities")
            color: Theme.dim
            font.pixelSize: Theme.fsLabel
            font.family: Theme.fam(text, Theme.families)
        }
        FocusScope {
            id: list
            visible: tt.acts.length > 0
            width: parent.width
            height: rows.implicitHeight
            activeFocusOnTab: true
            Accessible.role: Accessible.List
            Accessible.name: tt.tr("mod-health.ui.activities")
            Keys.onUpPressed: tt.picked = tt.acts[Math.max(0, tt.pickedIndex - 1)].id
            Keys.onDownPressed: tt.picked = tt.acts[Math.min(tt.acts.length - 1, tt.pickedIndex + 1)].id
            Column {
                id: rows
                width: parent.width
                Repeater {
                    model: tt.acts
                    Item {
                        id: rowItem
                        required property var modelData
                        required property int index
                        readonly property bool on: tt.pickedIndex === index
                        width: rows.width
                        height: Math.max(Theme.controlH, rowText.implicitHeight + Theme.gap)
                        Accessible.role: Accessible.ListItem
                        Accessible.selected: on
                        Accessible.name: rowText.text + ", " + rowFigs.text
                        Rectangle {
                            anchors.fill: parent
                            radius: Theme.rSm
                            color: rowItem.on ? Qt.alpha(Theme.fg, 0.07) : "transparent"
                        }
                        Rectangle {
                            visible: rowItem.on
                            x: 0
                            anchors.verticalCenter: parent.verticalCenter
                            width: 2
                            height: parent.height - Theme.gap
                            radius: 1
                            color: Theme.dataColor(2)
                        }
                        Icon {
                            id: kindIcon
                            x: Theme.gap
                            anchors.verticalCenter: parent.verticalCenter
                            name: rowItem.modelData.kind === "run" ? "directions_run" : rowItem.modelData.kind === "ride" ? "directions_bike" : "directions_walk"
                            glyph: "→"
                            size: Theme.fs + 2
                            color: rowItem.on ? Theme.fg : Theme.dim
                        }
                        Text {
                            id: rowText
                            x: kindIcon.x + kindIcon.width + Theme.gap
                            anchors.verticalCenter: parent.verticalCenter
                            text: tt.tr("mod-health.ui.kind." + rowItem.modelData.kind) + "  " + H.dateShort(rowItem.modelData.start_ms, tt.tr)
                            color: Theme.fg
                            font.pixelSize: Theme.fsLabel
                            font.family: Theme.fam(text, Theme.families)
                        }
                        Text {
                            id: rowFigs
                            anchors.right: parent.right
                            anchors.rightMargin: Theme.gap
                            anchors.verticalCenter: parent.verticalCenter
                            text: {
                                var a = rowItem.modelData, parts = []
                                if (a.distance_m) parts.push(tt.km(a.distance_m) + " " + tt.tr("mod-health.ui.unit.km"))
                                parts.push(H.clock(a.duration_s))
                                if (a.pace_s && a.kind === "run") parts.push(H.pace(a.pace_s) + " " + tt.tr("mod-health.ui.unit.pace"))
                                if (a.avg_hr) parts.push(a.avg_hr + " " + tt.tr("mod-health.ui.unit.bpm"))
                                return parts.join("  ·  ")
                            }
                            color: Theme.dim
                            font.pixelSize: Theme.fsCaption
                            font.features: ({ "tnum": 1 })
                            font.family: Theme.fam(text, Theme.families)
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: { tt.picked = rowItem.modelData.id; list.forceActiveFocus() }
                        }
                    }
                }
            }
            FocusRing { anchors.fill: parent; anchors.margins: -2; shown: list.activeFocus; corner: Theme.rSm }
        }
    }

    // ---- The picked activity in full.
    Column {
        visible: tt.act !== null
        width: parent.width
        spacing: Theme.gap
        Heading {
            text: tt.act ? tt.tr("mod-health.ui.kind." + tt.act.kind) + " · " + H.dateShort(tt.act.start_ms, tt.tr) + " " + H.hhmm(tt.act.start_ms) : ""
            aside: tt.act ? H.fill(tt.tr("mod-health.ui.effect"), { v: Number(tt.act.effect).toFixed(1) }) : ""
        }
        // Distance, time, pace, heart rate, as figures.
        Row {
            spacing: Theme.pad + Theme.xs
            Repeater {
                model: tt.act ? [
                    { k: "mod-health.ui.f.distance", v: tt.act.distance_m ? tt.km(tt.act.distance_m) : "—", u: "mod-health.ui.unit.km" },
                    { k: "mod-health.ui.f.time", v: H.clock(tt.act.duration_s), u: "" },
                    { k: "mod-health.ui.f.pace", v: tt.act.pace_s ? H.pace(tt.act.pace_s) : "—", u: "mod-health.ui.unit.pace" },
                    { k: "mod-health.ui.f.hr", v: tt.act.avg_hr + " / " + tt.act.max_hr, u: "mod-health.ui.unit.bpm" },
                    { k: "mod-health.ui.f.kcal", v: String(tt.act.calories || "—"), u: "" }
                ] : []
                Column {
                    required property var modelData
                    spacing: 1
                    Small {
                        text: tt.tr(modelData.k)
                    }
                    Row {
                        spacing: 2
                        Fig {
                            id: fv
                            text: modelData.v
                            size: Theme.fsTitle
                        }
                        Small {
                            anchors.baseline: fv.baseline
                            visible: modelData.u !== ""
                            text: modelData.u !== "" ? tt.tr(modelData.u) : ""
                        }
                    }
                }
            }
        }
        Small {
            visible: tt.act !== null && !tt.act.route
            width: parent.width
            wrapMode: Text.Wrap
            text: tt.tr("mod-health.ui.route.kept")
        }
        // The route and, beside it, the splits; one under the other where the card is narrow.
        Flow {
            visible: tt.act !== null && !!tt.act.route
            width: parent.width
            spacing: Theme.pad
            readonly property bool wide: width >= 460
            Route {
                width: parent.wide ? Math.floor(parent.width * 0.5) : parent.width
                height: parent.wide ? 200 : 180
                route: tt.act && tt.act.route ? tt.act.route : []
                hr: tt.act && tt.act.hr ? tt.act.hr : []
                zones: tt.zones
                Accessible.role: Accessible.Graphic
                Accessible.name: tt.tr("mod-health.ui.route.a11y")
            }
            Column {
                width: parent.wide ? parent.width - Math.floor(parent.width * 0.5) - Theme.pad : parent.width
                spacing: Theme.gap
                Heading { text: tt.tr("mod-health.ui.splits"); aside: tt.tr("mod-health.ui.unit.pace") }
                // A bar per kilometre: longer is faster; its colour, the zone the kilometre was run in.
                Column {
                    width: parent.width
                    spacing: 3
                    Repeater {
                        model: tt.act && tt.act.splits ? tt.act.splits : []
                        Item {
                            id: split
                            required property var modelData
                            required property int index
                            readonly property var all: tt.act.splits
                            readonly property real fastest: Math.min.apply(null, all.map(function (s) { return s[0] }))
                            readonly property real slowest: Math.max.apply(null, all.map(function (s) { return s[0] }))
                            width: parent.width
                            height: Math.max(14, Theme.fsCaption + 4)
                            Accessible.role: Accessible.StaticText
                            Accessible.name: H.fill(tt.tr("mod-health.ui.split.a11y"), { n: index + 1, pace: H.pace(modelData[0]), hr: modelData[1] })
                            Small {
                                id: kmText
                                width: Theme.fs * 1.4
                                anchors.verticalCenter: parent.verticalCenter
                                text: String(split.index + 1)
                                tnum: true
                            }
                            Rectangle {
                                x: kmText.width
                                anchors.verticalCenter: parent.verticalCenter
                                readonly property real room: split.width - kmText.width - paceText.width - Theme.gap
                                width: Math.max(4, room * (0.45 + 0.55 * (split.slowest - split.modelData[0]) / Math.max(1, split.slowest - split.fastest)))
                                height: Math.max(6, parent.height - 6)
                                radius: 2
                                color: tt.zoneColor(tt.zoneOf(split.modelData[1]))
                            }
                            Text {
                                id: paceText
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                text: H.pace(split.modelData[0])
                                color: Theme.fg
                                font.pixelSize: Theme.fsCaption
                                font.features: ({ "tnum": 1 })
                                font.family: Theme.fam(text, Theme.families)
                            }
                        }
                    }
                }
            }
        }
        // Heart rate along the way, and the zones' words.
        Column {
            visible: tt.act !== null && !!tt.act.hr
            width: parent.width
            spacing: Theme.xs
            Heading {
                text: tt.tr("mod-health.ui.hr_along")
                aside: tt.act ? H.fill(tt.tr("mod-health.ui.avg_max"), { avg: tt.act.avg_hr, max: tt.act.max_hr }) : ""
            }
            Spark {
                width: parent.width
                height: Math.max(36, Theme.fs * 2.8)
                values: tt.act && tt.act.hr ? tt.act.hr : []
                stroke: Theme.dataColor(4)
                ref: tt.act ? tt.act.avg_hr : null
                area: true
            }
            Flow {
                width: parent.width
                spacing: Theme.pad
                Repeater {
                    model: [1, 2, 3, 4, 5]
                    Row {
                        required property var modelData
                        spacing: Theme.xs
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 10; height: 3; radius: 1.5
                            color: tt.zoneColor(modelData)
                        }
                        Small {
                            text: H.fill(tt.tr("mod-health.ui.zone.range"), { n: modelData, from: tt.zones[modelData - 1] || "" })
                            tnum: true
                        }
                    }
                }
            }
        }
    }
}
