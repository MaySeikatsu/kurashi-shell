import QtQuick
import qs.core
import qs.kit
import "../Voice.js" as V

// The voice tile in quick settings (K28 slot `quick.tiles`, the QuickTile contract of docs/ux/COMPOSITION.md §5): on
// while the microphone is open (dictation or a recording), its subtitle what it is doing; its main zone starts or ends
// dictation (or ends a recording), its arrow opens the panel. Not ready (no model, no microphone): inert with the
// reason. It subscribes to `mod.voice` only.
QuickTile {
    id: tile
    // Handed in by ModLoader (K26 loader contract; the core singletons are imported too).
    required property var store
    required property var theme
    required property var i18n

    Watch { doc: "mod.voice" }
    readonly property var d: Store.docs["mod.voice"] || ({})
    readonly property bool live: !!(d.mic && d.mic.live)
    readonly property bool recording: !!(d.mic && d.mic.use === "record")
    function tr(k) { return I18n.tr(k) }

    icon: tile.recording ? "fiber_manual_record" : "mic"
    glyph: "🎙"
    label: tr("mod-voice.tile.label")
    subtitle: recording ? tr("mod-voice.ui.rec.on") : live || d.phase !== "idle" ? V.phaseWord(tr, d) : tr("mod-voice.tile.idle")
    reason: d.available === true && d.ready === false && !live && d.reason ? tr(d.reason) : ""
    on: live
    toggles: false
    acts: true
    hasPage: true

    onActivated: {
        if (tile.recording) Store.act("voice.record.stop", {}, function () {})
        else if (tile.live) Store.act("voice.stop", {}, function () {})
        else {
            // Quick settings step aside, so the words reach the window that had the keys.
            Store.act("ui.close", {}, function () {})
            Store.act("voice.listen", { mode: "dictate" }, function () {})
        }
    }
    onPageRequested: Store.act("mod.panel.open", { id: "voice", panel: "voice" }, function () {})
}
