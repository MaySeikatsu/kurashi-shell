import QtQuick
import QtQuick.Shapes
import "../../core"

// A neighbour's fillet tail in a rule's row (FramePieces, Bar; framegeom.js `tail`): drawn only on the rule's side of the
// line `L` — the neighbour draws its fillet from that line on, so the two never overlap (session 38, the user: the joins
// still showed "the overlap … a little": where both drew the same curve its antialiased edges lay twice, a thicker piece).
// `arc`: { p: points, edge, L } in the owner's frame; `areaW` × `areaH`: the owner's size.
Item {
    id: ta
    property var arc: null
    property real areaW: 0
    property real areaH: 0
    property real lineW: 1
    property color color: Theme.frameOutlineColor
    readonly property string edge: arc ? arc.edge : "top"
    readonly property real at: arc ? arc.L : 0
    clip: true
    x: edge === "right" ? at : 0
    y: edge === "bottom" ? at : 0
    width: edge === "left" ? at : edge === "right" ? areaW - at : areaW
    height: edge === "top" ? at : edge === "bottom" ? areaH - at : areaH
    Shape {
        x: -ta.x
        y: -ta.y
        width: ta.areaW
        height: ta.areaH
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            fillColor: "transparent"
            strokeColor: ta.color
            strokeWidth: ta.lineW
            capStyle: ShapePath.FlatCap
            PathPolyline { path: ta.arc ? ta.arc.p.map(function (q) { return Qt.point(q.x, q.y) }) : [] }
        }
    }
}
