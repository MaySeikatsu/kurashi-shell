import QtQuick
import qs.core
import qs.components
import "Weather.js" as W

// The days (W110, docs/ux/weather.md "Design"; iOS's ten-day list): per day its name, the sky's icon, the chance of rain
// where it is worth a word, the low, the range bar on the week's one scale (cool to warm along it) and the high. Today's
// bar carries a dot where the temperature is now. The columns are measured, not guessed: the longest day name in the
// language ("Today", 今日), the widest low, so nothing collides at any width or in ja.
Column {
    id: ds
    property var days: []
    property var now: null              // `now` of the document (today's dot), or null
    property string locale: "en"
    spacing: 0

    readonly property real lo: days.length ? Math.min.apply(null, days.map(function (x) { return x.min })) : 0
    readonly property real hi: days.length ? Math.max.apply(null, days.map(function (x) { return x.max })) : 1
    readonly property int iconSize: Theme.fs + 7
    readonly property int rowH: Math.max(iconSize + 2 * Theme.xs, Math.round(Theme.fs * 2.3))
    readonly property real nameW: Math.ceil(Math.max(todayM.advanceWidth, dayM.advanceWidth)) + Theme.xs
    readonly property real popW: Math.ceil(popM.advanceWidth) + Theme.xs
    readonly property real tempW: Math.ceil(tempM.advanceWidth)
    TextMetrics { id: todayM; font.pixelSize: Theme.fs; font.weight: Theme.wBold; font.family: Theme.fam(text, Theme.families); text: I18n.tr("mod-weather.today") }
    TextMetrics { id: dayM; font.pixelSize: Theme.fs; font.family: Theme.fam(text, Theme.families); text: Qt.locale(ds.locale).dayName(3, Locale.ShortFormat) }
    TextMetrics { id: popM; font.pixelSize: Theme.fsCaption; font.weight: Theme.wMedium; text: "100%" }
    TextMetrics { id: tempM; font.pixelSize: Theme.fs; font.features: { "tnum": 1 }; text: "-88°" }

    function dayLabel(iso, i) {
        if (i === 0) return I18n.tr("mod-weather.today")
        var t = W.ymd(iso)
        if (!t) return ""
        var dow = new Date(t[0], t[1] - 1, t[2]).getDay()
        return Qt.locale(ds.locale).dayName(dow === 0 ? 7 : dow, Locale.ShortFormat)
    }
    function pos(v, w) { return (v - ds.lo) / Math.max(1, ds.hi - ds.lo) * w }

    Repeater {
        model: ds.days
        Item {
            id: row
            required property var modelData
            required property int index
            readonly property bool rain: W.rainWorthShowing(modelData.pop)
            width: ds.width
            height: ds.rowH
            Accessible.role: Accessible.ListItem
            Accessible.name: ds.dayLabel(modelData.date, index) + ", " + I18n.tr("mod-weather.condition." + modelData.code) + ", "
                + W.fill(I18n.tr("mod-weather.high_low"), { max: W.deg(modelData.max), min: W.deg(modelData.min) })
                + (W.has(modelData.pop) ? ", " + W.fill(I18n.tr("mod-weather.a11y.rain"), { pop: W.num(modelData.pop) }) : "")
            // A hairline between the days, as a list's rule.
            Rectangle {
                visible: row.index > 0
                width: parent.width
                height: 1
                color: Qt.alpha(Theme.outline, 0.35)
            }
            Row {
                anchors.verticalCenter: parent.verticalCenter
                spacing: Theme.gap
                Label {
                    width: ds.nameW
                    anchors.verticalCenter: parent.verticalCenter
                    text: ds.dayLabel(row.modelData.date, row.index)
                    font.weight: row.index === 0 ? Theme.wBold : Theme.wRegular
                }
                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    width: ds.iconSize
                    height: ds.iconSize
                    name: W.icon(row.modelData.code, true)
                    glyph: W.glyph(row.modelData.code, true)
                    size: ds.iconSize
                    filled: true
                    color: row.rain ? Theme.dataColor(1) : Theme.fg
                }
                Label {
                    width: ds.popW
                    anchors.verticalCenter: parent.verticalCenter
                    text: row.rain ? W.num(row.modelData.pop) + "%" : ""
                    color: Theme.dataColor(1)
                    font.pixelSize: Theme.fsCaption
                    font.weight: Theme.wMedium
                    font.features: { "tnum": 1 }
                }
                Label {
                    width: ds.tempW
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: Text.AlignRight
                    dim: true
                    text: W.deg(row.modelData.min)
                    font.features: { "tnum": 1 }
                }
                Item {
                    id: track
                    width: Math.max(40, ds.width - ds.nameW - ds.iconSize - ds.popW - 2 * ds.tempW - 5 * Theme.gap)
                    height: ds.rowH
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width
                        height: 5
                        radius: 2.5
                        color: Qt.alpha(Theme.outline, 0.35)
                    }
                    // The day's range on the week's scale, cool to warm along it (the scale's colours, not the day's).
                    Rectangle {
                        id: range
                        anchors.verticalCenter: parent.verticalCenter
                        x: ds.pos(row.modelData.min, track.width)
                        width: Math.max(5, ds.pos(row.modelData.max, track.width) - x)
                        height: 5
                        radius: 2.5
                        gradient: Gradient {
                            orientation: Gradient.Horizontal
                            GradientStop { position: 0; color: Qt.tint(Theme.dataColor(1), Qt.alpha(Theme.dataColor(3), (row.modelData.min - ds.lo) / Math.max(1, ds.hi - ds.lo))) }
                            GradientStop { position: 1; color: Qt.tint(Theme.dataColor(1), Qt.alpha(Theme.dataColor(3), (row.modelData.max - ds.lo) / Math.max(1, ds.hi - ds.lo))) }
                        }
                    }
                    // Today: where the temperature is now, on the same scale.
                    Rectangle {
                        visible: row.index === 0 && ds.now !== null && W.has(ds.now.temp)
                        anchors.verticalCenter: parent.verticalCenter
                        x: Math.max(0, Math.min(track.width, ds.pos(ds.now ? ds.now.temp : 0, track.width))) - width / 2
                        width: 9
                        height: 9
                        radius: 4.5
                        color: Theme.fg
                        border.width: 2
                        border.color: Theme.surface
                    }
                }
                Label {
                    width: ds.tempW
                    anchors.verticalCenter: parent.verticalCenter
                    text: W.deg(row.modelData.max)
                    font.weight: Theme.wMedium
                    font.features: { "tnum": 1 }
                }
            }
        }
    }
}
