import QtQuick
import qs.core
import qs.kit
import "Anki.js" as A

// The Browse tab (W101, docs/ux/anki.md): a search field (Anki's own search: plain words, `deck:日本語`, `tag:n5`,
// `nid:…`), the notes as rows — the first field drawn with its ruby, the next field's text, the note type — and Return
// on a row opens its fields to edit in place. Down from the field goes to the rows, Up and Down along them. Loading,
// nothing found and an error are said.
Column {
    id: br
    property var doc: ({})
    readonly property var b: doc.browse || ({})
    property var open: 0
    readonly property alias field: q.input
    spacing: Theme.pad
    function tr(k) { return I18n.tr(k) }
    function search(text) { open = 0; Store.act("anki.search", { query: text }, function () {}) }
    function ask(text) { q.text = text; search(text) }

    Input {
        id: q
        width: br.width
        placeholder: br.tr("mod-anki.ui.search")
        a11y: br.tr("mod-anki.ui.search")
        onAccepted: br.search(q.text)
        onDownPressed: { var r = rows.itemAt(0); if (r) r.forceActiveFocus() }
    }
    Text {
        width: br.width
        visible: text !== ""
        wrapMode: Text.Wrap
        text: br.b.state === "loading" ? br.tr("mod-anki.ui.loading")
            : br.b.state === "error" ? br.tr(br.b.reason || "mod-anki.error.anki")
            : br.b.state === "ok" && br.b.total === 0 ? br.tr("mod-anki.ui.found.none")
            : br.b.state === "ok" ? A.fill(br.tr(br.b.total > (br.b.notes || []).length ? "mod-anki.ui.found.some" : "mod-anki.ui.found"), { n: br.b.total, shown: (br.b.notes || []).length })
            : ""
        color: br.b.state === "error" ? Theme.error : Theme.dim
        font.pixelSize: Theme.fsCaption
        font.family: Theme.fam(text, Theme.families)
    }
    Column {
        width: br.width
        spacing: 1
        Repeater {
            id: rows
            model: br.b.notes || []
            Column {
                id: row
                required property var modelData
                required property int index
                readonly property var first: modelData.fields[0] || ({ blocks: [], text: "" })
                readonly property var rest: modelData.fields.slice(1).filter(function (f) { return f.text !== "" && f.text !== row.first.text })
                width: br.width
                spacing: Theme.xs
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: first.text + (rest.length ? ", " + rest[0].text : "")
                Keys.onReturnPressed: br.open = br.open === modelData.id ? 0 : modelData.id
                Keys.onEnterPressed: br.open = br.open === modelData.id ? 0 : modelData.id
                Keys.onDownPressed: { var n = rows.itemAt(index + 1); if (n) n.forceActiveFocus() }
                Keys.onUpPressed: { var n = rows.itemAt(index - 1); if (n) n.forceActiveFocus(); else q.input.forceActiveFocus() }
                Item {
                    width: parent.width
                    height: Math.max(word.height, Theme.controlH) + Theme.xs
                    Rectangle {
                        anchors.fill: parent
                        radius: Theme.rSm
                        color: area.containsMouse || row.activeFocus ? Qt.alpha(Theme.fg, 0.06) : "transparent"
                    }
                    CardView {
                        id: word
                        x: Theme.gap
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.round(parent.width * 0.4)
                        base: Theme.fs + 2
                        blocks: row.first.blocks.map(function (b) { var c = JSON.parse(JSON.stringify(b)); c.a = "l"; return c }).slice(0, 1)
                    }
                    Text {
                        x: word.x + word.width + Theme.pad
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - x - model.width - Theme.pad
                        elide: Text.ElideRight
                        text: row.rest.map(function (f) { return f.text }).join(" · ")
                        color: Theme.dim
                        font.pixelSize: Theme.fsLabel
                        font.family: Theme.fam(text, Theme.families)
                    }
                    Text {
                        id: model
                        anchors.right: parent.right
                        anchors.rightMargin: Theme.gap
                        anchors.verticalCenter: parent.verticalCenter
                        text: row.modelData.model
                        color: Theme.dim
                        font.pixelSize: Theme.fsCaption
                    }
                    FocusRing { anchors.fill: parent; shown: row.activeFocus; corner: Theme.rSm }
                    MouseArea {
                        id: area
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: br.open = br.open === row.modelData.id ? 0 : row.modelData.id
                    }
                }
                Edit {
                    visible: br.open === row.modelData.id
                    x: Theme.pad
                    width: parent.width - 2 * Theme.pad
                    note: row.modelData.id
                    fields: row.modelData.fields.map(function (f) { return { name: f.name, value: f.value } })
                    onDone: { br.open = 0; row.forceActiveFocus() }
                }
            }
        }
    }
}
