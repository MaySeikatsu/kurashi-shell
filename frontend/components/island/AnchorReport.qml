import QtQuick

// W34: registers a bar widget as an origin a Stage panel grows out of (IslandGeom's registry, see there). Declared inside
// the widget: `AnchorReport { target: <the widget>; key: "quick"; output: <its bar's output> }`. Only on a top or bottom
// bar (`enabled`); registers on a change of key, output or enabled, and leaves on destruction. Nothing per frame (Ma).
QtObject {
    id: ar
    property Item target: null
    property string key: ""
    property string output: ""
    property bool enabled: true
    property string _key: ""
    property string _out: ""
    function sync() {
        if (_key !== "" && (_key !== key || _out !== output || !enabled)) { IslandGeom.unregister(_out, _key, ar); _key = "" }
        if (enabled && key !== "" && output !== "" && target) {
            IslandGeom.register(output, key, target, ar)
            _key = key
            _out = output
            if (!_laid) _laying = true
        }
    }
    // A widget registers as it is made, before its bar has laid it out: who reads its place then gets the bar's corner, and
    // a card that was open or opening stayed there. So the place is read once more, after the bar's next frame.
    property bool _laid: false
    property bool _laying: false
    property Connections _frame: Connections {
        target: ar._laying && ar.target ? ar.target.Window.window : null
        function onFrameSwapped() { ar._laid = true; ar._laying = false; IslandGeom.revision++ }
    }
    onKeyChanged: sync()
    onOutputChanged: sync()
    onEnabledChanged: sync()
    onTargetChanged: sync()
    Component.onCompleted: sync()
    Component.onDestruction: if (_key !== "") IslandGeom.unregister(_out, _key, ar)
}
