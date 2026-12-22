import QtQuick
import qs.core
import qs.components

// The pond's bar module (`widget:pond`): one button that opens it (`panel:pond`).
Item {
    id: w
    required property var store
    required property var theme
    required property var i18n
    property bool vertical: false
    property bool compact: false
    property real room: 100000
    implicitWidth: Theme.barH
    implicitHeight: Theme.barH
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: I18n.tr("mod-mizukagami.open")
    Accessible.onPressAction: open()
    function open() { Store.act("mod.panel.open", { id: "mizukagami", panel: "pond" }) }
    Keys.onReturnPressed: open()
    Keys.onEnterPressed: open()
    Keys.onSpacePressed: open()
    Icon {
        anchors.centerIn: parent
        name: "water_drop"
        glyph: "≈"
    }
    // Where the host cannot show the windows live the pond shows them as last seen. Those pictures live as long as somebody
    // subscribes, and are taken anew when the pointer comes to the bar (docs/ux/hover-previews.md).
    Host { id: host }
    Watch { doc: "svc.previews"; active: w.visible && !host.canLive }
    HoverHandler { enabled: !host.canLive; onHoveredChanged: if (hovered) Store.act("preview.refresh") }
    TapHandler { onTapped: w.open() }
}
