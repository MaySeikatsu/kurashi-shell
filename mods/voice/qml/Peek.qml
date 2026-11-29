import QtQuick
import qs.core
import qs.kit
import "Voice.js" as V

// The voice peek (K35): what it is doing in words, the last turn (what was heard, what was done), the recognizer (local
// and its model, or the cloud's host), and how to talk. Shown on hover or focus of the glance; it reads the document
// only while it shows (Ma).
PeekLines {
    id: peek
    // Handed in by ModLoader (K26); the core singletons are imported too.
    required property var store
    required property var theme
    required property var i18n

    Watch { doc: "mod.voice"; active: peek.visible }
    readonly property var d: Store.docs["mod.voice"] || ({})
    function tr(k) { return I18n.tr(k) }

    lines: {
        var out = []
        if (d.available !== true) return out
        out.push(d.mic && d.mic.live ? tr("mod-voice.ui.mic.on") + " · " + V.phaseWord(tr, d) : V.phaseWord(tr, d))
        if (d.ready === false && d.reason) out.push(tr(d.reason))
        var h = (d.history || [])[0]
        if (h) {
            if (h.heard) out.push("“" + (h.heard.length > 60 ? h.heard.slice(0, 57) + "…" : h.heard) + "”")
            var l = V.said(tr, h.say)
            if (l !== "") out.push(l)
        }
        var rec = (d.setup || {}).recognizer || {}
        out.push(rec.kind === "cloud" ? V.put(tr("mod-voice.ui.peek.cloud"), { host: rec.host || "" })
            : V.put(tr("mod-voice.ui.peek.local"), { model: rec.model || "" }))
        out.push(tr("mod-voice.ui.peek.how"))
        return out
    }
}
