import QtQuick
import qs.core
import qs.components
import "Health.js" as H

// The health panel (W100, docs/ux/health.md "panel:health"): a Stage card and a sidebar section (the same file; the width
// comes from the parent). On top, where the figures come from and how fresh they are (demo marked in words, loading,
// an error with its reason, the history kept and the backfill), with Sync now and Hide figures; Garmin's card when the
// source needs a key or the user asks for it (Connect.qml). Then the tabs, Today ·
// Sleep · Training · Trends · Week: Tab reaches the row, Left and Right move along it, Return or Space opens one. The
// panel opens on the tab `health.show` asked for (`mod.health.live.view.tab`). Only the open tab is made (Ma), and while
// the figures are hidden (sharing the screen, or asked) no tab shows its charts either: the card says so, with Show.
// Every operation is an action; a refusal is an i18n key, shown where it was asked.
Item {
    // Handed in by ModLoader (K26 loader contract; the core singletons are imported too).
    required property var store
    required property var theme
    required property var i18n
    id: p

    Watch { doc: "mod.health"; active: p.visible }
    Watch { doc: "mod.health.live"; active: p.visible }
    Clock { id: clock; wanted: p.visible }

    property real fillHeight: 0
    property int cardWidth: 560
    implicitWidth: cardWidth - 2 * (Theme.pad + 4)
    width: parent ? parent.width : implicitWidth
    implicitHeight: body.implicitHeight

    readonly property var d: Store.docs["mod.health"] || ({})
    readonly property var lv: Store.docs["mod.health.live"] || ({})
    readonly property bool ok: d.available === true
    readonly property var privacy: lv.privacy || ({})
    readonly property bool hidden: privacy.hidden === true
    readonly property var src: d.source || ({})
    readonly property bool hasToday: !!(d.today && d.today.date)
    readonly property real now: clock.now
    readonly property var tabs: ["today", "sleep", "training", "trends", "week"]
    readonly property string askedTab: (lv.view && lv.view.tab) || ""
    readonly property string askedActivity: (lv.view && lv.view.activity) || ""
    property string tab: askedTab !== "" ? askedTab : "today"
    onAskedTabChanged: if (askedTab !== "") tab = askedTab
    property string errorKey: ""
    // The Garmin card (Connect.qml): asked for by hand, or needed (no key, a refused key).
    property bool garminOpen: false
    readonly property bool needsKey: p.ok && src.id === "garmin" && ((src.garmin || {}).key === "missing"
        || ["mod-health.garmin.no_key", "mod-health.garmin.key_rejected", "mod-health.garmin.keyring",
            "mod-health.garmin.no_secret_tool"].indexOf(src.reason) >= 0)

    function tr(k) { return I18n.tr(k) }
    function act(name, args, then) {
        Store.act(name, args || {}, function (done, err) {
            p.errorKey = err ? (err.msg || "mod-health.error.args") : ""
            if (then) then(done, err)
        })
    }
    // A figure: heart rate from the live document while it beats; the rest from mod.health.
    function figure(id) {
        var l = p.lv.live || {}
        if (id === "hr" && l.state === "on") return { v: l.hr, live: true, zone: l.zone, at_ms: l.at_ms, stale: false }
        return (p.d.metrics || {})[id] || null
    }
    function select(i) {
        p.tab = p.tabs[(i + p.tabs.length) % p.tabs.length]
        var it = tabRep.itemAt((i + p.tabs.length) % p.tabs.length)
        if (it) it.forceActiveFocus()
    }

    // The body keeps clear of the card's scroll bar at its end edge (the Stage card scrolls a tall tab, I504).
    Column {
        id: body
        width: p.width - Theme.pad - Theme.xs
        spacing: Theme.pad

        // ---- Where the figures come from, and how fresh.
        Item {
            width: parent.width
            height: Math.max(srcCol.implicitHeight, tools.implicitHeight)
            Column {
                id: srcCol
                width: parent.width - tools.width - Theme.gap
                spacing: 2
                Row {
                    width: parent.width
                    spacing: Theme.gap
                    Rectangle {
                        id: demoChip
                        visible: p.d.demo === true
                        anchors.verticalCenter: parent.verticalCenter
                        width: demoText.implicitWidth + 2 * Theme.gap
                        height: demoText.implicitHeight + 4
                        radius: height / 2
                        color: "transparent"
                        border.width: 1
                        border.color: Theme.dim
                        Small {
                            id: demoText
                            anchors.centerIn: parent
                            text: p.tr("mod-health.ui.demo")
                        }
                    }
                    // A long refusal wraps beside the tools instead of running under them.
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - (demoChip.visible ? demoChip.width + Theme.gap : 0)
                        wrapMode: Text.Wrap
                        text: !p.ok ? p.tr("mod-health.ui.state.off")
                            : p.src.state === "error" ? H.fill(p.tr("mod-health.ui.state.error"), { reason: p.tr(p.src.reason || "mod-health.ui.state.unknown") })
                            : p.src.state === "loading" ? p.tr("mod-health.ui.state.loading")
                            : H.fill(p.tr("mod-health.ui.synced"), { age: H.ago(p.src.synced_ms, p.now, p.tr) })
                        color: p.src.state === "error" ? Theme.error : Theme.fg
                        font.pixelSize: Theme.fsLabel
                        font.family: Theme.fam(text, Theme.families)
                    }
                }
                Text {
                    width: parent.width
                    elide: Text.ElideRight
                    visible: text !== ""
                    text: {
                        var h = p.d.history || {}
                        var parts = []
                        if (p.hasToday && p.src.until_ms) parts.push(H.fill(p.tr("mod-health.ui.until"), { time: H.hhmm(p.src.until_ms) }))
                        if (h.days > 0) parts.push(H.fill(p.tr("mod-health.ui.history"), { n: h.days, from: H.dateOf(h.from, p.tr) }))
                        if (h.backfill_left > 0) parts.push(H.fill(p.tr("mod-health.ui.backfill"), { n: h.backfill_left }))
                        return parts.join(" · ")
                    }
                    color: Theme.dim
                    font.pixelSize: Theme.fsCaption
                    font.family: Theme.fam(text, Theme.families)
                }
                // The demo's way to the real thing (I618).
                Text {
                    visible: p.ok && p.d.demo === true && !p.garminOpen
                    text: p.tr("mod-health.ui.garmin.use")
                    color: useArea.containsMouse || activeFocus ? Theme.fg : Theme.dim
                    font.pixelSize: Theme.fsCaption
                    font.underline: true
                    font.family: Theme.fam(text, Theme.families)
                    activeFocusOnTab: true
                    Accessible.role: Accessible.Link
                    Accessible.name: text
                    Keys.onReturnPressed: p.garminOpen = true
                    Keys.onSpacePressed: p.garminOpen = true
                    MouseArea {
                        id: useArea
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: p.garminOpen = true
                    }
                }
                // Shōjiki: "hide while sharing" is on, but this compositor cannot say when the screen is shared.
                Small {
                    width: parent.width
                    wrapMode: Text.Wrap
                    visible: p.privacy.auto === true && p.privacy.sharing_known === false && !p.hidden
                    text: p.tr("mod-health.ui.sharing_unknown")
                }
            }
            Row {
                id: tools
                anchors.right: parent.right
                spacing: Theme.xs
                IconButton {
                    visible: p.ok && p.src.id === "garmin"
                    icon: "key"
                    glyph: "⚿"
                    lit: p.garminOpen || p.needsKey
                    a11y: p.tr("mod-health.ui.garmin.title")
                    onClicked: p.garminOpen = !p.garminOpen
                }
                IconButton {
                    icon: "sync"
                    glyph: "↻"
                    a11y: p.tr("mod-health.action.refresh")
                    enabled: p.ok
                    onClicked: p.act("health.refresh")
                }
                IconButton {
                    icon: p.hidden ? "visibility" : "visibility_off"
                    glyph: p.hidden ? "◉" : "◎"
                    lit: p.hidden
                    a11y: p.hidden ? p.tr("mod-health.ui.show_figures") : p.tr("mod-health.action.privacy")
                    onClicked: p.act("health.privacy", { on: !p.hidden })
                }
            }
        }

        // ---- Connecting Garmin.
        Loader {
            width: parent.width
            active: p.garminOpen || p.needsKey
            visible: active
            sourceComponent: Connect { pane: p }
        }

        // ---- The tabs.
        Item {
            width: parent.width
            height: tabRow.height + 1
            Rectangle {
                anchors.bottom: parent.bottom
                width: parent.width
                height: 1
                color: Qt.alpha(Theme.outline, 0.6)
            }
            Row {
                id: tabRow
                spacing: Theme.pad + Theme.xs
                Repeater {
                    id: tabRep
                    model: p.tabs
                    Item {
                        id: tabItem
                        required property var modelData
                        required property int index
                        readonly property bool on: p.tab === modelData
                        width: tabText.implicitWidth
                        height: tabText.implicitHeight + Theme.gap + 3
                        activeFocusOnTab: true
                        Accessible.role: Accessible.PageTab
                        Accessible.name: tabText.text
                        Accessible.selected: on
                        Keys.onLeftPressed: p.select(index - 1)
                        Keys.onRightPressed: p.select(index + 1)
                        Keys.onReturnPressed: p.tab = modelData
                        Keys.onEnterPressed: p.tab = modelData
                        Keys.onSpacePressed: p.tab = modelData
                        Text {
                            id: tabText
                            y: Theme.xs
                            text: p.tr("mod-health.ui.tab." + tabItem.modelData)
                            color: tabItem.on ? Theme.fg : Theme.dim
                            font.pixelSize: Theme.fsLabel
                            font.weight: tabItem.on ? Theme.wMedium : Theme.wRegular
                            font.family: Theme.fam(text, Theme.families)
                        }
                        // The open tab: a short bar in the ink on the row's rule.
                        Rectangle {
                            visible: tabItem.on
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: -1
                            width: parent.width
                            height: 2
                            radius: 1
                            color: Theme.fg
                        }
                        FocusRing { anchors.fill: parent; anchors.margins: -Theme.xs; shown: tabItem.activeFocus; corner: Theme.rSm }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: p.tab = tabItem.modelData
                        }
                    }
                }
            }
        }

        // ---- What a tab cannot show: hidden figures, no source, nothing yet.
        Column {
            id: blank
            visible: !p.ok || p.hidden || (!p.hasToday && p.tab === "today")
            width: parent.width
            spacing: Theme.gap
            Text {
                width: parent.width
                wrapMode: Text.Wrap
                text: !p.ok ? p.tr("mod-health.ui.state.off")
                    : p.hidden ? p.tr(p.privacy.reason === "sharing" ? "mod-health.ui.hidden.sharing" : "mod-health.ui.hidden")
                    : p.src.state === "loading" ? p.tr("mod-health.ui.state.loading")
                    : p.needsKey ? p.tr("mod-health.ui.garmin.first")
                    : p.src.state === "error" ? H.fill(p.tr("mod-health.ui.state.error"), { reason: p.tr(p.src.reason || "mod-health.ui.state.unknown") })
                    : p.tr("mod-health.ui.no_today")
                color: Theme.dim
                font.pixelSize: Theme.fs
                font.family: Theme.fam(text, Theme.families)
            }
            Button {
                visible: p.hidden
                label: p.tr("mod-health.ui.show_figures")
                onClicked: p.act("health.privacy", { on: false })
            }
            Button {
                visible: p.ok && !p.hidden && p.src.state === "error" && !p.needsKey
                label: p.tr("mod-health.ui.retry")
                onClicked: p.act("health.refresh")
            }
        }

        Loader {
            id: page
            width: parent.width
            active: p.ok && !blank.visible
            sourceComponent: p.tab === "sleep" ? sleepTab : p.tab === "training" ? trainingTab
                : p.tab === "trends" ? trendsTab : p.tab === "week" ? weekTab : todayTab
        }

        Text {
            visible: p.errorKey !== ""
            width: parent.width
            wrapMode: Text.Wrap
            text: p.tr(p.errorKey)
            color: Theme.error
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
        }
    }

    Component { id: todayTab; TodayTab { pane: p } }
    Component { id: sleepTab; SleepTab { pane: p } }
    Component { id: trainingTab; TrainingTab { pane: p } }
    Component { id: trendsTab; TrendsTab { pane: p } }
    Component { id: weekTab; WeekTab { pane: p } }
}
