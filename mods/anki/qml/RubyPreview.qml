import QtQuick
import qs.core
import qs.kit

// The live ruby preview under a field (W101b, docs/ux/anki.md "Browse", "Add"): a field kept in Anki's notation
// (`日本語[にほんご]を 話[はな]す`) drawn as the card would draw it, while the field holds the keys and has a reading in
// brackets. The daemon draws it (`anki.preview`, rule 1) after a short pause in typing; until the new one is there the
// last one stays, dimmed, so the line does not jump. Nothing runs while no field wants one (Ma).
Item {
    id: rpv
    property var doc: ({})
    property string text: ""
    property bool active: false
    readonly property bool wanted: active && /\[[^\]]+\]/.test(text)
    readonly property var pv: doc.preview || ({})
    readonly property bool fresh: pv.text === text
    visible: wanted && (pv.blocks || []).length > 0
    height: visible ? view.height + Theme.xs : 0
    onTextChanged: if (wanted) pause.restart()
    onWantedChanged: if (wanted) pause.restart()
    Accessible.role: Accessible.StaticText
    Accessible.name: I18n.tr("mod-anki.ui.preview")

    Timer { id: pause; interval: 250; onTriggered: if (rpv.wanted && !rpv.fresh) Store.act("anki.preview", { text: rpv.text }, function () {}) }
    CardView {
        id: view
        y: Theme.xs
        width: rpv.width
        base: Theme.fs + 2
        blocks: rpv.wanted ? (rpv.pv.blocks || []) : []
        opacity: rpv.fresh ? 1 : 0.45
    }
}
