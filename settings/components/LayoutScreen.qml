import QtQuick
import "../core"

// Settings › Layout, the screen at the top (K71; docs/ux/layout.md "Design" and "Keyboard + a11y", docs/ux/edge-modules.md
// "Placement"). The four edges drawn as a screen: each strip is a toggle for its bar (checked = a bar stands there), named
// and worded ("Bar" / "No bar"), not coloured alone. A radio group picks the edge whose section shows below. The selected
// edge's bar can move to a free edge (`layout.bar.move`: one change, its zones go with it, so the bar is never emptied).
// What no edge shows (`unplaced`, K72) is offered back to a zone of this output. `output` is the picker's ("" = all
// outputs), `edge` the page's selection; the layout document is watched only while this card is shown (Ma).
SectionCard {
    id: screen
    property string output: ""
    property string edge: "top"
    signal edgePicked(string edge)
    // The last move the daemon refused, as its text (a strip's toggle reports a refusal at its row instead).
    property string moveError: ""

    readonly property var edges: ["top", "bottom", "left", "right"]
    title: I18n.tr("settings.layout.screen")
    icon: "view_quilt"
    Component.onCompleted: Store.watch("runtime.layout")
    Component.onDestruction: Store.unwatch("runtime.layout")

    // Whether an edge has a bar on the output (the value in effect).
    function barOn(e) {
        Store.config
        return Store.valueOf("edges." + e + ".bar", screen.output) === true
    }
    // A strip's click or Space: the edge's bar is switched. The daemon answers with the change or a refusal.
    function toggleBar(e) {
        if (!Store.live) return
        Store.setValue("edges." + e + ".bar", !screen.barOn(e), screen.output)
    }
    // The strips and a move both name the edge the page shows below.
    function pick(e) { screen.edgePicked(e) }
    function stripOf(e) {
        for (var i = 0; i < stripRep.count; i++) if (stripRep.itemAt(i).e === e) return stripRep.itemAt(i)
        return null
    }
    // Moves the selected edge's bar to a free edge. On success the page follows the bar to its new edge.
    function moveBar(to) {
        const args = { from: screen.edge, to: to }
        if (screen.output !== "") args.output = screen.output
        screen.moveError = ""
        Store.act("layout.bar.move", args, function (m) {
            if (m.t === "done") { screen.pick(to); return }
            screen.moveError = Store.actError(m, "settings.layout.move_failed")
        })
    }
    // The edges a bar can move to: those with no bar on the output.
    function moveChoices() {
        Store.config
        return Store.freeEdges(screen.output).map(function (e) {
            return { value: e, label: "settings.layout.edge_name." + e }
        })
    }
    // The zones a module can be added to: each edge's start, centre and end.
    function zoneChoices() {
        const out = []
        screen.edges.forEach(function (e) {
            ["start", "center", "end"].forEach(function (z) {
                out.push({ value: "edges." + e + "." + z,
                           label: I18n.fmt("settings.layout.zone_of", { edge: I18n.tr("settings.layout.edge_name." + e),
                                                                        zone: I18n.tr("settings.layout.zone." + z) }) })
            })
        })
        return out
    }
    // An unplaced module goes to the end of the zone's list, as that list is in effect.
    function addTo(id, key) {
        const cur = Store.valueOf(key, screen.output)
        const list = Array.isArray(cur) ? cur : []
        if (list.indexOf(id) >= 0) return
        Store.setValue(key, list.concat([id]), screen.output)
    }

    Column {
        width: parent.width
        spacing: Theme.gap

        // --- the screen ------------------------------------------------------------------------------------------------
        Item {
            id: stage
            width: Math.min(screen.width, 320)
            height: 176
            readonly property int band: 40   // the top and bottom strips
            readonly property int side: 72   // the left and right strips

            Rectangle {
                anchors.fill: parent
                radius: Theme.rSm
                color: Theme.containerHigh
                border.width: 1
                border.color: Theme.outline
            }
            Repeater {
                id: stripRep
                model: screen.edges
                delegate: Rectangle {
                    id: strip
                    required property string modelData
                    readonly property string e: modelData
                    readonly property bool horizontal: e === "top" || e === "bottom"
                    readonly property bool on: screen.barOn(e)
                    readonly property bool selected: screen.edge === e
                    objectName: "edge:" + e
                    x: e === "right" ? stage.width - stage.side : 0
                    y: e === "bottom" ? stage.height - stage.band : (e === "top" ? 0 : stage.band)
                    width: horizontal ? stage.width : stage.side
                    height: horizontal ? stage.band : stage.height - 2 * stage.band
                    radius: Theme.rSm
                    color: on ? Theme.accent : Theme.container
                    border.width: selected ? 2 : 1
                    border.color: selected ? Theme.fg : Theme.outline
                    opacity: Store.live ? 1 : 0.5
                    // W102 (I598): the strips are the radio group that picks the edge shown below (one tab stop, the
                    // selected strip; arrows move along the edges, Space or Return picks); the edge's own "Bar" switch,
                    // in its section, puts a bar there or takes it away. Each strip still says whether a bar stands there.
                    activeFocusOnTab: Store.live && strip.selected

                    Accessible.role: Accessible.RadioButton
                    Accessible.checkable: true
                    Accessible.checked: strip.selected
                    Accessible.name: I18n.tr("settings.layout.edge_name." + e) + ", "
                        + I18n.tr(strip.on ? "settings.layout.bar_on" : "settings.layout.bar_off")

                    function step(d) {
                        const i = (screen.edges.indexOf(strip.e) + d + screen.edges.length) % screen.edges.length
                        screen.pick(screen.edges[i])
                        Qt.callLater(function () { const n = screen.stripOf(screen.edges[i]); if (n) n.forceActiveFocus() })
                    }
                    Keys.onSpacePressed: event => { screen.pick(strip.e); event.accepted = true }
                    Keys.onReturnPressed: event => { screen.pick(strip.e); event.accepted = true }
                    Keys.onEnterPressed: event => { screen.pick(strip.e); event.accepted = true }
                    Keys.onLeftPressed: event => { strip.step(-1); event.accepted = true }
                    Keys.onUpPressed: event => { strip.step(-1); event.accepted = true }
                    Keys.onRightPressed: event => { strip.step(1); event.accepted = true }
                    Keys.onDownPressed: event => { strip.step(1); event.accepted = true }

                    Column {
                        anchors.centerIn: parent
                        spacing: 2
                        Label {
                            anchors.horizontalCenter: parent.horizontalCenter
                            color: strip.on ? Theme.fgOnAccent : Theme.fg
                            font.pixelSize: Theme.fs - 2
                            font.weight: strip.selected ? Theme.wBold : Theme.wMedium
                            text: I18n.tr("settings.layout.edge_short." + strip.e)
                        }
                        Label {
                            anchors.horizontalCenter: parent.horizontalCenter
                            color: strip.on ? Theme.fgOnAccent : Theme.dim
                            font.pixelSize: Theme.fs - 3
                            text: I18n.tr(strip.on ? "settings.layout.bar_on" : "settings.layout.bar_off")
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        enabled: Store.live
                        onClicked: { screen.pick(strip.e); strip.forceActiveFocus() }
                    }
                    FocusRing {
                        anchors.fill: parent
                        shown: strip.activeFocus
                        corner: strip.radius
                    }
                }
            }
        }

        Label {
            width: parent.width
            wrapMode: Text.WordWrap
            dim: true
            font.pixelSize: Theme.fs - 2
            text: I18n.tr("settings.layout.pick_edge")
        }

        // --- the selected edge's bar, moved to a free edge (where a bar stands) -----------------------------------------
        Select {
            id: mover
            objectName: "move-bar"
            visible: screen.barOn(screen.edge)
            width: Math.min(screen.width, 280)
            label: I18n.tr("settings.layout.move_bar")
            placeholder: I18n.tr("settings.layout.move_bar")
            choices: screen.moveChoices()
            current: undefined
            enabled: Store.live && choices.length > 0
            onPicked: v => screen.moveBar(v)
        }
        Label {
            visible: screen.moveError !== ""
            width: parent.width
            wrapMode: Text.WordWrap
            color: Theme.error
            font.pixelSize: Theme.fs - 2
            text: "✕ " + I18n.tr("settings.ui.rejected") + ": " + screen.moveError
        }

        // --- what no edge shows (`unplaced`, K72): named, with its reason, and a zone to add it to ----------------------
        Repeater {
            model: { Store.docs; return Store.unplacedOf(screen.output) }
            delegate: Column {
                id: unplacedRow
                required property var modelData
                width: parent.width
                spacing: 2
                Label {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: I18n.fmt("settings.layout.unplaced", { name: Store.moduleName(unplacedRow.modelData.id) })
                }
                Label {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    dim: true
                    font.pixelSize: Theme.fs - 2
                    text: I18n.tr(unplacedRow.modelData.reason)
                }
                Select {
                    objectName: "unplaced:" + unplacedRow.modelData.id
                    width: Math.min(parent.width, 360)
                    label: I18n.fmt("settings.layout.unplaced", { name: Store.moduleName(unplacedRow.modelData.id) })
                    placeholder: I18n.tr("settings.layout.add_to")
                    choices: screen.zoneChoices()
                    current: undefined
                    enabled: Store.live
                    onPicked: v => screen.addTo(unplacedRow.modelData.id, v)
                }
            }
        }
    }
}
