pragma Singleton
import QtQuick
import Quickshell

// The surfaces on screen by name, for `mobile.state()` (the tests measure their press areas through it).
Singleton {
    property var items: ({})
    function add(name, item) { items[name] = item }
    function drop(name) { delete items[name] }
}
