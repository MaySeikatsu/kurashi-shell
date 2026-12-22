import QtQuick
import qs.core
import qs.kit
import qs.components.bar
import "ScreenTime.js" as S

// One app's time (W104, docs/ux/screen-time.md): its icon and name (the desktop entry's, through the shell's window-list
// chain), a bar as long as its time against the list's first, in its colour when it is one of the week's top four, and
// the time; the name stands inside the bar (session 38). `showId` puts the app id under the name (what a limit names). A limit shows as a chip, warm once reached.
Item {
    id: row
    property string app: ""
    property real ms: 0
    property real maxMs: 1
    property int rank: 0
    property int limitMin: 0
    property bool showId: false
    property bool selected: false
    property int iconSize: Math.round(Theme.iconSize * 1.05)
    AppName { id: named; app: row.app }
    readonly property var entry: named.entry
    readonly property string name: named.name
    readonly property color ink: row.rank > 0 ? Theme.dataColor(row.rank) : Qt.alpha(Theme.dim, 0.7)
    readonly property bool over: row.limitMin > 0 && row.ms >= row.limitMin * 60000
    implicitHeight: Math.max(row.iconSize, col.implicitHeight) + Theme.xs * 2
    Accessible.role: Accessible.ListItem
    Accessible.name: row.name + ", " + S.spoken(row.ms, I18n.tr)
        + (row.limitMin > 0 ? ", " + S.fill(I18n.tr("mod-screentime.ui.limit.say"), { t: S.spoken(row.limitMin * 60000, I18n.tr) }) : "")

    Rectangle {
        anchors.fill: parent
        radius: Theme.rSm
        visible: row.selected
        color: Qt.alpha(Theme.accent, 0.12)
    }
    AppIcon {
        id: icon
        x: Theme.xs
        anchors.verticalCenter: parent.verticalCenter
        width: row.iconSize
        height: row.iconSize
        appId: row.app === "?" ? "" : row.app
        entry: row.entry
    }
    Column {
        id: col
        anchors.left: icon.right
        anchors.leftMargin: Theme.gap
        anchors.right: time.left
        anchors.rightMargin: Theme.gap
        anchors.verticalCenter: parent.verticalCenter
        spacing: 3
        // The time as a thick bar with the name inside it (session 38, the user: "thicken the lines and integrate the
        // name into the line"): the track is the list's first app's time, the fill this one's, in its colour.
        Item {
            id: bar
            width: parent.width
            height: Math.max(22, Math.round(Theme.fsLabel * 1.75))
            Rectangle {
                anchors.fill: parent
                radius: Theme.rSm
                color: Qt.alpha(Theme.outline, 0.16)
            }
            Rectangle {
                width: Math.max(bar.height / 2, bar.width * Math.min(1, row.ms / Math.max(1, row.maxMs)))
                height: parent.height
                radius: Theme.rSm
                color: Qt.alpha(row.over ? Theme.warning : row.ink, row.rank > 0 || row.over ? 0.55 : 0.35)
            }
            Row {
                x: Theme.gap
                width: parent.width - 2 * Theme.gap
                anchors.verticalCenter: parent.verticalCenter
                spacing: Theme.xs + 2
                Text {
                    id: label
                    width: Math.min(implicitWidth, parent.width - (chip.visible ? chip.width + Theme.xs + 2 : 0))
                    elide: Text.ElideRight
                    text: row.name
                    color: Theme.fg
                    font.pixelSize: Theme.fsLabel
                    font.weight: row.rank > 0 ? Theme.wMedium : Font.Normal
                    font.family: Theme.fam(text, Theme.families)
                }
                Chip {
                    id: chip
                    visible: row.limitMin > 0
                    anchors.verticalCenter: label.verticalCenter
                    text: S.short(row.limitMin * 60000, I18n.tr)
                    fg: row.over ? Theme.warning : Theme.dim
                }
            }
        }
        Label {
            visible: row.showId && row.app !== "?"
            width: parent.width
            elide: Text.ElideMiddle
            text: row.app
            color: Theme.dim
            font.pixelSize: Theme.fsCaption
        }
    }
    Label {
        id: time
        anchors.right: parent.right
        anchors.rightMargin: Theme.xs
        anchors.verticalCenter: parent.verticalCenter
        text: S.short(row.ms, I18n.tr)
        color: Theme.dim
        font.pixelSize: Theme.fsLabel
        font.features: ({ "tnum": 1 })
    }
}
