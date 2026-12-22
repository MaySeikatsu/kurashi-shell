import QtQuick
import "../core"
import "../components"
import "../state"

// The shell's own keyboard, inside its own surface: `mode` "digits" (a pad) or "letters". It types into nothing itself:
// `typed`, `erased`, `cleared`, `done`. A letter counts when it is let go, shown enlarged while it is pressed.
Item {
    id: k
    property string mode: "letters"
    property bool both: false           // a pad that can switch to letters and back
    property int keyH: 48
    property int gap: 5
    property bool inert: false
    property bool walks: pad            // the arrows (a pad's D-pad) go from key to key
    property string go: "check"
    property string goGlyph: "✓"
    property string goName: I18n.tr("mobile.keys.done")
    signal typed(string text)
    signal erased()
    signal cleared()
    signal done()
    property bool shift: false
    property int page: 0                // letters: 0 the letters, 1 numbers and signs, 2 more signs
    readonly property bool pad: mode === "digits"
    readonly property var rows: pad
        ? [["1", "2", "3"], ["4", "5", "6"], ["7", "8", "9"], [both ? "{abc}" : "", "0", "{del}"], ["{go}"]]
        : page === 0 ? [["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"], ["a", "s", "d", "f", "g", "h", "j", "k", "l"],
                        ["{shift}", "z", "x", "c", "v", "b", "n", "m", "{del}"], ["{123}", ",", "{space}", ".", "{go}"]]
        : page === 1 ? [["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"], ["@", "#", "&", "_", "-", "+", "(", ")", "/"],
                        ["{more}", "*", "\"", "'", ":", ";", "!", "?", "{del}"], ["{abc}", ",", "{space}", ".", "{go}"]]
        : [["~", "`", "|", "=", "%", "^", "{", "}", "[", "]"], ["<", ">", "\\", "€", "£", "¥", "$", "°", "•"],
           ["{more}", "*", "\"", "'", ":", ";", "!", "?", "{del}"], ["{abc}", ",", "{space}", ".", "{go}"]]
    implicitHeight: rows.length * (keyH + gap) - gap + Theme.shadowDy
    function weight(x) { return pad ? 1 : x === "{space}" ? 4.4 : x === "{go}" ? 1.8 : x === "{123}" || (x === "{abc}") ? 1.6 : x.length > 1 ? 1.45 : 1 }
    // A key marked by the arrows of a surface that may not have the keyboard itself (the lock on a pair: the compositor
    // chooses the screen): `walk` moves the mark, and the owner presses `at`.
    property string at: ""
    function has(x) { return rows.some(function (l) { return l.indexOf(x) >= 0 }) }
    function middle(line, i) { var s = 0, m = 0; for (var c = 0; c < line.length; c++) { if (c === i) m = s + weight(line[c]) / 2; s += weight(line[c]) } return m / s }
    function walk(dx, dy) {
        var r = -1, c = -1
        for (var i = 0; i < rows.length; i++) if (at !== "" && rows[i].indexOf(at) >= 0) { r = i; c = rows[i].indexOf(at) }
        if (r < 0) { at = rows[0][0]; return }
        if (dx !== 0) { var n = rows[r][c + dx]; if (n) at = n; return }
        var line = rows[r + dy]
        if (!line) return
        var m = middle(rows[r], c), best = "", d = 9
        for (var j = 0; j < line.length; j++) { var e = Math.abs(middle(line, j) - m); if (line[j] !== "" && e < d) { d = e; best = line[j] } }
        if (best !== "") at = best
    }
    onRowsChanged: if (at !== "" && !has(at)) at = rows[0][0]
    function press(x) {
        if (inert || x === "") return
        switch (x) {
        case "{del}": erased(); return
        case "{go}": done(); return
        case "{shift}": shift = !shift; return
        case "{123}": page = 1; return
        case "{more}": page = page === 1 ? 2 : 1; return
        case "{abc}": if (pad) mode = "letters"; else if (page > 0) page = 0; return
        case "{pad}": mode = "digits"; return
        case "{space}": typed(" "); return
        }
        typed(shift && page === 0 ? x.toUpperCase() : x)
        shift = false
    }
    opacity: inert ? Theme.staleOpacity : 1
    Column {
        anchors.horizontalCenter: parent.horizontalCenter
        spacing: k.gap
        Repeater {
            model: k.rows
            delegate: Row {
                id: line
                required property var modelData
                required property int index
                readonly property real units: { var s = 0; for (var i = 0; i < modelData.length; i++) s += k.weight(modelData[i]); return s }
                readonly property real unit: k.pad ? (Math.min(k.width, 312) - (modelData.length - 1) * 8) / modelData.length
                    : index === 0 || index === 1 ? (k.width - 9 * k.gap) / 10 : (k.width - (modelData.length - 1) * k.gap) / units
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: k.pad ? 8 : k.gap
                Repeater {
                    model: line.modelData
                    delegate: Item {
                        id: cap
                        required property string modelData
                        readonly property string name: modelData
                        readonly property bool letter: name.length === 1
                        readonly property string face: k.shift && k.page === 0 && letter ? name.toUpperCase() : name
                        readonly property string icon: name === "{del}" ? "backspace" : name === "{shift}" ? "shift" : name === "{go}" && !k.pad ? k.go : ""
                        width: line.unit * k.weight(name)
                        height: k.keyH + (line.index === k.rows.length - 1 ? Theme.shadowDy : 0)
                        visible: name !== "" || k.pad
                        activeFocusOnTab: k.walks && name !== ""
                        Keys.onReturnPressed: k.press(name)
                        Keys.onEnterPressed: k.press(name)
                        Keys.onSpacePressed: k.press(name)
                        Accessible.role: Accessible.Button
                        Accessible.name: name === "{del}" ? I18n.tr("mobile.keys.erase") : name === "{go}" ? k.goName : name === "{shift}" ? I18n.tr("mobile.keys.shift")
                            : name === "{space}" ? I18n.tr("mobile.keys.space") : name === "{abc}" ? I18n.tr("mobile.keys.letters") : name === "{123}" || name === "{more}" ? I18n.tr("mobile.keys.signs") : face
                        Accessible.onPressAction: k.press(name)
                        Block {
                            id: blk
                            visible: cap.name !== ""
                            width: parent.width
                            height: k.keyH
                            radius: k.pad ? Theme.rLg : Theme.rSm
                            ringScale: k.pad ? 1 : 0.4
                            softScale: 0.3
                            fill: cap.name === "{go}" ? Theme.accent : (cap.name === "{shift}" && k.shift) ? Theme.selected
                                : cap.letter || cap.name === "{space}" ? Theme.containerHigh : Theme.container
                            pressed: area.pressed
                            Item {
                                width: blk.width - 2 * blk.inset
                                height: blk.faceH - 2 * blk.inset
                                readonly property color ink: cap.name === "{go}" ? Theme.fgOnAccent : cap.name === "{shift}" && k.shift ? Theme.fgOnSelected : Theme.fg
                                Icon { anchors.centerIn: parent; visible: cap.icon !== ""; name: cap.icon; glyph: cap.name === "{del}" ? "⌫" : cap.name === "{shift}" ? "⇧" : k.goGlyph; size: 20; color: parent.ink }
                                Label {
                                    anchors.centerIn: parent
                                    visible: cap.icon === "" && cap.name !== "{space}"
                                    color: parent.ink
                                    font.pixelSize: cap.letter ? Math.round(Theme.fsTitle * (k.pad ? 1.35 : 1.1)) : Theme.fs
                                    font.weight: k.pad || !cap.letter ? Theme.wBold : Font.Normal
                                    text: cap.name === "{123}" ? "?123" : cap.name === "{abc}" ? "abc" : cap.name === "{more}" ? (k.page === 1 ? "=\\<" : "?123") : cap.name === "{go}" ? k.goName : cap.face
                                }
                            }
                        }
                        Focus { shown: Touch.keys && (cap.activeFocus || k.at === cap.name && cap.name !== ""); corner: blk.radius; anchors.bottomMargin: cap.height - blk.faceH }
                        // The key enlarged over the finger.
                        Rectangle {
                            visible: area.pressed && cap.letter && !k.pad
                            z: 5
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: -height - 4
                            width: Math.max(44, parent.width + 8)
                            height: 52
                            radius: Theme.rLg
                            color: Theme.selected
                            border.width: Math.max(1, Theme.outlineW)
                            border.color: Theme.outlineW > 0 ? Theme.outlineColor : Theme.outline
                            Label { anchors.centerIn: parent; color: Theme.fgOnSelected; font.pixelSize: Math.round(Theme.fsTitle * 1.5); text: cap.face }
                        }
                        MouseArea {
                            id: area
                            property bool letter: !k.pad
                            anchors.fill: parent
                            // (the gap between two keys belongs to them)
                            anchors.margins: -k.gap / 2
                            preventStealing: true
                            enabled: cap.name !== "" && !k.inert
                            onPressed: Touch.keys = false
                            onReleased: if (containsMouse) k.press(cap.name)
                            onPressAndHold: if (cap.name === "{del}") k.cleared(); else if (cap.name === "{abc}" && !k.pad && k.both) k.press("{pad}")
                        }
                    }
                }
            }
        }
    }
}
