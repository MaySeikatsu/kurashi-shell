import QtQuick
import qs.core
import qs.kit
import "format.js" as F

// The trouble face opened (W111, docs/ux/sysmon.md "The Island"): the verdict and the culprit with End and Force quit in
// place (Hero), the reading's last minutes, and the way to the whole monitor. It reads `mod.sysmon.trouble` and, for the
// history, the summary — both only while it is open (Ma).
Column {
    id: view
    // Handed in by ModLoader (K26 loader contract; the core singletons are imported too).
    required property var store
    required property var theme
    required property var i18n

    Watch { doc: "mod.sysmon.trouble" }
    Watch { doc: "mod.sysmon" }
    readonly property var r: Store.docs["mod.sysmon.trouble"] || ({})
    readonly property var s: Store.docs["mod.sysmon"]
    readonly property var t: r.trouble || null

    width: parent ? parent.width : 400
    spacing: Theme.pad

    Hero {
        width: view.width
        verdict: view.t ? "trouble" : "fine"
        title: view.t ? F.fill(I18n.tr("sysmon.verdict.trouble_line"), {
            kind: I18n.tr("sysmon.face.kind." + view.t.kind), time: F.since(view.t.since, I18n.tr) }) : I18n.tr("sysmon.verdict.over")
        detail: !view.t ? I18n.tr("sysmon.verdict.over_detail")
            : F.fill(I18n.tr("sysmon.face.reading"), { value: view.t.kind === "temp" ? F.temp(view.t.value) : F.pct(view.t.value) })
        trouble: view.t
    }
    Spark {
        visible: !!view.t && view.t.kind !== undefined && view.s !== undefined && view.s.available === true
        width: view.width
        height: 44
        values: !visible ? [] : view.t.kind === "cpu" ? view.s.cpu.history : view.t.kind === "mem" ? view.s.mem.history
            : (view.s.temp ? view.s.temp.history : [])
        area: true
        stroke: Theme.error
        marks: !visible ? [] : view.t.kind === "cpu" ? [view.s.cpu.levels.activity, view.s.cpu.levels.critical]
            : view.t.kind === "mem" && view.s.mem ? [view.s.mem.levels.activity, view.s.mem.levels.critical]
            : view.s.temp ? [view.s.temp.levels.activity, view.s.temp.levels.critical] : []
        description: view.t ? F.fill(I18n.tr("sysmon.panel.history"), { what: I18n.tr("sysmon.face.kind." + view.t.kind), n: 60 }) : ""
    }
    Button {
        label: I18n.tr("sysmon.face.open")
        icon: "monitoring"
        onClicked: Store.act("mod.panel.open", { id: "sysmon", panel: "sysmon" })
    }
}
