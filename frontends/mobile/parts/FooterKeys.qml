import QtQuick
import "../core"
import "../components"
import "../state"

// The shell's own keys at the foot of the shade: everything a gesture does has a button here.
Column {
    id: f
    spacing: 4
    property string errText: ""
    Watch { doc: "svc.session" }
    readonly property bool session: (Store.docs["svc.session"] || ({})).available === true
    function send(action, args, shut) {
        errText = ""
        Store.act(action, args, function (d, e) { if (e) f.errText = Nav.errorText(e); else if (shut) Nav.closeAll() })
    }
    Label { visible: f.errText !== ""; width: f.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; color: Theme.error; font.pixelSize: Theme.fsCaption; text: f.errText }
    Row {
        width: f.width
        spacing: Theme.gap
        readonly property real cell: (width - 4 * spacing) / 5
        TouchButton { width: parent.cell; stacked: true; icon: "home"; glyph: "⌂"; text: I18n.tr("mobile.home"); onClicked: Nav.home() }
        TouchButton { width: parent.cell; stacked: true; icon: "layers"; glyph: "❐"; text: I18n.tr("mobile.tasks"); onClicked: Nav.openTasks() }
        TouchButton { width: parent.cell; stacked: true; icon: "lock"; glyph: "⚿"; text: I18n.tr("island.quick.session.lock"); why: f.session ? "" : I18n.tr("frontend.session.unavailable"); onClicked: f.send("session.lock", {}, true) }
        TouchButton { width: parent.cell; stacked: true; icon: "settings"; glyph: "⚙"; text: I18n.tr("mobile.settings"); onClicked: f.send("settings.open", {}, true) }
        TouchButton { width: parent.cell; stacked: true; icon: "power_settings_new"; glyph: "⏻"; text: I18n.tr("mobile.power"); onClicked: f.send("session.menu", {}, false) }
    }
}
