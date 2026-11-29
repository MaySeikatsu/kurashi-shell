import QtQuick
import qs.core
import "../ScreenTime.js" as S

// Day mark (W104; K28 slot `clock.expanded.daymark`, off by default: `mods.screentime.daymarks`): a short bar under each
// day of the clock's month, as long as that day's screen time against eight hours, in the accent; nothing for a day
// without. Said in words to a screen reader. The host gives `date`.
// W110 (docs/MODS.md "Day marks"): the setting is named as `setting` (the clock card's switch), `marksOn` says whether it
// is on, and the legend calls it "Screen time", beside a sample bar (`legend`).
Item {
    id: mark
    readonly property string setting: "mods.screentime.daymarks"
    readonly property var cfg: (Store.docs["config"] || {}).values || ({})
    readonly property bool marksOn: (cfg[setting] || {}).value === true
    readonly property string label: I18n.tr("mod-screentime.ui.daymark.legend")
    property bool legend: false
    Watch { doc: "mod.screentime"; active: mark.visible && mark.marksOn && !mark.legend }
    readonly property var marks: (Store.docs["mod.screentime"] || {}).daymarks || ({})
    // The day under which the mark stands (yyyy-mm-dd), handed by the clock's month.
    property string date: ""
    required property var store
    required property var theme
    required property var i18n
    readonly property int minutes: legend ? 300 : (marksOn && date !== "" ? (marks[date] || 0) : 0)

    implicitWidth: minutes > 0 ? 12 : 0
    implicitHeight: 10
    Accessible.role: Accessible.StaticText
    Accessible.name: !legend && minutes > 0 ? S.fill(I18n.tr("mod-screentime.ui.daymark"), { t: S.spoken(minutes * 60000, I18n.tr) }) : ""

    Rectangle {
        visible: mark.minutes > 0
        anchors.centerIn: parent
        width: 12
        height: 3
        radius: 1.5
        color: Qt.alpha(Theme.outline, 0.4)
        Rectangle {
            width: Math.max(2, parent.width * Math.min(1, mark.minutes / 480))
            height: parent.height
            radius: 1.5
            color: Theme.accent
        }
    }
}
