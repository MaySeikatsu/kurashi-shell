import QtQuick
import "../core"

// A contribution point of a core view (K28, docs/ux/COMPOSITION.md §3). Shows the `ready` contributions that
// runtime.slots lists for `slot`, one ModLoader each, in the given layout. Nothing contributed: the host is hidden
// and takes no space (no spacing, no placeholder). Something contributed: the hosting card grows with it. The host
// lives exactly as long as its view, so runtime.slots is watched only while that view is on screen (Ma).
// layout: column (a list), row (side by side), flow (tiles that wrap), stack (each contribution fills the host,
// a backdrop; the parent sizes the host, so it does not set its own height), cells (W18: the host lays nothing out;
// its caller places one `cell` per contribution in its own grid, each cellWidth x cellHeight and clipped to it).
Item {
    id: host
    property string slot: ""
    property string layout: "column"
    property real cellWidth: 0
    property real cellHeight: 0
    // Values for every contribution's own properties (row 200: the clock's agenda gets the selected day as `date`). They
    // are merged under the daemon's `reason`, which a host never replaces: extraOf writes the reason last.
    property var extra: ({})
    function extraOf(c) {
        var o = {}
        for (var k in host.extra) o[k] = host.extra[k]
        o.reason = c.reason
        return o
    }

    // One grid cell per contribution (layout "cells"): a ModLoader in an Item of the cell's size, clipped near it, so a
    // contribution that is not a tile is drawn inside its cell and never grows the grid. `tile` is the loaded root.
    // I110: such a plain contribution sits on a Block of the cell's size (the tiles' pill, in the theme's chrome), inset
    // by the block's chrome, so it reads as one of the grid's cells; a tile draws its own.
    readonly property Component cell: Component {
        Item {
            id: cellItem
            required property var modelData
            width: host.cellWidth
            height: host.cellHeight
            readonly property var tile: loader.item
            readonly property bool plain: loader.item !== null && loader.item !== undefined && loader.item.isTile !== true
            // I338: the clip keeps `room` round the cell, so a tile's shadow (soft chrome's, or its elevation) falls past its
            // edge as the core tiles' do — the cut it had was the cell's own edge.
            readonly property int room: 16
            Item {
                x: -cellItem.room
                y: -cellItem.room
                width: cellItem.width + 2 * cellItem.room
                height: cellItem.height + 2 * cellItem.room
                clip: true
                Item {
                    x: cellItem.room
                    y: cellItem.room
                    width: cellItem.width
                    height: cellItem.height
                    Block {
                        visible: cellItem.plain
                        anchors.fill: parent
                        radius: Theme.rFull
                        softScale: 0
                        fill: Theme.containerHigh
                    }
                    ModLoader {
                        id: loader
                        anchors.fill: parent
                        anchors.margins: cellItem.plain ? Theme.outlineW + Theme.ringW + Theme.xs : 0
                        anchors.bottomMargin: cellItem.plain ? Theme.outlineW + Theme.ringW + Theme.xs + Theme.shadowDy : 0
                        url: cellItem.modelData.qml
                        extra: host.extraOf(cellItem.modelData)
                    }
                }
            }
        }
    }

    Watch { doc: "runtime.slots" }
    // Changes only with runtime.slots itself, so the Repeater is not reset by other documents.
    readonly property var slotsDoc: Store.docs["runtime.slots"]
    readonly property var entries: {
        var list = (slotsDoc && slotsDoc[slot]) || []
        // W110: a contribution that needs setup (row 72: `reason`, its mod's document not available yet) shows too — its
        // call to action (the weather aside's "Set place") is the point of the reason; hiding it hid the step.
        return list.filter(function (c) {
            return (c.ready === true || (typeof c.reason === "string" && c.reason !== "")) && typeof c.qml === "string" && c.qml !== ""
        })
    }
    visible: entries.length > 0
    implicitWidth: body.implicitWidth
    implicitHeight: body.implicitHeight
    // Sized by its content, unless it is a backdrop that its parent sizes (anchors).
    Binding { target: host; property: "height"; value: body.implicitHeight; when: host.layout !== "stack" }

    Loader {
        id: body
        width: host.width
        height: host.layout === "stack" ? host.height : implicitHeight
        sourceComponent: host.layout === "cells" ? null : host.layout === "row" ? rowC : host.layout === "flow" ? flowC
            : host.layout === "stack" ? stackC : columnC
    }
    Component {
        id: columnC
        Column {
            width: body.width
            spacing: Theme.gap
            Repeater {
                model: host.entries
                delegate: contribution
            }
        }
    }
    Component {
        id: rowC
        Row {
            spacing: Theme.gap
            Repeater {
                model: host.entries
                delegate: contribution
            }
        }
    }
    Component {
        id: flowC
        Flow {
            width: body.width
            spacing: Theme.gap
            Repeater {
                model: host.entries
                delegate: contribution
            }
        }
    }
    Component {
        id: stackC
        Item {
            width: body.width
            height: body.height
            Repeater {
                model: host.entries
                delegate: ModLoader {
                    required property var modelData
                    anchors.fill: parent
                    url: modelData.qml
                    extra: host.extraOf(modelData)
                }
            }
        }
    }
    // One contribution: its file. A list takes the host's width; a row or tiles take what the component asks for.
    Component {
        id: contribution
        ModLoader {
            required property var modelData
            url: modelData.qml
            // W19 (row 72): the daemon's reason, for a contribution that declares `reason` (QuickTile does, the aside does).
            extra: host.extraOf(modelData)
            width: host.layout === "column" ? host.width : implicitWidth
            height: implicitHeight
        }
    }
}
