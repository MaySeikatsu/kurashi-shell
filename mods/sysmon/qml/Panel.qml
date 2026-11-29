pragma ComponentBehavior: Bound
import QtQuick
import qs.core
import qs.kit
import "format.js" as F

// The system monitor panel (`panel:sysmon`, W111, docs/ux/sysmon.md "The panel"): a Stage card and a sidebar section (the
// same file; the width comes from the parent). Top to bottom, the order of the question it answers:
//   1. the verdict (Hero): "All calm" / "Busy: CPU 92%" / "CPU critical for 2 min", and in trouble the culprit with End;
//   2. the gauges: CPU, memory, temperature and the GPU as rings with their figures and a word each (the cores, the GiB,
//      the sensor, the GPU asleep and never woken);
//   3. the apps that matter (AppList), with End and Force quit — what is eating it, in the card's first view;
//   4. the history: the last 60 samples of the stat its tabs pick, the levels in effect drawn across it, and for the CPU
//      each core as a bar;
//   5. the quiet facts: load, pressure, swap, disk, network, battery — each only where the machine reports it;
//   6. the footer: how often it samples, what this costs, whether the watch runs, the Lightweight mode.
// Every number and level is the daemon's; this file lays them out. Watched while open (Ma). Pause and Settings are in its
// header (and in the module menu the shell draws, W82).
Item {
    id: p
    // Handed in by ModLoader (K26 loader contract; the core singletons are imported too).
    required property var store
    required property var theme
    required property var i18n

    Watch { doc: "mod.sysmon"; active: p.visible }
    Watch { doc: "mod.sysmon.procs"; active: p.visible }

    property real fillHeight: 0
    // K171: the launcher's `> kill` question holds the keys while it waits (Return answers it); otherwise none.
    readonly property Item focusTarget: appList.askTarget
    // The card's outer width this panel asks for (contract row 66; the Stage clamps it to 360..720 px).
    property int cardWidth: 460
    implicitWidth: cardWidth - 2 * (Theme.pad + 4)
    width: parent ? parent.width : implicitWidth
    implicitHeight: body.implicitHeight

    readonly property var s: Store.docs["mod.sysmon"]
    readonly property var procs: Store.docs["mod.sysmon.procs"]
    readonly property bool ready: s !== undefined && s.loading !== true
    readonly property bool live: ready && s.available === true
    readonly property bool paused: s !== undefined && s.paused === true
    readonly property string pausedBy: s !== undefined && s.paused_by !== undefined ? s.paused_by : ""
    readonly property string verdict: F.verdict(s)
    readonly property var gpu: F.gpu(s)
    readonly property var cores: live && s.cpu.per_core !== undefined ? s.cpu.per_core : []
    property string chart: "cpu"
    property string notice: ""

    function tr(k) { return I18n.tr(k) }

    function detail() {
        switch (verdict) {
        case "fine": return tr("sysmon.verdict.fine_detail")
        case "busy": {
            var apps = procs && procs.apps ? procs.apps : []
            return apps.length > 0 && F.has(apps[0].cpu)
                ? F.fill(tr("sysmon.verdict.busy_detail"), { name: apps[0].name, pct: F.pct(apps[0].cpu) }) : ""
        }
        case "trouble": return s.trouble.culprit ? "" : tr("sysmon.verdict.trouble_none")
        case "paused": return tr(pausedBy === "settings" ? "sysmon.panel.paused_settings" : "sysmon.panel.stale")
        case "none": return tr("sysmon.panel.unavailable")
        default: return ""
        }
    }

    function historyOf(which) {
        if (!live) return []
        var src = which === "cpu" ? s.cpu : which === "mem" ? s.mem : s.temp
        return src && src.history ? src.history : []
    }
    function marksOf(which) {
        if (!live) return []
        var src = which === "cpu" ? s.cpu : which === "mem" ? s.mem : s.temp
        return src && src.levels ? [src.levels.activity, src.levels.critical] : []
    }
    function highest(v) {
        var m = 0
        for (var i = 0; i < v.length; i++) m = Math.max(m, v[i])
        return m
    }
    // The word under each gauge.
    function word(which) {
        if (!live) return ""
        if (which === "cpu") return F.fill(tr("sysmon.panel.cores_n"), { n: s.cpu.cores })
        if (which === "mem") return s.mem ? F.bytes(s.mem.used) + " / " + F.bytes(s.mem.total) : ""
        if (which === "temp") return s.temp ? s.temp.source : tr("sysmon.bar.no_sensor")
        if (which === "gpu") {
            if (!gpu) return ""
            if (gpu.state !== "awake") return tr("sysmon.panel.gpu_asleep_short")
            if (gpu.vram) return F.bytes(gpu.vram.used) + " / " + F.bytes(gpu.vram.total)
            return gpu.vendor || gpu.id
        }
        return ""
    }
    function gauge(which) {
        if (which === "gpu") {
            if (!gpu || gpu.state !== "awake" || !F.has(gpu.util)) return { share: -1, level: "normal", text: "—" }
            return { share: gpu.util / 100, level: "normal", text: F.pct(gpu.util) }
        }
        return F.stat(s, which)
    }

    // The body keeps clear of the card's scroll bar at its end edge (the Stage card scrolls a tall panel, I504).
    PanelColumn {
        id: body
        width: p.width - Theme.pad - Theme.xs
        ready: p.s !== undefined
        loadingWords: p.tr("sysmon.panel.loading")
        spacing: Theme.pad

        // ---- 1. the verdict, and Pause and Settings
        Item {
            width: parent.width
            height: Math.max(hero.implicitHeight, tools.implicitHeight)
            Hero {
                id: hero
                width: parent.width - tools.width - Theme.gap
                verdict: p.verdict
                // (in trouble the culprit has its own box under the title: the title names the kind and the time)
                title: p.verdict === "trouble" ? F.fill(p.tr("sysmon.verdict.trouble_line"), {
                    kind: p.tr("sysmon.face.kind." + p.s.trouble.kind), time: F.since(p.s.trouble.since, p.tr) })
                    : F.headline(p.s, p.tr)
                detail: p.detail()
                trouble: p.live && p.s.trouble ? p.s.trouble : null
            }
            Row {
                id: tools
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: Theme.xs
                IconButton {
                    icon: p.paused ? "play_arrow" : "pause"
                    glyph: p.paused ? "▶" : "‖"
                    lit: p.paused
                    enabled: p.pausedBy !== "settings"
                    a11y: p.pausedBy === "settings" ? p.tr("sysmon.panel.paused_settings_short")
                        : p.tr(p.paused ? "sysmon.panel.resume" : "sysmon.panel.pause")
                    onClicked: Store.act("sysmon.pause", { paused: !p.paused }, function (d, err) {
                        p.notice = err ? p.tr(err.msg) : ""
                    })
                }
                IconButton {
                    icon: "tune"
                    glyph: "⚙"
                    a11y: p.tr("sysmon.panel.menu.settings")
                    onClicked: {
                        Store.act("settings.open", { key: "mods.sysmon.interval" })
                        Store.act("ui.close")
                    }
                }
            }
        }
        Note {
            visible: p.notice !== ""
            error: true
            text: p.notice
        }
        Note {
            visible: p.live && p.s.host !== undefined && p.s.host !== null
            text: visible ? p.tr("sysmon.panel.host." + p.s.host) : ""
        }

        // ---- 2. the gauges
        Row {
            id: gauges
            visible: p.live
            width: parent.width
            opacity: p.paused ? Theme.staleOpacity : 1
            readonly property var which: p.gpu ? ["cpu", "mem", "temp", "gpu"] : ["cpu", "mem", "temp"]
            readonly property real colW: width / which.length
            Repeater {
                model: gauges.which
                delegate: Column {
                    id: gcell
                    required property string modelData
                    readonly property var st: p.gauge(modelData)
                    width: gauges.colW
                    spacing: Theme.xs
                    Accessible.role: Accessible.StaticText
                    Accessible.name: p.tr("sysmon.panel." + modelData) + ": " + gcell.st.text
                        + (gcell.st.level !== "normal" ? ", " + p.tr("sysmon.state." + gcell.st.level) : "")
                        + (p.word(modelData) !== "" ? ", " + p.word(modelData) : "")
                    Gauge {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 60
                        height: 60
                        stat: gcell.modelData
                        share: gcell.st.share
                        level: gcell.st.level
                        figure: gcell.st.text
                        line: 5
                        dimmed: gcell.modelData === "gpu" && (!p.gpu || p.gpu.state !== "awake")
                    }
                    Label {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        elide: Text.ElideRight
                        font.pixelSize: Theme.fsLabel
                        font.weight: Theme.wMedium
                        text: p.tr("sysmon.panel." + gcell.modelData)
                    }
                    Label {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        elide: Text.ElideRight
                        dim: true
                        font.pixelSize: Theme.fsCaption
                        font.features: { "tnum": 1 }
                        text: p.word(gcell.modelData)
                    }
                }
            }
        }
        // No sensor: what was looked for, so the user can name one (never a 0).
        Note {
            visible: p.live && p.s.temp === undefined && p.s.temp_search !== undefined
            text: !visible ? "" : p.tr("sysmon.panel.no_sensor") + " " + (p.s.temp_search.found.length === 0
                ? F.fill(p.tr("sysmon.panel.searched.none"), { wanted: p.s.temp_search.wanted.join(", ") })
                : F.fill(p.tr("sysmon.panel.searched"), { wanted: p.s.temp_search.wanted.join(", "), found: p.s.temp_search.found.join(", ") }))
        }

        // ---- 3. the apps (what is eating it: before the history, so it stands in the first view of a card at half the screen)
        AppList {
            id: appList
            visible: p.live
            width: parent.width
            doc: p.procs
            opacity: p.paused ? Theme.staleOpacity : 1
        }

        // ---- 4. the history
        Column {
            visible: p.live
            width: parent.width
            spacing: Theme.gap
            opacity: p.paused ? Theme.staleOpacity : 1
            Tabs {
                width: parent.width
                form: "line"
                model: p.s && p.s.temp !== undefined ? ["cpu", "mem", "temp"] : ["cpu", "mem"]
                current: p.chart
                label: function (id) { return p.tr("sysmon.panel." + id) }
                onPicked: function (id) { p.chart = id }
            }
            Spark {
                width: parent.width
                height: 64
                values: p.historyOf(p.chart)
                capacity: 60
                ceiling: 100
                area: true
                marks: p.marksOf(p.chart)
                stroke: F.ink(Theme, F.stat(p.s, p.chart).level)
                description: F.fill(p.tr("sysmon.panel.history"), { what: p.tr("sysmon.panel." + p.chart), n: p.historyOf(p.chart).length })
            }
            Label {
                width: parent.width
                dim: true
                font.pixelSize: Theme.fsCaption
                font.features: { "tnum": 1 }
                text: {
                    var h = p.historyOf(p.chart)
                    if (h.length === 0) return ""
                    var top = p.highest(h)
                    return F.fill(p.tr("sysmon.panel.history_caption"), {
                        time: F.since(h.length * (p.s.interval_s || 2), p.tr),
                        max: p.chart === "temp" ? F.temp(top) : F.pct(top)
                    })
                }
            }
            // Each core, under the CPU's history: up to 64 bars; above that the average stands (more would be noise).
            Row {
                id: coreRow
                visible: p.chart === "cpu" && p.cores.length > 1 && p.cores.length <= 64
                width: parent.width
                height: 26
                spacing: p.cores.length > 32 ? 1 : 2
                Repeater {
                    model: coreRow.visible ? p.cores : []
                    delegate: Item {
                        required property var modelData
                        required property int index
                        width: (coreRow.width - coreRow.spacing * (p.cores.length - 1)) / p.cores.length
                        height: coreRow.height
                        Accessible.role: Accessible.StaticText
                        Accessible.name: F.fill(p.tr("sysmon.panel.core"), { n: index + 1, pct: F.pct(modelData) })
                        Rectangle {
                            anchors.fill: parent
                            radius: 2
                            color: Qt.alpha(Theme.outline, 0.25)
                        }
                        Rectangle {
                            anchors.bottom: parent.bottom
                            width: parent.width
                            height: Math.max(2, parent.height * Math.min(100, parent.modelData) / 100)
                            radius: 2
                            color: F.ink(Theme, p.s.cpu.levels && p.s.cpu.levels.critical && parent.modelData >= p.s.cpu.levels.critical ? "critical"
                                : p.s.cpu.levels && p.s.cpu.levels.activity && parent.modelData >= p.s.cpu.levels.activity ? "activity" : "normal")
                        }
                    }
                }
            }
            Note {
                visible: p.chart === "cpu" && p.cores.length > 64
                text: F.fill(p.tr("sysmon.panel.cores_avg"), { n: p.cores.length })
            }
        }

        // ---- 5. the quiet facts
        Grid {
            id: facts
            visible: p.live
            width: parent.width
            columns: 3
            columnSpacing: Theme.pad
            rowSpacing: Theme.pad
            opacity: p.paused ? Theme.staleOpacity : 1
            readonly property real cellW: (width - 2 * columnSpacing) / 3
            Fact {
                visible: p.live && F.has(p.s.load1)
                width: facts.cellW
                icon: "speed"
                glyph: "≈"
                name: p.tr("sysmon.panel.load")
                value: p.live ? F.load(p.s.load1) : ""
                word: p.live ? F.fill(p.tr("sysmon.panel.load_of"), { n: p.s.cpu.cores }) : ""
                share: p.live && p.s.cpu.cores > 0 && F.has(p.s.load1) ? p.s.load1 / p.s.cpu.cores : -1
            }
            Fact {
                visible: p.live && p.s.pressure !== undefined && p.s.pressure.memory !== undefined
                width: facts.cellW
                icon: "compress"
                glyph: "⇊"
                name: p.tr("sysmon.panel.pressure_mem")
                value: visible ? F.pct(p.s.pressure.memory.some) : ""
                word: visible ? [p.s.pressure.cpu ? p.tr("sysmon.bar.cpu") + " " + F.pct(p.s.pressure.cpu.some) : "",
                    p.s.pressure.io ? "IO " + F.pct(p.s.pressure.io.some) : ""].filter(function (x) { return x !== "" }).join(" · ") : ""
                share: visible ? p.s.pressure.memory.some / 100 : -1
                ink: visible && p.s.pressure.memory.some >= 10 ? Theme.warning : Theme.secondary
            }
            Fact {
                visible: p.live && p.s.mem !== undefined && p.s.mem.swap !== undefined && p.s.mem.swap.total > 0
                width: facts.cellW
                icon: "swap_horiz"
                glyph: "⇄"
                name: p.tr("sysmon.panel.swap")
                value: visible ? F.bytes(p.s.mem.swap.used) : ""
                word: visible ? F.fill(p.tr("sysmon.panel.of"), { total: F.bytes(p.s.mem.swap.total) })
                    + (p.s.mem.zram ? " · " + F.fill(p.tr("sysmon.panel.zram"), { r: p.s.mem.zram.ratio.toFixed(1) }) : "") : ""
                share: visible ? p.s.mem.swap.used / p.s.mem.swap.total : -1
            }
            Fact {
                visible: p.live && p.s.disk !== undefined
                width: facts.cellW
                icon: "hard_drive"
                glyph: "▭"
                name: p.tr("sysmon.panel.disk")
                value: visible ? F.rate(p.s.disk.read_bps) : ""
                word: visible ? F.fill(p.tr("sysmon.panel.write"), { r: F.rate(p.s.disk.write_bps) }) : ""
            }
            Fact {
                visible: p.live && p.s.net !== undefined
                width: facts.cellW
                icon: "swap_vert"
                glyph: "⇅"
                name: p.tr("sysmon.panel.net")
                value: visible ? "↓ " + F.rate(p.s.net.rx_bps) : ""
                word: visible ? "↑ " + F.rate(p.s.net.tx_bps) : ""
            }
            Fact {
                visible: p.live && p.s.battery !== undefined
                width: facts.cellW
                icon: p.live && p.s.battery && p.s.battery.state === "charging" ? "battery_charging_full" : "battery_5_bar"
                glyph: "▮"
                name: p.tr("sysmon.panel.battery")
                value: visible ? (F.has(p.s.battery.watts) ? F.watts(p.s.battery.watts) : F.pct(p.s.battery.percent)) : ""
                word: {
                    if (!visible) return ""
                    var b = p.s.battery
                    var parts = [p.tr("sysmon.battery.state." + b.state)]
                    if (F.has(b.minutes_left)) parts.push(b.minutes_left < 60 ? F.fill(p.tr("sysmon.battery.left.m"), { m: b.minutes_left })
                        : F.fill(p.tr("sysmon.battery.left.hm"), { h: Math.floor(b.minutes_left / 60), m: b.minutes_left % 60 }))
                    return parts.join(" · ")
                }
                share: visible && F.has(p.s.battery.percent) ? p.s.battery.percent / 100 : -1
            }
        }
        // What drains the battery: the app that uses the most CPU while it discharges.
        Note {
            visible: p.live && p.s.battery !== undefined && p.s.battery.state === "discharging"
                && p.procs && p.procs.apps && p.procs.apps.length > 0 && F.has(p.procs.apps[0].cpu)
            text: visible ? F.fill(p.tr("sysmon.battery.drain"), { name: p.procs.apps[0].name, pct: F.pct(p.procs.apps[0].cpu) }) : ""
        }
        // The GPUs the gauge does not show, one line each (asleep ones included: never sampled).
        Repeater {
            model: p.live ? (p.s.gpus || []).filter(function (g) { return g !== p.gpu }) : []
            delegate: Note {
                required property var modelData
                text: p.tr("sysmon.panel.gpu") + " " + modelData.id + " · " + (modelData.state === "awake"
                    ? (F.has(modelData.util) ? F.pct(modelData.util) : p.tr("sysmon.panel.gpu_no_util")) : p.tr("sysmon.panel.gpu_asleep"))
            }
        }

        Note {
            visible: p.live && p.s.temp !== undefined && p.s.temp.kind === "control"
            text: p.tr("sysmon.panel.temp.control")
        }

        // ---- 6. the footer
        Note {
            visible: p.live
            text: {
                if (!p.live) return ""
                var parts = [F.fill(p.tr(p.s.light === true ? "sysmon.panel.footer_light" : "sysmon.panel.footer"), { s: p.s.interval_s })]
                if (p.s.cost && F.has(p.s.cost.share))
                    parts.push(F.fill(p.tr("sysmon.panel.cost"), { pct: p.s.cost.share < 0.1 ? "<0.1" : p.s.cost.share.toFixed(1) }))
                parts.push(p.tr(p.s.watching === true ? "sysmon.panel.watching" : "sysmon.panel.not_watching"))
                return parts.join(" · ")
            }
        }
    }
}
