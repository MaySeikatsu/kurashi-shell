import QtQuick
import qs.core
import qs.components
import "../Weather.js" as W
import ".."

// Today's weather on the desk (`desk:weather`, W92 row 2; docs/ux/weather.md; W110: the card's language at the desk's
// size): the condition's icon, the place, the temperature, the condition and today's range, the rain-soon line when rain
// is near, and the next hours as the card's strip (fixed: the columns that fit, no scrolling — the desk takes no keys).
// Height 0 while the mod has no place or no values yet (MODS.md, desk cards: a card with nothing to say is not drawn).
// A stale value is dimmed and says so. The desk has no keyboard focus (K43): a click opens the weather card.
Item {
    // Handed in by ModLoader (K26 loader contract).
    required property var store
    required property var theme
    required property var i18n
    id: dc

    // The card lives only while the desk is shown (its ModLoader is gated on that, Ma), so it watches for its lifetime:
    // the desk hides a card of height 0, and a watch gated on visibility would never see the snapshot that shows it.
    Watch { doc: "mod.weather" }

    readonly property var d: Store.docs["mod.weather"] || ({})
    readonly property var now: d.now || ({})
    readonly property bool wanted: d.available === true && d.now !== undefined
    readonly property bool dim: d.tier === "stale"
    readonly property var today: d.days && d.days.length > 0 ? d.days[0] : null
    readonly property string locale: (Store.docs["i18n"] && Store.docs["i18n"].locale) || "en"

    width: parent ? parent.width : 300
    implicitHeight: wanted ? card.height : 0

    DeskCard {
        id: card
        visible: dc.wanted
        width: dc.width

        Column {
            width: parent.width
            spacing: Theme.gap
            opacity: dc.dim ? Theme.staleOpacity : 1
            Row {
                width: parent.width
                spacing: Theme.pad
                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    name: W.icon(dc.now.code, dc.now.is_day)
                    glyph: W.glyph(dc.now.code, dc.now.is_day)
                    filled: true
                    size: 52
                    color: Theme.secondary
                }
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    Label {
                        dim: true
                        font.pixelSize: Theme.fsCaption
                        font.weight: Theme.wBold
                        font.letterSpacing: 1
                        font.capitalization: Font.AllUppercase
                        text: dc.d.place ? dc.d.place.name : ""
                    }
                    Label {
                        font.pixelSize: 34
                        font.weight: Font.Black
                        font.features: { "tnum": 1 }
                        text: W.deg(dc.now.temp)
                    }
                    Label {
                        dim: true
                        font.pixelSize: Theme.fs - 1
                        text: I18n.tr("mod-weather.condition." + (dc.now.code || "unknown"))
                            + (dc.today ? " · " + W.fill(I18n.tr("mod-weather.high_low.short"), { max: W.deg(dc.today.max), min: W.deg(dc.today.min) }) : "")
                    }
                }
            }
            // Rain near: the card's alert line, quieter.
            Row {
                visible: !!dc.d.rain_soon
                spacing: Theme.xs
                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    name: "umbrella"
                    glyph: "☂"
                    filled: true
                    color: Theme.dataColor(1)
                    size: Theme.fs + 2
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    font.weight: Theme.wMedium
                    text: dc.d.rain_soon ? W.fill(I18n.tr("mod-weather.rain_in"), { min: dc.d.rain_soon.in_min }) + " · "
                        + I18n.tr("mod-weather.rain_intensity." + W.intensityKey(dc.d.rain_soon.intensity)) : ""
                }
            }
            Hours {
                width: parent.width
                height: implicitHeight
                visible: (dc.d.hours || []).length > 1 && dc.d.tier !== "very_stale"
                fixed: true
                hours: dc.d.hours || []
                locale: dc.locale
            }
            Note {
                visible: dc.dim
                text: I18n.tr("mod-weather.tier.stale")
            }
        }

        // Under nothing clickable: the whole card opens the panel.
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: Store.act("mod.panel.open", { id: "weather", panel: "weather" }, function () {})
        }
    }
}
