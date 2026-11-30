import Quickshell
import QtQuick
import "../core"

// The bar of one output as the config document has it (`edges.<edge>.bar`, K71). The lookup is the
// one settings/core/Store.qml prov() uses: an output's own entry wins over the global value, so the
// shell shows what the daemon has in effect. Overlays take their clearance from here.
Scope {
    id: cfg

    // The output this is about (a PanelWindow's screen); null until the first screen is known.
    property var screen: null

    Watch { doc: "config" }

    // The config document as last copied out of Store. The copy is taken on the next event-loop
    // turn after the document itself changed, never inside the change: a Watch that unsubscribes
    // while the change is still being applied calls Store.setDoc again, and a binding on Store.docs
    // would re-enter itself (measured: "Binding loop detected for property config"). Store builds a
    // new object for every snapshot and patch, so identity tells a change; other documents cost one
    // comparison.
    property var config: ({})
    property var copied: undefined
    function refresh() {
        var c = Store.docs["config"]
        if (c === copied) return
        copied = c
        config = c || ({})
    }
    Connections {
        target: Store
        function onDocsChanged() { if (Store.docs["config"] !== cfg.copied) Qt.callLater(cfg.refresh) }
    }
    Component.onCompleted: refresh()

    function entry(key) {
        var c = config
        var out = screen ? screen.name : ""
        if (out !== "" && c.outputs && c.outputs[out] && c.outputs[out][key] !== undefined)
            return c.outputs[out][key]
        return c.values ? c.values[key] : undefined
    }
    function valueOf(key, dflt) {
        var p = entry(key)
        return p && p.value !== undefined ? p.value : dflt
    }

    // Schema v3 (K71): a bar per edge, as `runtime.layout` has it for this output (its own entry, else "*"). Readers that
    // take one bar (the Stage's card and peeks, the dock's clearance) get "the bar": the island's when its zone is on a bar
    // edge, else the first edge that has one, top, bottom, left, right; none, no bar. Before any layout document the
    // config's `edges.<edge>.bar` (schema defaults: a bar, on top).
    Watch { doc: "runtime.layout" }
    readonly property string outName: screen ? screen.name : ""
    readonly property var layout: ShellLayout.of(outName)
    readonly property bool hasDoc: ShellLayout.doc.outputs !== undefined
    function hasBar(e) {
        if (hasDoc) return ShellLayout.edgeOf(outName, e).bar === true
        return valueOf("edges." + e + ".bar", e === "top") === true
    }
    // How far a bar on `e` stands from its edge (a floating bar's band + gap; 0 docked), 0 without a bar.
    function insetOf(e) { return hasDoc && hasBar(e) ? Math.max(0, Math.round(ShellLayout.edgeOf(outName, e).inset || 0)) : 0 }
    readonly property string barEdge: {
        var isl = hasDoc ? layout.island : null
        if (isl && isl.host === "bar" && hasBar(isl.edge)) return isl.edge
        var order = ["top", "bottom", "left", "right"]
        for (var i = 0; i < order.length; i++)
            if (hasBar(order[i])) return order[i]
        return ""
    }
    readonly property bool enabled: barEdge !== ""
    readonly property string edge: barEdge !== "" ? barEdge : "top"
    readonly property bool atTop: enabled && edge === "top"
    readonly property bool atBottom: enabled && edge === "bottom"
    readonly property bool atRight: enabled && edge === "right"
    readonly property bool vertical: enabled && (edge === "left" || edge === "right")
    // W29 `sidebar.from_bar`: the quick settings button opens the right sidebar instead of the quick card.
    readonly property bool sidebarFromBar: valueOf("sidebar.from_bar", false) === true
    // I154: a button at each end of the bar opens that side's sidebar; the left one only while the left sidebar has tabs
    // configured (the daemon refuses it otherwise). K71: the buttons are the modules `sidebar_left` / `sidebar_right` in
    // the bar's zones (`sidebar.bar_buttons = false` migrated to zones without them).
    function zoneHas(id) {
        var zones = ["start", "center", "end"]
        // The top edge's schema defaults until the daemon says otherwise (the buttons at both ends).
        var top = [["sidebar_left"], [], ["sidebar_right"]]
        for (var i = 0; i < zones.length; i++) {
            var z = valueOf("edges." + edge + "." + zones[i], edge === "top" ? top[i] : [])
            if (Array.isArray(z) && z.indexOf(id) >= 0) return true
        }
        return false
    }
    readonly property bool sidebarButtons: zoneHas("sidebar_left") || zoneHas("sidebar_right")
    // Whether `side`'s sidebar has sections (left, top and bottom exist only then; K165).
    function sidebarHasSections(side) {
        var t = valueOf("sidebar." + side + ".sections", [])
        return Array.isArray(t) && t.length > 0
    }

    // Clearance for something that hugs an edge: past the bar when this output's bar sits there (its inset, K71, and its
    // thickness), else the screen-edge margin.
    readonly property int topInset: atTop ? insetOf("top") + Theme.barH + 4 : Theme.gap
    readonly property int bottomInset: atBottom ? insetOf("bottom") + Theme.barH + 4 : Theme.gap
    // (any bar on the bottom edge, also the second of two — a top status bar over a bottom navigation bar, W53.8)
    readonly property int bottomEdgeInset: hasBar("bottom") ? insetOf("bottom") + Theme.barH + 4 : Theme.gap
    readonly property int rightInset: atRight ? insetOf("right") + Theme.barH + 4 : Theme.gap
}
