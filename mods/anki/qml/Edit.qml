import QtQuick
import qs.core
import qs.kit

// A note's fields to edit (W101, docs/ux/anki.md "Edit while reviewing", Browse): one line per field as Anki keeps it
// (furigana in its brackets, `猫[ねこ]`), Save (Return in a field) writes them with `anki.note.save`, Cancel or Esc goes
// back. Only what changed is sent. The first field takes the keys when it opens. The field with the keys draws its ruby
// under itself as it is typed (`doc`: the `mod.anki` document, W101b).
Column {
    id: e
    property var doc: Store.docs["mod.anki"] || ({})
    property var note: 0
    // [{name, value}] in the note type's order.
    property var fields: []
    property string errorKey: ""
    signal done()
    spacing: Theme.gap
    function tr(k) { return I18n.tr(k) }
    function save() {
        var out = {}
        var any = false
        for (var i = 0; i < rep.count; i++) {
            var it = rep.itemAt(i)
            if (it && it.text !== e.fields[i].value) { out[e.fields[i].name] = it.text; any = true }
        }
        if (!any) { e.done(); return }
        Store.act("anki.note.save", { id: e.note, fields: out }, function (ok, err) {
            e.errorKey = err ? (err.msg || "mod-anki.error.save") : ""
            if (!err) e.done()
        })
    }
    onVisibleChanged: if (visible) Qt.callLater(function () { var f = rep.itemAt(0); if (f) f.input.forceActiveFocus() })

    Repeater {
        id: rep
        model: e.fields
        Input {
            required property var modelData
            width: e.width
            label: modelData.name
            text: modelData.value
            preview: e.doc
            onAccepted: e.save()
        }
    }
    Row {
        spacing: Theme.gap
        Button { primary: true; icon: "save"; label: e.tr("mod-anki.ui.save"); onClicked: e.save() }
        Button { label: e.tr("mod-anki.ui.cancel"); onClicked: e.done() }
    }
    Label {
        visible: e.errorKey !== ""
        text: e.tr(e.errorKey)
        color: Theme.error
        font.pixelSize: Theme.fsCaption
    }
}
