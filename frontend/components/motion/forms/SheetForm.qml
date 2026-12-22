import QtQuick
import ".."
import "../../../core"

// SheetForm (W59.4, K83; docs/ux/motion-engine.md §5 "sheet forms", §10, §11): the base of every sheet form — the whole
// card (fill, material, border, content) captured into one layer while it moves and drawn through a mesh warp. FormHost
// loads a sheet form only while 0 < p < 1 and sets {source, progress, edge, origin, params, size, direction, surface,
// form}; at rest the form and its layer are gone (Ma: no texture, no timer, PSS back to baseline).
//
// What the base gives a form:
//   capture      a ShaderEffectSource of `source` (live, hideSource, at device pixels), the `src` sampler of every pass;
//   canonical    the hinge frame: `a` along the hinge (the card's edge on the bar), `d` away from it, z toward the viewer.
//                `hinge`, `axisA`, `axisD` (item px; unit vectors on screen) and `along` × `away` (the card's size in
//                that frame) — the shaders work in it, so one shader serves a top, bottom, left or right bar;
//   perspective  a fixed focal length (`focal`, px) with its eye over the hinge's middle: a point lifted toward the
//                viewer projects away from that point, never back over the bar (D2: the hinge stays on the bar);
//   light        the K82 light (`Theme.lightDirToken`, toward the light, y down) — the crease shading of every form;
//   tones        `backside` (the back of the paper: the card's fill 8 % darker) and `cover` (a book's cover);
//   handover     `shadowK` (the elevation shadow's weight: out over the first 10 % of a close, in over the last 10 % of
//                an open), `filletK` (the join's fillets: in over the last 15 %), `coverP` (I694: from which progress on the
//                picture covers the card's whole box — FormHost then lets the blur region in under the still solid picture
//                and eases its fill to the rest look) — read by the host (CONTRACT-CHANGE row 656);
//   timing       `sub(p, a, b)` and `ease(s)`, for the per-panel lag of fold, book and crumple.
// The forms clamp p to [0, 1] (no sheet form overshoots: the meta says so) and land exactly flat at 1, so the frame at rest
// is the card itself.
Item {
    id: sheet
    anchors.fill: parent

    // --- from FormHost ---
    property Item source: null
    property real progress: 0
    property string edge: "top"
    property rect origin: Qt.rect(0, 0, 0, 0)
    property var params: ({})
    property size size: Qt.size(width, height)
    property string direction: "open"
    property string surface: "panel"
    property string form: ""
    // (I694) How solid the fill is drawn, 1 … 0 (the rest look); `drawsSolid`: the surface draws its fill at that weight
    // itself (FormHost.solid), so the passes leave its alpha as it is.
    property real solidK: 1
    property bool drawsSolid: false
    // The source is cut from a layer the window's size and place already (SheetRest); else see `register`.
    property bool aligned: false

    // --- derived ---
    readonly property real p: Math.max(0, Math.min(1, progress))
    readonly property bool horizontal: edge === "left" || edge === "right"
    // Where the captured card lies in this item (normally the same rect: FormHost's body fills it).
    readonly property rect area: {
        // (read again on every frame the window draws while the form is there: where the source lies may change — a
        // window kept after a close, K139, takes its width after it is shown — and mapToItem tells of no change)
        var dep = tick
        var s = source, w = width, h = height
        if (!s || s.width <= 0 || s.height <= 0) return Qt.rect(0, 0, w, h)
        var o = s.mapToItem(sheet, 0, 0)
        return Qt.rect(o.x, o.y, s.width, s.height)
    }
    property int tick: 0
    Connections {
        target: sheet.Window.window
        function onAfterAnimating() { sheet.tick++ }
    }
    readonly property real along: horizontal ? area.height : area.width
    readonly property real away: horizontal ? area.width : area.height
    // The hinge frame in the capture's item px: canonical (a, d) → hinge + a·axisA + d·axisD.
    readonly property point hinge: edge === "bottom" ? Qt.point(0, area.height)
        : edge === "right" ? Qt.point(area.width, 0) : Qt.point(0, 0)
    readonly property point axisA: horizontal ? Qt.point(0, 1) : Qt.point(1, 0)
    readonly property point axisD: edge === "bottom" ? Qt.point(0, -1) : edge === "right" ? Qt.point(-1, 0)
        : edge === "left" ? Qt.point(1, 0) : Qt.point(0, 1)
    // The origin's middle along the hinge (canonical a), clamped into the card; the card's middle without one.
    readonly property real originA: {
        if (origin.width <= 0 && origin.height <= 0) return along / 2
        var cx = origin.x + origin.width / 2 - area.x, cy = origin.y + origin.height / 2 - area.y
        var a = (cx - hinge.x) * axisA.x + (cy - hinge.y) * axisA.y
        return Math.max(0, Math.min(along, a))
    }
    // The eye: over the hinge's middle, `focal` px in front of the screen. Fixed (not per card), so every sheet in the
    // shell recedes alike; long enough that a lifted panel grows by a sixth, not a half.
    property real focal: 1400
    // The eye's place along the hinge (canonical a): the hinge's middle; a form may put it over what stays (fold's anchor).
    property real eyeA: along / 2

    // The K82 light, toward the light (x right, y down, z toward the viewer). A light straight on (a look without one:
    // [0, 0, 1]) would light every tilted panel alike and the folds would not read: then the paper's own studio light,
    // from the top left, as DESIGN-SYSTEM's bevels assume.
    readonly property vector3d light: {
        var t = Theme.lightDirToken
        var v = Qt.vector3d(t && t.length > 0 ? t[0] : 0, t && t.length > 1 ? t[1] : 0, t && t.length > 2 ? t[2] : 1)
        if (Math.hypot(v.x, v.y) < 0.12) v = Qt.vector3d(-0.36, -0.48, 0.8)
        return v.normalized()
    }
    // The card's fill as the paper's colour (a card is the bar's surface, I277): its back is that, 8 % darker; a book's
    // cover takes the accent into it.
    property color fill: Theme.surface
    readonly property color backside: Qt.darker(Qt.rgba(fill.r, fill.g, fill.b, 1), 1.087)
    readonly property color cover: Qt.tint(backside, Qt.alpha(Theme.accent, 0.16))
    // A translucent fill (glass, vibrancy) draws at its solid fallback while warped: the capture's alpha over this one is
    // full (the AA corners keep their fraction). 1 = opaque already.
    // (I694: over the end of the form it goes back to its own alpha, `solidK`)
    readonly property real ownAlpha: Math.max(0.05, Theme.panel.a)
    property real fillAlpha: drawsSolid ? 1 : ownAlpha / (ownAlpha + (1 - ownAlpha) * solidK)
    // How strongly the panels' tilt shades (fold's `crease` param, 0.35 by default).
    property real shade: 0.35

    // --- handover (read by the host: CONTRACT-CHANGE row 656) ---
    // (a form may widen these windows — genie's body pours a long way, so its shadow fades with it, S21)
    property real shadowK: smooth01((p - 0.9) / 0.1)
    // (session 29: the fillets come in from the form's middle on, not over its last 15 % — the neighbour's rule opens
    // for them as the form begins, and a join that stood without its fillets until the very end, beside a rule already
    // cut for them, read as a gap)
    property real filletK: smooth01((p - 0.5) / 0.4)
    // Measured per form (I694; a card and a sidebar): under 0.3 % of the box is open from here on.
    property real coverP: 0.95

    // --- timing helpers ---
    function clamp01(x) { return Math.max(0, Math.min(1, x)) }
    function smooth01(x) { var s = clamp01(x); return s * s * (3 - 2 * s) }
    // The fraction of [a, b] that p has crossed.
    function sub(x, a, b) { return b <= a ? (x >= b ? 1 : 0) : clamp01((x - a) / (b - a)) }
    // A panel's own motion: a soft start and a softer landing (smootherstep), on top of the transition's curve.
    function ease(s) { s = clamp01(s); return s * s * s * (s * (s * 6 - 15) + 10) }

    // --- the layer ---
    readonly property real dpr: Window.window && Window.window.screen ? Window.window.screen.devicePixelRatio
        : Screen.devicePixelRatio
    property alias capture: cap
    // B112: the wash and the material are placed by the window's pixel; in a layer of the card's own box they showed
    // another part of the sheet, and jumped at the landing. While either is on, the source is taken into a layer that lies
    // on the window, and its box is cut from that (SheetRest does the same for the joined surfaces: `aligned`).
    readonly property bool register: !aligned && source !== null && (Theme.washOn === true || Theme.texOn === true)
    readonly property point place: {
        var dep = tick
        return register ? source.mapToItem(null, 0, 0) : Qt.point(0, 0)
    }
    readonly property size winSize: Window.window ? Qt.size(Window.window.width, Window.window.height) : Qt.size(1, 1)
    WindowLayer {
        id: onWindow
        sourceItem: sheet.register ? sheet.source : null
        sourceRect: Qt.rect(-sheet.place.x, -sheet.place.y, sheet.winSize.width, sheet.winSize.height)
        width: sheet.winSize.width
        height: sheet.winSize.height
        textureSize: Qt.size(Math.ceil(width * sheet.dpr), Math.ceil(height * sheet.dpr))
    }
    Item {
        id: cut
        visible: sheet.register
        width: sheet.area.width
        height: sheet.area.height
        clip: true
        ShaderEffect {
            x: -sheet.place.x
            y: -sheet.place.y
            width: sheet.winSize.width
            height: sheet.winSize.height
            property var source: onWindow
            transform: Scale { yScale: onWindow.turned ? -1 : 1; origin.y: sheet.winSize.height / 2 }
        }
    }
    ShaderEffectSource {
        id: cap
        sourceItem: sheet.register ? cut : sheet.source
        hideSource: true
        live: true
        smooth: true
        visible: false
        textureSize: Qt.size(Math.ceil(sheet.area.width * sheet.dpr), Math.ceil(sheet.area.height * sheet.dpr))
    }

    // The uniforms every pass shares (the first vec4s of every sheet shader's block, in this order).
    readonly property vector4d uSize: Qt.vector4d(area.width, area.height, along, away)
    readonly property vector4d uAxes: Qt.vector4d(axisA.x, axisA.y, axisD.x, axisD.y)
    readonly property vector4d uHinge: Qt.vector4d(hinge.x, hinge.y, focal, eyeA)
    readonly property vector4d uLight: Qt.vector4d(light.x, light.y, light.z, shade / 0.35)
    readonly property vector4d uBack: Qt.vector4d(backside.r, backside.g, backside.b, 0.07)
    readonly property vector4d uCover: Qt.vector4d(cover.r, cover.g, cover.b, 0.04)
    readonly property vector4d uMisc: Qt.vector4d(fillAlpha, p, dpr, 0)

    // One mesh pass over the capture: a form names its shaders (`shaders/motion/<name>.{vert,frag}.qsb`) and grid, and
    // adds its own uniforms (u0 … u3) as properties.
    component Pass: ShaderEffect {
        property string name: ""
        property Item host: null
        x: host ? host.area.x : 0
        y: host ? host.area.y : 0
        width: host ? host.area.width : 0
        height: host ? host.area.height : 0
        property var src: host ? host.capture : null
        property vector4d uSize: host ? host.uSize : Qt.vector4d(0, 0, 0, 0)
        property vector4d uAxes: host ? host.uAxes : Qt.vector4d(1, 0, 0, 1)
        property vector4d uHinge: host ? host.uHinge : Qt.vector4d(0, 0, 1400, 0)
        property vector4d uLight: host ? host.uLight : Qt.vector4d(0, 0, 1, 1)
        property vector4d uBack: host ? host.uBack : Qt.vector4d(0, 0, 0, 0)
        property vector4d uCover: host ? host.uCover : Qt.vector4d(0, 0, 0, 0)
        property vector4d uMisc: host ? host.uMisc : Qt.vector4d(1, 0, 1, 0)
        property vector4d u0: Qt.vector4d(0, 0, 0, 0)
        property vector4d u1: Qt.vector4d(0, 0, 0, 0)
        property vector4d u2: Qt.vector4d(0, 0, 0, 0)
        property vector4d u3: Qt.vector4d(0, 0, 0, 0)
        blending: true
        cullMode: ShaderEffect.NoCulling
        vertexShader: name ? Qt.resolvedUrl("../../../shaders/motion/" + name + ".vert.qsb") : ""
        fragmentShader: name ? Qt.resolvedUrl("../../../shaders/motion/" + name + ".frag.qsb") : ""
    }

    // (FormHost sets the form after creation: the line waits for it)
    property bool announced: false
    onFormChanged: if (!announced && form !== "") {
        announced = true
        console.log("motion: sheet layer up " + surface + " " + form)
    }
    Component.onDestruction: if (announced) console.log("motion: sheet layer " + surface + " " + form + " released")
}
