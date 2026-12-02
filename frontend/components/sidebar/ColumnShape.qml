import QtQuick
import QtQuick.Shapes
import Quickshell
import "../../core"
import ".."
import "../pen.js" as Pen
import "../../core/corner.js" as Corner

// A column that stands on what is under it (K71, docs/ux/layout.md "Draw modes"): the sidebar, and the dock in its joined
// modes. Drawn in a canonical frame — a column whose OUTER side is the frame's right side (x = width) and whose ends are
// its top (start) and bottom (end); the caller mirrors the item for a left column, and the dock turns it to its edge.
// The body is the rect (x0, y0) – (x1, y1). A side that meets a neighbour (`openT` the start, `openB` the end, `openO`
// the outer side: a docked bar, the frame's band or the screen edge) lies `k` px past it, so no outline runs along it
// and column and neighbour read as one sheet; where a closed side meets an open one's edge the two are joined by a
// concave fillet of up to `neckT` / `neckB` / `neckO` px (the island's neck, MorphShape's strip topology, turned to the
// neighbour; 0 = a straight join, the connected mode). A fillet takes only the room there is (a column flush with its
// side has none on its outer side). The remaining corners are convex, `radius`; an outer one squares off on the frame's
// outer edge (`squareOuter`, a column landing flush).
// Where the neighbour rules its edge (`ruled`: line chrome) the outline runs round the fillet concentrically and meets the
// rule tangentially; elsewhere the fillet's outline thins out towards the neighbour's edge and melts into it.
// Every layer is one closed path; outline and ring are bands (odd-even), so the fill may be translucent. Chrome from
// tokens only (rule 4): outline `Theme.outlineW` in `Theme.outlineColor` (flat: a 1 px `Theme.outline` hairline); with
// `chrome` (the floating mode) also the ring and the hard shadow. Paths are rebuilt only when a number changes (Ma).
Shape {
    id: sh
    // I471d: under the torn edge the column is a sheet torn by hand (a layer of the whole shape; a side that lies on the
    // window's edge is joined to the screen's edge or the frame and is not torn).
    layer.enabled: Theme.edgeTorn && !Theme.painted && visible
    layer.effect: EdgeWarp {
        sides: Qt.vector4d(sh.x0 <= 1.5 ? 0 : 1, sh.y0 <= 1.5 ? 0 : 1, sh.x1 >= sh.width - 1.5 ? 0 : 1, sh.y1 >= sh.height - 1.5 ? 0 : 1)
    }
    property real x0: 0
    property real y0: 0
    property real x1: 0
    property real y1: 0
    property bool openT: false
    property bool openB: false
    property bool openO: false
    property real neckT: 0
    property real neckB: 0
    property real neckO: 0
    property real radius: Theme.rLg
    // Outer corners are square once they lie on the frame's outer edge (flush with the screen).
    property bool squareOuter: true
    property bool ruled: false
    property bool chrome: false        // ring and hard shadow (the floating mode's block)
    property bool flipY: false         // the frame is mirrored vertically: the hard shadow still falls down on screen
    property bool flipX: false         // the frame is mirrored horizontally (a left column): it still falls the screen's way
    // K183: the frame turned to the top (1: canonical x up the screen) or the bottom edge (2: down it), for a top or bottom
    // sidebar: the hard shadow still falls the screen's way.
    property int turn: 0
    // The fill ends on the neighbour's edge instead of running `k` px past it (it keeps the feet of its fillets, which
    // lie in the neighbour's rule). For a caller that draws the shape a line's width into its neighbour — so the
    // outline's tail, tangent to the neighbour's rule, is whole — over a translucent neighbour: a fill that ran on
    // would lie twice along the connecting edge.
    property bool flushFill: false
    property color fill: Theme.panel

    // A shape joined to the frame's ruled band (`ruled`) is outlined as the frame is (its ink and stroke, I303).
    // One that floats (`chrome`) is a surface by itself: the chrome's outline, or the hairline the frame's outline gives
    // (Theme.surfaceLineW). Joined and not ruled — the frame's outline is off — it has no line at all.
    readonly property real ow: ruled ? Theme.frameOutlineW : (chrome ? Theme.surfaceLineW : 0)
    // (W75, B118: the still ink while hidden — a kept sidebar's or the closed launcher's window stays mapped, and a moving
    // ink would draw it at every step of the colour flow)
    readonly property color oc: !visible && Theme.frameOutline ? Theme.frameOutlineStill
        : ruled ? Theme.frameOutlineColor : Theme.surfaceLineColor
    readonly property real gw: chrome ? Theme.ringW * 0.5 : 0
    // The hard shadow's vector (K67; `Theme.shadowDy` straight down by default), in the canonical frame.
    readonly property real sdx: !chrome ? 0 : turn === 1 ? -Theme.sinkY : turn === 2 ? Theme.sinkY : (flipX ? -1 : 1) * Theme.sinkX
    readonly property real sdy: !chrome ? 0 : turn !== 0 ? Theme.sinkX : Theme.sinkY
    readonly property real sd: (flipY ? -1 : 1) * sdy
    readonly property bool casts: sdx !== 0 || sdy !== 0
    // How far an open side lies past its neighbour's edge: further than every inset and the shadow (either way it falls).
    readonly property real k: ow + gw + Math.max(Math.abs(sdx), Math.abs(sdy), chrome ? Theme.shadowDy : 0) + 4
    readonly property real bw: x1 - x0
    readonly property real bh: y1 - y0
    readonly property bool shown: visible && bw >= 1 && bh >= 1

    readonly property real rc: Math.max(0, Math.min(radius, bw / 2, bh / 2))
    // An outer corner squares off as it reaches the outer edge (a column landing flush), smoothly.
    readonly property real ro: squareOuter ? Math.max(0, Math.min(rc, 2 * (width - x1))) : rc
    readonly property real rTL: openT ? 0 : rc
    readonly property real rBL: openB ? 0 : rc
    readonly property real rTR: openT || openO ? 0 : ro
    readonly property real rBR: openB || openO ? 0 : ro
    // The fillets: at the start on the inner (fTi) and outer (fTo) side, at the end likewise, along the outer side at its
    // two ends (fOt, fOb).
    function room(v) { return Math.max(0, v) }
    readonly property real fTi: openT ? room(Math.min(neckT, bh - rBL, bh / 2, x0)) : 0
    readonly property real fTo: openT && !openO ? room(Math.min(neckT, bh - rBR, bh / 2, width - x1)) : 0
    readonly property real fBi: openB ? room(Math.min(neckB, bh - rTL, bh / 2, x0)) : 0
    readonly property real fBo: openB && !openO ? room(Math.min(neckB, bh - rTR, bh / 2, width - x1)) : 0
    readonly property real fOt: openO && !openT ? room(Math.min(neckO, y0, bw - rc, bw / 2)) : 0
    readonly property real fOb: openO && !openB ? room(Math.min(neckO, height - y1, bw - rc, bw / 2)) : 0

    // The inner fillets as they stand at rest, for a neck of `n` px (the caller's, while a motion form still grows the
    // drawn ones: what the neighbour is told must not move with every frame of that, B90).
    function restTi(n) { return openT ? room(Math.min(n, bh - rBL, bh / 2, x0)) : 0 }
    // How far of a ruled fillet of `f` px the neighbour should leave its rule out: the fillet less its tail. The
    // fillet's line meets the rule tangentially, so over its last sqrt(2 (f + ow) ow) px it lies in the rule's own row —
    // the neighbour's, where a window that ends on that edge (a pinned column, the dock) draws nothing. Left out there,
    // the line thinned to nothing some pixels before the rule began (the user, session 29, with two screenshots: "like
    // there is a pixel missing or not fully aligned"). The rule runs under the tail instead and hands over exactly where
    // the curve leaves its row.
    // (By the corner's shape, `theme.join_corner`: a stair's line lies in the rule's row for its first run, a square
    // corner's for the whole fillet, a cut's and an outward quarter's for about the line's width.)
    function ruleReach(f) {
        if (!(f > 0.5) || !(ow > 0)) return f
        var j = Theme.joinCorner
        var tail = j === "steps" ? f - (Math.ceil(f / Corner.STEP - 1e-6) - 1) * Corner.STEP
            : j === "square" ? f
            : j === "chamfer" || j === "bulge" ? ow
            : Math.ceil(Math.sqrt(2 * (f + ow) * ow))
        return Math.max(0, f - tail)
    }
    function restTo(n) { return openT && !openO ? room(Math.min(n, bh - rBR, bh / 2, width - x1)) : 0 }
    function restBi(n) { return openB ? room(Math.min(n, bh - rTL, bh / 2, x0)) : 0 }
    function restOt(n) { return openO && !openT ? room(Math.min(n, y0, bw - rc, bw / 2)) : 0 }
    function restOb(n) { return openO && !openB ? room(Math.min(n, height - y1, bw - rc, bw / 2)) : 0 }

    function f(v) { return Math.round(v * 100) / 100 }
    // (`ref`: the radius this corner has on the shape's own contour, d = 0 — written where an arc has no use for a
    // number, its rotation, for corner.js's stepped corners)
    function arc(r, sweep, x, y, ref) { return r > 0.05 ? " A " + f(r) + " " + f(r) + " " + f(ref > 0 ? ref : 0) + " 0 " + sweep + " " + f(x) + " " + f(y) : " L " + f(x) + " " + f(y) }
    function ln(x, y) { return " L " + f(x) + " " + f(y) }

    // The outline inset by `d`, moved down by `dy` (the hard shadow); `fl` false leaves the fillets out (the shadow).
    // Clockwise: the start side (left to right), the outer side (down), the end side (right to left), the inner side (up).
    function path(d, fl, dy, flush) {
        if (!shown) return ""
        var X0 = x0 + d, X1 = x1 - d, Y0 = y0 + d + dy, Y1 = y1 - d + dy
        var Et = y0 + dy, Eb = y1 + dy, T = y0 - k + d + dy, B = y1 + k - d + dy, S = x1, R = x1 + k - d
        if (flush) { T = Et; B = Eb; R = S }
        if (X1 - X0 < 1) return ""
        if ((openT ? Et : Y0) >= (openB ? Eb : Y1) - 1) return ""
        var tl = Math.max(0, rTL - d), tr = Math.max(0, rTR - d), br = Math.max(0, rBR - d), bl = Math.max(0, rBL - d)
        var a = fl ? fTi : 0, b = fl ? fTo : 0, c = fl ? fBo : 0, e = fl ? fBi : 0, g = fl ? fOt : 0, h = fl ? fOb : 0
        var s
        // The start side.
        if (openT) {
            s = "M " + f(X0) + " " + f(T)
            if (openO) s += ln(R, T)
            else {
                s += ln(X1, T)
                if (b > 0.5) {
                    if (ruled) s += ln(X1, Et - d) + ln(x1 + b, Et - d) + arc(b + d, 0, X1, Et + b, b)
                    else s += ln(X1, Et) + ln(X1 + b, Et) + arc(b, 0, X1, Et + b, b)
                }
            }
        } else {
            s = "M " + f(X0) + " " + f(Y0 + tl) + arc(tl, 1, X0 + tl, Y0, rTL)
            if (openO) {
                if (g > 0.5) {
                    if (ruled) s += ln(S - g, Y0) + arc(g + d, 0, S + d, y0 - g + dy, g) + ln(R, y0 - g + dy)
                    else s += ln(S - g, Y0) + arc(g, 0, S, Y0 - g, g) + ln(R, Y0 - g)
                } else s += ln(R, Y0)
            } else s += ln(X1 - tr, Y0) + arc(tr, 1, X1, Y0 + tr, rTR)
        }
        // The outer side.
        if (openO) {
            if (openB) s += ln(R, B)
            else if (h > 0.5) {
                if (ruled) s += ln(R, y1 + h + dy) + ln(S + d, y1 + h + dy) + arc(h + d, 0, S - h, Y1, h)
                else s += ln(R, Y1 + h) + ln(S, Y1 + h) + arc(h, 0, S - h, Y1, h)
            } else s += ln(R, Y1)
        } else if (openB) {
            if (c > 0.5) {
                if (ruled) s += ln(X1, Eb - c) + arc(c + d, 0, x1 + c, Eb + d, c) + ln(X1, Eb + d)
                else s += ln(X1, Eb - c) + arc(c, 0, X1 + c, Eb, c) + ln(X1, Eb)
            }
            s += ln(X1, B)
        } else s += ln(X1, Y1 - br) + arc(br, 1, X1 - br, Y1, rBR)
        // The end side.
        if (openB) {
            s += ln(X0, B)
            if (e > 0.5) {
                if (ruled) s += ln(X0, Eb + d) + ln(x0 - e, Eb + d) + arc(e + d, 0, X0, Eb - e, e)
                else s += ln(X0, Eb) + ln(X0 - e, Eb) + arc(e, 0, X0, Eb - e, e)
            }
        } else s += ln(X0 + bl, Y1) + arc(bl, 1, X0, Y1 - bl, rBL)
        // The inner side.
        if (openT) {
            if (a > 0.5) {
                if (ruled) s += ln(X0, Et + a) + arc(a + d, 0, x0 - a, Et - d, a) + ln(X0, Et - d)
                else s += ln(X0, Et + a) + arc(a, 0, X0 - a, Et, a) + ln(X0, Et)
            }
            s += ln(X0, T)
        } else s += ln(X0, Y0 + tl)
        return Corner.squircled(s + " Z", Theme.squircle, Theme.joinCorner)
    }
    function band(a, b) { var p = path(a, true, 0), q = path(b, true, 0); return p === "" ? "" : p + " " + q }

    // The fill's own path (inside the outline and the ring): the caller clips the column's relief to it.
    readonly property string fillPath: shown ? path(ow + gw, true, 0, flushFill) : ""
    // The body's rect without the fillets (the soft shadow's).
    readonly property rect bodyRect: Qt.rect(x0, y0, bw, bh)
    // The body's corners as they lie on screen (the caller's mirroring undone), for the window's blur region: it follows
    // the body's rounding, never past the outline (I276); the fillets beyond are left out.
    readonly property real sTL: flipY ? (flipX ? rBR : rBL) : (flipX ? rTR : rTL)
    readonly property real sTR: flipY ? (flipX ? rBL : rBR) : (flipX ? rTL : rTR)
    readonly property real sBL: flipY ? (flipX ? rTR : rTL) : (flipX ? rBR : rBL)
    readonly property real sBR: flipY ? (flipX ? rTL : rTR) : (flipX ? rBL : rBR)

    // K62: with a pen in effect the pen draws the outline along its centre line (one closed line; the open sides lie
    // past the neighbour's edge).
    readonly property bool penOn: Theme.penOutline
    function penPaths() {
        if (!shown || !penOn) return []
        var subs = Pen.svgPaths(path(ow / 2, true, 0)), out = []
        for (var i = 0; i < subs.length; i++) out.push({ points: subs[i].pts, closed: subs[i].closed, width: ow })
        return out
    }
    Loader {
        anchors.fill: parent
        active: sh.penOn && sh.shown
        sourceComponent: PenOutline {
            color: sh.oc
            lineWidth: sh.ow
            seed: 0x51DE3
            paths: sh.penPaths()
        }
    }

    preferredRendererType: Shape.CurveRenderer
    // The hard shadow: the outline moved along the vector — down the path, across by this layer's place (z −1: under the
    // shape's own layers).
    Shape {
        z: -1
        x: sh.sdx
        width: sh.width
        height: sh.height
        visible: sh.casts
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeWidth: -1
            strokeColor: "transparent"
            fillColor: sh.casts && !Theme.painted ? Theme.line : "transparent"
            PathSvg { path: sh.casts ? sh.path(0, false, sh.sd) : "" }
        }
    }
    // I471b: under the painted look the column is brushed freely: bands of a brush over its box, no fill or outline.
    Loader {
        // (a side that lies on the window's edge is joined to the screen's edge or the frame: the paint runs over it,
        // into the frame's paint, so the column stays connected)
        readonly property real joinL: sh.x0 <= 1.5 ? 22 : 0
        readonly property real joinR: sh.x1 >= sh.width - 1.5 ? 22 : 0
        readonly property real joinT: sh.y0 <= 1.5 ? 22 : 0
        readonly property real joinB: sh.y1 >= sh.height - 1.5 ? 22 : 0
        x: sh.x0 - joinL
        y: sh.y0 - joinT
        width: sh.x1 - sh.x0 + joinL + joinR
        height: sh.y1 - sh.y0 + joinT + joinB
        active: Theme.painted && sh.visible && width > 24 && height > 14
        // (in the sheet's own colour — the frame's and the bar's — so the column reads as part of them, with only a
        // breath of the second colour)
        sourceComponent: PaintBands { color: Theme.paintSheet; wild: true; blend: Theme.paintBlend * 0.3 }
    }
    // Session 29: the outline as a stroke along its centre line (as the pen draws it, and the frame its rule), not
    // the band between two contours a line's width apart: the curve renderer antialiases such a band unevenly round a
    // corner, and the user saw a card's corner rougher than the frame's beside it.
    readonly property bool stroked: !penOn && !Theme.painted && ow > 0 && shown
    ShapePath {
        strokeWidth: sh.stroked ? sh.ow : -1
        strokeColor: sh.stroked ? sh.oc : "transparent"
        fillColor: "transparent"
        capStyle: ShapePath.FlatCap
        joinStyle: ShapePath.MiterJoin
        PathSvg { path: sh.stroked ? sh.path(sh.ow / 2, true, 0) : "" }
    }
    ShapePath {
        strokeWidth: -1
        strokeColor: "transparent"
        fillRule: ShapePath.OddEvenFill
        fillColor: sh.gw > 0 && !Theme.painted ? Theme.ring : "transparent"
        PathSvg { path: sh.gw > 0 ? sh.band(sh.ow, sh.ow + sh.gw) : "" }
    }
    ShapePath {
        strokeWidth: -1
        strokeColor: "transparent"
        fillColor: Theme.painted ? "transparent" : sh.fill
        PathSvg { path: sh.fillPath }
    }
}
