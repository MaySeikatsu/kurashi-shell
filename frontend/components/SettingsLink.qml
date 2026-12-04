import QtQuick
import "../core"
import "island"

// "Settings for this" (W102, docs/ux/settings-rework.md §4): a card's way to its own page in Settings — the page, or one
// setting's row (`key` wins). The card closes first, as the appearance menu's link does, so Settings is not opened under it.
// The one place a card links to Settings; the page ids come from the schema's catalogue.
KeyButton {
    id: sl
    property string page: ""
    property string key: ""
    side: 28
    icon: "settings"
    iconSize: Theme.fs + 4
    a11y: I18n.tr("action.settings.open")
    onClicked: {
        const args = sl.key !== "" ? { key: sl.key } : { page: sl.page }
        Store.act("ui.close", {}, function () { Store.act("settings.open", args) })
    }
}
