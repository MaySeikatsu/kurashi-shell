import QtQuick
import qs.core
import qs.components
import "Health.js" as H

// Connecting Garmin (I618; docs/ux/health.md "First run"): the panel shows it while the Garmin source has no key or its
// key was refused, and when asked (the demo's "Use my Garmin…", the key button beside Sync now). Two steps in words, the key page (Garmin's website: keys are
// made there only), a hidden field for the key, Connect. The key goes to the keyring through `health.garmin.key`, which
// also switches the source; it never comes back to a view. With a key: whether the last test went through, Test, New
// key, Forget the key. The work-in-progress mark says what is unverified (Shōjiki). Every operation is an action.
Column {
    id: c
    required property var pane
    readonly property var src: pane.src
    readonly property var g: src.garmin || ({})
    readonly property bool isGarmin: src.id === "garmin"
    readonly property bool keySet: isGarmin && g.key === "set"
    readonly property bool refused: isGarmin && src.reason === "mod-health.garmin.key_rejected"
    // A new key is asked for: none yet, Garmin refused the one there, or the user asked to replace it.
    property bool replacing: false
    readonly property bool asking: !keySet || refused || replacing
    property string answer: ""
    property bool busy: false
    spacing: Theme.gap

    function connect() {
        var key = field.text.trim()
        if (key === "" || c.busy) return
        c.busy = true
        c.pane.act("health.garmin.key", { key: key }, function (done, err) {
            c.busy = false
            field.clear()
            var r = done && done.data
            c.answer = err ? "" : (r && r.reason) || ""
            if (!err) c.replacing = false
        })
    }
    function test() {
        c.busy = true
        c.pane.act("health.garmin.test", {}, function (done, err) {
            c.busy = false
            var r = done && done.data
            c.answer = err ? "" : (r && r.reason) || ""
        })
    }

    // The heading takes the row; the work-in-progress mark stands at its end.
    Item {
        width: parent.width
        height: Math.max(head.implicitHeight, wip.height)
        Heading { id: head; anchors.verticalCenter: parent.verticalCenter; text: c.pane.tr("mod-health.ui.garmin.title") }
        Rectangle {
            id: wip
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            width: wipText.implicitWidth + 2 * Theme.gap
            height: wipText.implicitHeight + 4
            radius: Math.min(Theme.rFull, height / 2)
            color: "transparent"
            border.width: 1
            border.color: Theme.dim
            Small { id: wipText; anchors.centerIn: parent; text: c.pane.tr("mod-health.ui.garmin.wip") }
        }
    }

    // ---- No key, a refused key, or a new one asked for.
    Column {
        visible: c.asking
        width: parent.width
        spacing: Theme.gap
        Text {
            width: parent.width
            wrapMode: Text.Wrap
            text: c.pane.tr("mod-health.ui.garmin.steps")
            color: Theme.fg
            font.pixelSize: Theme.fsLabel
            font.family: Theme.fam(text, Theme.families)
        }
        Button {
            label: c.pane.tr("mod-health.ui.garmin.open_page")
            icon: "open_in_new"
            onClicked: Qt.openUrlExternally(c.g.key_page || "https://connect.garmin.com/app/settings/personalApiToken")
        }
        Row {
            width: parent.width
            spacing: Theme.gap
            TextField {
                id: field
                width: parent.width - connectButton.width - Theme.gap
                secret: true
                a11y: c.pane.tr("mod-health.ui.garmin.field")
                placeholder: c.pane.tr("mod-health.ui.garmin.placeholder")
                onAccepted: c.connect()
            }
            Button {
                id: connectButton
                primary: true
                enabled: field.text.trim() !== "" && !c.busy
                label: c.pane.tr("mod-health.ui.garmin.connect")
                onClicked: c.connect()
            }
        }
    }

    // ---- A key in the keyring.
    Item {
        visible: !c.asking
        width: parent.width
        height: Math.max(keyLine.implicitHeight, keyTools.implicitHeight)
        Text {
            id: keyLine
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - keyTools.width - Theme.gap
            wrapMode: Text.Wrap
            text: {
                var t = c.g.test
                if (t && t.ok) return H.fill(c.pane.tr("mod-health.ui.garmin.tested_ok"), { age: H.ago(t.at_ms, c.pane.now, c.pane.tr) })
                return c.pane.tr("mod-health.ui.garmin.key_set")
            }
            color: Theme.fg
            font.pixelSize: Theme.fsLabel
            font.family: Theme.fam(text, Theme.families)
        }
        Row {
            id: keyTools
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: Theme.xs
            Button { label: c.pane.tr("mod-health.ui.garmin.test"); enabled: !c.busy; onClicked: c.test() }
            Button { label: c.pane.tr("mod-health.ui.garmin.replace"); onClicked: { c.replacing = true; field.focusField() } }
            Button {
                label: c.pane.tr("mod-health.ui.garmin.forget")
                onClicked: c.pane.act("health.garmin.forget_key", {}, function () { c.answer = "" })
            }
        }
    }

    // What Garmin said to the key just given or tested (the panel's own line shows a refusal of the action itself).
    Text {
        visible: c.answer !== "" || (!!c.g.test && c.g.test.ok === false)
        width: parent.width
        wrapMode: Text.Wrap
        text: c.pane.tr(c.answer !== "" ? c.answer : (c.g.test && c.g.test.reason) || "mod-health.ui.state.unknown")
        color: Theme.error
        font.pixelSize: Theme.fsCaption
        font.family: Theme.fam(text, Theme.families)
    }

    Small {
        width: parent.width
        wrapMode: Text.Wrap
        text: c.pane.tr("mod-health.ui.garmin.unverified")
    }

    // Opened by hand (the demo's "Use my Garmin…", the key button): closed by hand. A missing or refused key keeps it.
    Button {
        visible: !c.pane.needsKey
        label: c.pane.tr("mod-health.ui.garmin.close")
        onClicked: { c.pane.garminOpen = false; c.replacing = false; c.answer = "" }
    }
}
