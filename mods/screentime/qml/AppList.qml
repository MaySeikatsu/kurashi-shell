import QtQuick
import qs.core
import qs.kit
import "ScreenTime.js" as S

// The apps of a day or a week by time (W104), the week's top four in their colours, the rest summed on one line. One
// keyboard stop: Up and Down move along it (each app said with its time), Return or a click opens the app's limits
// (`limits`: Off, 30 min, 1 h, 2 h — `screentime.limit`), Esc closes them. Empty: said so.
FocusScope {
    id: list
    property var apps: []
    property real others: 0
    property bool limits: false
    property int current: -1
    property int open: -1
    readonly property var ranked: ((Store.docs["mod.screentime"] || {}).week || {}).top || []
    implicitHeight: col.implicitHeight
    activeFocusOnTab: apps.length > 0
    Accessible.role: Accessible.List
    Accessible.name: I18n.tr("mod-screentime.ui.apps")
    Keys.onUpPressed: list.current = Math.max(0, list.current - 1)
    Keys.onDownPressed: list.current = Math.min(list.apps.length - 1, list.current + 1)
    Keys.onReturnPressed: if (list.limits && list.current >= 0) list.open = list.open === list.current ? -1 : list.current
    Keys.onEscapePressed: function (e) { if (list.open >= 0) { list.open = -1; e.accepted = true } else e.accepted = false }
    onActiveFocusChanged: if (activeFocus && current < 0 && apps.length) current = 0
    onAppsChanged: { if (current >= apps.length) current = apps.length - 1; open = -1 }

    function setLimit(app, minutes) {
        Store.act("screentime.limit", { app: app, minutes: minutes }, function () {})
        list.open = -1
    }

    Column {
        id: col
        width: list.width
        spacing: 2
        Text {
            visible: list.apps.length === 0
            text: I18n.tr("mod-screentime.ui.empty")
            color: Theme.dim
            font.pixelSize: Theme.fsLabel
            font.family: Theme.fam(text, Theme.families)
        }
        Repeater {
            model: list.apps
            Column {
                id: entry
                required property var modelData
                required property int index
                width: col.width
                AppRow {
                    id: arow
                    width: parent.width
                    app: entry.modelData.app
                    ms: entry.modelData.ms
                    maxMs: list.apps.length ? list.apps[0].ms : 1
                    rank: S.rank(entry.modelData.app, list.ranked)
                    limitMin: entry.modelData.limit_min || 0
                    showId: list.open === entry.index
                    selected: list.activeFocus && list.current === entry.index
                    Accessible.focused: selected
                    TapHandler {
                        enabled: list.limits
                        onTapped: { list.current = entry.index; list.open = list.open === entry.index ? -1 : entry.index; list.forceActiveFocus() }
                    }
                    HoverHandler { enabled: list.limits; cursorShape: Qt.PointingHandCursor }
                }
                Row {
                    visible: list.open === entry.index
                    leftPadding: Theme.iconSize + Theme.gap * 2
                    spacing: Theme.xs + 2
                    bottomPadding: Theme.xs
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: I18n.tr("mod-screentime.ui.limit")
                        color: Theme.dim
                        font.pixelSize: Theme.fsCaption
                        font.family: Theme.fam(text, Theme.families)
                    }
                    Repeater {
                        model: [0, 30, 60, 120]
                        Button {
                            required property var modelData
                            label: modelData === 0 ? I18n.tr("mod-screentime.ui.limit.off") : S.short(modelData * 60000, I18n.tr)
                            primary: (entry.modelData.limit_min || 0) === modelData
                            onClicked: list.setLimit(entry.modelData.app, modelData)
                        }
                    }
                }
            }
        }
        Text {
            visible: list.others > 0
            text: S.fill(I18n.tr("mod-screentime.ui.others"), { t: S.short(list.others, I18n.tr) })
            color: Theme.dim
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
        }
    }
    FocusRing { anchors.fill: parent; anchors.margins: -2; shown: list.activeFocus && list.current < 0; corner: Theme.rSm }
}
