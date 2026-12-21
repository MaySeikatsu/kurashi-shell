import QtQuick

// The keyboard focus stays in view (W94, W112): when a control inside the view takes the focus, the view scrolls the least
// that shows it, clear of the blend at the cut edge (ScrollEdge) — down a column, or along a row. Every scroller with
// controls in it has one, inside the Flickable it drives, as KineticWheel: `FocusFollow { view: flick }`; `reveal(item)`
// is also there for an item that is not focused (a preview opened, a result that appeared). Shared with Settings and the
// mods' kit. (A list whose keys move its `currentIndex` follows by itself.)
Item {
    id: ff
    property Flickable view: null
    // Room at the view's top something sticky covers.
    property real cover: 0
    property real at: 0

    // (the blend's reach, ScrollEdge `zone`)
    function roomOf(size) { return Math.max(Math.min(16, size / 3), Math.min(28, size * 0.14)) }
    // Where a view of `size` over [lo, lo + all] that stands at `now` goes to show [from, to].
    function shown(now, lo, all, size, cover, from, to) {
        if (all <= size) return now
        var room = roomOf(size), end = lo + all - size
        // (an item taller than the view: its top)
        if (from < now + cover || to - from > size - cover) return Math.max(lo, Math.min(from - cover - room, end))
        return to > now + size ? Math.min(to - size + room, end) : now
    }
    function reveal(item) {
        var v = ff.view
        if (!v || !item) return
        var p = item.mapToItem(v.contentItem, 0, 0)
        var y = shown(v.contentY, v.originY, v.contentHeight, v.height, ff.cover, p.y, p.y + item.height)
        var x = shown(v.contentX, v.originX, v.contentWidth, v.width, 0, p.x, p.x + item.width)
        if (y !== v.contentY) v.contentY = y
        if (x !== v.contentX) v.contentX = x
    }
    function follow() {
        var w = ff.view ? ff.view.Window.window : null
        var f = w ? w.activeFocusItem : null
        for (var it = f; it; it = it.parent) if (it === ff.view) { ff.reveal(f); return }
    }
    Connections {
        target: ff.view ? ff.view.Window.window : null
        // (again once the layout has settled: a question that opens takes the keys before it has a height, I689; and a view
        // inside this one scrolls first)
        function onActiveFocusItemChanged() { ff.at = Date.now(); ff.follow(); Qt.callLater(ff.follow) }
    }
    Connections {
        target: ff.view
        function onContentHeightChanged() { if (Date.now() - ff.at < 400) Qt.callLater(ff.follow) }
    }
}
