import QtQuick
import "../core"
import "../components"
import "../parts"
import "../state"

// The open windows, over everything: one row of cards, "Close all" and Home.
Sheet {
    id: sheet
    st: Nav.tasks
    title: I18n.tr("mobile.tasks")
    Item {
        id: body
        readonly property bool two: sheet.cls === "wide" || sheet.cls === "deck"
        property string errText: ""
        property bool clearing: false
        MouseArea { anchors.fill: parent; onClicked: Nav.closeAll() }
        TaskRow {
            id: row
            width: parent.width
            height: keys.y - 8
            live: Nav.tasks.up
            first: Screens.roles.main || Screens.roles.companion
            side: sheet.side
            cardW: sheet.cls === "narrow" ? Math.min(300, Math.round(width * 0.7)) : sheet.cls === "deck" ? 220 : 340
            cardH: Math.min(height - 8, sheet.cls === "narrow" ? Math.round(cardW * 1.67) : sheet.cls === "deck" ? 260 : 300)
            onNoneChanged: if (none && body.clearing) Nav.home()
            onMenu: (win, card) => menu.show(card.name, AppMenu.task(win, function (t) { body.errText = t }), card)
        }
        Label { visible: body.errText !== ""; anchors.horizontalCenter: parent.horizontalCenter; y: keys.y - height - 4; color: Theme.error; text: body.errText }
        Row {
            id: keys
            anchors.horizontalCenter: parent.horizontalCenter
            y: parent.height - height - 8
            spacing: Theme.pad
            TouchButton { visible: !row.none; width: Math.max(120, implicitWidth); text: I18n.tr("mobile.tasks.close_all"); icon: "clear_all"; glyph: "✕"; onClicked: { body.clearing = true; row.closeAll() } }
            TouchButton { width: Math.max(120, implicitWidth); text: I18n.tr("mobile.home"); icon: "home"; glyph: "⌂"; onClicked: Nav.home() }
        }
        HoldMenu { id: menu }
    }
}
