import QtQuick
import "../core"

// Under "Lightweight mode" (W108, I608, docs/ux/light-core.md): what the mode turns off, by name (Shōjiki). The list is
// the schema's — every row coupled to `lightweight.on` (`overridden_by`, with the value it forces) — so there is no list
// of its own to drift (rule 3).
// - Off: what it would turn off now — the coupled settings whose value in effect is not already the one it forces.
// - On: what it turned off — the settings it holds whose value beneath its layer (cfg.why, asked per held key once per
//   config change) differs from the forced one; the rest were already off.
Column {
    id: ls
    objectName: "lightweight-status"
    width: parent ? parent.width : 400
    spacing: 2

    readonly property string mode: "lightweight.on"
    readonly property bool on: Store.valueOf(mode) === true
    // [{key, label, forces}] of every row the mode holds, in page order.
    readonly property var coupled: {
        var out = [], rows = Store.allRows()
        for (var i = 0; i < rows.length; i++) {
            var cs = rows[i].row.couplings || []
            for (var j = 0; j < cs.length; j++)
                if (cs[j].kind === "overridden_by" && cs[j].key === mode && cs[j].forces !== undefined)
                    out.push({ key: rows[i].row.key, label: rows[i].row.label, forces: cs[j].forces })
        }
        return out
    }
    function same(a, b) { return JSON.stringify(a) === JSON.stringify(b) }
    // The value beneath the mode's layers (forced:lightweight, and forced:power for the switch itself), from cfg.why.
    function beneath(key) {
        var l = Store.explained[key + "|"]
        if (l === undefined) { Store.explain(key, "", null); return undefined }
        for (var i = l.length - 1; i >= 0; i--) {
            var s = l[i].source || {}
            if (s.kind === "forced" && (s.name === "lightweight" || s.name === "power")) continue
            return l[i].value
        }
        return undefined
    }
    readonly property var changed: {
        Store.explained
        var out = []
        for (var i = 0; i < coupled.length; i++) {
            var c = coupled[i]
            var p = Store.prov(c.key)
            if (!p) continue
            if (on) {
                if (p.forced_by !== mode) continue
                var b = beneath(c.key)
                if (b !== undefined && !same(b, c.forces)) out.push(c)
            } else if (!same(p.value, c.forces)) {
                out.push(c)
            }
        }
        return out
    }
    function names(list) {
        var seen = {}, out = []
        for (var i = 0; i < list.length; i++) {
            var n = I18n.tr(list[i].label)
            if (!seen[n]) { seen[n] = true; out.push(n) }
        }
        return out.join(I18n.tr("settings.lightweight.separator"))
    }

    Label {
        width: ls.width
        wrapMode: Text.WordWrap
        dim: true
        font.pixelSize: Theme.fs - 1
        text: ls.changed.length === 0
            ? I18n.tr(ls.on ? "settings.lightweight.on_nothing" : "settings.lightweight.off_nothing")
            : I18n.fmt(ls.on ? "settings.lightweight.on_list" : "settings.lightweight.off_list",
                       { n: ls.changed.length, names: ls.names(ls.changed) })
    }
}
