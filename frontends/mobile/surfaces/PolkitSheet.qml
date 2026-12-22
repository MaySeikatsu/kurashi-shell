import QtQuick
import Quickshell
import Quickshell.Wayland
import Quickshell.Services.Polkit
import "../core"
import "../components"
import "../parts"
import "../state"

// The polkit agent with a sheet for touch (docs/ux/polkit.md; the agent, its switch and its rules are the desktop
// dialog's). The answer is a string only until it is submitted, and cleared before that call.
Scope {
    id: pd
    readonly property string envAgent: Quickshell.env("KURASHI_POLKIT_AGENT") || ""
    readonly property bool agentWanted: envAgent === "1" || (envAgent !== "0" && (Quickshell.env("KURASHI_SANDBOX_NETNS_ID") || "") === "")
    property var fakeFlow: null         // (the tests' and the shots' own flow)
    readonly property var agent: agentLd.item
    readonly property var flow: fakeFlow ? fakeFlow : (agent && agent.isActive && agent.flow ? agent.flow : null)
    readonly property bool active: flow !== null
    property bool told: false
    LazyLoader { id: agentLd; active: pd.agentWanted; PolkitAgent {} }
    function tell() {
        if (!Store.live || active === told) return
        told = active
        Store.act("ui.polkit", { active: active })
    }
    onActiveChanged: {
        if (active) { way.screen = Screens.panel; secret = ""; failed = false; busy = false; mode = "letters" }
        way.want = active
        tell()
    }
    Connections { target: Store; function onLiveChanged() { pd.told = false; if (Store.live && pd.active) pd.tell() } }
    Component.onDestruction: if (told) Store.act("ui.polkit", { active: false })

    property string secret: ""
    property string mode: "letters"
    property bool busy: false
    property bool failed: false
    function submit() {
        if (!flow || busy || secret === "") return
        var s = secret
        secret = ""
        failed = false
        busy = true
        flow.submit(s)
    }
    function cancel() { secret = ""; if (flow && !flow.isCompleted) flow.cancelAuthenticationRequest() }
    Connections {
        target: pd.flow
        function onAuthenticationFailed() { pd.busy = false; pd.failed = true }
        function onIsResponseRequiredChanged() { if (pd.flow && pd.flow.isResponseRequired) pd.busy = false }
    }
    function key(event) {
        if (event.key === Qt.Key_Escape) { cancel(); return true }
        if (busy) return true
        if (event.key === Qt.Key_Backspace) { secret = secret.slice(0, -1); return true }
        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { submit(); return true }
        if (event.text.length > 0 && event.text >= " " && event.key !== Qt.Key_Delete && !(event.modifiers & (Qt.ControlModifier | Qt.AltModifier))) { secret += event.text; return true }
        return false
    }
    SheetState { id: way; name: "polkit" }
    Sheet {
        id: sheet
        st: way
        full: false
        dismissable: false
        title: I18n.tr("polkit.a11y.dialog").replace("{message}", String((pd.flow && pd.flow.message) || ""))
        keyFn: event => pd.key(event)
        Item {
            implicitHeight: col.implicitHeight
            Column {
                id: col
                x: sheet.side
                width: parent.width - 2 * sheet.side
                spacing: 8
                Label { width: parent.width; font.pixelSize: Theme.fsTitle; font.weight: Theme.wBold; wrapMode: Text.WordWrap; text: I18n.tr("polkit.title") }
                Label { width: parent.width; wrapMode: Text.WordWrap; textFormat: Text.PlainText; text: String((pd.flow && pd.flow.message) || "") }
                Label {
                    width: parent.width
                    visible: text !== ""
                    dim: true
                    font.pixelSize: Theme.fsCaption
                    text: pd.flow && pd.flow.selectedIdentity ? I18n.tr("polkit.as").replace("{user}", String(pd.flow.selectedIdentity.displayName || pd.flow.selectedIdentity.string || "")) : ""
                }
                Block {
                    id: field
                    width: parent.width
                    height: Touch.key + Theme.shadowDy
                    fill: Theme.containerHigh
                    flatBorder: pd.failed ? Theme.error : Theme.outline
                    Label {
                        x: 16
                        width: parent.width - 32
                        height: field.faceH - 2 * field.inset
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideLeft
                        dim: pd.secret === ""
                        text: pd.secret === "" ? I18n.tr(pd.flow && pd.flow.responseVisible ? "polkit.response" : "polkit.password")
                            : pd.flow && pd.flow.responseVisible ? pd.secret : "●".repeat(pd.secret.length)
                    }
                }
                Label {
                    width: parent.width
                    visible: text !== ""
                    wrapMode: Text.WordWrap
                    color: pd.failed ? Theme.error : Theme.dim
                    text: pd.busy ? I18n.tr("polkit.checking") : pd.failed ? I18n.tr("polkit.failed") : String((pd.flow && pd.flow.supplementaryMessage) || "")
                }
                Row {
                    width: parent.width
                    spacing: Theme.gap
                    TouchButton { width: (parent.width - Theme.gap) / 2; text: I18n.tr("polkit.cancel"); onClicked: pd.cancel() }
                    TouchButton { width: (parent.width - Theme.gap) / 2; tone: "accent"; text: I18n.tr("polkit.authenticate"); enabled: !pd.busy && pd.secret !== ""; onClicked: pd.submit() }
                }
                KeyPad {
                    x: -8
                    width: parent.width + 16
                    keyH: sheet.cls === "narrow" ? Touch.key : 44
                    both: true
                    walks: true
                    mode: pd.mode
                    inert: pd.busy
                    goName: I18n.tr("polkit.authenticate")
                    onTyped: t => pd.secret += t
                    onErased: pd.secret = pd.secret.slice(0, -1)
                    onCleared: pd.secret = ""
                    onDone: pd.submit()
                }
            }
        }
    }
}
