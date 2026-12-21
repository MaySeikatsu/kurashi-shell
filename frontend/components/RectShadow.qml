import QtQuick

// The soft shadow (or glow) of a rounded box: the one every surface, block and face draws. It takes QtQuick.Effects'
// RectangularShadow's properties and draws the same picture; that type is not used any more (B156, session 39): each one made
// kept about 6 KiB for good when it went — a card has dozens of blocks, so every opening of a card left some 200 KiB
// behind — and it set its shader again at every change of size.
Item {
    id: rs
    property vector2d offset: Qt.vector2d(0, 0)
    property color color: "black"
    // How far the shadow reaches past the box, and how much larger than it the shadow is (px).
    property real blur: 10
    property real spread: 0
    property real radius: 0

    ShaderEffect {
        z: -1
        visible: rs.width > 0 && rs.height > 0
        x: rs.offset.x - rs.blur - rs.spread
        y: rs.offset.y - rs.blur - rs.spread
        width: Math.max(0, rs.width + 2 * (rs.blur + rs.spread))
        height: Math.max(0, rs.height + 2 * (rs.blur + rs.spread))
        // The box is drawn in as the blur grows (the fade runs both ways over the edge), its corners with it. The numbers
        // are RectangularShadow's (Qt 6.11), so no look changed.
        readonly property real drawnIn: rs.blur * 1.8 + 1
        readonly property real corner: {
            var s = rs.spread, r = rs.radius
            var grown = r + s
            if (s !== 0 && r < s) { var k = r / s - 1; grown = r + s * (1 + k * k * k) }
            var less = rs.blur * 0.75
            return Math.min(Math.max(0, grown - less), Math.min(rs.width, rs.height) / 2 + 2 * s - less)
        }
        readonly property color uColor: rs.color
        readonly property vector4d uBox: Qt.vector4d(width, height, width / 2 - drawnIn, height / 2 - drawnIn)
        readonly property vector2d uEdge: Qt.vector2d(corner, rs.blur * 2.1 + 1)
        fragmentShader: Qt.resolvedUrl("../shaders/rect_shadow.frag.qsb")
    }
}
