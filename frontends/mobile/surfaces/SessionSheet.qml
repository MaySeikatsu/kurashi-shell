import QtQuick
import "../core"
import "../components"
import "../parts"
import "../state"

// Lock, suspend, log out, restart, shut down: whole rows on a sheet from the foot. All but the lock ask for a second
// press within three seconds, and the daemon refuses them without it.
Sheet {
    id: sheet
    st: Nav.session
    title: I18n.tr("action.session.menu")
    full: false
    Item {
        id: body
        implicitHeight: col.implicitHeight
        property int armed: -1
        property string errText: ""
        Watch { doc: "svc.session" }
        readonly property bool gated: (Store.docs["svc.session"] || ({})).available === false
        Timer { interval: 3000; running: body.armed >= 0; onTriggered: body.armed = -1 }
        readonly property var entries: [
            { action: "session.lock", label: "action.session.lock", icon: "lock", glyph: "⚿", ask: "" },
            { action: "session.suspend", label: "action.session.suspend", icon: "bedtime", glyph: "☾", ask: "frontend.session.confirm.suspend" },
            { action: "session.logout", label: "action.session.logout", icon: "logout", glyph: "⇥", ask: "frontend.session.confirm.logout" },
            { action: "session.reboot", label: "action.session.reboot", icon: "restart_alt", glyph: "↻", ask: "frontend.session.confirm.reboot" },
            { action: "session.poweroff", label: "action.session.poweroff", icon: "power_settings_new", glyph: "⏻", ask: "frontend.session.confirm.poweroff" }
        ]
        function run(i) {
            var e = entries[i]
            if (gated) return
            errText = ""
            if (e.ask !== "" && armed !== i) { armed = i; return }
            armed = -1
            Store.act(e.action, e.ask !== "" ? { confirm: true } : {}, function (d, err) { if (err) body.errText = Nav.errorText(err); else Nav.closeAll() })
        }
        Column {
            id: col
            x: sheet.side
            width: parent.width - 2 * sheet.side
            spacing: 6
            Label {
                visible: body.gated || body.errText !== ""
                width: parent.width
                wrapMode: Text.WordWrap
                bottomPadding: 6
                color: body.errText !== "" ? Theme.error : Theme.dim
                text: body.errText !== "" ? body.errText : I18n.tr("frontend.session.unavailable")
            }
            Repeater {
                model: body.entries.length
                delegate: TouchButton {
                    required property int index
                    readonly property var e: body.entries[index]
                    width: col.width
                    implicitHeight: (sheet.cls === "narrow" ? Touch.row : Touch.key) + Theme.shadowDy
                    round: false
                    tone: body.armed === index ? "accent" : "plain"
                    icon: e.icon; glyph: e.glyph
                    text: I18n.tr(body.armed === index ? e.ask : e.label)
                    enabled: !body.gated && Store.connected
                    onClicked: body.run(index)
                }
            }
        }
    }
}
