import QtQuick
import qs.core
import "../Anki.js" as A

// Day mark (W101; K28 slot `clock.expanded.daymark`, docs/ux/anki.md "The clock's month"): a small square under each day
// of the clock's month that had Anki reviews (`mod.anki.days[date]`), as deep as the day's count against 100, in the
// review green; nothing for a day without. The count is said in words to a screen reader. The host gives `date`.
Item {
    id: mark
    // The day this mark is under (yyyy-mm-dd), from the clock's month.
    property string date: ""
    required property var i18n
    required property var theme
    required property var store

    Watch { doc: "mod.anki"; active: mark.visible }
    readonly property var days: (Store.docs["mod.anki"] || {}).days || ({})
    readonly property int n: date !== "" ? (days[date] || 0) : 0

    implicitWidth: n > 0 ? 10 : 0
    implicitHeight: 10
    Accessible.role: Accessible.StaticText
    Accessible.name: n > 0 ? A.fill(I18n.tr("mod-anki.ui.daymark"), { n: n }) : ""

    Rectangle {
        visible: mark.n > 0
        anchors.centerIn: parent
        width: 6
        height: 6
        radius: 1
        color: Qt.alpha(Theme.dataColor(2), 0.3 + 0.7 * Math.min(1, mark.n / 100))
    }
}
