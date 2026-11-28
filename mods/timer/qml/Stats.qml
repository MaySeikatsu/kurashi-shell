import QtQuick
import qs.core
import qs.components
import "Timer.js" as T

// The focus stats (W103, docs/ux/time-and-weather.md "Pomodoro, designed"): today against the daily goal (a dot per
// session, filled as they are done), the streak, the week as seven bars (today in the accent), and this week's intents by
// time. Every figure is the daemon's (`mod.timer` `stats`, from the focus that ran to its end); the view only draws. With
// no history it says how the count starts. `compact` (the desk card) draws today and the week only.
Column {
    id: st
    property var stats: ({})
    property bool compact: false
    spacing: Theme.gap
    width: parent ? parent.width : 300

    function tr(k) { return I18n.tr(k) }
    readonly property var today: stats.today || ({ sessions: 0, focus_ms: 0 })
    readonly property int goal: Math.max(1, stats.goal || 8)
    readonly property var week: stats.week || []
    readonly property var intents: stats.intents || []
    readonly property bool empty: (stats.total || 0) === 0
    readonly property real weekMax: {
        var m = 1
        for (var i = 0; i < week.length; i++) m = Math.max(m, week[i].focus_ms || 0)
        return m
    }
    function len(ms) { return T.length(ms, tr("mod-timer.unit.h"), tr("mod-timer.unit.min")) }
    readonly property string lang: (Store.docs["i18n"] || ({})).locale === "ja" ? "ja" : "en"
    function weekday(date) {
        var m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(String(date || ""))
        if (!m) return ""
        return new Date(+m[1], +m[2] - 1, +m[3], 12).toLocaleDateString(Qt.locale(lang), "ddd").slice(0, lang === "ja" ? 1 : 2)
    }

    Label {
        visible: st.empty
        width: st.width
        wrapMode: Text.WordWrap
        dim: true
        font.pixelSize: Theme.fsLabel
        text: st.tr("mod-timer.stats.empty")
    }

    // ---- Today against the goal.
    Item {
        visible: !st.empty
        width: st.width
        height: Math.max(dots.height, todayText.implicitHeight)
        Accessible.role: Accessible.StaticText
        Accessible.name: todayText.text
        Flow {
            id: dots
            width: Math.min(st.width * 0.45, st.goal * 12)
            spacing: 4
            anchors.verticalCenter: parent.verticalCenter
            Repeater {
                model: st.goal
                Rectangle {
                    required property int index
                    width: 8
                    height: 8
                    radius: 4
                    color: index < st.today.sessions ? Theme.accent : "transparent"
                    border.width: 1
                    border.color: index < st.today.sessions ? Theme.accent : Theme.outline
                }
            }
        }
        Label {
            id: todayText
            anchors.left: dots.right
            anchors.leftMargin: Theme.gap
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            elide: Text.ElideRight
            font.pixelSize: Theme.fsLabel
            text: (st.today.sessions >= st.goal ? st.tr("mod-timer.stats.goal_met") : st.tr("mod-timer.stats.today"))
                .replace("{n}", st.today.sessions).replace("{goal}", st.goal).replace("{time}", st.len(st.today.focus_ms))
        }
    }

    // ---- The streak.
    Row {
        visible: !st.empty && (st.stats.streak || 0) > 0
        spacing: Theme.xs
        Icon {
            anchors.verticalCenter: parent.verticalCenter
            name: "local_fire_department"
            glyph: "*"
            color: Theme.warning
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            font.pixelSize: Theme.fsLabel
            dim: true
            text: (st.stats.streak === 1 ? st.tr("mod-timer.stats.streak_one") : st.tr("mod-timer.stats.streak")).replace("{n}", st.stats.streak)
        }
    }

    // ---- The week: seven bars, today last.
    Item {
        visible: !st.empty && st.week.length > 0
        width: st.width
        height: st.compact ? 34 : 52
        Accessible.role: Accessible.StaticText
        Accessible.name: st.tr("mod-timer.stats.week")
        Row {
            id: bars
            anchors.fill: parent
            spacing: Theme.xs
            Repeater {
                model: st.week
                Item {
                    id: day
                    required property var modelData
                    required property int index
                    readonly property bool isToday: index === st.week.length - 1
                    width: (bars.width - bars.spacing * 6) / 7
                    height: bars.height
                    Label {
                        id: dayName
                        anchors.bottom: parent.bottom
                        anchors.horizontalCenter: parent.horizontalCenter
                        font.pixelSize: Theme.fsCaption
                        dim: !day.isToday
                        text: st.weekday(day.modelData.date)
                    }
                    Rectangle {
                        readonly property real room: day.height - dayName.implicitHeight - 2
                        anchors.bottom: dayName.top
                        anchors.bottomMargin: 2
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: Math.min(parent.width, 14)
                        height: day.modelData.focus_ms > 0 ? Math.max(3, room * day.modelData.focus_ms / st.weekMax) : 2
                        radius: Math.min(width / 2, Theme.rSm)
                        color: day.modelData.focus_ms > 0 ? (day.isToday ? Theme.accent : Qt.alpha(Theme.accent, 0.45)) : Theme.outline
                    }
                }
            }
        }
    }

    // ---- This week's intents by time.
    Column {
        visible: !st.compact && st.intents.length > 0
        width: st.width
        spacing: Theme.xs
        Label {
            font.pixelSize: Theme.fsCaption
            dim: true
            text: st.tr("mod-timer.stats.intents")
        }
        Repeater {
            model: st.intents
            Item {
                id: it
                required property var modelData
                width: st.width
                height: itText.implicitHeight + 4
                Accessible.role: Accessible.StaticText
                Accessible.name: itText.text
                Rectangle {
                    anchors.bottom: parent.bottom
                    height: 2
                    radius: 1
                    width: parent.width * Math.min(1, it.modelData.focus_ms / Math.max(1, st.intents[0].focus_ms))
                    color: Qt.alpha(Theme.accent, 0.5)
                }
                Label {
                    id: itText
                    width: parent.width
                    elide: Text.ElideRight
                    font.pixelSize: Theme.fsLabel
                    text: it.modelData.label + " · " + st.len(it.modelData.focus_ms)
                }
            }
        }
    }
}
