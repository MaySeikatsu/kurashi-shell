import QtQuick
import qs.core
import qs.kit
import "Calendar.js" as C

// Bar widget of the calendar mod (docs/ux/calendar.md "Views"): an event icon and "Standup · 12 min" while the next
// timed event starts within the hour, "Standup · now" while it runs; nothing at all otherwise (it takes no room). On a
// side bar the icon and the minutes stack. A click (Return, Enter, Space) opens the island's card (the clock with the
// day's agenda). Ma: no ticking while there is nothing to show; one timer is armed for the moment an event comes within
// the hour, and while shown the minutes update every 30 s.
ModWidget {
    id: w

    // The widget exists while the bar shows it; it watches for its lifetime (a hidden widget must still see an event come).
    Watch { doc: "mod.calendar" }

    readonly property var d: Store.docs["mod.calendar"] || ({})
    readonly property string todayKey: d.today || C.key(new Date())
    readonly property int horizon: 3600
    property real nowS: Date.now() / 1000
    readonly property var ev: C.next(d, nowS, todayKey, horizon)
    readonly property bool has: ev !== null
    readonly property bool running: has && C.isRunning(ev, nowS)
    readonly property string when: !has ? "" : running ? I18n.tr("mod-calendar.now")
        : C.fill(I18n.tr(w.vertical ? "mod-calendar.min_tiny" : "mod-calendar.min_short"), { n: Math.max(0, Math.ceil((ev.start - nowS) / 60)) })

    // Wake when the shown text can change: every 30 s while shown, else when the next event comes within the hour.
    function arm() {
        var now = Date.now() / 1000
        if (has) { tick.interval = 30000; tick.restart(); return }
        var list = C.upcoming(d, now, todayKey)
        if (list.length === 0) { tick.stop(); return }
        var secs = Math.max(1, Math.min(6 * 3600, list[0].start - horizon - now))
        tick.interval = Math.ceil(secs * 1000)
        tick.restart()
    }
    Timer {
        id: tick
        repeat: false
        onTriggered: { w.nowS = Date.now() / 1000; w.arm() }
    }
    onDChanged: { nowS = Date.now() / 1000; arm() }
    Component.onCompleted: arm()

    visible: has
    implicitWidth: !has ? 0 : w.vertical ? Theme.barH : row.implicitWidth + Theme.gap * 2
    implicitHeight: !has ? 0 : w.vertical ? row.implicitHeight + Theme.gap : Theme.controlH
    activeFocusOnTab: has
    Accessible.name: !has ? "" : C.fill(I18n.tr(running ? "mod-calendar.a11y.widget_now" : "mod-calendar.a11y.widget"),
        { title: ev.title || I18n.tr("mod-calendar.untitled"), n: Math.max(0, Math.ceil((ev.start - nowS) / 60)) })
    // CONTRACT-CHANGE row 203: the clock card opens on its agenda even while another face (media) is current. Row 412: an
    // island whose list leaves the clock out refuses the clock face (`invalid`, K68), and the card then opens the island's
    // own face instead (I203; test-calendar.sh, row 454).
    onActivated: w.open()
    function open() {
        Store.act("island.expand", { face: "clock" }, function (done, err) {
            if (err && err.kind === "invalid") Store.act("island.expand", {})
        })
    }

    // W110 (docs/ux/time-and-weather.md "The module recolours"; the user, session 37: "for specific calendar events … the
    // bar's module recolours"): the widget's ground takes the event's calendar colour as it comes — within the soon window
    // (`mods.calendar.ambient_minutes`, 10 by default) a faint wash fills from the left towards the start; while the event
    // runs the ground is tinted and fills with its elapsed share. The text says the same ("· 5 min", "· now"), so colour is
    // never the only sign. No motion: it moves on the widget's own 30 s tick.
    readonly property var cfgv: (Store.docs["config"] || {}).values || ({})
    readonly property int soonMin: Number((cfgv["mods.calendar.ambient_minutes"] || {}).value || 10)
    readonly property color evColor: has && ev.color ? ev.color : Theme.accent
    readonly property real share: !has ? 0 : running
        ? Math.max(0, Math.min(1, (nowS - ev.start) / Math.max(60, ev.end - ev.start)))
        : Math.max(0, Math.min(1, 1 - (ev.start - nowS) / (soonMin * 60)))
    readonly property bool soon: has && !running && ev.start - nowS <= soonMin * 60
    Rectangle {
        id: wash
        visible: w.soon || w.running
        anchors.fill: parent
        anchors.topMargin: w.vertical ? 0 : 3
        anchors.bottomMargin: w.vertical ? 0 : 3
        radius: Theme.rSm
        color: Qt.alpha(w.evColor, w.running ? 0.22 : 0.1)
        clip: true
        Rectangle {
            width: w.vertical ? parent.width : parent.width * w.share
            height: w.vertical ? parent.height * w.share : parent.height
            y: w.vertical ? parent.height - height : 0
            color: Qt.alpha(w.evColor, w.running ? 0.25 : 0.2)
        }
    }
    GlanceRow {
        id: row
        vertical: w.vertical
        // The calendar's colour: a bar before the mark, a line under it on a side bar.
        Rectangle {
            width: w.vertical ? Theme.fs + 2 : 3
            height: w.vertical ? 3 : Theme.fs + 2
            radius: 1.5
            color: w.has ? (w.ev.color || Theme.accent) : "transparent"
        }
        Icon { name: "event"; glyph: "▦"; color: w.running ? Theme.accent : Theme.fg }
        GlanceText {
            visible: !w.vertical
            width: Math.min(implicitWidth, 160)
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: w.has ? (w.ev.title || I18n.tr("mod-calendar.untitled")) : ""
        }
        GlanceText {
            color: w.running ? Theme.accent : w.vertical ? Theme.fg : Theme.dim
            text: w.vertical ? w.when : "· " + w.when
        }
    }
}
