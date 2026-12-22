import QtQuick
import "../core"

// Tabs (qs.kit, I631): a view's row of tabs. `model` is the tabs' ids, `current` the open one, `label(id)` its words,
// `count(id)` a count beside them (-1: none). `form`: `line` for a panel's views (words on the row's rule, the open one
// underlined in the ink) or `pill` (a row of Pills) for a choice inside a view. Tab reaches the row, Left and Right move
// along it and open the next, Return, Enter or Space opens one, a click too: each is `picked(id)` — the owner sets `current` (from its document or its own state). A screen
// reader hears page tabs, the open one selected. `focusAt(i)` puts the keys on tab `i`.
Item {
    id: t
    property var model: []
    property string current: ""
    property var label: function (id) { return id }
    property var count: function (id) { return -1 }
    property string form: "pill"
    signal picked(string id)

    implicitWidth: row.implicitWidth
    implicitHeight: row.implicitHeight + (form === "line" ? 1 : 0)

    // The first tab (a view's `focusTarget`), once it is made.
    readonly property Item first: rep.count > 0 ? rep.itemAt(0) : null

    // The open tab: the keys of a view with no better place for them (W118).
    readonly property Item open: rep.count > 0 ? rep.itemAt(Math.max(0, model.indexOf(current))) : null

    function focusAt(i) {
        var it = rep.itemAt(i)
        if (it) it.forceActiveFocus()
    }
    function step(i) {
        var n = (i + t.model.length) % t.model.length
        t.picked(t.model[n])
        t.focusAt(n)
    }

    // W119: the open tab's bar slides over from the tab before (off with motion off or reduced: `Theme.springOn`). A change
    // on the way starts from where the bar is.
    property string was: current
    property real fromX: 0
    property real fromW: 0
    Glide { id: over; to: 1 }
    onCurrentChanged: {
        var o = rep.itemAt(t.model.indexOf(was))
        was = current
        if (!o || t.form !== "line" || !Theme.springOn) { over.snap(1); return }
        var v = over.value
        var x = o.x + (fromX - o.x) * (1 - v), w = o.width + (fromW - o.width) * (1 - v)
        fromX = x
        fromW = w
        over.snap(0)
        over.go()
    }

    // The row's rule under line tabs.
    Rectangle {
        visible: t.form === "line"
        anchors.bottom: parent.bottom
        width: parent.width
        height: 1
        color: Qt.alpha(Theme.outline, 0.6)
    }
    Row {
        id: row
        spacing: t.form === "line" ? Theme.pad + Theme.xs : Theme.xs + 2
        Repeater {
            id: rep
            model: t.model
            Loader {
                id: tab
                required property var modelData
                required property int index
                readonly property bool on: t.current === modelData
                readonly property string words: t.label(modelData)
                sourceComponent: t.form === "line" ? lineTab : pillTab
                activeFocusOnTab: true
                Accessible.role: Accessible.PageTab
                Accessible.name: t.count(modelData) >= 0 ? words + ", " + t.count(modelData) : words
                Accessible.selected: on
                Keys.onLeftPressed: t.step(index - 1)
                Keys.onRightPressed: t.step(index + 1)
                Keys.onReturnPressed: t.picked(modelData)
                Keys.onEnterPressed: t.picked(modelData)
                Keys.onSpacePressed: t.picked(modelData)
                Component {
                    id: pillTab
                    Pill {
                        text: tab.words
                        on: tab.on
                        count: t.count(tab.modelData)
                        activeFocusOnTab: false
                        Accessible.ignored: true
                        onPicked: t.picked(tab.modelData)
                        FocusRing { anchors.fill: parent; anchors.margins: -2; shown: tab.activeFocus; corner: Math.min(Theme.rFull, height / 2) }
                    }
                }
                Component {
                    id: lineTab
                    Item {
                        implicitWidth: words.implicitWidth + (num.visible ? num.implicitWidth + Theme.xs : 0)
                        implicitHeight: words.implicitHeight + Theme.gap + 3
                        Text {
                            id: words
                            y: Theme.xs
                            text: tab.words
                            color: tab.on ? Theme.fg : Theme.dim
                            font.pixelSize: Theme.fsLabel
                            font.weight: tab.on ? Theme.wMedium : Theme.wRegular
                            font.family: Theme.fam(text, Theme.families)
                        }
                        Label {
                            id: num
                            visible: t.count(tab.modelData) >= 0
                            anchors.left: words.right
                            anchors.leftMargin: Theme.xs
                            anchors.baseline: words.baseline
                            text: String(t.count(tab.modelData))
                            color: t.count(tab.modelData) > 0 ? Theme.dataColor(2) : Theme.dim
                            font.pixelSize: Theme.fsCaption
                            font.features: ({ "tnum": 1 })
                        }
                        // The open tab: a short bar in the ink on the row's rule.
                        Rectangle {
                            visible: tab.on
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: -1
                            x: (t.fromX - tab.x) * (1 - over.value)
                            width: parent.width + (t.fromW - parent.width) * (1 - over.value)
                            height: 2
                            radius: 1
                            color: Theme.fg
                        }
                        FocusRing { anchors.fill: parent; anchors.margins: -Theme.xs; shown: tab.activeFocus; corner: Theme.rSm }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: t.picked(tab.modelData)
                        }
                    }
                }
            }
        }
    }
}
