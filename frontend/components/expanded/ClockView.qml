import QtQuick
import Quickshell
import "../../core"
import ".."
import "../island"

// The expanded view of the clock face (K24; island brief 5): the selected day's date, the month grid with today in the
// accent, the selected day's agenda (the clock.expanded.day slot, with its reason while no calendar contributes), the
// weather aside (clock.expanded.aside) and the footer slot (clock.expanded.footer). Keyboard on the grid: the arrows move
// the selected day (Up and Down a week), PageUp and PageDown a month, Home goes to today. Dates are written in kurashi's
// language, the i18n document's locale (ja, else English, the daemon's fallback), not the system's (B19).
// W19 (rows 71, 72; I46): the weeks start on `clock.week_start` (auto: Sunday for ja, Monday otherwise), and the grid shows
// ISO week numbers when `clock.week_numbers` is on. Each day cell hosts the `clock.expanded.daymark` contributions (three
// at most, side by side under the number, each given the cell's `date`); with none, no object is made.
// The grid is built from svc.clock.date, the day the daemon means. Watches svc.clock and config only while on screen (Ma).
Column {
    id: view
    width: parent.width
    spacing: Theme.gap

    Watch { doc: "svc.clock" }
    Watch { doc: "config" }
    readonly property var d: Store.docs["svc.clock"] || ({})
    readonly property string lang: (Store.docs["i18n"] || ({})).locale === "ja" ? "ja" : "en"
    readonly property var loc: Qt.locale(lang)
    readonly property string headerFmt: lang === "ja" ? "yyyy年M月d日（dddd）" : "dddd, d MMMM yyyy"
    readonly property string monthFmt: lang === "ja" ? "yyyy年M月" : "MMMM yyyy"
    readonly property string agendaFmt: lang === "ja" ? "M月d日（ddd）" : "ddd d MMM"
    // W110: the header's two lines.
    readonly property string weekdayFmt: "dddd"
    readonly property string dateFmt: lang === "ja" ? "yyyy年M月d日" : "d MMMM yyyy"

    // A value the daemon serves in `config` (`values[key].value`, with its provenance beside it); undefined until it does.
    function configValue(key) {
        var c = Store.docs["config"]
        var p = c && c.values ? c.values[key] : undefined
        return p ? p.value : undefined
    }
    // The first day of the week, as JS numbers it (0 Sunday .. 6 Saturday). auto, or a value this build does not know:
    // Sunday for Japanese, Monday otherwise (the schema's own text for the key).
    readonly property int firstDow: {
        var w = configValue("clock.week_start")
        if (w === "sunday") return 0
        if (w === "monday") return 1
        if (w === "saturday") return 6
        return lang === "ja" ? 0 : 1
    }
    readonly property bool weekNumbers: configValue("clock.week_numbers") === true
    readonly property int weekW: weekNumbers ? 26 : 0      // the week-number column and its gap, left of the grid

    // YYYY-MM-DD in the local zone. Anything else shows no grid rather than a guessed one.
    readonly property var ymd: /^\d{4}-\d{2}-\d{2}$/.test(d.date ?? "") ? String(d.date).split("-").map(Number) : []
    readonly property bool valid: ymd.length === 3
    readonly property date today: valid ? new Date(ymd[0], ymd[1] - 1, ymd[2]) : new Date(0)
    // The selected day; the grid shows its month. Starts on today.
    property date sel: today
    readonly property int year: sel.getFullYear()
    readonly property int month: sel.getMonth()             // 0..11
    // The selected day as yyyy-mm-dd: the `date` the agenda slot is given (CONTRACT-CHANGE row 200), empty when not valid.
    readonly property string selIso: valid ? isoDate(year, month, sel.getDate()) : ""
    readonly property string todayIso: valid ? isoDate(ymd[0], ymd[1] - 1, ymd[2]) : ""
    readonly property date first: new Date(year, month, 1)
    readonly property int lead: (first.getDay() - firstDow + 7) % 7     // cells before day 1, counted from the week's first day
    readonly property int count: new Date(year, month + 1, 0).getDate()
    // The grid's weeks: five for most months, six when the month reaches a sixth row (I203: no empty row above the agenda).
    // Synchronous from the props, so the grid's box has its final height before its cells are made (B37).
    readonly property int weeks: valid ? Math.ceil((lead + count) / 7) : 0
    readonly property bool todayInView: valid && today.getFullYear() === year && today.getMonth() === month
    readonly property int todayDay: today.getDate()
    // A day's cell: 36 px, or wider where two digits of the type do not fit (W53.5: a wide pixel face, large text) — two
    // glyphs' advance, the day block's 2 px inset each side, and a grid pixel (or 2 px) of air between the digits' cells.
    TextMetrics { id: twoDigits; font.pixelSize: Theme.fs; font.family: Theme.families[0]; font.features: { "tnum": 1 }; text: "28" }
    // W53.5: the month's long name and whether it fits the header between its keys (measured apart from the header's Text,
    // whose family follows its text: no binding loop).
    readonly property string monthLong: valid ? loc.toString(first, monthFmt) : ""
    TextMetrics {
        id: monthM
        font.pixelSize: Theme.fsLabel
        font.weight: Theme.wMedium
        font.family: Theme.fam(view.monthLong, Theme.families)
        text: view.monthLong
    }
    readonly property bool monthFits: monthM.advanceWidth <= monthText.width
    readonly property int cell: Math.max(36, Math.ceil(twoDigits.advanceWidth) + 4 + 2 * Math.max(2, Theme.grid(Screen.height)))
    // The card width this view asks the Stage for (its grid, the week column and the card's padding); 0 = the card's own.
    readonly property int cardWant: 7 * cell + weekW + 2 * (Theme.pad + 4) + 8
    // W53.3 (`[decor] calendar.cells = flat`): the days without keys — today an accent circle, the selected day a subtle one
    // (11's calendar); `boxed` = today's small blocks.
    readonly property bool flatCells: Theme.decor("calendar.cells", "boxed") === "flat"

    function select(date) { sel = new Date(date.getFullYear(), date.getMonth(), date.getDate()) }
    function shiftDays(n) { select(new Date(sel.getFullYear(), sel.getMonth(), sel.getDate() + n)) }
    // The same day of the month in another month, or its last day when that month is shorter.
    function shiftMonths(n) {
        var y = sel.getFullYear(), m = sel.getMonth() + n
        var last = new Date(y, m + 1, 0).getDate()
        select(new Date(y, m, Math.min(sel.getDate(), last)))
    }
    function goToday() { if (valid) select(today) }
    // YYYY-MM-DD of a day: the `date` a day mark is given.
    function isoDate(y, m, d) {
        return y + "-" + (m < 9 ? "0" : "") + (m + 1) + "-" + (d < 10 ? "0" : "") + d
    }
    // ISO 8601 week number of grid row `row` (0..5): the week of the row's Thursday, which lies in the row whatever day
    // the weeks start on, so a Sunday-first row and a Monday-first row number alike.
    function isoWeekOfRow(row) {
        var start = new Date(year, month, 1 - lead + row * 7)
        var thu = new Date(start.getFullYear(), start.getMonth(), start.getDate() + (4 - start.getDay() + 7) % 7)
        var y = thu.getFullYear()
        var days = Math.round((Date.UTC(y, thu.getMonth(), thu.getDate()) - Date.UTC(y, 0, 1)) / 86400000)
        return Math.floor(days / 7) + 1
    }

    // W110 (docs/ux/calendar.md "The clock card"): the header is two lines that never wrap — the weekday small in the
    // accent, the date large under it — so the date never folds beside the aside; each line shrinks to fit (down to the
    // title size), then elides. The aside (the weather's, ≤ 140 px) stands to its right, centred on the two lines.
    Item {
        id: header
        width: view.width
        height: Math.max(headCol.implicitHeight, aside.visible ? aside.height : 0)
        Column {
            id: headCol
            width: view.width - (aside.visible ? aside.width + Theme.pad : 0)
            anchors.verticalCenter: parent.verticalCenter
            spacing: 0
            Label {
                visible: view.valid
                width: parent.width
                elide: Text.ElideRight
                color: Theme.accent
                font.pixelSize: Theme.fsLabel
                font.weight: Theme.wBold
                text: view.valid ? view.loc.toString(view.sel, view.weekdayFmt) : ""
            }
            Label {
                visible: view.valid
                width: parent.width
                elide: Text.ElideRight
                fontSizeMode: Text.HorizontalFit
                minimumPixelSize: Theme.fsTitle
                font.pixelSize: Theme.fsDisplay
                font.weight: Theme.wMedium
                font.features: { "lnum": 1 }
                text: view.valid ? view.loc.toString(view.sel, view.dateFmt) : ""
            }
        }
        SlotHost {
            id: aside
            slot: "clock.expanded.aside"
            width: 140
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
        }
    }
    StaleNote { face: "clock" }
    // W103 (docs/ux/time-and-weather.md "Ambient time"): what the frame's edge shows and who asked — its text twin.
    Row {
        visible: Ambient.claimed
        width: view.width
        spacing: Theme.xs
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: 10
            height: 3
            radius: 1.5
            color: Ambient.color
            opacity: Ambient.on ? 1 : 0.4
        }
        Label {
            width: parent.width - 10 - Theme.xs
            wrapMode: Text.WordWrap
            dim: true
            font.pixelSize: Theme.fsCaption
            text: !Ambient.claimed ? ""
                : I18n.tr(Ambient.on ? "edge-modules.clock.ambient" : "edge-modules.clock.ambient.hidden")
                    .replace("{label}", Ambient.label).replace("{by}", Ambient.modName(Ambient.by))
                + (Ambient.others.length > 0 ? " · " + I18n.tr("edge-modules.clock.ambient.then").replace("{label}", String(Ambient.others[0].label || "")) : "")
        }
    }

    Row {
        id: nav
        width: view.width
        spacing: Theme.gap
        KeyButton {
            id: prevMonth
            side: Math.max(28, Theme.fs + 12)
            iconSize: Theme.fs + 6
            icon: "chevron_left"
            glyph: "‹"
            a11y: I18n.tr("island.clock.prev_month")
            enabled: view.valid
            onClicked: view.shiftMonths(-1)
        }
        Label {
            id: monthText
            width: view.width - prevMonth.width - nextMonth.width - todayBtn.width - calSettings.width - 4 * Theme.gap
            height: prevMonth.height
            font.weight: Theme.wMedium
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            font.pixelSize: Theme.fsLabel
            font.family: Theme.fam(view.monthLong, Theme.families)
            // W53.5: the short month where the long one does not fit (a wide pixel face, large text), then an ellipsis.
            elide: Text.ElideRight
            text: view.monthFits || !view.valid ? view.monthLong
                : view.loc.toString(view.first, view.lang === "ja" ? view.monthFmt : "MMM yyyy")
        }
        KeyButton {
            id: nextMonth
            side: Math.max(28, Theme.fs + 12)
            iconSize: Theme.fs + 6
            icon: "chevron_right"
            glyph: "›"
            a11y: I18n.tr("island.clock.next_month")
            enabled: view.valid
            onClicked: view.shiftMonths(1)
        }
        KeyButton {
            id: todayBtn
            side: Math.max(28, Theme.fs + 12)
            primary: true
            label: I18n.tr("island.clock.today")
            enabled: view.valid
            onClicked: view.goToday()
        }
        // W102: the calendar's settings (first day of the week, week numbers) in Settings.
        SettingsLink { id: calSettings; side: Math.max(28, Theme.fs + 12); key: "clock.week_start" }
    }

    // The month grid is one focus stop (Tab). Its keys move the selected day; the selected day is the ring.
    Item {
        id: cal
        width: view.width
        height: grid.height
        // The box clips the grid and the week numbers while the grid eases to its height (I203).
        clip: true
        activeFocusOnTab: view.valid
        Accessible.role: Accessible.Table
        Accessible.name: I18n.tr("island.clock.grid")
        Keys.onPressed: event => {
            switch (event.key) {
            case Qt.Key_Left: view.shiftDays(-1); break
            case Qt.Key_Right: view.shiftDays(1); break
            case Qt.Key_Up: view.shiftDays(-7); break
            case Qt.Key_Down: view.shiftDays(7); break
            case Qt.Key_PageUp: view.shiftMonths(-1); break
            case Qt.Key_PageDown: view.shiftMonths(1); break
            case Qt.Key_Home: view.goToday(); break
            default: event.accepted = false; return    // Escape and the rest go on to the card (the Stage closes on Escape)
            }
            event.accepted = true
        }
        // The day marks' contributions (row 71). The host draws none itself: each day cell below places one ModLoader
        // per contribution, so this host only lists them.
        SlotHost { id: marks; slot: "clock.expanded.daymark"; layout: "cells" }
        // The 42 day cells are made with the view, in one go (session 29). They were made off the frame (B37, W35: a
        // Block each, ~65 ms), and a card or a sidebar that opens in a motion form showed the grid filling in cell by
        // cell after everything else stood — seconds, where something else in the shell was animating and the
        // incubator got a slice a frame (the user: "why is it not spawning directly like the rest?"). So each cell is
        // kept light instead: one focus ring and one pointer area for the whole grid, the marks' row only where a mod
        // contributes marks.
        Loader {
            id: grid
            x: Math.round((cal.width - view.weekW - width) / 2 + view.weekW)
            width: 7 * view.cell
            height: view.cell / 2 + view.weeks * view.cell
            // I203: the sixth row comes and goes with the month. The box eases to its new height, so the agenda below it (and the
            // card, which follows the view's height) glide instead of jumping. Off while the card is away or the month not dated.
            Behavior on height {
                enabled: view.visible && view.valid && Theme.springOn
                NumberAnimation { duration: Theme.stdMs; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.enterCurve }
            }
            sourceComponent: Item {
                id: gridBox
                // The cell under a press (its key sinks), and the one the press began on (a click is a release on it).
                property int pressedIdx: -1
                property int downIdx: -1
                // The cell's index at a point of the day rows, or -1 outside the month.
                function idxAt(mx, my) {
                    var c = Math.floor(mx / view.cell), r = Math.floor(my / view.cell)
                    if (c < 0 || c > 6 || r < 0 || r >= view.weeks) return -1
                    var d = r * 7 + c - view.lead + 1
                    return d >= 1 && d <= view.count ? r * 7 + c : -1
                }
            Grid {
                columns: 7
                Repeater {
                    model: 7
                    delegate: Text {
                        required property int index
                        width: view.cell
                        height: view.cell / 2
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        color: Theme.dim
                        font.pixelSize: Theme.fsCaption
                        font.family: Theme.fam(text, Theme.families)
                        // Column 0 is the week's first day. Qt numbers Monday 1 to Sunday 7, JS numbers Sunday 0.
                        readonly property int qd: { var dow = (view.firstDow + index) % 7; return dow === 0 ? 7 : dow }
                        // W53.5: the narrow name where the short one does not fit the cell (a wide pixel face).
                        id: dayName
                        TextMetrics {
                            id: dayM
                            font.pixelSize: Theme.fsCaption
                            font.family: Theme.fam(text, Theme.families)
                            text: view.loc.standaloneDayName(dayName.qd, Locale.ShortFormat)
                        }
                        text: dayM.advanceWidth <= width - 2 ? dayM.text : view.loc.standaloneDayName(qd, Locale.NarrowFormat)
                    }
                }
                Repeater {
                    model: view.weeks * 7
                    // W21: each day is a small block (a keycap under keycap chrome); today is lit in the accent, the selected
                    // day is tonal (Theme.selected) and ringed while the grid has the keyboard.
                    delegate: Item {
                        id: dayCell
                        required property int index
                        readonly property int day: index - view.lead + 1
                        readonly property bool inMonth: day >= 1 && day <= view.count
                        readonly property bool isToday: inMonth && view.todayInView && day === view.todayDay
                        readonly property bool isSel: inMonth && day === view.sel.getDate()
                        // The cell's date (yyyy-mm-dd) for the day marks; empty outside the month.
                        readonly property string iso: inMonth ? view.isoDate(view.year, view.month, day) : ""
                        // The keycap's face (Block.face: the block less its hard shadow; a press sinks it, and the number and the
                        // marks sink with it) and the middle of the band above the day mark (I203). The mark is a 5 px dot centred
                        // in its row, the row's foot on the face's foot; with no mark the number is centred on the face.
                        readonly property real faceTop: dayBlock.y + dayBlock.face.y
                        readonly property real faceBot: faceTop + dayBlock.face.height
                        readonly property real dotTop: marksRow.height > 0 ? faceBot - (marksRow.height + 5) / 2 : faceBot
                        readonly property real numberMid: (faceTop + dotTop) / 2
                        width: view.cell
                        height: view.cell
                        Accessible.role: Accessible.Cell
                        Accessible.name: inMonth ? view.loc.toString(new Date(view.year, view.month, day), view.headerFmt) : ""
                        Block {
                            id: dayBlock
                            visible: dayCell.inMonth && (!view.flatCells || dayCell.isToday || dayCell.isSel)
                            // A grid of 31 keys: no soft shadow each (the card has one).
                            softScale: 0
                            x: 2
                            y: 2 - Math.round(Theme.shadowDy / 2)
                            width: parent.width - 4
                            height: parent.height - 4
                            radius: view.flatCells ? Math.min(width, height) / 2 : Theme.rSm + 2
                            ringScale: 0
                            animate: view.visible
                            fill: dayCell.isToday ? Theme.accent
                                : (dayCell.isSel ? (view.flatCells ? Qt.alpha(Theme.fg, 0.08) : Theme.selected) : Theme.containerHigh)
                            flatBorder: dayCell.isSel && !dayCell.isToday ? Qt.alpha(Theme.fg, 0.25) : "transparent"
                            pressed: gridBox.pressedIdx === dayCell.index
                        }
                        Label {
                            anchors.centerIn: dayBlock
                            anchors.verticalCenterOffset: dayCell.numberMid - (dayBlock.y + dayBlock.height / 2)
                            visible: parent.inMonth
                            color: parent.isToday ? Theme.fgOnAccent
                                : (parent.isSel && !view.flatCells ? Theme.fgOnSelected : Theme.fg)
                            font.weight: parent.isToday || parent.isSel ? Theme.wBold : Theme.wRegular
                            // Lining figures too (W53.6): a book face's old-style "1" is an x-height stroke, unreadable in a key.
                            font.features: { "tnum": 1, "lnum": 1 }
                            text: parent.day
                        }
                        // The day marks (row 71): one ModLoader per contribution, three at most, side by side under the number, on the
                        // keycap's foot (I203). Each gets the cell's date; a cell outside the month gets none. Made only
                        // where a mod contributes marks at all.
                        Loader {
                            id: marksRow
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: dayCell.faceBot - height
                            active: dayCell.inMonth && view.markOn.length > 0
                            sourceComponent: Row {
                                spacing: 2
                                Repeater {
                                    model: view.markOn.slice(0, 3)
                                    delegate: ModLoader {
                                        required property var modelData
                                        url: modelData.qml
                                        extra: ({ date: dayCell.iso })
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // The selected day's ring, one for the grid: on that day's key (its face, less the hard shadow), a pixel out.
            FocusRing {
                readonly property int idx: view.lead + view.sel.getDate() - 1
                x: (idx % 7) * view.cell + 1
                y: view.cell / 2 + Math.floor(idx / 7) * view.cell + 1 - Math.round(Theme.shadowDy / 2)
                width: view.cell - 2
                height: view.cell - 3 - Theme.shadowDy
                shown: view.valid && cal.activeFocus
                corner: view.flatCells ? (view.cell - 4) / 2 + 1 : Theme.rSm + 3
            }
            // One pointer area for the day rows: the day under the pointer sinks while pressed, a click on a day of the
            // month selects it; outside the month a press goes on to what lies under the grid.
            MouseArea {
                y: view.cell / 2
                width: 7 * view.cell
                height: view.weeks * view.cell
                onPressed: ev => {
                    gridBox.downIdx = gridBox.idxAt(ev.x, ev.y)
                    gridBox.pressedIdx = gridBox.downIdx
                    if (gridBox.downIdx < 0) ev.accepted = false
                }
                onPositionChanged: ev => { gridBox.pressedIdx = pressed && gridBox.idxAt(ev.x, ev.y) === gridBox.downIdx ? gridBox.downIdx : -1 }
                onReleased: gridBox.pressedIdx = -1
                onCanceled: gridBox.pressedIdx = -1
                onClicked: ev => {
                    var i = gridBox.idxAt(ev.x, ev.y)
                    if (i < 0 || i !== gridBox.downIdx) return
                    view.select(new Date(view.year, view.month, i - view.lead + 1))
                    cal.forceActiveFocus()
                }
            }
            }
        }
        // ISO week numbers beside the rows (W19, I46), when clock.week_numbers is on. Not focus stops: the grid's keys do it.
        Repeater {
            model: view.weekNumbers ? view.weeks : 0
            delegate: Text {
                required property int index
                readonly property string week: String(view.isoWeekOfRow(index))
                x: grid.x - view.weekW
                y: grid.y + view.cell / 2 + index * view.cell
                width: view.weekW - Theme.xs
                height: view.cell
                horizontalAlignment: Text.AlignRight
                verticalAlignment: Text.AlignVCenter
                color: Theme.dim
                font.pixelSize: Theme.fsCaption
                font.family: Theme.fam(text, Theme.families)
                text: week
                Accessible.role: Accessible.StaticText
                Accessible.name: I18n.tr("frontend.clock.week_n").replace("{n}", week)
            }
        }
    }

    // W110 (docs/MODS.md "Day marks"): the legend under the grid — what each mark means, in the words its contribution
    // declares (`label`), with its own mark beside the words (the contribution drawn once with `legend: true`). Only the
    // marks that are on (`marksOn`, the contribution's own setting; a contribution that declares none is on) are drawn in
    // the days and named here. The tune key opens the marks' switches in the card: each contribution that names its
    // setting (`setting`, a config key of its own mod) gets a switch; one without says it is always shown.
    property var markOn: []
    property bool marksOpen: false
    property bool marksTunable: false
    readonly property bool marksLog: Quickshell.env("KURASHI_CLOCK_DEBUG") === "1"
    function legendLabels() {
        var out = []
        for (var i = 0; i < legendRep.count; i++) {
            var l = legendRep.itemAt(i)
            if (l && l.shown) out.push(l.label)
        }
        return out
    }
    function recountMarks() {
        var out = [], tunable = false
        for (var i = 0; i < legendRep.count; i++) {
            var l = legendRep.itemAt(i)
            if (l && l.on) out.push(l.modelData)
            if (l && l.setting !== "") tunable = true
        }
        var a = out.map(function (e) { return e.qml }).join("|"), b = markOn.map(function (e) { return e.qml }).join("|")
        if (a !== b) markOn = out
        // Test only (KURASHI_CLOCK_DEBUG=1, mods/calendar/test-calendar.sh): which mods mark the days and what the legend says.
        if (marksLog) console.log("clock-marks on=" + out.map(function (e) { return e.mod }).join(",")
            + " labels=" + legendLabels().join("|"))
        marksTunable = tunable
    }
    function setMarks(key, on) {
        Store.apply([{ set: key, value: on }], function (errors) {
            if (errors) console.warn("ClockView: day marks " + key + ": " + JSON.stringify(errors))
        })
    }
    Item {
        id: legend
        visible: view.valid && marks.entries.length > 0
        width: view.width
        height: Math.max(legendFlow.implicitHeight, tune.visible ? tune.height : 0)
        Flow {
            id: legendFlow
            width: legend.width - (tune.visible ? tune.width + Theme.gap : 0)
            anchors.verticalCenter: parent.verticalCenter
            spacing: Theme.pad
            Repeater {
                id: legendRep
                model: marks.entries
                delegate: Item {
                    id: lg
                    required property var modelData
                    readonly property var it: ld.item
                    readonly property bool on: it ? (it.marksOn === undefined ? true : it.marksOn === true) : false
                    readonly property string label: it && it.label ? String(it.label) : ""
                    readonly property string setting: it && it.setting ? String(it.setting) : ""
                    onOnChanged: Qt.callLater(view.recountMarks)
                    onItChanged: Qt.callLater(view.recountMarks)
                    Component.onCompleted: Qt.callLater(view.recountMarks)
                    Component.onDestruction: Qt.callLater(view.recountMarks)
                    readonly property bool shown: on && label !== ""
                    width: shown ? lgRow.implicitWidth : 0
                    height: shown ? lgRow.implicitHeight : 0
                    opacity: shown ? 1 : 0
                    Accessible.role: Accessible.StaticText
                    Accessible.name: shown ? label : ""
                    Row {
                        id: lgRow
                        spacing: Theme.xs
                        Item {
                            width: Math.max(10, ld.implicitWidth)
                            height: lgLabel.implicitHeight
                            ModLoader {
                                id: ld
                                anchors.centerIn: parent
                                url: lg.modelData.qml
                                extra: ({ legend: true, date: "" })
                            }
                        }
                        Label {
                            id: lgLabel
                            dim: true
                            font.pixelSize: Theme.fsCaption
                            text: lg.label
                        }
                    }
                }
            }
        }
        IconButton {
            id: tune
            visible: view.marksTunable
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            icon: "tune"
            glyph: "⋯"
            lit: view.marksOpen
            a11y: I18n.tr("edge-modules.clock.marks")
            onClicked: view.marksOpen = !view.marksOpen
        }
    }
    // The marks' switches (the tune key): one on/off pill per contribution that names its setting (the events' marks name
    // none: always on, the note says so). A forced setting (K66) is inert and says so.
    Column {
        visible: view.marksOpen && legend.visible
        width: view.width
        spacing: Theme.gap
        Note { text: I18n.tr("edge-modules.clock.marks.help") }
        Flow {
            width: parent.width
            spacing: Theme.xs
            Repeater {
                model: view.marksOpen ? legendRep.count : 0
                delegate: Pill {
                    id: sw
                    required property int index
                    readonly property Item lg: legendRep.itemAt(index)
                    readonly property string key: lg ? lg.setting : ""
                    readonly property var prov: key !== "" && Store.docs["config"] && Store.docs["config"].values ? Store.docs["config"].values[key] : undefined
                    readonly property bool forced: !!(prov && prov.forced_by)
                    visible: lg !== null && lg.label !== "" && key !== ""
                    toggle: true
                    on: lg ? lg.on : false
                    text: (lg ? lg.label : "") + (forced ? " · " + I18n.tr("edge-modules.clock.marks.forced") : "")
                    opacity: forced ? 0.6 : 1
                    onPicked: if (!sw.forced) view.setMarks(sw.key, !sw.on)
                }
            }
        }
    }

    // The agenda of the selected day. The slot's contributions (a calendar mod) fill it; with none, the reason says why.
    Column {
        width: view.width
        spacing: Theme.xs
        Label {
            visible: view.valid
            width: parent.width
            dim: true
            font.pixelSize: Theme.fsLabel
            font.weight: Theme.wMedium
            text: view.valid ? I18n.tr(view.selIso === view.todayIso ? "island.clock.today" : "island.clock.agenda")
                + " · " + view.loc.toString(view.sel, view.agendaFmt) : ""
        }
        SlotHost { id: agendaHost; slot: "clock.expanded.day"; width: parent.width; extra: ({ date: view.selIso }) }
        Label {
            visible: agendaHost.entries.length === 0
            width: parent.width
            wrapMode: Text.WordWrap
            dim: true
            font.pixelSize: Theme.fsCaption
            text: I18n.tr("island.clock.agenda.none")
        }
    }
    SlotHost { slot: "clock.expanded.footer"; width: view.width }
}
