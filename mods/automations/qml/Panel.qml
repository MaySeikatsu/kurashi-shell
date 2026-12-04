import QtQuick
import qs.core
import qs.kit
import "Auto.js" as A

// The Automations panel (W105, docs/ux/automations.md "The editor"): a card of its own on the screen (`panel_place`,
// K102), a Stage card or a sidebar section. On top what the engine does in words (paused, the rules on, the runs
// today) with Pause and New rule; the questions waiting for an answer (Run · Not now); then Rules · Log as pills, or the
// editor. Only the open view is made (Ma); the editor's document (the catalogue and the picks) is followed only while
// the editor is open. The keys go to the view's first control when the panel opens (`focusTarget`, K171); Esc leaves
// the editor first.
Item {
    // Handed in by ModLoader (K26 loader contract; the core singletons are imported too).
    required property var store
    required property var theme
    required property var i18n
    id: p

    Watch { doc: "mod.automations"; active: p.visible }
    Watch { doc: "mod.automations.editor"; active: p.visible && p.view === "editor" }

    property real fillHeight: 0
    // K164: the editor wants the room of a large card, so a rule reads top to bottom; the list stays a small card.
    readonly property bool cardLarge: p.view === "editor"
    property int cardWidth: 720
    implicitWidth: cardWidth - 2 * (Theme.pad + 4)
    width: parent ? parent.width : implicitWidth
    implicitHeight: body.implicitHeight
    readonly property Item focusTarget: page.item ? page.item.keys : null

    readonly property var d: Store.docs["mod.automations"] || ({})
    readonly property var ed: Store.docs["mod.automations.editor"] || ({})
    property string view: "rules"
    property var draft: null
    property real now: Date.now()
    Timer { interval: 30000; repeat: true; running: p.visible; onTriggered: p.now = Date.now() }
    function tr(k) { return I18n.tr(k) }
    function act(name, args, cb) { Store.act(name, args || {}, cb || function () {}) }
    function edit(rule) {
        p.draft = rule ? A.draftOf(rule) : A.blank()
        p.view = "editor"
        Qt.callLater(function () { if (page.item && page.item.keys) page.item.keys.forceActiveFocus() })
    }
    function back() {
        p.view = "rules"
        p.draft = null
        Qt.callLater(function () { if (page.item && page.item.keys) page.item.keys.forceActiveFocus() })
    }
    function show(v) {
        p.view = v
        Qt.callLater(function () { (tabRep.itemAt(v === "log" ? 1 : 0) || p).forceActiveFocus() })
    }
    // `automations.open {rule | new}` (Settings' Add and Edit, session 38): the editor on that rule, or on a new one. An
    // ask older than a few seconds is one an earlier opening took, so a later opening does not take it again.
    readonly property int askedN: p.d.editor_ask ? p.d.editor_ask.n : 0
    onAskedNChanged: {
        var a = p.d.editor_ask
        if (!a || Date.now() - a.at_ms > 8000) return
        if (a.rule === "") { p.edit(null); return }
        var r = (p.d.rules || []).find(function (x) { return x.id === a.rule })
        if (r) p.edit(r)
    }
    // A closed panel opens on the rules again; an unsaved draft is dropped with it (Cancel).
    onVisibleChanged: if (!visible) { p.view = "rules"; p.draft = null }
    Keys.onEscapePressed: event => {
        if (p.view === "editor") { p.back(); event.accepted = true }
        else event.accepted = false
    }

    readonly property string status: {
        if (p.d.available !== true) return ""
        if (p.d.paused) return p.tr("mod-automations-ui.head.paused")
        var c = p.d.counts || {}
        return A.put(p.tr("mod-automations-ui.head.counts"), { rules: c.rules || 0, on: c.on || 0, today: c.today || 0 })
    }

    PanelColumn {
        id: body
        width: p.width - Theme.pad - Theme.xs
        ready: p.d.available === true
        loadingWords: p.tr("mod-automations-ui.loading")

        // ---- What the engine does, in words; Pause and New rule.
        Row {
            visible: p.d.available === true && p.view !== "editor"
            width: parent.width
            spacing: Theme.gap
            Column {
                width: parent.width - pauseBtn.width - Theme.gap
                spacing: 2
                Label { text: p.tr("mod-automations.name"); font.pixelSize: Theme.fsLabel }
                Label {
                    width: parent.width
                    wrapMode: Text.Wrap
                    dim: !p.d.paused
                    color: p.d.paused ? Theme.warning : Theme.dim
                    font.pixelSize: Theme.fsCaption
                    text: p.status
                }
            }
            Button {
                id: pauseBtn
                icon: p.d.paused ? "play_arrow" : "pause"
                label: p.tr(p.d.paused ? "mod-automations-ui.head.resume_all" : "mod-automations-ui.head.pause_all")
                onClicked: p.act("automations.pause", { on: !p.d.paused })
            }
        }

        // ---- Questions waiting for the user (Ask first): the same answer the notification takes.
        Repeater {
            model: p.d.asking || []
            delegate: Block {
                required property var modelData
                width: body.width
                implicitHeight: qcol.implicitHeight + 2 * Theme.pad
                Column {
                    id: qcol
                    x: Theme.pad
                    y: Theme.pad
                    width: parent.width - 2 * Theme.pad
                    spacing: Theme.xs
                    Label {
                        width: qcol.width
                        wrapMode: Text.Wrap
                        text: A.put(p.tr("mod-automations-ui.ask.line"), { name: modelData.name || modelData.rule })
                    }
                    Row {
                        spacing: Theme.gap
                        Button {
                            primary: true
                            label: p.tr("mod-automations.ask.run")
                            onClicked: p.act("automations.answer", { run: modelData.run, yes: true })
                        }
                        Button {
                            label: p.tr("mod-automations.ask.skip")
                            onClicked: p.act("automations.answer", { run: modelData.run, yes: false })
                        }
                    }
                }
            }
        }

        // ---- Rules · Log (pills), hidden while the editor is open.
        Row {
            visible: p.view !== "editor" && p.d.available === true
            spacing: Theme.xs
            Repeater {
                id: tabRep
                model: ["rules", "log"]
                delegate: Button {
                    required property string modelData
                    required property int index
                    label: p.tr("mod-automations-ui.tab." + modelData)
                    primary: p.view === modelData
                    Accessible.role: Accessible.PageTab
                    Accessible.name: label + (primary ? ": " + p.tr("mod-automations-ui.tab.open") : "")
                    onClicked: p.show(modelData)
                    Keys.onRightPressed: p.show(index === 0 ? "log" : "rules")
                    Keys.onLeftPressed: p.show(index === 0 ? "log" : "rules")
                }
            }
        }

        Loader {
            id: page
            width: body.width
            active: p.d.available === true
            sourceComponent: p.view === "editor" && p.draft ? editorC : p.view === "log" ? logC : rulesC
        }
    }

    Component { id: rulesC; Rules { panel: p; width: page.width } }
    Component { id: logC; Log { panel: p; width: page.width } }
    Component { id: editorC; Editor { panel: p; width: page.width; fillHeight: p.fillHeight > 0 ? Math.max(200, p.fillHeight - page.y) : 0 } }
}
