import QtQuick
import qs.core
import "Anki.js" as A

// The streak in one line (W101): "12 days in a row · longest 40 · 210 days this year", or "Review today to keep 12 days"
// while today has no review yet; with `heat`, the last weeks under it as a strip of days shaded by their count (Review
// Heatmap's vocabulary, docs/ux/anki.md). The strip says its summary to a screen reader; a day's shade is never the only
// sign of anything.
Column {
    id: k
    property var doc: ({})
    property bool heat: false
    property int weeks: 26
    readonly property var s: doc.streak || ({})
    spacing: Theme.gap
    function tr(x) { return I18n.tr(x) }

    Text {
        width: k.width
        wrapMode: Text.Wrap
        text: !k.s.days ? k.tr("mod-anki.ui.streak.none")
            : (k.s.today ? A.fill(k.tr("mod-anki.ui.streak.on"), { n: k.s.days }) : A.fill(k.tr("mod-anki.ui.streak.keep"), { n: k.s.days }))
              + " · " + A.fill(k.tr("mod-anki.ui.streak.best"), { n: k.s.best || 0 })
              + " · " + A.fill(k.tr("mod-anki.ui.streak.year"), { n: k.s.learned || 0 })
        color: k.s.days && !k.s.today ? Theme.warning : Theme.dim
        font.pixelSize: Theme.fsCaption
        font.family: Theme.fam(text, Theme.families)
    }
    Heat {
        visible: k.heat
        width: k.width
        days: k.doc.days || ({})
        today: (k.doc.today || {}).date || ""
        weeks: k.weeks
    }
}
