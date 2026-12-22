import QtQuick
import qs.core
import qs.kit

// Anki's three counts (W101): new, learning, review, in Anki's own order and colours — new cool, learning red, review
// green, as the theme's data colours — the current card's kind underlined, as Anki's reviewer does. Each says its kind to
// a screen reader; a colour is never the only sign (the order is Anki's, the names are in the accessible text).
Row {
    id: c
    property var counts: ({})
    property string current: ""
    property real size: Theme.fs
    spacing: Math.round(size * 0.7)
    Accessible.role: Accessible.StaticText
    Accessible.name: ["new", "learn", "review"].map(function (k) {
        return I18n.tr("mod-anki.ui.kind." + k) + " " + (c.counts[k] || 0)
    }).join(", ")

    Repeater {
        model: [{ k: "new", i: 1 }, { k: "learn", i: 4 }, { k: "review", i: 2 }]
        Label {
            required property var modelData
            text: String(c.counts[modelData.k] || 0)
            color: Theme.dataColor(modelData.i)
            font.pixelSize: c.size
            font.weight: c.current === modelData.k ? Theme.wBold : Theme.wMedium
            font.underline: c.current === modelData.k
            font.features: ({ "tnum": 1 })
        }
    }
}
