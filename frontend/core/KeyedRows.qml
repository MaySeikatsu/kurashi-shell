import QtQuick

// A list's rows by key (W67; shared in W119): the daemon sends a fresh list each time, and a view given one makes every row
// anew, in one frame. `put(keys, map)` diffs the new list against the rows shown and applies only the moves, inserts and
// removes, so a row that stays keeps its delegate and slides (components/ListMotion.qml has the transitions). Keys are
// unique within a list. A delegate takes `required property string k`, reads `byKey[k]` and latches it: the row that leaves
// keeps its face while it fades.
ListModel {
    id: km
    // key → row of the latest list.
    property var byKey: ({})
    property var keys: []
    function put(want, map) {
        byKey = map
        var cur = keys.slice()
        // Leaving rows first (from the end), then each place in turn: the row that belongs there moves up, or comes in.
        for (var i = cur.length - 1; i >= 0; i--)
            if (map[cur[i]] === undefined) { km.remove(i, 1); cur.splice(i, 1) }
        for (i = 0; i < want.length; i++) {
            if (cur[i] === want[i]) continue
            var j = cur.indexOf(want[i], i + 1)
            if (j >= 0) { km.move(j, i, 1); cur.splice(j, 1) }
            else km.insert(i, { k: want[i] })
            cur.splice(i, 0, want[i])
        }
        keys = cur
    }
    function reset() {
        km.clear()
        keys = []
        byKey = ({})
    }
}
