import QtQuick
import qs.core
import qs.components
import "Weather.js" as W

// Bar widget of the weather mod (docs/ux/weather.md, Design): the glyph and temperature in the
// template the user set. Stale data is dimmed, and the peek (Peek.qml, K35) names its age and tier, so
// the state is never colour alone. No place, loading, offline and very stale are named in words, never shown as
// 0 degrees (Shōjiki). With no place, a click opens the place setting (K32); otherwise a click opens
// the panel, middle click asks for a refresh (the daemon allows one a minute) and scroll moves to the
// next saved place. Visible = subscribed (Ma): hidden, it holds nothing.
Item {
    // Handed in by ModLoader (K26 loader contract; the core singletons are imported too).
    required property var store
    required property var theme
    required property var i18n
    id: w
    // A side bar hands this over (the bar's Binding): the widget is then the glyph over the temperature, in the bar's 36 px.
    property bool vertical: false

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

    readonly property string label: {
        if (!loaded) return "…"
        if (!hasPlace) return I18n.tr("mod-weather.set_place")
        if (!ok) return d.reason === "mod-weather.loading" ? "…" : "—"
        if (!hasNow) return "—"
        return W.fill(d.template || "{glyph} {temp}", {
            glyph: W.glyph(now.code, now.is_day),
            temp: W.deg(now.temp),
            feels: W.deg(now.feels)
        })
    }

    // A side bar: the glyph over the temperature. The template's full text is the accessible name's and the peek's; these
    // are the short marks of the same states: "+" for no place (the click opens its setting), "…" loading, "—" no value.
    readonly property string vGlyph: !loaded ? "…" : !hasPlace ? "+"
        : !ok ? (d.reason === "mod-weather.loading" ? "…" : "—")
        : !hasNow ? "—" : W.glyph(now.code, now.is_day)
    readonly property string vTemp: hasNow ? W.deg(now.temp) : ""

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

    // B48 (docs/ux/bar-fit.md, the widget's fit): compact — a crowded bar — the condition's glyph alone; the temperature
    // stays the accessible name. Both widths from metrics (a hidden text is not laid out).
    property bool compact: false
    readonly property string shownText: w.compact && w.hasNow ? w.vGlyph : w.label
    TextMetrics { id: fullM; text: w.iconic ? w.pre + w.post : w.label; font.pixelSize: Theme.fs; font.family: Theme.fam(text, Theme.families) }
    TextMetrics { id: glyphM; text: w.hasNow ? w.vGlyph : w.label; font.pixelSize: Theme.fs; font.family: Theme.fam(text, Theme.families) }
    readonly property real fullWidth: Math.ceil(fullM.advanceWidth) + Theme.gap * 2
        + (w.iconic ? Theme.iconSize + Theme.xs * ((w.pre !== "" ? 1 : 0) + (w.post !== "" ? 1 : 0)) : 0)
    readonly property real compactWidth: (w.iconic ? Theme.iconSize : Math.ceil(glyphM.advanceWidth)) + Theme.gap * 2
    implicitWidth: w.vertical ? Theme.barH : label_t.implicitWidth + Theme.gap * 2
    implicitHeight: w.vertical ? col.implicitHeight : Theme.controlH
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: !loaded ? I18n.tr("mod-weather.loading")
        : !hasPlace ? I18n.tr("mod-weather.a11y.widget_none")
        : hasNow
            ? W.fill(I18n.tr("mod-weather.a11y.widget"), { place: placeName, temp: W.deg(now.temp), condition: I18n.tr("mod-weather.condition." + now.code), age: ageText })
            : W.fill(I18n.tr("mod-weather.a11y.widget_state"), { place: placeName, state: stateText })

    Keys.onReturnPressed: w.primary()
    Keys.onEnterPressed: w.primary()
    Keys.onSpacePressed: w.primary()

    // W110: the condition is the card's icon (one visual language), drawn where the template says {glyph}; the template's
    // other text stays text around it. States without values (no place, loading, none) are words, as before.
    readonly property string tpl: d.template || "{glyph} {temp}"
    readonly property bool iconic: w.hasNow && tpl.indexOf("{glyph}") >= 0
    function part(s) {
        return W.fill(s, { temp: W.deg(now.temp), feels: W.deg(now.feels), glyph: "" })
    }
    readonly property string pre: iconic ? part(tpl.substring(0, tpl.indexOf("{glyph}"))).trim() : ""
    readonly property string post: iconic ? part(tpl.substring(tpl.indexOf("{glyph}") + 7)).trim() : ""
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
    Row {
        id: label_t
        visible: !w.vertical
        anchors.centerIn: parent
        spacing: Theme.xs
        opacity: w.dim ? Theme.staleOpacity : 1
        Label {
            anchors.verticalCenter: parent.verticalCenter
            visible: !w.iconic || (w.pre !== "" && !w.compact)
            text: w.iconic ? w.pre : w.shownText
        }
        Icon {
            anchors.verticalCenter: parent.verticalCenter
            visible: w.iconic
            name: w.alertIcon !== "" ? w.alertIcon : w.hasNow ? W.icon(w.now.code, w.now.is_day) : ""
            color: w.alertIcon !== "" ? w.alertColor : Theme.fg
            glyph: w.hasNow ? W.glyph(w.now.code, w.now.is_day) : ""
            size: Theme.iconSize
            filled: true
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            visible: w.iconic && w.post !== "" && !w.compact
            text: w.post
            font.features: { "tnum": 1 }
        }
    }
    Column {
        id: col
        visible: w.vertical
        anchors.centerIn: parent
        opacity: w.dim ? Theme.staleOpacity : 1
        Icon {
            visible: w.hasNow
            width: Theme.barH
            name: w.alertIcon !== "" ? w.alertIcon : w.hasNow ? W.icon(w.now.code, w.now.is_day) : ""
            color: w.alertIcon !== "" ? w.alertColor : Theme.fg
            glyph: w.vGlyph
            size: Theme.iconSize
            filled: true
        }
        Text {
            visible: !w.hasNow
            width: Theme.barH
            horizontalAlignment: Text.AlignHCenter
            text: w.vGlyph
            color: Theme.fg
            font.pixelSize: Theme.fs
            font.family: Theme.fam(text, Theme.families)
        }
        Text {
            visible: w.vTemp !== ""
            width: Theme.barH
            horizontalAlignment: Text.AlignHCenter
            text: w.vTemp
            color: Theme.fg
            font.pixelSize: Theme.fs
            font.family: Theme.fam(text, Theme.families)
            font.features: ({"tnum": 1})
        }
    }

    FocusRing { anchors.fill: parent; shown: w.activeFocus; corner: Theme.rSm }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
        cursorShape: Qt.PointingHandCursor
        onClicked: function (mouse) {
            if (mouse.button === Qt.MiddleButton) w.refresh()
            else w.primary()
        }
        onWheel: function (wheel) {
            // One saved place per wheel notch (120 units), not per pixel of a touchpad swipe.
            if (Math.abs(wheel.angleDelta.y) >= 120) Store.act("weather.place.next", {})
            wheel.accepted = true
        }
    }

}
