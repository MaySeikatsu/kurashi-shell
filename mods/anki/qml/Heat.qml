import QtQuick
import qs.core

// Days with reviews as a strip of weeks (W101, the Review Heatmap's picture): a column per week, Monday on top, the newest
// week at the end; a day's square as deep as its count against the busiest day shown (four steps), an empty outline for
// a day without. Drawn once from the document (`days`: {date: count}); nothing moves (Ma).
Item {
    id: h
    property var days: ({})
    property string today: ""
    property int weeks: 26
    readonly property real cell: Math.max(4, Math.min(12, Math.floor((width - (weeks - 1) * 2) / weeks)))
    readonly property var grid: build()
    implicitHeight: 7 * cell + 6 * 2
    height: implicitHeight
    Accessible.role: Accessible.StaticText
    Accessible.name: I18n.tr("mod-anki.ui.heat")

    function build() {
        if (!h.today) return []
        var t = new Date(h.today + "T12:00:00")
        var dow = (t.getDay() + 6) % 7
        var start = new Date(t.getTime() - ((h.weeks - 1) * 7 + dow) * 86400000)
        var max = 1
        for (var k in h.days) max = Math.max(max, h.days[k])
        var out = []
        for (var i = 0; i < h.weeks * 7; i++) {
            var day = new Date(start.getTime() + i * 86400000)
            if (day > t) break
            var key = Qt.formatDate(day, "yyyy-MM-dd")
            var n = h.days[key] || 0
            out.push({ col: Math.floor(i / 7), row: i % 7, level: n === 0 ? 0 : Math.min(4, Math.ceil(4 * n / max)) })
        }
        return out
    }

    Repeater {
        model: h.grid
        Rectangle {
            required property var modelData
            x: modelData.col * (h.cell + 2)
            y: modelData.row * (h.cell + 2)
            width: h.cell
            height: h.cell
            radius: Math.min(2, h.cell / 4)
            color: modelData.level === 0 ? "transparent" : Qt.alpha(Theme.dataColor(2), 0.2 + 0.2 * modelData.level)
            border.width: modelData.level === 0 ? 1 : 0
            border.color: Qt.alpha(Theme.outline, 0.5)
        }
    }
}
