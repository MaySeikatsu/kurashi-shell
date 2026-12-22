import QtQuick
import "../core"
import "../components"
import "../state"

// What one locked screen shows: the clock, how many notices wait (never what they say), the secret as dots, the
// daemon's message, and the keys.
FocusScope {
    id: v
    property var lock: null
    property bool keyed: true
    property string output: ""
    readonly property string cls: Screens.classOf(width, height)
    readonly property var inset: Screens.insetsOf(output)
    readonly property bool two: keyed && (cls === "wide" || cls === "large" || cls === "deck")
    readonly property int unread: Number((Store.docs["svc.notifications"] || ({})).unread) || 0
    focus: true
    readonly property alias pad: keys
    function claim() { if (keyed && lock) lock.pad = keys }
    onKeyedChanged: claim()             // (the surface learns its screen after it was made)
    Keys.onPressed: event => { v.lock.key(event); event.accepted = true }
    Loader { active: Theme.texShell; anchors.fill: parent; sourceComponent: Relief { anchors.fill: parent } }
    onOutputChanged: Register.add("lock:" + output, v)
    Component.onCompleted: { Register.add("lock:" + output, v); claim(); forceActiveFocus() }
    Component.onDestruction: { if (lock.pad === keys) lock.pad = null; Register.drop(v) }
    Item {
        id: area
        x: v.inset.left + 16
        y: v.inset.top + 12
        width: v.width - v.inset.left - v.inset.right - 32
        height: v.height - v.inset.top - v.inset.bottom - 28
        readonly property real colW: v.two ? (width - Theme.pad * 2) / 2 : width
        Column {
            id: head
            width: v.keyed ? area.colW : area.width
            y: v.two || !v.keyed ? Math.max(0, (area.height - height) / 2) : Math.max(8, (keyCol.y - height) * 0.42)
            spacing: Theme.gap
            ClockBlock {
                width: parent.width
                centred: !v.two
                digits: (v.cls === "deck" ? 3 : v.cls === "large" ? 6 : 4) * Theme.fsTitle
            }
            Label {
                visible: v.unread > 0
                width: parent.width
                horizontalAlignment: v.two ? Text.AlignLeft : Text.AlignHCenter
                text: I18n.tr(v.unread === 1 ? "mobile.lock.notice" : "mobile.lock.notices").replace("{n}", v.unread)
            }
        }
        Column {
            id: keyCol
            visible: v.keyed
            x: area.width - width
            width: area.colW
            y: v.two ? Math.max(0, (area.height - height) / 2) : area.height - height
            spacing: 6
            // The secret: a dot for each letter, or the words of a question that may be seen.
            Item {
                width: parent.width
                height: 34
                Row {
                    anchors.centerIn: parent
                    visible: !v.lock.echo
                    spacing: 8
                    Repeater {
                        model: Math.min(18, v.lock.secret.length)
                        delegate: Rectangle { width: 11; height: 11; radius: 5.5; color: Theme.fg }
                    }
                }
                Rectangle {
                    visible: v.lock.secret.length === 0 || v.lock.echo
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: parent.height - 4
                    width: Math.min(200, parent.width * 0.6)
                    height: 2
                    color: v.lock.wrong ? Theme.error : Theme.outline
                }
                Label { anchors.centerIn: parent; visible: v.lock.echo; width: Math.min(implicitWidth, parent.width); elide: Text.ElideLeft; font.pixelSize: Theme.fsTitle; text: v.lock.secret }
            }
            Label {
                id: msg
                width: parent.width
                height: Math.max(implicitHeight, Theme.fs * 1.5)
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                color: v.lock.wrong || !Store.connected ? Theme.error : Theme.dim
                text: v.lock.message
                Accessible.role: Accessible.AlertMessage
                Accessible.name: text
            }
            KeyPad {
                id: keys
                width: parent.width
                both: true
                walks: false            // (the lock moves the mark: LockScreen.key)
                mode: v.lock.mode
                onModeChanged: v.lock.mode = mode
                keyH: pad ? Math.max(44, Math.min(56, Math.floor((area.height - 34 - msg.height - 12 - 4 * gap - 4) / 5)))
                    : Math.max(44, Math.min(52, Math.floor((area.height - 34 - msg.height - 12) / 4) - gap))
                inert: v.lock.inert
                goName: I18n.tr("mobile.keys.unlock")
                onTyped: t => v.lock.secret += t
                onErased: v.lock.secret = v.lock.secret.slice(0, -1)
                onCleared: v.lock.secret = ""
                onDone: v.lock.submit()
            }
        }
    }
}
