import QtQuick
import qs.core
import qs.components
import "Weather.js" as W

// The hourly strip (W110, docs/ux/weather.md "Design"): one readable row — per hour its time, the sky's icon, the
// temperature, and the chance of rain under it in the rain colour where it is worth a word (≥ 10 %, as iOS does), so the
// hours that may rain stand out without a legend row. Whole columns only: the column width is fitted so the strip's
// edge never cuts an hour in half; the rest scrolls (wheel, Left/Right, a drag) and rests on whole columns, and a hairline
// under the strip shows which of the 24 hours are in view (no fade: a faded hour is a cut one). The day's first hour after
// midnight names its weekday. `fixed` (the desk card) shows the first columns that fit
// and does not scroll or take the keyboard.
Item {
    id: hs
    property var hours: []
    property bool fixed: false
    property string locale: "en"
    // The column's width the strip aims for; the real one fills the strip with whole columns.
    property int want: Math.max(46, Theme.fs * 4)
    readonly property int fits: Math.max(1, Math.floor(width / want))
    readonly property int shownCount: fixed ? Math.min(hours.length, fits) : hours.length
    readonly property real colW: hours.length > 0 ? width / Math.min(fits, hours.length) : want
    readonly property int iconSize: Theme.fs + 9
    readonly property int rowGap: Theme.xs
    readonly property bool scrolls: !fixed && shownCount > fits
    readonly property int barH: scrolls ? 2 + rowGap : 0
    implicitHeight: 2 * capM.implicitHeight + iconSize + bodyM.implicitHeight + 3 * rowGap + 2 + barH

    // (one line of each row's type, so every column lines up whatever its text)
    Label { id: capM; visible: false; font.pixelSize: Theme.fsCaption; text: "00:00" }
    Label { id: bodyM; visible: false; text: "0°" }

    function weekday(iso) {
        var t = W.ymd(iso)
        if (!t) return ""
        var dow = new Date(t[0], t[1] - 1, t[2]).getDay()
        return Qt.locale(hs.locale).dayName(dow === 0 ? 7 : dow, Locale.ShortFormat)
    }
    function spoken(h, i) {
        var parts = [i === 0 ? I18n.tr("mod-weather.now") : W.hm(h.t), W.deg(h.temp), I18n.tr("mod-weather.condition." + h.code)]
        if (W.has(h.pop)) parts.push(W.fill(I18n.tr("mod-weather.a11y.rain"), { pop: W.num(h.pop) }))
        return parts.join(", ")
    }

    Flickable {
        id: strip
        width: hs.width
        height: hs.height - hs.barH
        clip: true
        onMovementEnded: step(0)
        interactive: !hs.fixed
        activeFocusOnTab: !hs.fixed
        flickableDirection: Flickable.HorizontalFlick
        contentWidth: hs.shownCount * hs.colW
        contentHeight: height
        boundsBehavior: Flickable.StopAtBounds
        Accessible.role: Accessible.List
        Accessible.name: I18n.tr("mod-weather.hours")
        // A key moves one column; the strip rests on whole columns.
        function step(n) {
            var max = Math.max(0, contentWidth - width)
            contentX = Math.max(0, Math.min(max, Math.round(contentX / hs.colW + n) * hs.colW))
        }
        Keys.onLeftPressed: step(-1)
        Keys.onRightPressed: step(1)
        WheelHandler {
            enabled: !hs.fixed
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            onWheel: function (event) {
                var d = event.angleDelta.y !== 0 ? event.angleDelta.y : event.angleDelta.x
                if (Math.abs(d) >= 120) strip.step(d > 0 ? -1 : 1)
                else strip.contentX = Math.max(0, Math.min(Math.max(0, strip.contentWidth - strip.width), strip.contentX - d / 2))
            }
        }
        Row {
            Repeater {
                model: hs.hours.slice(0, hs.shownCount)
                Item {
                    id: col
                    required property var modelData
                    required property int index
                    readonly property bool midnight: index > 0 && W.hm(modelData.t) === "00:00"
                    readonly property bool rain: W.rainWorthShowing(modelData.pop)
                    width: hs.colW
                    height: strip.height
                    Accessible.role: Accessible.ListItem
                    Accessible.name: hs.spoken(modelData, index)
                    // The day changes: a hairline before the column, and its weekday instead of 00:00.
                    Rectangle {
                        visible: col.midnight
                        x: 0
                        y: hs.rowGap
                        width: 1
                        height: parent.height - 2 * hs.rowGap
                        color: Qt.alpha(Theme.outline, 0.5)
                    }
                    Column {
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: hs.rowGap
                        Label {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: col.index === 0 ? I18n.tr("mod-weather.now") : col.midnight ? hs.weekday(col.modelData.t) : W.hm(col.modelData.t)
                            dim: col.index !== 0 && !col.midnight
                            font.pixelSize: Theme.fsCaption
                            font.weight: col.index === 0 || col.midnight ? Theme.wBold : Theme.wRegular
                            font.features: { "tnum": 1 }
                        }
                        Icon {
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: hs.iconSize
                            height: hs.iconSize
                            name: W.icon(col.modelData.code, col.modelData.is_day)
                            glyph: W.glyph(col.modelData.code, col.modelData.is_day)
                            size: hs.iconSize
                            filled: true
                            color: col.rain ? Theme.dataColor(1) : Theme.fg
                        }
                        Label {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: W.deg(col.modelData.temp)
                            font.weight: Theme.wMedium
                            font.features: { "tnum": 1 }
                        }
                        // The chance of rain where it is worth a word; an empty line elsewhere keeps the row's rhythm.
                        Label {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: col.rain ? W.num(col.modelData.pop) + "%" : " "
                            color: Theme.dataColor(1)
                            font.pixelSize: Theme.fsCaption
                            font.weight: Theme.wMedium
                            font.features: { "tnum": 1 }
                        }
                    }
                }
            }
        }
        FocusRing { anchors.fill: parent; shown: strip.activeFocus; corner: Theme.rSm }
    }
    // Which hours are in view: a hairline track the strip's width, its thumb the window on the 24 hours.
    Rectangle {
        visible: hs.scrolls
        y: hs.height - 2
        width: hs.width
        height: 2
        radius: 1
        color: Qt.alpha(Theme.outline, 0.3)
        Rectangle {
            x: strip.contentWidth > 0 ? strip.contentX / strip.contentWidth * parent.width : 0
            width: strip.contentWidth > 0 ? strip.width / strip.contentWidth * parent.width : 0
            height: 2
            radius: 1
            color: Theme.dim
        }
    }
}
