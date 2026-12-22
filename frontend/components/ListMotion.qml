import QtQuick
import "../core"

// How a list's or a grid's rows come, go and make room (W67, docs/ux/launcher.md "Results while typing"; shared in W119):
// a row that stays slides to its new place, a new one fades and grows in, a dropped one fades out. Interrupted, a row goes on
// from where it is, and an interrupted arrival still ends whole: the slides take opacity and scale to 1 too. One that comes
// into view from past an edge does not travel the whole way — several would start stacked at the edge and slide over each
// other — but fades in over the last `nudge` px. For a view on a KeyedRows model:
//   ListMotion { id: lm; view: list; on: … }   ListView { id: list; add: lm.add; remove: lm.remove; move: lm.move; displaced: lm.move }
// A Column or a Grid of a Repeater takes `add` and `move` (no `view`: nothing is scrolled out; what leaves is gone at once).
// Off with motion off or reduced (`Theme.springOn`): the rows cut. Nothing runs at rest (Ma).
QtObject {
    id: lm
    property Item view: null
    property bool on: true
    readonly property bool go: on && Theme.springOn
    // The size a row comes in at and leaves at.
    property real small: 0.94
    property real nudge: 8
    readonly property Transition add: Transition {
        enabled: lm.go
        NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Theme.stdMs; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.enterCurve }
        NumberAnimation { property: "scale"; from: lm.small; to: 1; duration: Theme.stdMs; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.enterCurve }
    }
    readonly property Transition remove: Transition {
        enabled: lm.go
        NumberAnimation { property: "opacity"; to: 0; duration: Theme.quickMs; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.continuousCurve }
        NumberAnimation { property: "scale"; to: lm.small; duration: Theme.quickMs; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.continuousCurve }
    }
    readonly property Transition move: Transition { id: slide
        enabled: lm.go
        NumberAnimation { property: "x"; from: lm.entry(slide.ViewTransition.item, slide.ViewTransition.destination, "x"); duration: Theme.stdMs; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.continuousCurve }
        NumberAnimation { property: "y"; from: lm.entry(slide.ViewTransition.item, slide.ViewTransition.destination, "y"); duration: Theme.stdMs; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.continuousCurve }
        NumberAnimation { property: "opacity"; from: lm.entry(slide.ViewTransition.item, null, "opacity"); to: 1; duration: Theme.stdMs; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.continuousCurve }
        NumberAnimation { property: "scale"; to: 1; duration: Theme.stdMs; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.continuousCurve }
    }
    // (read once per row, when its transition starts)
    function entry(it, d, p) {
        if (!it) return p === "opacity" ? 1 : 0
        if (!view) return it[p]
        var out = it.y >= view.contentY + view.height - 1 || it.y + it.height <= view.contentY + 1
        if (p === "opacity") return out ? 0 : it.opacity
        if (!out) return it[p]
        return p === "y" ? d.y + (it.y > d.y ? 1 : -1) * Math.min(nudge, Math.abs(it.y - d.y)) : d[p]
    }
}
