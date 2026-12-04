import QtQuick
import qs.core
import qs.components
import "../Weather.js" as W

// Clock aside (K28 slot `clock.expanded.aside`, at most 140 × 120 px; docs/ux/weather.md, "Clock aside"). W110: compact
// and readable beside the clock card's two-line date — the sky's icon, the temperature large, today's high and low and
// the chance of rain under it, nothing that wraps. The data's age is said only when it matters (stale: dimmed and
// "Stale · 2 h ago"; too old: "Last known at 09:10" alone), the rest is in the accessible name and the card. A click,
// Return, Enter or Space opens the weather card. The host mounts it only while the mod is on, so no gap is left when off.
// W19 (row 72): while no place is saved the host hands `reason`; the aside then says "No place set" and offers
// "Set place", which opens Settings on the place key, instead of an empty box.
Item {
    // Handed in by ModLoader (K26 loader contract; the core singletons are imported too).
    required property var store
    required property var theme
    required property var i18n
    // The daemon's reason while this contribution needs setup (an i18n key); "" otherwise.
    property string reason: ""
    readonly property bool needsSetup: reason !== ""
    id: a

    // The host sizes its loader from the implicit size: an explicit width and height alone collapse it to 0.
    implicitWidth: 140
    implicitHeight: needsSetup ? setup.implicitHeight + 2 * Theme.gap : Math.max(col.implicitHeight + 2 * Theme.gap, 52)
    width: implicitWidth
    height: implicitHeight
    property bool live: visible
    Watch { doc: "mod.weather"; active: a.live }

    readonly property var d: Store.docs["mod.weather"] || ({})
    readonly property bool ok: d.available === true
    readonly property var now: d.now || ({})
    readonly property bool hasNow: ok && d.now !== undefined
    readonly property var today: d.days && d.days.length > 0 ? d.days[0] : null
    readonly property bool stale: ok && d.tier === "stale"
    readonly property bool veryStale: ok && d.tier === "very_stale"
    readonly property string ageText: {
        var g = W.ageParts(d.age_s)
        return g.n > 0 ? W.fill(I18n.tr(g.key), { n: g.n }) : I18n.tr(g.key)
    }
    readonly property string detail: {
        if (!a.today) return ""
        return W.fill(I18n.tr("mod-weather.high_low.short"), { max: W.deg(a.today.max), min: W.deg(a.today.min) })
    }
    readonly property string rainText: a.today && W.rainWorthShowing(a.today.pop)
        ? W.fill(I18n.tr("mod-weather.aside.rain"), { pop: W.num(a.today.pop) }) : ""
    function open() { Store.act("mod.panel.open", { id: "weather", panel: "weather" }) }

    Accessible.role: Accessible.Button
    Accessible.name: needsSetup
        ? I18n.tr("frontend.clock.aside.no_place")
        : hasNow
            ? W.fill(I18n.tr("mod-weather.a11y.widget"), {
                place: d.place ? d.place.name : "",
                temp: W.deg(now.temp),
                condition: I18n.tr("mod-weather.condition." + now.code),
                age: a.ageText
            })
            : veryStale
                ? W.fill(I18n.tr("mod-weather.very_stale"), { time: W.hm(d.updated_local) })
                : I18n.tr(d.reason || "mod-weather.loading")
    activeFocusOnTab: true
    Keys.onReturnPressed: a.open()
    Keys.onEnterPressed: a.open()
    Keys.onSpacePressed: a.open()

    Rectangle {
        anchors.fill: parent
        radius: Theme.rSm
        color: hover.hovered ? Qt.alpha(Theme.fg, 0.08) : Qt.alpha(Theme.fg, 0.04)
    }
    HoverHandler { id: hover }

    // The whole aside opens the card. It sits under the content, so the setup button takes its own clicks.
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: a.open()
    }

    Row {
        id: col
        anchors.centerIn: parent
        spacing: Theme.gap
        visible: !a.needsSetup
        opacity: a.stale ? Theme.staleOpacity : 1
        Icon {
            anchors.verticalCenter: parent.verticalCenter
            visible: a.hasNow
            name: a.hasNow ? W.icon(a.now.code, a.now.is_day) : ""
            glyph: a.hasNow ? W.glyph(a.now.code, a.now.is_day) : ""
            size: Theme.fsDisplay + 6
            filled: true
            color: Theme.secondary
        }
        Column {
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, 140 - 2 * Theme.gap - (a.hasNow ? Theme.fsDisplay + 6 + Theme.gap : 0))
            Label {
                visible: a.hasNow
                font.pixelSize: Theme.fsTitle + 2
                font.weight: Theme.wMedium
                font.features: { "tnum": 1 }
                text: a.hasNow ? W.deg(a.now.temp) : ""
            }
            Label {
                visible: a.hasNow && a.detail !== ""
                dim: true
                font.pixelSize: Theme.fsCaption
                font.features: { "tnum": 1 }
                text: a.detail
            }
            // The chance of rain today where it is worth a word, in the rain colour; else a state in place of the values,
            // or the age once it matters. One line, elided, never wrapped.
            Label {
                readonly property string state: a.veryStale ? W.fill(I18n.tr("mod-weather.very_stale"), { time: W.hm(d.updated_local) })
                    : !a.hasNow ? I18n.tr(d.reason || "mod-weather.loading")
                    : a.stale ? I18n.tr("mod-weather.tier.stale") + " · " + a.ageText
                    : ""
                visible: text !== ""
                width: Math.min(implicitWidth, 140 - 2 * Theme.gap - (a.hasNow ? Theme.fsDisplay + 6 + Theme.gap : 0))
                elide: Text.ElideRight
                color: state === "" ? Theme.dataColor(1) : Theme.dim
                font.pixelSize: Theme.fsCaption
                text: state !== "" ? state : a.rainText
            }
        }
    }

    // Needs setup (row 72): the words and the one step that fixes them. The button opens Settings on the place key.
    Column {
        id: setup
        anchors.centerIn: parent
        width: parent.width - Theme.gap * 2
        spacing: Theme.xs
        visible: a.needsSetup
        Label {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
            font.pixelSize: Theme.fsCaption
            text: I18n.tr("frontend.clock.aside.no_place")
        }
        Item {
            width: setup.width
            height: place.height
            Button {
                id: place
                anchors.horizontalCenter: parent.horizontalCenter
                primary: true
                label: I18n.tr("mod-weather.set_place")
                onClicked: Store.act("settings.open", { key: "mods.weather.place" })
            }
        }
    }

    FocusRing { anchors.fill: parent; shown: a.activeFocus; corner: Theme.rSm }
}
