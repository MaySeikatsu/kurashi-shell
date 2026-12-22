import QtQuick
import qs.core
import qs.kit
import "Anki.js" as A

// The Add tab (W101, docs/ux/anki.md "Add from anywhere"): the deck and the note type (Anki's, remembered after each
// add), one line per field of the type, the tags; Anki's own duplicate check under the first field as it is typed (a
// short pause after the last key, no timer otherwise); Return in the last field or Ctrl+Return anywhere adds and stays,
// the deck, type and tags kept for the next word. A word handed in (`> anki add 猫`, the clipboard) fills the first field
// and the keys go to the second.
Column {
    id: ad
    property var doc: ({})
    readonly property var a: doc.add || ({})
    property string deck: a.deck || ""
    property string model: a.model || ""
    property string tags: a.tags || ""
    readonly property var models: doc.models || []
    readonly property var type: models.filter(function (m) { return m.name === ad.model })[0] || ({ fields: [] })
    readonly property var check: a.check || ({})
    property string done: ""
    property string errorKey: ""
    spacing: Theme.gap + 2
    function tr(k) { return I18n.tr(k) }

    function values() {
        var out = {}
        for (var i = 0; i < rep.count; i++) out[ad.type.fields[i]] = rep.itemAt(i).text
        return out
    }
    function firstText() { var f = rep.itemAt(0); return f ? f.text : "" }
    function add() {
        if (ad.firstText().trim() === "") return
        var word = ad.firstText()
        Store.act("anki.add", { deck: ad.deck, model: ad.model, tags: tagField.text, fields: ad.values() }, function (ok, err) {
            ad.errorKey = err ? (err.msg || "mod-anki.error.anki") : ""
            if (err) return
            ad.done = word
            for (var i = 0; i < rep.count; i++) rep.itemAt(i).text = ""
            ad.focusFirst()
        })
    }
    function focusFirst() { var f = rep.itemAt(0); if (f) f.input.forceActiveFocus() }
    // A word handed in: into the first field, the keys to the second.
    function prefill(text) {
        Qt.callLater(function () {
            var f = rep.itemAt(0)
            if (!f) return
            f.text = text || ""
            var next = rep.itemAt(text ? 1 : 0) || f
            next.input.forceActiveFocus()
        })
    }
    Timer { id: pause; interval: 450; onTriggered: if (ad.firstText().trim() !== "") Store.act("anki.check", { deck: ad.deck, model: ad.model, fields: ad.values() }, function () {}) }
    onDeckChanged: pause.restart()

    Label {
        visible: ad.models.length === 0
        width: ad.width
        wrapMode: Text.Wrap
        text: ad.tr("mod-anki.ui.add.no_types")
        color: Theme.dim
        font.pixelSize: Theme.fs
    }
    Label { text: ad.tr("mod-anki.ui.add.deck"); color: Theme.dim; font.pixelSize: Theme.fsCaption }
    Flow {
        width: ad.width
        spacing: Theme.xs + 2
        Repeater {
            model: (ad.doc.decks || []).filter(function (d) { return d.name !== "Default" || d.cards > 0 })
            Pill {
                required property var modelData
                text: modelData.depth > 0 ? "› " + modelData.short : modelData.name
                on: ad.deck === modelData.name
                onPicked: ad.deck = modelData.name
            }
        }
    }
    Label { text: ad.tr("mod-anki.ui.add.type"); color: Theme.dim; font.pixelSize: Theme.fsCaption }
    Flow {
        width: ad.width
        spacing: Theme.xs + 2
        Repeater {
            model: ad.models
            Pill {
                required property var modelData
                text: modelData.name
                on: ad.model === modelData.name
                onPicked: ad.model = modelData.name
            }
        }
    }
    Repeater {
        id: rep
        model: ad.type.fields
        Input {
            required property var modelData
            required property int index
            width: ad.width
            label: modelData
            preview: ad.doc
            bad: index === 0 && ad.check.ok === false && ad.check.text === text
            onTextChanged: if (index === 0) { ad.done = ""; pause.restart() }
            onAccepted: { var n = rep.itemAt(index + 1); if (n) n.input.forceActiveFocus(); else ad.add() }
            onAcceptedHard: ad.add()
        }
    }
    Text {
        visible: ad.check.ok === false && ad.check.text === ad.firstText() && ad.firstText() !== ""
        text: ad.tr(ad.check.reason || "mod-anki.add.refused")
        color: Theme.error
        font.pixelSize: Theme.fsCaption
        font.family: Theme.fam(text, Theme.families)
    }
    Input {
        id: tagField
        width: ad.width
        label: ad.tr("mod-anki.ui.add.tags")
        text: ad.tags
        onAcceptedHard: ad.add()
        onAccepted: ad.add()
    }
    Row {
        spacing: Theme.gap
        Button {
            primary: true
            icon: "add_card"
            label: ad.tr("mod-anki.ui.add.button")
            enabled: ad.model !== "" && ad.deck !== ""
            onClicked: ad.add()
        }
        Button {
            icon: "content_paste"
            label: ad.tr("mod-anki.ui.add.paste")
            onClicked: Store.act("anki.compose", { clipboard: true }, function () {})
        }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: ad.done !== "" ? A.fill(ad.tr("mod-anki.ui.add.done"), { word: ad.done }) : ad.tr("mod-anki.ui.key.add")
            color: ad.done !== "" ? Theme.dataColor(2) : Theme.dim
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
        }
    }
    Label {
        visible: ad.errorKey !== ""
        width: ad.width
        wrapMode: Text.Wrap
        text: ad.tr(ad.errorKey)
        color: Theme.error
        font.pixelSize: Theme.fsCaption
    }
}
