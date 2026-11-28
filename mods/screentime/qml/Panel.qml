import QtQuick
import qs.core
import qs.kit
import "ScreenTime.js" as S

// The screen time panel (W104, docs/ux/screen-time.md "panel:screentime"): a Stage card and a sidebar section (the width
// comes from the parent). On top, today's total large with the change against the daily average, what the counter does
// now ("Counting · Firefox", "Paused", "Idle — not counted"), Pause and Hide names. Then Day · Week as pills (Tab
// reaches them, Left and Right move, Return or Space opens). Day: ‹ the date › ([ and ] too), the 24 hours, the
// figures (pickups, unlocks, first and last use, longest stretch, kept awake, no window), the apps with their bars; an
// app opens a row of limits (Off, 30 min, 1 h, 2 h). Week: ‹ the week ›, the seven days stacked by the week's top four
// apps with the average as a dashed line (a day opens in Day), the total, the average and the change, the week's apps.
// Under it all, the uptime, what the record keeps, Export. What the counter cannot tell is said (idle watch off, apps
// unknown, the record not written). Every operation is an action; the panel fetches a past day or week by action and
// keeps nothing else.
Item {
    required property var store
    required property var theme
    required property var i18n
    id: p

    Watch { doc: "mod.screentime"; active: p.visible }

    property real fillHeight: 0
    property int cardWidth: 560
    implicitWidth: cardWidth - 2 * (Theme.pad + 4)
    width: parent ? parent.width : implicitWidth
    implicitHeight: body.implicitHeight
    // K171: what takes the keyboard when the panel opens.
    readonly property Item focusTarget: tabRep.count > 0 ? tabRep.itemAt(0) : null

    readonly property var d: Store.docs["mod.screentime"] || ({})
    readonly property bool ok: d.available === true
    readonly property var today: d.today || ({})
    readonly property string todayDate: today.date || ""
    readonly property var view: d.view || ({})
    readonly property var tabs: ["day", "week"]
    property string tab: "day"
    property string date: ""
    property int offset: 0
    property var dayData: null
    property var weekData: null
    property int seenSeq: -1
    property real now: Date.now()
    property string errorKey: ""
    property bool confirmForget: false
    Timer { interval: 60000; repeat: true; running: p.visible; onTriggered: p.now = Date.now() }
    onVisibleChanged: if (visible) { now = Date.now(); p.refetch() }
    function tr(k) { return I18n.tr(k) }
    function act(name, args, then) {
        Store.act(name, args || {}, function (m, err) {
            p.errorKey = err ? (err.msg || "") : ""
            if (then && !err) then(m && m.data ? m.data : {})
        })
    }

    readonly property bool isToday: p.date === "" || p.date === p.todayDate
    readonly property var day: p.isToday ? p.today : (p.dayData || ({}))
    readonly property var week: p.offset === 0 ? (d.week || ({})) : (p.weekData || ({}))
    readonly property var leaders: (p.week.top && p.week.top.length) ? p.week.top : ((d.week || {}).top || [])
    readonly property bool hidden: d.hidden !== undefined

    function refetch() {
        if (!p.isToday) p.act("screentime.day", { date: p.date }, function (r) { p.dayData = r.day || null })
        if (p.offset !== 0) p.act("screentime.week", { offset: p.offset }, function (r) { p.weekData = r.week || null })
    }
    function stepDay(n) {
        var from = p.isToday ? p.todayDate : p.date
        if (from === "") return
        var next = S.shift(from, n)
        if (next > p.todayDate) return
        var first = (d.history || {}).first || p.todayDate
        if (next < first && n < 0) return
        p.date = next === p.todayDate ? "" : next
        p.dayData = null
        p.refetch()
    }
    function stepWeek(n) {
        var next = Math.min(0, p.offset + n)
        if (next === p.offset) return
        p.offset = next
        p.weekData = null
        p.refetch()
    }
    function openDay(date) {
        p.tab = "day"
        p.date = date === p.todayDate ? "" : date
        p.dayData = null
        p.refetch()
    }
    // An action asked for a tab (and a day): follow it once per ask.
    function follow() {
        if (view.seq === undefined || view.seq === p.seenSeq) return
        p.seenSeq = view.seq
        p.tab = view.tab || "day"
        p.date = view.date || ""
        p.offset = 0
        p.refetch()
    }
    onViewChanged: follow()
    Component.onCompleted: follow()
    Keys.onPressed: function (e) {
        if (e.text === "[" || e.text === "]") {
            var n = e.text === "[" ? -1 : 1
            if (p.tab === "day") p.stepDay(n)
            else p.stepWeek(n)
            e.accepted = true
        }
    }
    function select(i) {
        var n = (i + p.tabs.length) % p.tabs.length
        p.tab = p.tabs[n]
        var it = tabRep.itemAt(n)
        if (it) it.forceActiveFocus()
    }

    // A pill of the tab row: lit while chosen.
    component Tab: Item {
        id: t
        property string key: ""
        property bool chosen: false
        signal chose()
        implicitWidth: word.implicitWidth + Theme.pad * 2
        implicitHeight: Math.round(Theme.controlH * 0.85)
        activeFocusOnTab: true
        Accessible.role: Accessible.PageTab
        Accessible.name: word.text
        Accessible.selected: t.chosen
        Keys.onReturnPressed: t.chose()
        Keys.onSpacePressed: t.chose()
        Rectangle {
            anchors.fill: parent
            radius: height / 2
            color: t.chosen ? Qt.alpha(Theme.accent, 0.2) : (hover.hovered ? Qt.alpha(Theme.fg, 0.06) : "transparent")
            border.width: 1
            border.color: t.chosen ? Theme.accent : Qt.alpha(Theme.outline, 0.8)
        }
        Text {
            id: word
            anchors.centerIn: parent
            text: I18n.tr("mod-screentime.ui.tab." + t.key)
            color: t.chosen ? Theme.fg : Theme.dim
            font.pixelSize: Theme.fsLabel
            font.weight: t.chosen ? Theme.wMedium : Theme.wRegular
            font.family: Theme.fam(text, Theme.families)
        }
        HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: t.chose() }
        FocusRing { anchors.fill: parent; anchors.margins: -2; shown: t.activeFocus; corner: height / 2 }
    }
    // A figure: its value over its words.
    component Figure: Column {
        property string value: ""
        property string words: ""
        spacing: 1
        Accessible.role: Accessible.StaticText
        Accessible.name: words + ": " + value
        Text {
            text: parent.value
            color: Theme.fg
            font.pixelSize: Theme.fs
            font.weight: Theme.wMedium
            font.features: ({ "tnum": 1 })
        }
        Text {
            text: parent.words
            color: Theme.dim
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
        }
    }
    // ‹ a title › for stepping through the days or weeks.
    component Stepper: Row {
        id: st
        property string title: ""
        property bool canBack: true
        property bool canOn: true
        signal back()
        signal later()
        spacing: Theme.gap
        IconButton { icon: "chevron_left"; glyph: "‹"; enabled: st.canBack; a11y: I18n.tr("mod-screentime.ui.earlier"); onClicked: st.back() }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: st.title
            color: Theme.fg
            font.pixelSize: Theme.fsLabel
            font.weight: Theme.wMedium
            font.family: Theme.fam(text, Theme.families)
        }
        IconButton { icon: "chevron_right"; glyph: "›"; enabled: st.canOn; a11y: I18n.tr("mod-screentime.ui.later"); onClicked: st.later() }
    }

    Column {
        id: body
        width: p.width - Theme.pad - Theme.xs
        spacing: Theme.pad

        Text {
            visible: !p.ok
            text: p.tr("mod-screentime.ui.off")
            color: Theme.dim
            font.pixelSize: Theme.fs
        }

        // ---- Today, and what the counter does now.
        Row {
            visible: p.ok
            width: parent.width
            spacing: Theme.gap
            Column {
                width: parent.width - pauseBtn.width - hideBtn.width - 2 * Theme.gap
                spacing: 2
                Row {
                    spacing: Theme.pad
                    Text {
                        text: S.short(p.today.total_ms || 0, p.tr)
                        color: Theme.fg
                        font.pixelSize: Theme.fsDisplay
                        font.weight: Theme.wMedium
                        font.features: ({ "tnum": 1 })
                        Accessible.role: Accessible.StaticText
                        Accessible.name: S.fill(p.tr("mod-screentime.ui.glance.total"), { t: S.spoken(p.today.total_ms || 0, p.tr) })
                    }
                    Text {
                        anchors.baseline: parent.children[0].baseline
                        visible: (p.d.avg7_ms || 0) > 0
                        text: S.fill(p.tr("mod-screentime.ui.avg7"), { t: S.short(p.d.avg7_ms || 0, p.tr) })
                        color: Theme.dim
                        font.pixelSize: Theme.fsCaption
                        font.family: Theme.fam(text, Theme.families)
                    }
                }
                Text {
                    width: parent.width
                    elide: Text.ElideRight
                    color: p.d.state === "counting" ? Theme.fg : Theme.dim
                    font.pixelSize: Theme.fsLabel
                    font.family: Theme.fam(text, Theme.families)
                    text: {
                        var s = p.tr("mod-screentime.ui.state." + (p.d.state || "counting"))
                        if (p.d.state === "counting" && p.d.app) s += " · " + nowName.name
                        else if (p.d.private_now) s += " · " + p.tr("mod-screentime.ui.private")
                        if (p.d.awake) s += " · " + p.tr("mod-screentime.ui.awake_now")
                        return s
                    }
                    AppName { id: nowName; app: p.d.app || "" }
                }
            }
            IconButton {
                id: pauseBtn
                icon: p.d.state === "paused" ? "play_circle" : "pause_circle"
                glyph: p.d.state === "paused" ? "▶" : "⏸"
                lit: p.d.state === "paused"
                a11y: p.tr(p.d.state === "paused" ? "mod-screentime.ui.resume" : "mod-screentime.action.pause")
                onClicked: p.act("screentime.pause", {})
            }
            IconButton {
                id: hideBtn
                icon: p.d.hidden === "manual" ? "visibility" : "visibility_off"
                glyph: "◌"
                lit: p.d.hidden === "manual"
                a11y: p.tr(p.d.hidden === "manual" ? "mod-screentime.ui.show_names" : "mod-screentime.action.privacy")
                onClicked: p.act("screentime.privacy", {})
            }
        }

        // ---- What the counter cannot tell, and why the names are gone.
        Repeater {
            model: p.ok ? (p.d.notes || []).concat((p.d.history || {}).error ? ["history"] : []).concat(p.hidden ? ["hidden." + p.d.hidden] : []) : []
            Text {
                required property var modelData
                width: body.width
                wrapMode: Text.Wrap
                text: p.tr("mod-screentime.ui.note." + modelData)
                color: modelData === "history" ? Theme.error : Theme.dim
                font.pixelSize: Theme.fsCaption
                font.family: Theme.fam(text, Theme.families)
            }
        }

        // ---- The tabs.
        Row {
            visible: p.ok
            spacing: Theme.xs + 2
            Repeater {
                id: tabRep
                model: p.tabs
                Tab {
                    required property var modelData
                    required property int index
                    key: modelData
                    chosen: p.tab === modelData
                    Keys.onLeftPressed: p.select(index - 1)
                    Keys.onRightPressed: p.select(index + 1)
                    onChose: p.tab = modelData
                }
            }
        }

        // ---- Day.
        Column {
            visible: p.ok && p.tab === "day"
            width: parent.width
            spacing: Theme.pad
            Stepper {
                title: p.isToday ? p.tr("mod-screentime.ui.today") : (p.date !== "" ? S.dayName(p.date, p.tr) : "")
                canBack: (p.isToday ? p.todayDate : p.date) > ((p.d.history || {}).first || p.todayDate)
                canOn: !p.isToday
                onBack: p.stepDay(-1)
                onLater: p.stepDay(1)
            }
            Text {
                visible: !p.isToday
                text: S.fill(p.tr("mod-screentime.ui.day_total"), { t: S.short(p.day.total_ms || 0, p.tr) })
                color: Theme.fg
                font.pixelSize: Theme.fs
                font.weight: Theme.wMedium
            }
            Bars {
                width: parent.width
                height: 96
                bars: S.hourBars(p.day, p.tr)
                interactive: false
                activeFocusOnTab: true
            }
            Flow {
                width: parent.width
                spacing: Theme.pad + Theme.xs
                Figure { value: String(p.day.pickups || 0); words: p.tr("mod-screentime.ui.fig.pickups") }
                Figure { value: String(p.day.unlocks || 0); words: p.tr("mod-screentime.ui.fig.unlocks") }
                Figure { visible: !!p.day.first_ms; value: S.clock(p.day.first_ms); words: p.tr("mod-screentime.ui.fig.first") }
                Figure { visible: !!p.day.last_ms; value: S.clock(p.day.last_ms); words: p.tr("mod-screentime.ui.fig.last") }
                Figure { visible: (p.day.longest_ms || 0) > 0; value: S.short(p.day.longest_ms, p.tr); words: p.tr("mod-screentime.ui.fig.longest") }
                Figure { visible: (p.day.awake_ms || 0) > 0; value: S.short(p.day.awake_ms, p.tr); words: p.tr("mod-screentime.ui.fig.awake") }
                Figure { visible: (p.day.bare_ms || 0) > 0; value: S.short(p.day.bare_ms, p.tr); words: p.tr("mod-screentime.ui.fig.bare") }
                Figure { visible: (p.day.private_ms || 0) > 0; value: S.short(p.day.private_ms, p.tr); words: p.tr("mod-screentime.ui.private") }
            }
            AppList { width: parent.width; apps: p.day.apps || []; others: p.day.others_ms || 0; limits: true }
        }

        // ---- Week.
        Column {
            visible: p.ok && p.tab === "week"
            width: parent.width
            spacing: Theme.pad
            Stepper {
                title: p.week.from ? S.fill(p.tr("mod-screentime.ui.week_of"), { from: S.dayName(p.week.from, p.tr), to: S.dayName(p.week.to, p.tr) }) : ""
                canBack: (p.week.from || "") > ((p.d.history || {}).first || "9999")
                canOn: p.offset < 0
                onBack: p.stepWeek(-1)
                onLater: p.stepWeek(1)
            }
            Flow {
                width: parent.width
                spacing: Theme.pad + Theme.xs
                Figure { value: S.short(p.week.total_ms || 0, p.tr); words: p.tr("mod-screentime.ui.fig.total") }
                Figure { value: S.short(p.week.avg_ms || 0, p.tr); words: p.tr("mod-screentime.ui.fig.avg") }
                Figure {
                    readonly property var c: S.change(p.week.change_pct)
                    visible: c !== null
                    value: c ? (c.n === 0 ? "=" : (p.week.change_pct < 0 ? "−" : "+") + c.n + "%") : ""
                    words: c ? S.fill(p.tr(c.key), { n: c.n }) : ""
                }
            }
            Bars {
                id: weekBars
                width: parent.width
                height: 120
                bars: S.weekBars(p.week, p.tr)
                avg: p.week.avg_ms || 0
                interactive: true
                onOpened: function (i) { var b = weekBars.bars[i]; if (b && !b.future) p.openDay(b.date) }
            }
            // The legend: the week's top apps in their colours.
            Flow {
                visible: p.leaders.length > 0
                width: parent.width
                spacing: Theme.pad
                Repeater {
                    model: p.leaders
                    Row {
                        required property var modelData
                        required property int index
                        spacing: Theme.xs
                        Rectangle { width: 8; height: 8; radius: 2; anchors.verticalCenter: parent.verticalCenter; color: Theme.dataColor(index + 1) }
                        Text {
                            text: legendName.name
                            color: Theme.dim
                            font.pixelSize: Theme.fsCaption
                            font.family: Theme.fam(text, Theme.families)
                            AppName { id: legendName; app: modelData }
                        }
                    }
                }
            }
            AppList { width: parent.width; apps: p.week.apps || []; others: p.week.others_ms || 0; limits: false }
        }

        // ---- The uptime, the record, Export.
        Text {
            visible: p.ok
            width: parent.width
            wrapMode: Text.Wrap
            color: Theme.dim
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
            text: {
                var up = p.d.uptime || {}
                var parts = []
                if (up.boot_ms) parts.push(S.fill(p.tr("mod-screentime.ui.up"), { t: S.since(up.boot_ms, p.now, p.tr) }))
                if (up.session_ms) parts.push(S.fill(p.tr("mod-screentime.ui.session"), { t: S.since(up.session_ms, p.now, p.tr) }))
                var h = p.d.history || {}
                parts.push(h.keep_days > 0 ? S.fill(p.tr("mod-screentime.ui.kept"), { n: h.keep_days }) : p.tr("mod-screentime.ui.kept_all"))
                return parts.join(" · ")
            }
        }
        Row {
            visible: p.ok
            spacing: Theme.gap
            Button {
                label: p.tr("mod-screentime.ui.export")
                icon: "download"
                onClicked: p.act("screentime.export", { format: "csv" }, function (r) { p.errorKey = r.path ? "" : p.errorKey; exported.text = r.path ? S.fill(p.tr("mod-screentime.ui.exported"), { path: r.path }) : "" })
            }
            Button {
                label: p.tr(p.confirmForget ? "mod-screentime.ui.forget_sure" : "mod-screentime.ui.forget")
                icon: "delete"
                onClicked: {
                    if (!p.confirmForget) { p.confirmForget = true; return }
                    p.confirmForget = false
                    p.act("screentime.forget", {})
                }
            }
            Button {
                visible: p.confirmForget
                label: p.tr("mod-screentime.ui.keep")
                onClicked: p.confirmForget = false
            }
            IconButton {
                icon: "settings"
                glyph: "⚙"
                a11y: p.tr("mod-screentime.ui.settings")
                onClicked: Store.act("settings.open", { key: "mods.screentime.daily_limit" }, function () {})
            }
        }
        Text {
            id: exported
            visible: text !== ""
            width: parent.width
            wrapMode: Text.WrapAnywhere
            color: Theme.dim
            font.pixelSize: Theme.fsCaption
        }
        Label {
            visible: p.errorKey !== ""
            width: parent.width
            wrapMode: Text.Wrap
            color: Theme.error
            font.pixelSize: Theme.fsCaption
            text: p.tr(p.errorKey)
        }
    }
}
