import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.core
import qs.components

// The terminal's bar module (`widget:terminal`; docs/ux/terminal.md "The bar module"). Three forms (`bar_mode`):
//   icon    a shell symbol, lit while the drop-down is out;
//   status  the symbol and the active tab's state: the program in the foreground, else the directory's last part;
//   input   a field: a click (or Enter on its tab stop) takes the keyboard, Enter runs the line in the terminal (`run_in`:
//           the current tab or a new one; `input_target`: show the drop-down, or run quietly), Up/Down walk the history,
//           Esc gives the keyboard back. The bar's own window takes no keyboard, so the field is a small layer window of its
//           own laid over the module while it is used (mapped on the click, gone on Enter or Esc: 0 frames otherwise).
// A hover or a click opens the terminal's card here (`panel:terminal`, through ModWidget: the shell's hover machinery);
// a middle click toggles the drop-down. Visible = subscribed (Ma).
Item {
    id: w
    required property var store
    required property var theme
    required property var i18n
    property bool vertical: false
    // The bar's fit (docs/ux/bar-fit.md): the field is elastic down to `minWidth`; compact is the symbol alone.
    property bool compact: false
    property real room: 100000
    readonly property real fullWidth: mode === "input" ? Theme.barH + 220 : (mode === "status" && statusText !== "" ? Theme.barH + Math.min(200, Math.ceil(tm.advanceWidth) + 2) + Theme.gap : Theme.barH)
    readonly property real compactWidth: Theme.barH
    readonly property bool elastic: mode !== "icon"
    readonly property real minWidth: mode === "input" ? Theme.barH + 120 : Theme.barH

    property bool live: visible
    Watch { doc: "mod.terminal"; active: w.live }
    readonly property var d: Store.docs["mod.terminal"] || ({})
    readonly property var s: d.settings || ({})
    readonly property string mode: vertical || compact ? "icon" : String(s.bar_mode || "icon")
    readonly property bool out: !!(d.dropdown && d.dropdown.open)
    readonly property var host: d.host || ({})
    readonly property bool broken: host.state === "missing" || host.state === "failed" || host.crashed === true
    readonly property string outName: QsWindow.window && QsWindow.window.screen ? QsWindow.window.screen.name : ""
    readonly property var activeTab: {
        var t = d.tabs || []
        for (var i = 0; i < t.length; i++) if (t[i].id === d.active) return t[i]
        return null
    }
    function tail(p) { var parts = String(p || "").split("/").filter(function (x) { return x !== "" }); return parts.length ? parts[parts.length - 1] : "" }
    readonly property string statusText: !activeTab ? "" : (activeTab.program ? String(activeTab.program) : tail(activeTab.cwd || activeTab.dir))

    implicitWidth: Math.max(compactWidth, Math.min(room, fullWidth))
    implicitHeight: Theme.barH
    activeFocusOnTab: true
    Accessible.role: mode === "input" ? Accessible.EditableText : Accessible.Button
    Accessible.name: (broken ? I18n.tr("terminal.widget.broken") : I18n.tr("terminal.widget"))
        + (out ? ", " + I18n.tr("terminal.widget.out") : "")
        + (statusText !== "" ? ", " + statusText : "")

    function toggle() { Store.act("terminal.toggle", outName !== "" ? { output: outName } : {}) }
    // Enter on the tab stop: the field in input mode, else the card (as every module's key opens its card).
    Keys.onReturnPressed: mode === "input" ? field.open() : Store.act("mod.panel.open", { id: "terminal", panel: "terminal" })
    Keys.onEnterPressed: mode === "input" ? field.open() : Store.act("mod.panel.open", { id: "terminal", panel: "terminal" })

    Icon {
        id: glyph
        x: (Theme.barH - width) / 2
        y: (Theme.barH - height) / 2
        name: "terminal"
        glyph: "›_"
        filled: w.out
        color: w.broken ? Theme.error : (w.out ? Theme.accent : Theme.fg)
    }
    // (measured apart from the label, B139: an elided Text sized to its slot reports no natural width)
    TextMetrics { id: tm; font: statusLabel.font; text: statusLabel.text }
    Text {
        id: statusLabel
        visible: w.mode === "status" && w.statusText !== ""
        x: Theme.barH
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(0, w.width - Theme.barH - Theme.xs)
        elide: Text.ElideRight
        text: w.statusText
        color: w.activeTab && w.activeTab.program ? Theme.fg : Theme.dim
        font.pixelSize: Theme.fs
        font.family: Theme.tok("font.family_mono", "monospace")
    }

    // The field's face in the bar (what the user sees before and after typing).
    Rectangle {
        id: face
        visible: w.mode === "input"
        x: Theme.barH
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(0, w.width - Theme.barH - Theme.xs)
        height: Theme.barH - 10
        radius: Theme.rSm
        color: Qt.alpha(Theme.fg, 0.08)
        border.width: 1
        border.color: field.visible ? Theme.accent : Qt.alpha(Theme.fg, 0.18)
        Text {
            anchors.verticalCenter: parent.verticalCenter
            x: Theme.gap
            width: parent.width - 2 * Theme.gap
            elide: Text.ElideRight
            visible: !field.visible
            text: I18n.tr("terminal.input.placeholder").replace("{prefix}", String(w.s.run_prefix || "!"))
            color: Theme.dim
            font.pixelSize: Theme.fs
            font.family: Theme.tok("font.family_mono", "monospace")
        }
    }

    // The field itself: a layer window over the face while it is used, so the keyboard can reach it.
    PanelWindow {
        id: field
        visible: false
        screen: QsWindow.window ? QsWindow.window.screen : null
        color: "transparent"
        exclusionMode: ExclusionMode.Ignore
        exclusiveZone: 0
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "kurashi-terminal-field"
        WlrLayershell.keyboardFocus: visible ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
        anchors.top: true
        anchors.left: true
        property point at: Qt.point(0, 0)
        // The favourite folders (Tab on an empty field): a menu under the field (over it on a bottom bar), in the window.
        property bool picking: false
        readonly property var favs: (w.s.favourites || [])
        readonly property bool up: !!screen && at.y > screen.height / 2
        readonly property real pickW: Math.max(face.width, 300)
        readonly property real pickH: picking ? pickCol.implicitHeight + 2 * Theme.pad : 0
        margins.left: at.x
        margins.top: at.y - (up && picking ? pickH + Theme.xs : 0)
        implicitWidth: Math.max(1, picking ? pickW : face.width)
        implicitHeight: Math.max(1, face.height + (picking ? pickH + Theme.xs : 0))
        function pickTree() {
            var kids = []
            for (var i = 0; i < favs.length; i++) {
                var f = favs[i], name = String(f.label || "") !== "" ? String(f.label) : w.tail(f.path)
                kids.push({ id: 100 + i, enabled: f.missing !== true,
                            label: f.missing === true ? I18n.tr("terminal.menu.dir_missing").replace("{label}", name)
                                                      : I18n.tr("terminal.dir.open").replace("{label}", name) })
            }
            if (kids.length === 0) kids.push({ id: 1, enabled: false, label: I18n.tr("terminal.menu.no_favourites") })
            return { children: kids }
        }
        function pick(id) {
            var f = favs[id - 100]
            picking = false
            if (!f) return
            Store.act("terminal.open_dir", { path: f.path, show: w.s.input_target !== "quiet", output: w.outName })
            close()
        }
        property int hist: -1
        function open() {
            if (w.mode !== "input" || !QsWindow.window) return
            var o = Light.originOf(QsWindow.window)
            var p = face.mapToItem(null, 0, 0)
            at = Qt.point(Math.round(o.x + p.x), Math.round(o.y + p.y))
            hist = -1
            input.text = ""
            visible = true
            input.forceActiveFocus()
        }
        function close() { picking = false; visible = false }
        MenuCard {
            visible: field.picking
            width: field.pickW
            height: field.pickH
            y: field.up ? 0 : face.height + Theme.xs
            Accessible.role: Accessible.PopupMenu
            Accessible.name: I18n.tr("terminal.menu.favourites")
            Column {
                id: pickCol
                x: Theme.pad
                y: Theme.pad
                width: field.pickW - 2 * Theme.pad
                TrayMenu {
                    id: picker
                    objectName: "terminal-field-picker"
                    width: parent.width
                    tree: field.picking ? field.pickTree() : null
                    onChosen: id => field.pick(id)
                }
            }
        }
        Rectangle {
            y: field.up && field.picking ? field.pickH + Theme.xs : 0
            width: face.width
            height: face.height
            radius: Theme.rSm
            color: Theme.surface
            border.width: 1
            border.color: Theme.accent
            TextInput {
                id: input
                anchors.verticalCenter: parent.verticalCenter
                x: Theme.gap
                width: parent.width - 2 * Theme.gap
                clip: true
                color: Theme.fg
                selectionColor: Qt.alpha(Theme.accent, 0.4)
                font.pixelSize: Theme.fs
                font.family: Theme.tok("font.family_mono", "monospace")
                Accessible.role: Accessible.EditableText
                Accessible.name: I18n.tr("terminal.input.a11y")
                // (while the folders are listed the keys walk them: TrayMenu's Up/Down and Enter; Esc puts them away, any
                // other key goes on to the field. The specific handlers come before Keys.onPressed, so each asks first.)
                Keys.onPressed: e => {
                    if (field.picking) { field.picking = false; return }
                    if (e.key === Qt.Key_Tab && input.text === "") { field.picking = true; picker.step(1); e.accepted = true }
                }
                Keys.onReturnPressed: field.picking ? picker.handleKey(Qt.Key_Return) : field.run()
                Keys.onEnterPressed: field.picking ? picker.handleKey(Qt.Key_Return) : field.run()
                Keys.onEscapePressed: { if (field.picking) field.picking = false; else field.close() }
                Keys.onUpPressed: field.picking ? picker.handleKey(Qt.Key_Up) : field.walk(1)
                Keys.onDownPressed: field.picking ? picker.handleKey(Qt.Key_Down) : field.walk(-1)
                onActiveFocusChanged: if (!activeFocus && field.visible) field.close()
            }
        }
        function walk(by) {
            var h = w.d.history || []
            if (h.length === 0) return
            hist = Math.max(-1, Math.min(h.length - 1, hist + by))
            input.text = hist < 0 ? "" : String(h[h.length - 1 - hist])
            input.cursorPosition = input.text.length
        }
        function run() {
            var t = input.text
            if (t.trim() === "") { close(); return }
            Store.act("terminal.run", { text: t, show: w.s.input_target !== "quiet", output: w.outName })
            close()
        }
    }

    FocusRing { anchors.fill: parent; shown: w.activeFocus; corner: Theme.rSm }
    // The field's click: its own (the card opens on a hover, or a click on the symbol).
    MouseArea {
        visible: w.mode === "input"
        x: face.x
        width: face.width
        height: parent.height
        cursorShape: Qt.IBeamCursor
        onClicked: field.open()
    }
    MouseArea {
        width: w.mode === "input" ? Theme.barH : parent.width
        height: parent.height
        acceptedButtons: Qt.MiddleButton
        onClicked: w.toggle()
    }
}
