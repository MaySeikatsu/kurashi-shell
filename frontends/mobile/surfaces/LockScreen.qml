import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"
import "../components"
import "../parts"
import "../state"

// The session lock for touch (docs/ux/mobile.md "Lock"). The daemon owns the lock: this mirrors `runtime.lock` and hands
// it the secret; only its word unlocks, and a lost daemon leaves the session locked. The keys stand on the screen the
// shell lives on, the other shows the clock. The secret is a string here only until it is sent, cleared first.
Item {
    id: root
    readonly property var st: Store.docs["runtime.lock"] || ({})
    readonly property bool locked: st.locked === true
    property double deadline: 0
    property int remainingMs: 0
    Watch { doc: "runtime.lock" }
    Watch { doc: "svc.clock"; active: root.locked }
    Watch { doc: "svc.notifications"; active: root.locked }
    property string secret: ""
    property string mode: "digits"
    onLockedChanged: { secret = ""; mode = "digits" }
    onStChanged: {
        deadline = st.retry_in_ms > 0 ? Date.now() + st.retry_in_ms : 0
        remainingMs = st.retry_in_ms > 0 ? st.retry_in_ms : 0
    }
    Timer {
        interval: 1000; repeat: true; running: root.locked && root.deadline > 0
        onTriggered: {
            var left = root.deadline - Date.now()
            if (left <= 0) { root.deadline = 0; root.remainingMs = 0 } else root.remainingMs = left
        }
    }
    readonly property bool waiting: remainingMs > 0
    readonly property bool busy: st.busy === true
    readonly property bool inert: waiting || busy || !Store.connected
    readonly property bool wrong: waiting || !!st.message_key || !!(st.pam_message && st.pam_message.kind === "error")
    readonly property string message: !Store.connected ? I18n.tr("lockui.disconnected")
        : waiting ? I18n.tr("lockui.retry_in").replace("{s}", Math.ceil(remainingMs / 1000))
        : busy ? I18n.tr("lockui.checking")
        : st.message_key ? I18n.tr(st.message_key)
        : st.pam_message && st.pam_message.text ? st.pam_message.text
        : st.caps_lock === true ? I18n.tr("lockui.caps_lock")
        : st.fingerprint && st.fingerprint.available === true && st.fingerprint.state === "scanning" ? I18n.tr("lockui.fingerprint.scanning")
        : st.prompt_key ? I18n.tr(st.prompt_key) : st.prompt ? st.prompt : I18n.tr("lockui.prompt.password")
    readonly property bool echo: st.prompt_echo === true
    function submit() {
        if (inert) return
        var s = secret
        secret = ""
        Store.send({ t: "intent", key: "lock.submit", value: s, coalesce: false })
    }
    // The keys' surface, whichever screen the compositor gives the keyboard to: the arrows walk its keys (a handheld may
    // have a D-pad and no keyboard), Enter presses the marked one; a letter typed takes the mark away.
    property var pad: null
    function key(event) {
        var dx = event.key === Qt.Key_Left ? -1 : event.key === Qt.Key_Right ? 1 : 0
        var dy = event.key === Qt.Key_Up ? -1 : event.key === Qt.Key_Down ? 1 : 0
        if (pad && !inert && (dx !== 0 || dy !== 0)) { Touch.keys = true; pad.walk(dx, dy); return }
        if (pad && pad.at !== "" && (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)) { pad.press(pad.at); return }
        if (pad && event.text.length > 0) pad.at = ""
        if (event.key === Qt.Key_CapsLock) { Store.send({ t: "intent", key: "lock.caps", value: null, coalesce: false }); return }
        if (event.key === Qt.Key_Escape) { secret = ""; Store.send({ t: "intent", key: "lock.cancel", value: null, coalesce: false }); return }
        if (inert) return
        if (event.key === Qt.Key_Backspace) { if (event.modifiers & Qt.ControlModifier) secret = ""; else secret = secret.slice(0, -1); return }
        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { submit(); return }
        if (event.text.length > 0 && event.text >= " " && event.key !== Qt.Key_Delete && !(event.modifiers & (Qt.ControlModifier | Qt.AltModifier))) secret += event.text
    }

    WlSessionLock {
        locked: root.locked
        WlSessionLockSurface {
            id: surf
            color: Theme.surface
            property var tileSheet: tiles.item
            Loader { id: tiles; active: Theme.texOn && Theme.texTilePx > 0; sourceComponent: TileSheet {} }
            readonly property string output: screen ? screen.name : ""
            // (a lone surface always has the keys)
            readonly property bool keyed: Quickshell.screens.length < 2 || !Screens.panel || output === Screens.panel.name
            LockView { anchors.fill: parent; lock: root; keyed: surf.keyed; output: surf.output }
        }
    }
}
