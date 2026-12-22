import QtQuick
import Quickshell
import qs.core
import qs.components

// The pond (`panel:pond`; docs/ux/showcases.md "Mizukagami"): the open windows stand on still water, live, and the water
// mirrors them. The pointer over the water, a press and a window that changes send rings. A press on a window, or on its
// mirror image, goes to it; arrows choose, Return goes, Escape closes as every card. With motion off the water lies
// still. Hidden: no capture, no clock, no document.
Item {
    id: pond
    required property var store
    required property var theme
    required property var i18n
    property real fillHeight: 0
    // (no `placement`: it would name this a panel with a surface of its own, and the Stage hands those no height)
    readonly property bool cardLarge: true
    property int cardWidth: 1040
    readonly property Item focusTarget: row

    width: parent ? parent.width : cardWidth
    implicitWidth: cardWidth
    implicitHeight: fillHeight > 0 ? fillHeight : 420

    Watch { doc: "svc.workspaces"; active: pond.visible }
    Watch { doc: "svc.previews"; active: pond.visible }
    readonly property var previews: (Store.docs["svc.previews"] || ({})).windows || ({})
    readonly property var windows: {
        var ws = Store.docs["svc.workspaces"] || ({})
        var list = Array.isArray(ws.windows) ? ws.windows.slice() : []
        list.sort(function (a, b) { return a.workspace - b.workspace || a.id - b.id })
        return list
    }
    Host { id: host }
    readonly property bool motion: Theme.springOn
    readonly property real horizon: Math.round(height * 0.62)
    readonly property real side: Theme.pad
    // On a wide card the water runs to the card's own edges, over the padding the Stage leaves round a view.
    readonly property real bleed: width > 700 ? Theme.pad + 4 : 0

    property int at: 0
    property var titles: ({})
    function ask() {
        for (var i = 0; i < windows.length; i++) (function (id) {
            Store.act("window.title", { id: id }, function (m) {
                var t = Object.assign({}, pond.titles)
                t[id] = m && m.data && m.data.title ? String(m.data.title) : ""
                pond.titles = t
            })
        })(windows[i].id)
    }
    readonly property string ids: windows.map(function (w) { return w.id }).join(",")
    onIdsChanged: { ask(); at = Math.max(0, Math.min(at, windows.length - 1)) }
    Component.onCompleted: {
        for (var i = 0; i < windows.length; i++) if (windows[i].focused) at = i
        ask()
        Store.act("preview.refresh")
        rise.restart()
    }
    function go(i) {
        var w = windows[i]
        if (!w) return
        Store.act("window.focus", { id: w.id })
        Store.act("ui.close")
    }

    // ---- over the water: what the mirror shows ----
    Item {
        id: over
        x: -pond.bleed
        width: pond.width + 2 * pond.bleed
        height: pond.horizon
        clip: true
        Text {
            visible: pond.windows.length === 0
            anchors.centerIn: parent
            text: I18n.tr("mod-mizukagami.empty")
            color: Theme.dim
            font { family: Theme.families[0]; pixelSize: Theme.fsTitle }
        }
        Flickable {
            id: flick
            x: pond.side + pond.bleed
            width: parent.width - 2 * x
            height: parent.height
            contentWidth: Math.max(width, row.width)
            flickableDirection: Flickable.HorizontalFlick
            boundsBehavior: Flickable.StopAtBounds
            interactive: contentWidth > width
            Row {
                id: row
                readonly property real gap: 2 * Theme.pad
                readonly property real capH: Theme.controlH
                property real aspects: 1.6
                function measure() {
                    var s = 0
                    for (var i = 0; i < rep.count; i++) { var it = rep.itemAt(i); s += it ? it.aspect : 1.6 }
                    aspects = Math.max(0.1, s)
                }
                // The tallest that lets all stand side by side; from 110 px down the row scrolls instead.
                readonly property real picH: Math.round(Math.max(110, Math.min(pond.horizon - capH - Theme.xs,
                    (flick.width - gap * Math.max(0, rep.count - 1)) / aspects)))
                property real up: 1
                x: Math.max(0, (flick.width - width) / 2)
                y: pond.horizon - capH - picH + (1 - up) * picH * 0.35
                spacing: gap
                activeFocusOnTab: true
                Accessible.role: Accessible.List
                Accessible.name: I18n.tr("mod-mizukagami.title")
                Keys.onLeftPressed: row.step(-1)
                Keys.onRightPressed: row.step(1)
                Keys.onReturnPressed: pond.go(pond.at)
                Keys.onEnterPressed: pond.go(pond.at)
                Keys.onSpacePressed: pond.go(pond.at)
                Keys.onPressed: function (e) {
                    if (e.key === Qt.Key_Home || e.key === Qt.Key_End) {
                        row.step(e.key === Qt.Key_Home ? -pond.at : rep.count - 1 - pond.at)
                        e.accepted = true
                    }
                }
                function step(d) {
                    var n = Math.max(0, Math.min(rep.count - 1, pond.at + d))
                    if (n === pond.at) return
                    pond.at = n
                    var it = rep.itemAt(n)
                    if (!it) return
                    flick.contentX = Math.max(0, Math.min(flick.contentWidth - flick.width, it.x + it.width / 2 - flick.width / 2))
                    row.ringAt(it, 0.55)
                }
                function ringAt(it, s) { water.drop(flick.x + row.x - flick.contentX + it.x + it.width / 2, 3, s) }
                NumberAnimation on up {
                    id: rise
                    running: false
                    from: pond.motion ? 0 : 1; to: 1
                    duration: pond.motion ? Theme.emphMs : 0
                    easing.type: Easing.BezierSpline
                    easing.bezierCurve: Theme.enterCurve
                    onFinished: if (rep.count > 0 && rep.itemAt(pond.at)) row.ringAt(rep.itemAt(pond.at), 0.8)
                }
                Repeater {
                    id: rep
                    // (by id: a list that changes keeps the panes of the windows that stay, and their pictures)
                    model: ScriptModel { values: pond.windows.map(function (w) { return w.id }) }
                    onItemAdded: row.measure()
                    onItemRemoved: Qt.callLater(row.measure)
                    Pane {
                        required property int modelData
                        required property int index
                        win: pond.windows.find(function (w) { return w.id === modelData }) || ({ id: modelData, app_id: "" })
                        onAspectChanged: row.measure()
                        still: pond.previews[modelData] || null
                        canLive: host.canLive
                        open: pond.visible
                        picH: row.picH
                        title: pond.titles[modelData] || ""
                        current: index === pond.at
                        onPicked: pond.go(index)
                        // A window that changes stirs the water at its foot, at most four times a second.
                        property real stirred: 0
                        onChanged: {
                            var now = Date.now()
                            if (rise.running || now - stirred < 250) return
                            stirred = now
                            row.ringAt(this, 0.16)
                        }
                    }
                }
            }
        }
    }

    // ---- the water ----
    Water {
        id: water
        x: -pond.bleed
        y: pond.horizon
        width: pond.width + 2 * pond.bleed
        height: pond.height - pond.horizon + pond.bleed
        over: over
        radius: Math.max(0, Theme.rLg - 1)
        moving: pond.motion
        // The palette's own colours: its deepest ground with a breath of the accent; the crests in its lightest ink.
        deep: Qt.alpha(Qt.tint(Theme.surface, Qt.alpha(Theme.accent, 0.26)), 0.96)
        light: Theme.darkScheme ? Qt.tint("#ffffff", Qt.alpha(Theme.accent, 0.35)) : "#ffffff"
        glint: Theme.darkScheme ? 0.7 : 0.95
        HoverHandler {
            property point was: Qt.point(-100, -100)
            onPointChanged: {
                var q = point.position
                if (!hovered || Math.hypot(q.x - was.x, q.y - was.y) < 46) return
                was = q
                water.drop(q.x, q.y, 0.34)
            }
        }
        // The mirror image is the window too.
        TapHandler {
            onTapped: function (e) {
                water.drop(e.position.x, e.position.y, 1)
                var x = e.position.x - flick.x - row.x + flick.contentX
                for (var i = 0; i < rep.count; i++) {
                    var it = rep.itemAt(i)
                    if (it && x >= it.x && x < it.x + it.width && e.position.y < row.picH) { pond.go(i); return }
                }
            }
        }
    }
}
