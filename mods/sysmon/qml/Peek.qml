import QtQuick
import qs.core
import qs.kit
import "format.js" as F

// The sysmon peek (W111, docs/ux/sysmon.md "The peek"): the glance in words — the verdict first ("All calm", "Busy: CPU",
// "CPU critical for 2 min · stress (Ghostty)"), then each stat with its figure, the cores (highest and average), memory
// pressure, the app that uses the most CPU, and how often it samples. The Stage draws it on hover or keyboard focus of
// the bar widget (K35). It subscribes to the summary and to the app list only while it shows (Ma).
PeekLines {
    id: peek
    // Handed in by ModLoader (K26); the core singletons are imported too.
    required property var store
    required property var theme
    required property var i18n
    Watch { doc: "mod.sysmon" }
    Watch { doc: "mod.sysmon.procs" }

    readonly property var s: Store.docs["mod.sysmon"]
    readonly property var procs: Store.docs["mod.sysmon.procs"]

    function tr(key) { return I18n.tr(key) }

    lines: {
        var v = F.verdict(s)
        if (v === "loading") return [tr("sysmon.panel.loading")]
        var out = [F.headline(s, tr)]
        if (v === "none") return out
        var stats = ["cpu", "mem", "temp"]
        var figs = []
        for (var i = 0; i < stats.length; i++) {
            var st = F.stat(s, stats[i])
            if (st.value !== null) figs.push(tr("sysmon.bar." + stats[i]) + " " + st.text)
        }
        if (figs.length > 0) out.push(figs.join(" · "))
        var per = s.cpu !== undefined ? s.cpu.per_core : undefined
        if (per !== undefined && per.length > 0) {
            var max = 0
            var sum = 0
            for (var c = 0; c < per.length; c++) {
                max = Math.max(max, per[c])
                sum += per[c]
            }
            out.push(F.fill(tr("sysmon.bar.peek.cores"), { max: Math.round(max), avg: Math.round(sum / per.length) }))
        }
        if (s.pressure !== undefined && s.pressure.memory !== undefined)
            out.push(F.fill(tr("sysmon.peek.pressure"), { v: Math.round(s.pressure.memory.some) }))
        var apps = procs && procs.apps ? procs.apps : []
        if (apps.length > 0 && F.has(apps[0].cpu))
            out.push(F.fill(tr("sysmon.bar.peek.top"), { name: F.name(apps[0].name, 24), pct: F.pct(apps[0].cpu) }))
        out.push(F.fill(tr(s.light === true ? "sysmon.panel.footer_light" : "sysmon.panel.footer"), { s: s.interval_s }))
        return out
    }
}
