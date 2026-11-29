pragma ComponentBehavior: Bound
import QtQuick
import qs.core
import qs.kit
import "format.js" as F

// The bar's glance (W111, docs/ux/sysmon.md "The glance"): a visual, not a sentence. Each stat Settings chose is a ring
// filled to its share, the stat's icon inside, its figure beside ("rings", the default); or the stat's last 30 samples
// beside its figure ("sparks"); or the figures alone ("text"). Calm while fine: the quiet ink of the time family. A level
// above normal colours that stat (warning, error) and at the critical level its icon becomes an exclamation mark — never
// colour alone, never blinking. A sustained trouble tints the widget's ground in the error colour (as the weather widget
// takes the rain colour), so the bar says "look here" once, without moving.
// Forms: horizontal; compact (a crowded bar, B48: the rings alone, the figures in the accessible name and the peek);
// vertical (a side bar: per stat its icon, its short figure and a meter of its share, in the bar's 36 px). Paused: dimmed (the accessible name
// and the peek say "Paused"). A click opens the panel; middle click shows one stat after another, then all again; the right
// click is the shell's module menu (Pause, Trouble watch, By memory, Open in btop; W82). The peek is Peek.qml (K35).
// Visible = subscribed (Ma): hidden, it holds nothing.
Item {
    id: w
    // (set by the bar: a side bar, a crowded bar)
    property bool compact: false
    property bool vertical: false
    // ModLoader hands these in (K26); the views read the core singletons instead.
    required property var i18n
    required property var theme
    required property var store

    Watch { doc: "mod.sysmon"; active: w.visible }

    readonly property var s: Store.docs["mod.sysmon"]
    readonly property bool loaded: s !== undefined && s.loading !== true
    readonly property var stats: loaded && s.bar !== undefined ? s.bar : ["cpu", "mem"]
    // Middle click: 0 shows every chosen stat, n shows only the n-th one.
    property int view: 0
    readonly property var shown: view >= 1 && view <= stats.length ? [stats[view - 1]] : stats
    readonly property bool paused: loaded && s.paused === true
    readonly property string glance: loaded && s.glance ? s.glance : "rings"
    readonly property bool trouble: loaded && !!s.trouble && !paused
    readonly property string level: {
        var l = []
        for (var i = 0; i < shown.length; i++) l.push(F.stat(s, shown[i]).level)
        return F.worst(l)
    }

    function tr(key) { return I18n.tr(key) }

    // The stat's short name ("CPU", "RAM") and its figure.
    function short(stat) { return tr("sysmon.bar." + stat) }
    function figureOf(stat) {
        if (!loaded) return "…"
        if (s.available !== true) return "—"
        var st = F.stat(s, stat)
        return st.text
    }
    function historyOf(stat) {
        if (!loaded || s.available !== true) return []
        var src = stat === "cpu" ? s.cpu : stat === "mem" ? s.mem : stat === "temp" ? s.temp : null
        return src && src.history ? src.history.slice(-30) : []
    }
    function spoken() {
        if (!loaded) return tr("sysmon.panel.loading")
        if (s.available !== true) return tr("sysmon.panel.unavailable")
        var parts = []
        for (var i = 0; i < shown.length; i++) {
            var st = F.stat(s, shown[i])
            var p = tr("sysmon.panel." + shown[i]) + " " + st.text
            if (st.level !== "normal") p += ", " + tr("sysmon.state." + st.level)
            if (shown[i] === "temp" && s.temp === undefined) p += ", " + tr("sysmon.bar.no_sensor")
            parts.push(p)
        }
        return parts.join(", ")
    }

    function open() {
        Store.act("mod.panel.open", { id: "sysmon", panel: "sysmon" })
    }

    readonly property int ringSize: Math.round(Math.min(Theme.barH, Theme.controlH) * 0.62)
    // B48 (the widget's fit): both widths whatever is drawn now — each stat's mark (ring, or icon and spark), then its figure.
    readonly property real markW: glance === "rings" ? ringSize : glance === "sparks" ? Theme.iconSize - 2 + Theme.xs + 30 : Theme.iconSize - 2
    readonly property real gapW: glance === "text" ? Theme.xs : Theme.gap
    readonly property real compactWidth: shown.length * markW + Math.max(0, shown.length - 1) * gapW + Theme.gap * 2
    readonly property real fullWidth: compactWidth + shown.length * (Theme.xs + pctM.width)
    implicitWidth: w.vertical ? Theme.barH : row.implicitWidth + Theme.gap * 2
    implicitHeight: w.vertical ? w.shown.length * w.cellH + Math.max(0, w.shown.length - 1) * Theme.xs + Theme.xs * 2 : Theme.controlH
    opacity: w.paused ? Theme.staleOpacity : 1
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: tr("sysmon.bar.open") + ": " + spoken()
        + (paused ? ", " + tr("sysmon.panel.paused") : "")
        + (trouble ? ", " + tr("sysmon.verdict.trouble") : "")
    Keys.onReturnPressed: w.open()
    Keys.onEnterPressed: w.open()
    Keys.onSpacePressed: w.open()

    // A sustained trouble: the ground takes the error colour, faintly.
    Rectangle {
        visible: w.trouble
        anchors.fill: parent
        anchors.topMargin: w.vertical ? 0 : 3
        anchors.bottomMargin: w.vertical ? 0 : 3
        radius: Theme.rSm
        color: Qt.alpha(Theme.error, 0.18)
    }

    // ---- horizontal (and compact)
    Row {
        id: row
        visible: !w.vertical
        anchors.centerIn: parent
        spacing: w.glance === "text" ? Theme.xs : Theme.gap
        Repeater {
            model: w.vertical ? [] : w.shown
            delegate: Row {
                id: cell
                required property var modelData
                required property int index
                readonly property var st: F.stat(w.s, modelData)
                spacing: Theme.xs
                // (text: the separator between figures)
                Label {
                    visible: w.glance === "text" && cell.index > 0
                    anchors.verticalCenter: parent.verticalCenter
                    text: "·"
                    dim: true
                }
                Gauge {
                    visible: w.glance === "rings"
                    anchors.verticalCenter: parent.verticalCenter
                    width: w.ringSize
                    height: w.ringSize
                    stat: cell.modelData
                    share: cell.st.share
                    level: cell.st.level
                    line: 2.5
                }
                Icon {
                    visible: w.glance !== "rings"
                    anchors.verticalCenter: parent.verticalCenter
                    name: cell.st.level === "critical" ? "priority_high" : F.icon(cell.modelData)
                    glyph: F.glyph(cell.modelData)
                    size: Theme.iconSize - 2
                    filled: true
                    color: cell.st.level === "normal" ? Theme.dim : F.ink(Theme, cell.st.level)
                }
                Spark {
                    visible: w.glance === "sparks" && cell.modelData !== "load"
                    anchors.verticalCenter: parent.verticalCenter
                    width: visible ? 30 : 0
                    height: Math.round(Theme.barH * 0.42)
                    values: w.historyOf(cell.modelData)
                    capacity: 30
                    ceiling: 100
                    stroke: F.ink(Theme, cell.st.level)
                    area: true
                }
                Label {
                    visible: !w.compact
                    anchors.verticalCenter: parent.verticalCenter
                    // Every figure keeps the width of its widest value, so a changing number never moves its neighbours.
                    width: Math.max(implicitWidth, cell.modelData === "load" ? loadM.width : pctM.width)
                    horizontalAlignment: Text.AlignLeft
                    text: w.figureOf(cell.modelData)
                    color: cell.st.level === "critical" ? Theme.error : cell.st.level === "activity" ? Theme.warning : Theme.fg
                    font.weight: cell.st.level === "normal" ? Theme.wRegular : Theme.wBold
                    font.features: { "tnum": 1 }
                }
            }
        }
    }
    TextMetrics { id: pctM; text: "100%"; font.pixelSize: Theme.fs; font.family: Theme.fam(text, Theme.families); font.features: { "tnum": 1 } }
    TextMetrics { id: loadM; text: "10.00"; font.pixelSize: Theme.fs; font.family: Theme.fam(text, Theme.families); font.features: { "tnum": 1 } }

    // ---- vertical: per stat its icon, its short figure and a meter of its share, in the bar's 36 px (no ring: a
    // column cell is too short for one to read, and the meter says the same at that size)
    readonly property int cellH: Theme.iconSize - 2 + vfig.implicitHeight + 3 + 2 * 2
    Label { id: vfig; visible: false; font.pixelSize: Theme.fsCaption; text: "0%" }
    Column {
        id: col
        visible: w.vertical
        anchors.centerIn: parent
        spacing: Theme.xs
        Repeater {
            model: w.vertical ? w.shown : []
            delegate: Column {
                id: vcell
                required property var modelData
                readonly property var st: F.stat(w.s, modelData)
                width: Theme.barH
                height: w.cellH
                spacing: 2
                Icon {
                    anchors.horizontalCenter: parent.horizontalCenter
                    name: vcell.st.level === "critical" ? "priority_high" : F.icon(vcell.modelData)
                    glyph: F.glyph(vcell.modelData)
                    size: Theme.iconSize - 2
                    filled: true
                    color: vcell.st.level === "normal" ? Theme.fg : F.ink(Theme, vcell.st.level)
                }
                Label {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    text: w.figureOf(vcell.modelData)
                    font.pixelSize: Theme.fsCaption
                    font.weight: vcell.st.level === "normal" ? Theme.wRegular : Theme.wBold
                    font.features: { "tnum": 1 }
                    color: vcell.st.level === "critical" ? Theme.error : Theme.fg
                }
                Rectangle {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: Math.round(Theme.barH * 0.6)
                    height: 3
                    radius: 1.5
                    color: Qt.alpha(Theme.outline, 0.45)
                    Rectangle {
                        width: Math.max(vcell.st.share > 0 ? 2 : 0, parent.width * Math.max(0, vcell.st.share))
                        height: parent.height
                        radius: 1.5
                        color: F.ink(Theme, vcell.st.level)
                    }
                }
            }
        }
    }

    FocusRing { anchors.fill: parent; shown: w.activeFocus; corner: Theme.rSm }

    // Left: the panel. Middle: the next view of the stats. The right button is left to the shell (the module menu).
    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
        cursorShape: Qt.PointingHandCursor
        onClicked: function (mouse) {
            if (mouse.button === Qt.MiddleButton) w.view = (w.view + 1) % (w.stats.length + 1)
            else w.open()
        }
    }
}
