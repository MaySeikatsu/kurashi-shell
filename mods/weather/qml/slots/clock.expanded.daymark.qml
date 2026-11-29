import QtQuick
import qs.core
import qs.components
import "../Weather.js" as W

// Day mark (K28 slot `clock.expanded.daymark`, row 71; docs/ux/weather.md "Clock view integration"): the forecast's icon
// under the number of each day the month grid shows that `mod.weather.days` covers, and nothing for any other date. The
// host gives `date` (yyyy-mm-dd, the cell's local date) on each load and whenever it changes. A day with no mark takes no
// room, so the marks of a day sit where they would sit alone. A stale forecast is dimmed (Shōjiki).
// W110 (docs/MODS.md "Day marks"): off by default — `mods.weather.daymarks` (`marksOn`, named as `setting` so the clock
// card's switch can turn it on); the legend calls it "Forecast", beside a sample icon (`legend`). The icon is the card's
// (Weather.js `icon`), one visual language with the bar, the card and the desk.
Item {
    id: mark
    // Handed in by ModLoader (K26 loader contract; the core singletons are imported too).
    required property var store
    required property var theme
    required property var i18n
    property string date: ""
    property bool legend: false

    readonly property string setting: "mods.weather.daymarks"
    readonly property var cfg: (Store.docs["config"] || {}).values || ({})
    readonly property bool marksOn: (cfg[setting] || {}).value === true
    readonly property string label: I18n.tr("mod-weather.daymark.legend")

    property bool live: visible && marksOn && !legend
    Watch { doc: "mod.weather"; active: mark.live }

    readonly property var d: Store.docs["mod.weather"] || ({})
    readonly property bool ok: d.available === true
    readonly property bool stale: ok && (d.tier === "stale" || d.tier === "very_stale")
    // The forecast of this date, or null when the forecast does not cover it.
    readonly property var day: {
        if (legend) return { code: "partly_cloudy" }
        if (!marksOn || !ok || !d.days || date === "") return null
        for (var i = 0; i < d.days.length; i++) {
            if (d.days[i].date === date) return d.days[i]
        }
        return null
    }

    implicitWidth: day !== null ? 12 : 0
    implicitHeight: 12
    Accessible.role: Accessible.StaticText
    Accessible.name: !legend && day !== null ? I18n.tr("mod-weather.condition." + day.code) : ""

    Icon {
        anchors.centerIn: parent
        visible: mark.day !== null
        name: mark.day !== null ? W.icon(mark.day.code, true) : ""
        glyph: mark.day !== null ? W.glyph(mark.day.code, true) : ""
        size: 12
        filled: true
        color: Theme.secondary
        opacity: mark.stale ? Theme.staleOpacity : 1
    }
}
