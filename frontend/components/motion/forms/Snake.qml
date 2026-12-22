import QtQuick
import "../../../core"

// snake (I467, K114; docs/ux/motion-engine.md §5 — the snake game): the card is a grid of large cells and the snake draws
// it: along the first row from the side the card came from, down one, back along the next, and so on away from the bar. One
// round body in the ink that glides, bends through the corners and thins to its tail (W119: it was small cells a step at a
// time), a head with eyes in the head's colour; the card stands where it has passed. At p = 1 the snake has left the last
// cell: the card itself. Closing, it eats the card the same way back.
// Params (`motion.form_params.snake`): cell (px, default by the card's size), length (cells, default 5), ink: "accent"
// (the default), "secondary", "tertiary" or "text". The head is the text's colour. The pass is snake.frag.
SheetForm {
    id: sn
    coverP: 0.97

    readonly property string role: params && params.ink ? params.ink : "accent"
    readonly property color ink: role === "secondary" ? Theme.secondary : role === "tertiary" ? Theme.tertiary
        : role === "text" ? Theme.fg : Theme.accent
    readonly property color headInk: role === "text" ? Theme.accent : Theme.fg
    readonly property real cell: params && params.cell > 0 ? Math.max(12, Math.min(96, params.cell))
        : Math.max(28, Math.min(96, Math.sqrt(along * away / 42)))
    readonly property real len: params && params.length > 0 ? Math.max(1, Math.min(40, params.length)) : 5

    SheetForm.Pass {
        host: sn
        name: "snake"
        u0: Qt.vector4d(sn.cell, sn.len, sn.originA > sn.along / 2 ? 1 : 0, 0)
        u1: Qt.vector4d(sn.ink.r, sn.ink.g, sn.ink.b, 0)
        u2: Qt.vector4d(sn.headInk.r, sn.headInk.g, sn.headInk.b, 0)
        u3: Qt.vector4d(sn.edge === "bottom" || sn.edge === "right" ? 1 : 0, sn.horizontal ? 1 : 0, 0, 0)
    }
}
