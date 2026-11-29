import QtQuick
import qs.core
import qs.kit

// The question before a signal (I28, B24; docs/ux/sysmon.md "End and Force quit"): it names what ends and the signal —
// End is SIGTERM (the program may save first), Force quit is SIGKILL (unsaved work is lost) — then the answer and Cancel.
// Shared by the panel's apps, the trouble's culprit (the panel's hero and the Island's expanded face) and the launcher's
// `> kill` question. The answer takes the keyboard when it appears: Return answers, Tab reaches Cancel.
Column {
    id: c
    property string question: ""
    property string yes: ""
    signal answered()
    signal cancelled()
    spacing: Theme.xs
    Accessible.role: Accessible.AlertMessage
    Accessible.name: question

    Label {
        width: c.width
        wrapMode: Text.Wrap
        text: c.question
        font.pixelSize: Theme.fsLabel
    }
    Row {
        spacing: Theme.gap
        Button {
            id: yesButton
            label: c.yes
            primary: true
            onClicked: c.answered()
        }
        Button {
            label: I18n.tr("sysmon.panel.cancel")
            onClicked: c.cancelled()
        }
    }
    onVisibleChanged: if (visible) yesButton.forceActiveFocus()
    Component.onCompleted: if (visible) yesButton.forceActiveFocus()
}
