pragma Singleton
import QtQuick
import Quickshell

// The surfaces on screen by name, for `mobile.state()` (the tests measure their press areas through it).
Singleton {
    property var items: ({})
    function add(name, item) { drop(item); items[name] = item }
    // (by the thing itself: its screen may have lost its name by then)
    function drop(item) { for (var n in items) if (items[n] === item) delete items[n] }
}
