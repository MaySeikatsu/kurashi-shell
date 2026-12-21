import QtQuick

// The soft shadow under a page frame: the caller's RectShadow, handed in as a component (`shadow`) as FrameBox's box is.
// These files are one folder under two paths (mods/webdock/qml/frames is a link here), so they import nothing by a path of
// their own: `../components` exists beside the host's only, and in the shell the type it should have named took the whole
// shell down (Qt's type loader follows the failed import). Made only while the look has a soft shadow.
Loader {
    id: fs
    property Component shadow: null
    property var theme: null
    property real radius: 0
    active: shadow !== null && theme !== null && theme.softR > 0
    sourceComponent: shadow
    onLoaded: {
        item.offset = Qt.binding(function () { return Qt.vector2d(fs.theme.shadowX, fs.theme.shadowY) })
        item.blur = Qt.binding(function () { return fs.theme.softR })
        item.spread = -1
        item.radius = Qt.binding(function () { return fs.radius })
        item.color = Qt.binding(function () { return fs.theme.softColor })
    }
}
