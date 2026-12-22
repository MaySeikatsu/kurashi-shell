import QtQuick
import qs.core
import qs.kit
import "Weather.js" as W

// Bar widget of the weather mod (docs/ux/weather.md, Design): the glyph and temperature in the
// template the user set. Stale data is dimmed, and the peek (Peek.qml, K35) names its age and tier, so
// the state is never colour alone. No place, loading, offline and very stale are named in words, never shown as
// 0 degrees (Shōjiki). With no place, a click opens the place setting (K32); otherwise a click opens
// the panel, middle click asks for a refresh (the daemon allows one a minute) and scroll moves to the
// next saved place. Visible = subscribed (Ma): hidden, it holds nothing.
ModWidget {
    id: w
    glance: row
    takesMiddle: true
    takesWheel: true
    onActivated: w.primary()
    onMiddleClicked: w.refresh()
    onNotched: Store.act("weather.place.next", {})

    property bool live: visible
    Watch { doc: "mod.weather"; active: w.live }

    readonly property var d: Store.docs["mod.weather"] || ({})
    readonly property bool loaded: Store.docs["mod.weather"] !== undefined
    readonly property bool hasPlace: d.reason !== "mod-weather.no_location"
    readonly property bool ok: d.available === true
    readonly property var now: d.now || ({})
    readonly property bool hasNow: ok && d.now !== undefined
    readonly property string tier: d.tier || ""
    readonly property bool veryStale: tier === "very_stale"
    readonly property bool dim: tier === "stale" || veryStale
    readonly property string placeName: d.place ? d.place.name : ""
    readonly property int savedCount: (d.places || []).length
    // The state in words for the accessible name: the place's last value, its age, or why there is none.
    readonly property string stateText: veryStale
        ? W.fill(I18n.tr("mod-weather.very_stale"), { time: W.hm(d.updated_local) })
        : I18n.tr(d.reason || "mod-weather.loading")

    // The mark: the condition's icon (W110: the card's own), a storm's or rain's when it matters; without values, the
    // cloud while the forecast loads, a struck cloud when there is none, a pin when no place is set. It is drawn where
    // the template says {glyph}; the template's other text stands around it (`pre`, `post`).
    readonly property string tpl: d.template || "{glyph} {temp}"
    readonly property bool marked: !w.hasNow || w.vertical || w.compact || tpl.indexOf("{glyph}") >= 0
    readonly property string mark: !loaded || d.reason === "mod-weather.loading" ? "cloud" : !hasPlace ? "location_on"
        : !hasNow ? "cloud_off" : alertIcon !== "" ? alertIcon : W.icon(now.code, now.is_day)
    function part(s) {
        return W.fill(s, { temp: W.deg(now.temp), feels: W.deg(now.feels), glyph: "" }).trim()
    }
    readonly property string pre: !w.hasNow || w.vertical ? "" : tpl.indexOf("{glyph}") < 0 ? part(tpl) : part(tpl.substring(0, tpl.indexOf("{glyph}")))
    readonly property string post: w.vertical ? (w.hasNow ? W.deg(now.temp) : "")
        : !loaded || d.reason === "mod-weather.loading" ? "…" : !hasPlace ? I18n.tr("mod-weather.set_place")
        : !hasNow ? "" : tpl.indexOf("{glyph}") < 0 ? "" : part(tpl.substring(tpl.indexOf("{glyph}") + 7))

    readonly property string ageText: {
        var p = W.ageParts(d.age_s)
        return p.n > 0 ? W.fill(I18n.tr(p.key), { n: p.n }) : I18n.tr(p.key)
    }

    function openPanel() {
        Store.act("mod.panel.open", { id: "weather", panel: "weather" })
    }

    // The primary action: with no place there is nothing to show, so it opens the place setting (K32);
    // otherwise the panel.
    function primary() {
        if (w.loaded && !w.hasPlace) Store.act("settings.open", { key: "mods.weather.place" })
        else w.openPanel()
    }

    // The daemon allows one manual refresh a minute. The panel shows the wait after a refresh; the widget keeps no countdown.
    function refresh() {
        Store.act("weather.refresh", {})
    }

    // B48 (docs/ux/bar-fit.md, the widget's fit): compact — a crowded bar — the mark alone; the temperature stays the
    // accessible name. Both widths from metrics (a hidden text is not laid out).
    TextMetrics { id: preM; text: w.pre; font: postT.font }
    TextMetrics { id: postM; text: w.post; font: postT.font }
    readonly property real markW: Math.round(Theme.iconSize * Theme.iconScale)
    readonly property real compactWidth: markW + Theme.gap * 2
    readonly property real fullWidth: (!w.hasNow || tpl.indexOf("{glyph}") >= 0 ? compactWidth : Theme.gap)
        + (w.pre !== "" ? Math.ceil(preM.advanceWidth) + Theme.xs : 0) + (w.post !== "" ? Math.ceil(postM.advanceWidth) + Theme.xs : 0)
    Accessible.name: !loaded ? I18n.tr("mod-weather.loading")
        : !hasPlace ? I18n.tr("mod-weather.a11y.widget_none")
        : hasNow
            ? W.fill(I18n.tr("mod-weather.a11y.widget"), { place: placeName, temp: W.deg(now.temp), condition: I18n.tr("mod-weather.condition." + now.code), age: ageText })
            : W.fill(I18n.tr("mod-weather.a11y.widget_state"), { place: placeName, state: stateText })


    // W110 (docs/ux/time-and-weather.md "The module recolours"; the user: "… or the bar's module recolours. Same for
    // weather"): when it matters — rain within the hour, a thunderstorm in the next hours — the widget's ground takes the
    // rain colour (or the warning colour) and its icon is the umbrella or the storm; the peek and the accessible name say
    // it in words. Fair weather leaves the widget as it is (Ma: no noise).
    readonly property var storm: hasNow && !dim ? W.stormAhead(d.hours || [], 4) : null
    readonly property string alertIcon: !hasNow || dim ? "" : d.rain_soon ? "umbrella" : storm ? "thunderstorm" : ""
    readonly property color alertColor: d.rain_soon ? Theme.dataColor(1) : Theme.warning
    Rectangle {
        visible: w.alertIcon !== ""
        anchors.fill: parent
        anchors.topMargin: w.vertical ? 0 : 3
        anchors.bottomMargin: w.vertical ? 0 : 3
        radius: Theme.rSm
        color: Qt.alpha(w.alertColor, 0.18)
    }
    GlanceRow {
        id: row
        vertical: w.vertical
        opacity: w.dim || (w.loaded && w.hasPlace && !w.hasNow) ? Theme.staleOpacity : 1
        GlanceText { visible: w.pre !== "" && !w.compact; text: w.pre }
        Icon {
            visible: w.marked
            name: w.mark
            glyph: w.hasNow ? W.glyph(w.now.code, w.now.is_day) : "☁"
            color: w.alertIcon !== "" ? w.alertColor : Theme.fg
            filled: w.hasNow
        }
        GlanceText { id: postT; visible: w.post !== "" && !w.compact; text: w.post }
    }
}
