import QtQuick
import qs.core
import qs.kit

// The handwriting mod's bar widget (K102): a pen; a click opens the panel, a second one puts it away. Nothing runs behind
// it: it watches no document of its own and draws once.
ModWidget {
    id: w
    onActivated: Store.act("mod.panel.open", { id: "handwriting", panel: "handwriting" })
    Accessible.name: I18n.tr("mods.handwriting.widget")
    Icon { anchors.centerIn: parent; name: "draw"; glyph: "✎" }
}
