import QtQuick
import qs.core
import qs.kit
import "Anki.js" as A

// Where Anki is, in words, with the one step that helps (W101, docs/ux/anki.md "States"): not installed (the
// Home-Manager option), closed (Start Anki), starting, AnkiConnect silent (its name and number), its key asked (a hidden
// field, kept in the keyring), too old, an error with Anki's words, a session that could not start; Anki's first start
// (shown, it asks for its language) and a hidden Anki that waited on a dialog (W101b). Nothing while Anki answers and
// nothing failed.
Column {
    id: s
    property var doc: ({})
    property var review: ({})
    readonly property var anki: doc.anki || ({})
    readonly property string st: anki.state || "closed"
    readonly property string why: (review.state === "error" && review.reason) ? review.reason : (anki.reason || ("mod-anki.state." + st))
    property string errorKey: ""
    spacing: Theme.gap
    function tr(k) { return I18n.tr(k) }
    function act(name, args) { Store.act(name, args || {}, function (ok, err) { s.errorKey = err ? (err.msg || "") : "" }) }

    Text {
        width: s.width
        wrapMode: Text.Wrap
        text: s.st === "starting" ? s.tr(s.anki.reason || "mod-anki.state.starting") : s.tr(s.why)
        color: s.st === "error" || s.st === "old" ? Theme.error : Theme.fg
        font.pixelSize: Theme.fs
        font.family: Theme.fam(text, Theme.families)
    }
    Text {
        visible: text !== ""
        width: s.width
        wrapMode: Text.Wrap
        text: s.st === "missing" ? s.tr("mod-anki.state.missing.how")
            : s.why === "mod-anki.error.no_answer" ? s.tr("mod-anki.state.no_connect.how")
            : s.why === "mod-anki.error.hidden_wait" ? s.tr("mod-anki.error.hidden_wait.how")
            : s.anki.detail || ""
        color: Theme.dim
        font.pixelSize: Theme.fsCaption
        font.family: Theme.fam(text, Theme.families)
    }
    Row {
        spacing: Theme.gap
        visible: s.st === "closed" || s.st === "error"
        Button {
            primary: true
            icon: "play_arrow"
            label: s.tr("mod-anki.ui.start_anki")
            onClicked: s.act("anki.start", {})
        }
        Button {
            label: s.tr("mod-anki.ui.show_anki")
            onClicked: s.act("anki.start", { window: "shown" })
        }
    }
    Row {
        visible: s.st === "key"
        spacing: Theme.gap
        Input {
            id: key
            width: Math.min(280, s.width - keyBtn.width - Theme.gap)
            placeholder: s.tr("mod-anki.ui.key.placeholder")
            input.echoMode: TextInput.Password
            onAccepted: s.act("anki.key", { key: key.text })
        }
        Button { id: keyBtn; label: s.tr("mod-anki.ui.key.save"); onClicked: s.act("anki.key", { key: key.text }) }
    }
    Text {
        visible: s.errorKey !== ""
        width: s.width
        wrapMode: Text.Wrap
        text: s.tr(s.errorKey)
        color: Theme.error
        font.pixelSize: Theme.fsCaption
    }
}
