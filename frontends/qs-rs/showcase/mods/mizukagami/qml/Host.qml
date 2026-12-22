import QtQuick

// The host's own answer to "can you show a window as it is now": qs-rs has a type that says so (niri's ScreenCast answers, or
// the compositor copies toplevels); Quickshell has none, and the question must not cost it a warning.
QtObject {
    id: h
    property bool canLive: false
    property QtObject asked: null
    Component.onCompleted: {
        try {
            asked = Qt.createQmlObject("import QtQuick; import Quickshell.Wayland; QtObject { readonly property bool ok: typeof QsWindowCaptureSupport !== \"undefined\" && QsWindowCaptureSupport.available }", h)
            canLive = Qt.binding(function () { return h.asked !== null && h.asked.ok })
        } catch (e) { canLive = false }
    }
}
