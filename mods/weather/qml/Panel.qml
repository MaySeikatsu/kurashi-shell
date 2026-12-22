import QtQuick
import qs.core
import qs.components
import "Weather.js" as W

// Panel of the weather mod (docs/ux/weather.md "Design", redesigned in W110). The Stage card hosts it and draws the
// frame, so the panel draws none of its own. One hero, the rest quiet: the header (the place, the data's age only when it
// matters, refresh, places, settings) → the hero (the sky's icon, the temperature large, the condition, feels-like and
// today's high and low) → an alert line only when rain is near or a storm is ahead → the hours as one readable row
// (temperature and the chance of rain together, whole columns, scrolling) → the days on the week's one scale → the quiet
// facts (wind, humidity, UV, the sun) → the credit. When there is no forecast to show, the state is said in words with
// its one step (no place, loading, offline, too old). The places mode searches the geocoder in the UI language,
// previews a result before it is saved, and moves and removes saved places. Every value is the daemon's; this file maps
// and lays out.
Item {
    // Handed in by ModLoader (K26 loader contract; the core singletons are imported too).
    required property var store
    required property var theme
    required property var i18n
    id: p

    // Visible = open: the document is subscribed only while the panel can be seen (Ma).
    property bool live: visible
    Watch { doc: "mod.weather"; active: p.live }

    // The Stage card's outer width this panel asks for (contract row 66, I53: 360 to 720 px, and the output's
    // width). The card gives the panel its content width (the card less its margins); the panel lays out to it.
    property int cardWidth: hasNow && mode === "weather" ? 660 : 420
    width: parent.width
    implicitHeight: body.implicitHeight
    // (K171) the keys go to the hourly strip when the card opens on the forecast, to the search field in the places mode.
    readonly property Item focusTarget: p.mode === "places" ? searchField : null

    readonly property var d: Store.docs["mod.weather"] || ({})
    readonly property bool loaded: Store.docs["mod.weather"] !== undefined
    readonly property bool hasPlace: d.reason !== "mod-weather.no_location"
    readonly property bool noPlace: loaded && !hasPlace
    readonly property bool ok: d.available === true
    readonly property var now: d.now || ({})
    readonly property bool hasNow: ok && d.now !== undefined
    readonly property string tier: d.tier || ""
    readonly property bool veryStale: ok && tier === "very_stale"
    readonly property bool stale: tier === "stale"
    readonly property bool dim: stale || veryStale
    readonly property string locale: (Store.docs["i18n"] && Store.docs["i18n"].locale) || "en"
    readonly property var hours: d.hours || []
    readonly property var days: d.days || []
    readonly property var saved: d.places || []
    readonly property string unitTemp: I18n.tr("mod-weather.unit.temp." + (d.units || "metric"))
    readonly property string unitWind: I18n.tr("mod-weather.unit.wind." + (d.units || "metric"))
    readonly property bool wide: width >= 560
    readonly property string ageText: p.ageOf(d.age_s)
    // The header's second line: the age, said only when it matters — aging or stale data, or a failed fetch (fresh data
    // needs no "updated just now"; the peek and the accessible name say it).
    readonly property string subText: {
        if (!p.ok || !d.updated_local) return ""
        if (p.stale) return I18n.tr("mod-weather.tier.stale") + " · " + W.fill(I18n.tr("mod-weather.updated"), { age: p.ageText })
        if (p.tier === "aging" || d.reason !== undefined) return W.fill(I18n.tr("mod-weather.updated"), { age: p.ageText })
        return ""
    }
    readonly property string hiLo: days.length
        ? W.fill(I18n.tr("mod-weather.high_low"), { max: W.deg(days[0].max), min: W.deg(days[0].min) })
        : ""
    // The alert line: rain within the hour (the nowcast), else a thunderstorm in the next three hours. Nothing otherwise.
    readonly property var storm: hasNow ? W.stormAhead(hours, 4) : null
    readonly property string alertText: {
        if (!hasNow || veryStale) return ""
        if (d.rain_soon) return W.fill(I18n.tr("mod-weather.rain_in"), { min: d.rain_soon.in_min }) + " · "
            + I18n.tr("mod-weather.rain_intensity." + W.intensityKey(d.rain_soon.intensity))
        if (storm) return W.fill(I18n.tr("mod-weather.sky.storm"), { time: W.hm(storm.t) })
        return ""
    }
    readonly property string sunrise: d.sun && d.sun.sunrise ? W.hm(d.sun.sunrise) : ""
    readonly property string sunset: d.sun && d.sun.sunset ? W.hm(d.sun.sunset) : ""

    // Places mode state: the last search, the chosen result, and what the last action answered.
    property string mode: "weather"
    property int waitS: 0
    property var results: []
    property var selected: null
    property string searchStatus: ""
    property string saveStatus: ""
    // The daemon's forecast of the chosen result (null while it is asked for, or when it refused: previewStatus says why).
    property var preview: null
    property string previewStatus: ""

    Accessible.role: Accessible.Pane
    Accessible.name: I18n.tr("mod-weather.title")

    // A place as the user reads it: "Tokyo, JP".
    function labelOf(pl) {
        return pl.name + (pl.country_code ? ", " + pl.country_code : "")
    }

    // A search result as the list and its accessible name read it: "Tokyo · Tokyo · Japan".
    function placeLine(pl) {
        return pl.name + (pl.admin ? " · " + pl.admin : "") + (pl.country ? " · " + pl.country : "")
    }

    // The candidate's forecast as one line: "Tokyo, JP · ⛅ 21°C · Partly cloudy · High 24° · low 14°". Until the daemon
    // answers, or when it refuses, the place and the state say so.
    function previewLine(pl) {
        var parts = [p.labelOf(pl)]
        if (!p.preview) return p.previewStatus !== "" ? parts[0] + " · " + p.previewStatus : parts[0]
        var n = p.preview.now || ({})
        if (W.has(n.temp)) parts.push(W.glyph(n.code, n.is_day) + " " + W.num(n.temp) + I18n.tr("mod-weather.unit.temp." + (p.preview.units || "metric")))
        if (n.code) parts.push(I18n.tr("mod-weather.condition." + n.code))
        var t = p.preview.today
        if (t) parts.push(W.fill(I18n.tr("mod-weather.high_low"), { max: W.deg(t.max), min: W.deg(t.min) }))
        return parts.join(" · ")
    }

    // An age in seconds as its words ("just now", "5 min ago").
    function ageOf(sec) {
        var a = W.ageParts(sec)
        return a.n > 0 ? W.fill(I18n.tr(a.key), { n: a.n }) : I18n.tr(a.key)
    }

    function refresh() {
        Store.act("weather.refresh", {}, function (done, err) {
            if (done && done.data) p.waitS = done.data.started ? 0 : (done.data.retry_in_s || 0)
        })
    }

    function runSearch() {
        var q = searchField.text.trim()
        p.selected = null
        p.saveStatus = ""
        p.preview = null
        p.previewStatus = ""
        if (q.length === 0) {
            p.results = []
            p.searchStatus = ""
            return
        }
        if (q.length < 2) {
            p.results = []
            p.searchStatus = I18n.tr("mod-weather.error.query_short")
            return
        }
        p.searchStatus = I18n.tr("mod-weather.search.searching")
        Store.act("weather.place.search", { query: q, lang: p.locale }, function (done, err) {
            if (q !== searchField.text.trim()) return
            if (err) {
                p.results = []
                p.searchStatus = I18n.tr(err.msg)
                return
            }
            p.results = (done && done.data && done.data.results) || []
            p.searchStatus = p.results.length === 0 ? W.fill(I18n.tr("mod-weather.search.none"), { query: q }) : ""
        })
    }

    // A search result is chosen for the preview; saving is a second, explicit step. The preview is the daemon's
    // forecast for the result's coordinates; an answer that arrives for a result no longer chosen is dropped.
    function choose(place) {
        p.selected = place
        p.saveStatus = ""
        p.preview = null
        p.previewStatus = I18n.tr("mod-weather.preview.loading")
        Store.act("weather.place.preview", { lat: place.lat, lon: place.lon }, function (done, err) {
            if (!p.selected || p.selected.id !== place.id) return
            if (err) {
                p.preview = null
                p.previewStatus = I18n.tr(err.msg)
                return
            }
            p.preview = (done && done.data) || null
            p.previewStatus = ""
        })
    }

    function save() {
        if (!p.selected) return
        Store.act("weather.place.add", { place: p.selected }, function (done, err) {
            if (err) p.saveStatus = I18n.tr(err.msg)
            else p.saveStatus = I18n.tr(done && done.data && done.data.added === false
                ? "mod-weather.search.already" : "mod-weather.search.saved")
        })
    }

    function move(id, dir) {
        Store.act("weather.place.move", { id: id, dir: dir }, function (done, err) {
            if (err) p.saveStatus = I18n.tr(err.msg)
        })
    }

    function remove(id) {
        Store.act("weather.place.remove", { id: id }, function (done, err) {
            if (err) p.saveStatus = I18n.tr(err.msg)
        })
    }

    // The manual refresh's wait counts down on screen; the timer runs only while the panel is open and waiting.
    Timer {
        interval: 1000
        repeat: true
        running: p.live && p.waitS > 0
        onTriggered: p.waitS = Math.max(0, p.waitS - 1)
    }

    PanelColumn {
        id: body
        width: p.width
        ready: p.loaded
        loadingWords: I18n.tr("mod-weather.loading")

        // Header: the place (and its age only when it matters), then refresh, the places toggle and settings.
        Item {
            id: header
            width: body.width
            height: Math.max(titles.implicitHeight, buttons.height)
            Column {
                id: titles
                anchors.left: parent.left
                anchors.right: buttons.left
                anchors.rightMargin: Theme.gap
                anchors.verticalCenter: parent.verticalCenter
                spacing: 2
                Label {
                    width: parent.width
                    elide: Text.ElideRight
                    font.pixelSize: Theme.fsTitle
                    font.weight: Theme.wMedium
                    text: p.mode === "places" ? I18n.tr("mod-weather.places") : p.d.place ? p.d.place.name : I18n.tr("mod-weather.title")
                }
                Label {
                    width: parent.width
                    visible: text !== ""
                    elide: Text.ElideRight
                    dim: true
                    font.pixelSize: Theme.fsCaption
                    text: p.mode !== "weather" ? "" : p.waitS > 0 ? W.fill(I18n.tr("mod-weather.refresh_wait"), { n: p.waitS }) : p.subText
                }
            }
            Row {
                id: buttons
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: Theme.xs
                IconButton {
                    visible: p.mode === "weather" && p.hasPlace
                    icon: "refresh"
                    glyph: "↻"
                    a11y: I18n.tr("mod-weather.refresh")
                    onClicked: p.refresh()
                }
                IconButton {
                    icon: p.mode === "places" ? "close" : "location_on"
                    glyph: p.mode === "places" ? "✕" : "⌖"
                    lit: p.mode === "places"
                    a11y: p.mode === "places" ? I18n.tr("mod-weather.forecast") : I18n.tr("mod-weather.places")
                    onClicked: p.mode = p.mode === "places" ? "weather" : "places"
                }
                SettingsLink { key: "mods.weather.place" }
            }
        }

        // The failure of the last fetch, beside the data it did not replace (offline, rate limit, server).
        Note {
            visible: p.mode === "weather" && p.ok && p.d.reason !== undefined
            error: true
            text: p.d.reason !== undefined
                ? (p.d.next_try_s !== undefined
                    ? I18n.tr(p.d.reason).replace(/[.。]$/, "") + " · " + W.fill(I18n.tr("mod-weather.next_try"), { n: Math.max(1, Math.ceil(p.d.next_try_s / 60)) })
                    : I18n.tr(p.d.reason))
                : ""
        }

        // No forecast to show: the state in words (Shōjiki), a large quiet icon, and the call to action where there is one.
        Column {
            id: states
            width: body.width
            spacing: Theme.gap
            visible: p.mode === "weather" && !p.hasNow
            Icon {
                anchors.horizontalCenter: parent.horizontalCenter
                name: p.noPlace ? "location_on" : (p.d.reason === "mod-weather.error.offline" ? "cloud_off" : "cloud")
                glyph: p.noPlace ? "⌖" : "☁"
                size: Theme.fsDisplay * 2
                color: Theme.dim
            }
            LoadingText {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                loading: !p.noPlace && !p.veryStale && (p.d.reason === undefined || p.d.reason === "mod-weather.loading")
                color: p.noPlace ? Theme.fg : Theme.dim
                font.pixelSize: p.noPlace ? Theme.fsTitle : Theme.fs
                words: p.noPlace ? I18n.tr("mod-weather.no_location")
                    : p.veryStale ? W.fill(I18n.tr("mod-weather.very_stale"), { time: W.hm(p.d.updated_local) })
                    : I18n.tr(p.d.reason || "mod-weather.loading")
            }
            Note {
                visible: p.noPlace
                horizontalAlignment: Text.AlignHCenter
                text: I18n.tr("mod-weather.no_location.help")
            }
            // While data is shown, the failure and its next try are the header's line; without data they are here, once.
            Note {
                visible: !p.ok && p.d.next_try_s !== undefined && !p.noPlace
                horizontalAlignment: Text.AlignHCenter
                text: p.d.next_try_s !== undefined
                    ? W.fill(I18n.tr("mod-weather.next_try"), { n: Math.max(1, Math.ceil(p.d.next_try_s / 60)) })
                    : ""
            }
            Item {
                visible: p.noPlace
                width: parent.width
                height: setPlace.height
                Button {
                    id: setPlace
                    anchors.horizontalCenter: parent.horizontalCenter
                    label: I18n.tr("mod-weather.search.label")
                    primary: true
                    onClicked: p.mode = "places"
                }
            }
        }

        // The forecast's blocks: the hero and its alert (A), the facts (B), the days (C) and the hours (D). In the bar's card
        // (wide, two columns) A and B stand left of C, D under them across the card, so the whole forecast fits the card's
        // height without scrolling; narrow (a sidebar) they stack A, D, C, B — now, the next hours, the week, the details.
        Item {
            id: blocks
            width: body.width
            visible: p.mode === "weather" && p.ok && !p.veryStale && p.hasNow
            readonly property real colW: p.wide ? Math.floor((width - 2 * Theme.pad) / 2) : width
            readonly property real aH: blockA.implicitHeight
            readonly property real bH: facts.visible ? facts.implicitHeight : 0
            readonly property real cH: dayList.visible ? dayList.implicitHeight : 0
            readonly property real dH: hoursStrip.visible ? hoursStrip.implicitHeight : 0
            readonly property real leftH: aH + (bH > 0 ? Theme.pad + bH : 0)
            height: p.wide ? Math.max(leftH, cH) + (dH > 0 ? Theme.pad + dH : 0)
                : aH + (dH > 0 ? Theme.pad + dH : 0) + (cH > 0 ? Theme.pad + cH : 0) + (bH > 0 ? Theme.pad + bH : 0)
            opacity: p.dim ? Theme.staleOpacity : 1

        Column {
            id: blockA
            width: blocks.colW
            spacing: Theme.pad
        Row {
            id: hero
            width: parent.width
            spacing: Theme.pad
            Accessible.role: Accessible.StaticText
            Accessible.name: p.hasNow ? W.fill(I18n.tr("mod-weather.a11y.widget"), {
                place: p.d.place ? p.d.place.name : "", temp: W.num(p.now.temp) + p.unitTemp,
                condition: I18n.tr("mod-weather.condition." + p.now.code), age: p.ageText }) : ""
            Icon {
                id: heroIcon
                anchors.verticalCenter: parent.verticalCenter
                name: p.hasNow ? W.icon(p.now.code, p.now.is_day) : ""
                glyph: p.hasNow ? W.glyph(p.now.code, p.now.is_day) : ""
                size: Theme.fsDisplay * 2 + 8
                filled: true
                color: Theme.secondary
            }
            Label {
                id: heroTemp
                anchors.verticalCenter: parent.verticalCenter
                text: p.hasNow ? W.deg(p.now.temp) : ""
                font.pixelSize: Theme.fsDisplay * 2 + 4
                font.weight: Theme.wMedium
                font.features: { "tnum": 1 }
            }
            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: hero.width - heroIcon.width - heroTemp.width - 2 * Theme.pad
                spacing: 2
                Label {
                    width: parent.width
                    elide: Text.ElideRight
                    font.pixelSize: Theme.fsTitle
                    text: p.hasNow ? I18n.tr("mod-weather.condition." + p.now.code) : ""
                }
                Label {
                    width: parent.width
                    elide: Text.ElideRight
                    dim: true
                    font.pixelSize: Theme.fsLabel
                    text: p.hasNow ? W.fill(I18n.tr("mod-weather.feels"), { temp: W.deg(p.now.feels) }) : ""
                }
                Label {
                    width: parent.width
                    visible: p.hiLo !== ""
                    elide: Text.ElideRight
                    dim: true
                    font.pixelSize: Theme.fsLabel
                    text: p.hiLo
                }
            }
        }

        // The alert: rain within the hour, or a storm ahead — the one thing worth the accent, said once.
        Rectangle {
            visible: p.alertText !== ""
            width: parent.width
            height: alertRow.implicitHeight + 2 * Theme.gap
            radius: Theme.rSm
            color: Qt.alpha(p.d.rain_soon ? Theme.dataColor(1) : Theme.warning, 0.16)
            Accessible.role: Accessible.AlertMessage
            Accessible.name: p.alertText
            Row {
                id: alertRow
                anchors.verticalCenter: parent.verticalCenter
                x: Theme.gap
                width: parent.width - 2 * Theme.gap
                spacing: Theme.gap
                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    name: p.d.rain_soon ? "umbrella" : "thunderstorm"
                    glyph: p.d.rain_soon ? "☂" : "⛈"
                    filled: true
                    color: p.d.rain_soon ? Theme.dataColor(1) : Theme.warning
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - Theme.iconSize - Theme.gap
                    wrapMode: Text.WordWrap
                    font.weight: Theme.wMedium
                    text: p.alertText
                }
            }
        }

        }

        // The hours: one row, temperature and the chance of rain together, whole columns, scrolling.
        Hours {
            id: hoursStrip
            width: blocks.width
            height: implicitHeight
            y: p.wide ? Math.max(blocks.leftH, blocks.cH) + Theme.pad : blocks.aH + Theme.pad
            visible: p.hours.length > 0
            hours: p.hours
            locale: p.locale
        }

        // The days on the week's one scale.
        Days {
            id: dayList
            width: blocks.colW
            x: p.wide ? blocks.width - blocks.colW : 0
            y: p.wide ? 0 : blocks.aH + (blocks.dH > 0 ? Theme.pad + blocks.dH : 0) + Theme.pad
            visible: p.days.length > 0
            days: p.days
            now: p.hasNow ? p.now : null
            locale: p.locale
        }

        // The quiet facts, two columns. Only what the daemon sent.
        Grid {
            id: facts
            width: blocks.colW
            y: p.wide ? blocks.aH + Theme.pad : blocks.aH + (blocks.dH > 0 ? Theme.pad + blocks.dH : 0) + (blocks.cH > 0 ? Theme.pad + blocks.cH : 0) + Theme.pad
            columns: 2
            columnSpacing: Theme.pad
            rowSpacing: Theme.pad
            readonly property real cellW: (width - (columns - 1) * columnSpacing) / columns
            Fact {
                visible: W.has(p.now.wind)
                width: facts.cellW
                icon: "air"
                glyph: "≈"
                name: I18n.tr("mod-weather.fact.wind")
                value: W.num(p.now.wind) + " " + p.unitWind
                word: W.has(p.now.gust) ? W.fill(I18n.tr("mod-weather.chip.gust"), { gust: W.num(p.now.gust), unit: p.unitWind }) : ""
            }
            Fact {
                visible: W.has(p.now.humidity)
                width: facts.cellW
                icon: "water_drop"
                glyph: "💧"
                name: I18n.tr("mod-weather.fact.humidity")
                value: W.num(p.now.humidity) + "%"
                share: W.has(p.now.humidity) ? p.now.humidity / 100 : -1
                ink: Theme.dataColor(1)
            }
            Fact {
                visible: W.has(p.now.uv)
                width: facts.cellW
                icon: "sunny"
                glyph: "☀"
                name: I18n.tr("mod-weather.fact.uv")
                value: W.num(p.now.uv)
                word: W.has(p.now.uv) ? I18n.tr("mod-weather.uv." + W.uvLevel(p.now.uv)) : ""
                share: W.has(p.now.uv) ? p.now.uv / 11 : -1
                ink: Theme.dataColor(3)
            }
            Fact {
                visible: p.sunrise !== "" || p.sunset !== "" || (p.d.sun && p.d.sun.polar !== undefined)
                width: facts.cellW
                icon: "wb_twilight"
                glyph: "◒"
                name: I18n.tr("mod-weather.fact.sun")
                value: p.d.sun && p.d.sun.polar === "day" ? I18n.tr("mod-weather.sun.polar_day_short")
                    : p.d.sun && p.d.sun.polar === "night" ? I18n.tr("mod-weather.sun.polar_night_short")
                    : p.sunrise + " – " + p.sunset
                word: p.d.sun && p.d.sun.polar !== undefined ? "" : I18n.tr("mod-weather.fact.sun.word")
            }
        }
        }

        // Too old to show values (very stale): the last forecast's hours and days are gone with them; the state above
        // says when it was last known. Stale (2× the refresh) keeps them, dimmed.
        Note {
            visible: p.mode === "weather" && p.ok
            text: I18n.tr("mod-weather.credit")
        }

        // Places mode: search, preview, save; then the saved list. The top place is the default unless Settings
        // names another; the move buttons change the order and remove drops a place.
        Column {
            id: places
            width: body.width
            spacing: Theme.gap
            visible: p.mode === "places"

            Text {
                width: parent.width
                text: I18n.tr("mod-weather.search.label")
                color: Theme.dim
                font.pixelSize: Theme.fsCaption
                font.family: Theme.fam(text, Theme.families)
            }
            Rectangle {
                width: parent.width
                height: Theme.controlH
                radius: Theme.rSm
                color: Theme.containerHigh
                border.width: 1
                border.color: searchField.activeFocus ? Theme.focusRing : Theme.outline
                TextInput {
                    id: searchField
                    anchors.fill: parent
                    anchors.margins: Theme.gap
                    verticalAlignment: TextInput.AlignVCenter
                    clip: true
                    color: Theme.fg
                    font.pixelSize: Theme.fs
                    font.family: Theme.fam(text, Theme.families)
                    Accessible.role: Accessible.EditableText
                    Accessible.name: I18n.tr("mod-weather.search.label")
                    onTextChanged: debounce.restart()
                    Text {
                        anchors.fill: parent
                        verticalAlignment: Text.AlignVCenter
                        visible: searchField.text === ""
                        text: I18n.tr("mod-weather.search.placeholder")
                        color: Theme.dim
                        font.pixelSize: Theme.fs
                        font.family: Theme.fam(text, Theme.families)
                    }
                }
            }
            Timer {
                id: debounce
                interval: 300
                onTriggered: p.runSearch()
            }
            Text {
                width: parent.width
                visible: p.searchStatus !== ""
                wrapMode: Text.WordWrap
                text: p.searchStatus
                color: Theme.dim
                font.pixelSize: Theme.fsCaption
                font.family: Theme.fam(text, Theme.families)
            }
            Column {
                width: parent.width
                spacing: 2
                Repeater {
                    model: p.results
                    Rectangle {
                        id: resultRow
                        width: places.width
                        height: 28
                        radius: Theme.rSm
                        activeFocusOnTab: true
                        color: p.selected && p.selected.id === modelData.id ? Theme.containerHigh : "transparent"
                        Keys.onReturnPressed: p.choose(modelData)
                        Keys.onEnterPressed: p.choose(modelData)
                        FocusRing { anchors.fill: parent; shown: resultRow.activeFocus; corner: Theme.rSm }
                        Text {
                            x: Theme.gap
                            width: parent.width - Theme.gap * 2
                            anchors.verticalCenter: parent.verticalCenter
                            elide: Text.ElideRight
                            text: p.placeLine(modelData)
                            color: Theme.fg
                            font.pixelSize: Theme.fsCaption
                            font.family: Theme.fam(text, Theme.families)
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: p.choose(modelData)
                        }
                        Accessible.role: Accessible.ListItem
                        Accessible.name: p.placeLine(modelData)
                    }
                }
            }
            // The preview is the forecast of the chosen result, one line, before it is saved. Its coordinates and zone
            // are the accessible description (the list and the line name the place).
            Text {
                width: parent.width
                visible: p.selected !== null
                wrapMode: Text.WordWrap
                color: p.preview ? Theme.fg : Theme.dim
                font.pixelSize: Theme.fs
                font.family: Theme.fam(text, Theme.families)
                text: p.selected ? p.previewLine(p.selected) : ""
                Accessible.role: Accessible.StaticText
                Accessible.name: text
                Accessible.description: p.selected
                    ? W.fill(I18n.tr("mod-weather.search.preview"), {
                        name: p.labelOf(p.selected),
                        lat: Number(p.selected.lat).toFixed(2),
                        lon: Number(p.selected.lon).toFixed(2),
                        tz: p.selected.tz
                    }) + (p.preview ? " · " + p.ageOf(p.preview.age_s) : "")
                    : ""
            }
            Row {
                spacing: Theme.gap
                visible: p.selected !== null
                Button {
                    label: I18n.tr("mod-weather.search.save")
                    primary: true
                    onClicked: p.save()
                }
                Text {
                    visible: p.saveStatus !== ""
                    text: p.saveStatus
                    color: Theme.dim
                    font.pixelSize: Theme.fsCaption
                    font.family: Theme.fam(text, Theme.families)
                }
            }

            Text {
                width: parent.width
                text: I18n.tr("mod-weather.places")
                color: Theme.dim
                font.pixelSize: Theme.fsCaption
                font.family: Theme.fam(text, Theme.families)
            }
            Text {
                width: parent.width
                visible: p.saved.length === 0
                wrapMode: Text.WordWrap
                text: I18n.tr("mod-weather.saved.none")
                color: Theme.dim
                font.pixelSize: Theme.fsCaption
                font.family: Theme.fam(text, Theme.families)
            }
            Text {
                width: parent.width
                visible: p.saved.length > 1
                wrapMode: Text.WordWrap
                text: I18n.tr("mod-weather.saved.hint")
                color: Theme.dim
                font.pixelSize: Theme.fsCaption
                font.family: Theme.fam(text, Theme.families)
            }
            Repeater {
                model: p.saved
                Item {
                    id: savedRow
                    required property var modelData
                    required property int index
                    width: places.width
                    height: 28
                    readonly property bool isDefault: modelData.id === p.d.default_id
                    Row {
                        id: rowButtons
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 2
                        IconButton {
                            icon: "arrow_upward"
                            glyph: "↑"
                            enabled: savedRow.index > 0
                            a11y: W.fill(I18n.tr("mod-weather.saved.up"), { name: savedRow.modelData.name })
                            onClicked: p.move(savedRow.modelData.id, "up")
                        }
                        IconButton {
                            icon: "arrow_downward"
                            glyph: "↓"
                            enabled: savedRow.index < p.saved.length - 1
                            a11y: W.fill(I18n.tr("mod-weather.saved.down"), { name: savedRow.modelData.name })
                            onClicked: p.move(savedRow.modelData.id, "down")
                        }
                        IconButton {
                            icon: "close"
                            glyph: "✕"
                            a11y: W.fill(I18n.tr("mod-weather.saved.remove"), { name: savedRow.modelData.name })
                            onClicked: p.remove(savedRow.modelData.id)
                        }
                    }
                    Chip {
                        id: defaultChip
                        anchors.right: rowButtons.left
                        anchors.rightMargin: Theme.gap
                        anchors.verticalCenter: parent.verticalCenter
                        visible: savedRow.isDefault
                        text: I18n.tr("mod-weather.saved.default")
                    }
                    Text {
                        anchors.left: parent.left
                        anchors.right: savedRow.isDefault ? defaultChip.left : rowButtons.left
                        anchors.rightMargin: Theme.gap
                        anchors.verticalCenter: parent.verticalCenter
                        elide: Text.ElideRight
                        text: p.labelOf(savedRow.modelData)
                        color: Theme.fg
                        font.pixelSize: Theme.fs
                        font.family: Theme.fam(text, Theme.families)
                    }
                }
            }
        }

    }
}
