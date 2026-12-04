import QtQuick
import "../core"

// Note (rule 10, session 38): the caption line under a view's content — a hint (`dim`, the default) or what went wrong
// (`error: true`) — wrapped to the width it is given (its parent's by default). The mods' faces and panels each drew it
// with the same six lines.
Label {
    property bool error: false
    width: parent ? parent.width : implicitWidth
    wrapMode: Text.Wrap
    dim: !error
    color: error ? Theme.error : Theme.dim
    font.pixelSize: Theme.fsCaption
}
