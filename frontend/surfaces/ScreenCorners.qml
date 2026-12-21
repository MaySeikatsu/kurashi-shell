import QtQuick
import QtQuick.Shapes
import Quickshell
import Quickshell.Wayland
import "../core"
import "../core/corner.js" as Corner

// Rounded screen corners (K47 (6), K74: `runtime.layout`'s `screen_radius`): four concave quarter-circle fillets in black — the
// panel's own edge — at the corners of one output, while the radius is > 0 (shellseikatsu `Widgets/ScreenCorners.qml`,
// Caelestia's rounded border). Click-through (`mask: Region {}`), no keyboard, ignoring exclusive zones so they sit on
// the panel's corners. On the overlay layer: the screen's edge is the topmost thing the shell draws — no bar, frame strip,
// dock or sidebar mapped later (a hover bar maps on its first reveal) comes out over it (user, session 15).
// Unlike shellseikatsu's one full-screen surface, two strips as tall as the radius, along the top and the bottom edge: small
// buffers instead of a transparent full-output one, and two windows, not one per corner (B153: a window costs the frontend
// 3–4 MiB and a render thread, on every output). Static: drawn once (a Shape, no Canvas, no animation), 0 frames idle; no
// surface at all while the radius is 0.
Scope {
    id: sc
    required property var modelData

    // (`runtime.layout`'s `screen_radius`: the corner radius while they follow it, K74, else theme.shape.screen_corners)
    Watch { doc: "runtime.layout" }
    readonly property int radius: ShellLayout.screenRadiusOf(modelData ? modelData.name : "")

    // One fillet: black from the corner to the arc, drawn for the top-left corner and turned for the others.
    component Fillet: Shape {
        width: sc.radius
        height: sc.radius
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            fillColor: "black"
            strokeWidth: -1
            // (squircle in a squircle look, I281, concentric with the frame's band)
            PathSvg { path: "M 0 0 L " + sc.radius + " 0" + Corner.quarter(sc.radius, 0, sc.radius, 0, 0, sc.radius, Theme.squircle) + " Z" }
        }
    }
    component Strip: PanelWindow {
        id: strip
        property bool foot: false
        anchors { left: true; right: true; top: !foot; bottom: foot }
        screen: sc.modelData
        implicitHeight: sc.radius
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
        WlrLayershell.namespace: "kurashi-corners"
        color: "transparent"
        mask: Region {}
        updatesEnabled: still.draws
        StillWindow { id: still; shows: sc.radius + " " + Theme.squircle }
        Fillet { anchors.left: parent.left; rotation: strip.foot ? 270 : 0 }
        Fillet { anchors.right: parent.right; rotation: strip.foot ? 180 : 90 }
    }

    LazyLoader {
        active: sc.radius > 0
        Scope {
            Strip {}
            Strip { foot: true }
        }
    }
}
