import QtQuick
import "../core"

// Why a control has no effect now, in one line, with the link to the setting that decides it ("Only applies while Night light
// is on. → open"). A row says its own (SettingRow); a card whose rows all wait for the same thing says it once (SettingsPages).
Row {
    id: rl
    // {kind, text, key} (Store.inertReasons)
    property var reason: ({})
    property real maxWidth: 400
    signal openKey(string key)
    spacing: Theme.gap
    Label {
        anchors.verticalCenter: parent.verticalCenter
        width: Math.min(implicitWidth, rl.maxWidth - (link.visible ? link.width + Theme.gap : 0))
        wrapMode: Text.WordWrap
        dim: true
        font.pixelSize: Theme.fs - 2
        text: (rl.reason.kind === "pending" ? "↻ " : "⊘ ") + (rl.reason.text || "")
    }
    LinkText {
        id: link
        anchors.verticalCenter: parent.verticalCenter
        visible: !!rl.reason.key
        text: I18n.tr("settings.ui.open")
        onActivated: rl.openKey(rl.reason.key)
    }
}
