import QtQuick
import "../core"
import "decor"

// Block (K42, K45): the one shape every chrome is made of, drawn from tokens only (rule 4: nothing here or in a caller
// compares the chrome's name). The four chromes are four sets of widths and colours:
//   outline  `Theme.outlineW` px in `Theme.outlineColor` (keycap ink, line chrome's outline role, soft chrome's faint
//            light rim; 0 under flat chrome, where `flatBorder` may still draw a hairline);
//   ring     `Theme.ringW` px in `Theme.ring` between outline and fill (keycap only), `ringScale` of it;
//   shadow   a hard one in `Theme.line` along the shadow vector `Theme.sinkX/Y` (keycap; K67: the user's strength and
//            direction, `Theme.shadowDy` straight down by default), or a soft one — `Theme.softR` blur, offset along
//            `Theme.shadowX/Y`, `Theme.softColor` — under the face (soft chrome; `softScale` of it, 0 for none). The soft
//            shadow is one RectShadow, made only while the chrome has one: static, nothing runs per frame;
//   press    the face sinks onto its hard shadow, along the vector, and springs back with Theme.overshoot; or it shrinks
//            to `Theme.pressScale`; a chrome with neither (line, a keycap at strength 0) flashes its fill instead.
// Children land on the fill. The block's size includes the hard shadow: the face is `height - Theme.shadowDy` tall
// (`faceH`); centre content on `face` (anchors.centerIn: blk.face), not on the block.
// K59 (docs/ux/texture.md): a block with a fill of its own (`fill.a > 0`) carries the material's relief under its content,
// and over it with `Theme.texText`; the outline and the ring stay flat. A transparent block lies on the material beneath
// it, so the sheet is shaded once. `relief: false` for a picture (album art, a wallpaper thumbnail, an avatar) or a web page.
// W39 (I199, I204): a Block is in every key, tile and card, so it is kept light — a quick card makes ~30, a month grid 42.
// What only some looks draw (the press flash, the reliefs, the pen's outline, the decor frame) is made by two Loaders, one
// under the content and one over it, only while the look has any of it; the sink and the shrink share one eased value and
// the fill one colour animation (two Behaviors, not five). The stacking order is the same as before, so every chrome
// draws what it drew (tools/bench/block-identity.sh).
// W53.0a (K80): the bevel chrome — `Theme.bevelW` px light/dark pairs over the face's edge (decor/BevelEdge.qml), the
// pairs swapped while pressed or `sunken` (a text field, the tray well), the content moved `Theme.bevelPress` px down
// and right while pressed (no sink, no shrink, no flash); and the materials next to blur — a glow and a bloom under the
// face, a sheen on its upper half — each made only while the look has it (0 frames idle).
// W53.5: a card-sized block (the frame's "card": ≥ 120 × 64) of a look with `[decor] fill.bands` draws its fill in that
// many hard bands, `Theme.bandTop` → `Theme.bandBottom` (16-bit RPG windows); on a pixel grid (`Theme.pixelGrid`) the
// block's edges are drawn without antialiasing, so a small radius is a stepped corner, as pixel art draws it.
Item {
    id: blk
    property color fill: Theme.containerHigh
    property real radius: Theme.rLg
    property bool pressed: false
    // A well (K80): drawn pressed in at rest — the bevel's pairs swapped. Only a bevel look draws it.
    property bool sunken: false
    // W53.4 (row 604): a look's part draws this block's face (a push button's `[slots] button`): no fill, outline, shadow,
    // glow, press motion or frame of its own — only the content.
    property bool bare: false
    // A hairline when the chrome has no outline of its own (flat cards, popups).
    property color flatBorder: "transparent"
    property bool animate: visible
    // K59: false for a picture (album art, a wallpaper thumbnail, an avatar) or a web page: the texture never shades it.
    property bool relief: true
    // Thinner keycap ring for small things (chips, bar pills): 0..1 of the token ring.
    property real ringScale: 1
    // How much of the soft shadow this block casts: 1 for a card or a key, less for small things inside other blocks.
    property real softScale: 1
    // (B79: the room a ring of light has round this block, SoftShadow's `room`)
    property real glowRoom: -1
    // (I471b: a block that stands by itself on the desk or the bar — a bar's group, the island's pill — is painted
    // however narrow it is; a narrow one inside a painted surface is not)
    property bool paintAlways: false
    // K62: the pen's salt for this block's outline (≥ 0); -1 = the block's place in its parent (pen.js `salt`).
    property int penSeed: -1
    // W53.5: false keeps the look's frame off this block (a text field drawn as an underline: `[decor] field.form`).
    property bool framed: true
    readonly property real ringW: Theme.ringW * ringScale
    // The content sits inside the outline, the ring and both bevel pairs.
    readonly property real inset: Theme.outlineW + ringW + 2 * Theme.bevelW
    readonly property real faceH: height - Theme.shadowDy
    // What the chrome adds to its content's height (W118): a block sized by its content is `content + 2 * pad + chromeH`.
    readonly property real chromeH: 2 * inset + Theme.shadowDy
    readonly property alias face: face
    default property alias content: fillRect.data
    // The press a chrome has: a sink (hard shadow), a shrink (press scale), a bevel's swap, else a flash of the fill (also
    // a keycap whose shadow is set to nothing: K67, nothing to sink onto).
    // (On a pixel grid a block never shrinks — a scaled pixel blurs — it flashes instead.)
    readonly property bool flashes: Theme.sinkX === 0 && Theme.sinkY === 0 && (Theme.pressScale >= 1 || !smoothEdges) && Theme.bevelW === 0
    // How far the content moves down and right while pressed (a bevel's press; 0 for every other chrome).
    readonly property int shift: pressed ? Theme.bevelPress : 0
    // The outline this block draws (0: none): the chrome's, else the flat hairline.
    readonly property real outlineWidth: Theme.outlineW > 0 ? Theme.outlineW : (flatBorder.a > 0 ? 1 : 0)
    readonly property color outlineInk: Theme.outlineW > 0 ? Theme.outlineColor : flatBorder
    // I281: a squircle look draws the shadow, the rim and the ring's fill as squircles (SquircleRect, made only then);
    // a pill (its corner half the face or more) stays round.
    // (I492: or the sheet's corner shape, `Theme.blockJoin`; a pill stays round either way)
    readonly property bool cornered: Math.min(blk.radius, blk.faceH / 2) < Math.min(blk.width, blk.faceH) / 2 - 0.5
    readonly property string join: Theme.blockJoin !== "" && cornered && blk.radius > 0.5 ? Theme.blockJoin : ""
    readonly property bool sq: (Theme.squircle > 0 || join !== "") && cornered
    // W53.5: the banded fill (card-sized blocks with a fill, while the look has bands) and the pixel grid's hard edges.
    readonly property bool banded: Theme.fillBands > 1 && fill.a > 0 && width >= 120 && faceH >= 64
    readonly property bool smoothEdges: Theme.pixelGrid <= 0

    implicitHeight: Theme.controlH + Theme.shadowDy

    // The hard shadow along the shadow vector (K67: `Theme.sinkX/Y`, straight down by `Theme.shadowDy` by default). The
    // block keeps `Theme.shadowDy` of room below its face whatever the vector; a longer or sideways shadow reaches past it.
    Rectangle {
        visible: (Theme.sinkX !== 0 || Theme.sinkY !== 0) && !blk.bare
        x: Theme.sinkX
        y: Theme.sinkY
        width: blk.width
        height: blk.faceH
        radius: face.r
        color: blk.sq ? "transparent" : Theme.line
        antialiasing: true
        Loader {
            anchors.fill: parent
            active: blk.sq
            sourceComponent: SquircleRect { radius: face.r; color: Theme.line; join: blk.join }
        }
    }
    // I471b: under the painted edge a block's ground is one stroke of a brush, past its ends and with no outline, ring or
    // shadow: a ground's own fill (the surface, a container, none) is laid in the accent, thin; a fill that says
    // something (the accent of a pressed key, a selected tone) in that colour, thicker.
    readonly property bool painted: Theme.edgeStyle === "painted" && !blk.bare && blk.width > 14 && blk.height > 10
    readonly property bool paintGround: blk.fill.a < 0.5 || Qt.colorEqual(blk.fill, Theme.surface) || Qt.colorEqual(blk.fill, Theme.surfaceAlpha) || Qt.colorEqual(blk.fill, Theme.panel)
        || Qt.colorEqual(blk.fill, Theme.container) || Qt.colorEqual(blk.fill, Theme.containerHigh)
        || Qt.colorEqual(blk.fill, Theme.tok("color.surface_container_low", "#000"))
    Loader {
        z: -1
        width: blk.width
        height: blk.faceH
        // (a small thing with a ground's fill — a digit's tile, a day, a small key — stands on the surface's paint: no
        // stroke of its own; one that says something keeps its colour)
        active: blk.painted && (!blk.paintGround || blk.width >= 96 || blk.paintAlways)
        // (a block as tall as a card is covered in bands; a key, a tile or a bar's group is one stroke)
        sourceComponent: PaintBands {
            color: blk.paintGround ? (blk.faceH > 96 ? Theme.paintGround : Theme.paintControl)
                : Qt.alpha(blk.fill, Math.min(0.9, Math.max(0.6, blk.fill.a)))
        }
    }
    Item {
        id: face
        // I471d: a torn edge, the whole face through one layer (outline, ring, fill and what stands on it).
        // Only a face with a fill of its own: on a clear one the layer's edges would be its text's.
        layer.enabled: Theme.edgeTorn && !blk.painted && !blk.bare && blk.fill.a > 0.5 && blk.width > 14 && blk.height > 14
        layer.effect: EdgeWarp { bold: blk.paintAlways; fillHint: Qt.rgba(face.shownFill.r, face.shownFill.g, face.shownFill.b, 1) }
        // The face's corner, and the fill's inside the outline and the ring.
        // (I471d: a torn sheet has no round corners: under the torn edge a block is a scrap with nearly square ones)
        readonly property real r: Theme.edgeStyle === "ripped" && !blk.bare ? Math.min(blk.radius, 3) : Math.min(blk.radius, blk.faceH / 2)
        readonly property real innerR: Math.max(0, r - blk.inset)
        // The fill as drawn: it follows `fill` through one colour animation (the ring's colour never animates).
        // (I471d: under the torn edge a scrap with a ground's fill is a shade off the sheet it lies on, so it reads as its
        // own piece of paper)
        property color shownFill: Theme.edgeStyle === "ripped" && !blk.bare && blk.fill.a > 0.5 && blk.paintGround && !blk.paintAlways
            ? Qt.tint(blk.fill, Theme.darkScheme ? Qt.rgba(1, 1, 1, 0.09) : Qt.rgba(0, 0, 0, 0.085)) : blk.fill
        Behavior on shownFill { enabled: blk.animate; ColorAnimation { duration: Theme.quickMs } }
        // 0 at rest, 1 pressed: the sink along the vector and the shrink to the press scale, one eased value (a chrome
        // has one or the other). At the ends it is exactly what it stands for, so a block at rest or held is unchanged.
        property real pressP: blk.pressed ? 1 : 0
        readonly property bool shrinks: Theme.sinkX === 0 && Theme.sinkY === 0
        Behavior on pressP {
            enabled: blk.animate && Theme.springOn
            NumberAnimation {
                duration: blk.pressed ? (face.shrinks ? 80 : 70) : (face.shrinks ? Theme.stdMs : Theme.stdMs + 60)
                easing.type: blk.pressed ? Easing.OutQuad : Easing.OutBack
                easing.overshoot: Theme.overshoot
            }
        }
        width: blk.width
        height: blk.faceH
        // The press sinks the face onto its shadow, along the vector.
        x: blk.bare ? 0 : Theme.sinkX * pressP
        y: blk.bare ? 0 : Theme.sinkY * pressP
        scale: blk.bare || !blk.smoothEdges ? 1 : 1 - (1 - Theme.pressScale) * pressP
        // W53.0a: the glow (a role's colour) and the bloom (the face's own, lighter) round the face: two static halos, made
        // only while the look has either; small things inside blocks glow as little as they cast shadows (`softScale`).
        Loader {
            z: -1
            anchors.fill: parent
            active: (Theme.glow > 0 || Theme.bloom > 0) && blk.softScale > 0 && !blk.bare && !blk.painted
            sourceComponent: Item {
                RectShadow {
                    anchors.fill: parent
                    visible: Theme.glow > 0
                    blur: Theme.glowR * blk.softScale
                    spread: 0
                    radius: Math.min(face.r, Math.min(width, height) / 2)
                    color: Qt.alpha(Theme.glowColor, Theme.glow)
                }
                RectShadow {
                    anchors.fill: parent
                    visible: Theme.bloom > 0
                    blur: Theme.bloomR * blk.softScale
                    spread: 2
                    radius: Math.min(face.r, Math.min(width, height) / 2)
                    color: Qt.alpha(Qt.lighter(face.shownFill, 1.6), Theme.bloom)
                }
            }
        }
        // I338: where the chrome casts no shadow of its own (flat, line, bevel) and elevation is on, a block lifts a little off
        // what it stands on — a small key shadow along the surfaces' light (`elevation.dir`), `elevation.blocks` of it (the
        // look's), `softScale` for small things inside other blocks. Not under a see-through fill: it would show through.
        Loader {
            z: -1
            anchors.fill: parent
            readonly property real amount: Theme.elevBlocks * blk.softScale
            active: amount > 0 && !blk.bare && !blk.painted && Theme.softR <= 0 && Theme.sinkX === 0 && Theme.sinkY === 0
                && face.shownFill.a > 0.99 && blk.width > 0
            sourceComponent: RectShadow {
                readonly property real a: parent ? parent.amount : 0
                offset.x: Theme.elevationDir[0] * 2 * Theme.elevationDir[2] * Theme.elevationStrength * a
                offset.y: Theme.elevationDir[1] * 2 * Theme.elevationDir[2] * Theme.elevationStrength * a
                blur: 6 * Math.max(0.5, Theme.elevationStrength) * a
                spread: -1
                radius: Math.min(face.r, Math.min(width, height) / 2)
                color: Qt.alpha(Theme.elevInk, Math.min(0.9, 0.2 * Theme.elevationStrength * (Theme.darkScheme ? 1.6 : 1) * a))
            }
        }
        // The soft shadow (soft chrome): made only while the theme has one and this block casts it.
        SoftShadow {
            anchors.fill: parent
            radius: blk.radius
            amount: blk.bare || blk.painted ? 0 : blk.softScale
            room: blk.glowRoom
        }
        Rectangle {
            id: rim
            anchors.fill: parent
            radius: face.r
            readonly property color fillC: blk.ringW > 0 ? Theme.ring : face.shownFill
            // A frame that draws the outline itself (kami's pen), or the pen (K62), replaces the straight line.
            readonly property real lineW: over.item !== null && over.item.hidesOutline ? 0 : blk.outlineWidth
            visible: !blk.bare && !blk.painted
            color: blk.sq ? "transparent" : fillC
            border.width: blk.sq ? 0 : lineW
            border.color: blk.outlineInk
            antialiasing: blk.smoothEdges
            Loader {
                anchors.fill: parent
                active: blk.sq
                sourceComponent: SquircleRect {
                    radius: face.r
                    join: blk.join
                    color: rim.fillC
                    borderWidth: rim.lineW
                    borderColor: blk.outlineInk
                }
            }
        }
        // I460 prototype: the wash over a ground's fill (the surface and the lower containers: cards, panels; not buttons).
        Loader {
            anchors.fill: parent
            anchors.margins: rim.lineW
            // (I492: under a corner shape the wash is cut to the block's own shape — a mask of it, drawn once per size,
            // as the Stage's card; a squircle block has none, as before)
            active: Theme.washOn && !blk.bare && (!blk.sq || blk.join !== "") && blk.ringW <= 0 && face.shownFill.a > 0.99
                && (Qt.colorEqual(blk.fill, Theme.surface) || Qt.colorEqual(blk.fill, Theme.container)
                    || Qt.colorEqual(blk.fill, Theme.tok("color.surface_container_low", "#000"))
                    || Qt.colorEqual(blk.fill, Theme.tok("color.surface_container_lowest", "#000")))
            sourceComponent: Item {
                Loader {
                    id: washMask
                    anchors.fill: parent
                    active: blk.join !== ""
                    sourceComponent: Item {
                        readonly property alias copy: maskCopy
                        SquircleRect {
                            id: maskDraw
                            anchors.fill: parent
                            radius: Math.max(0, face.r - rim.lineW)
                            refRadius: face.r
                            join: blk.join
                            color: "white"
                            onOuterChanged: maskCopy.scheduleUpdate()
                        }
                        StillCopy {
                            id: maskCopy
                            x: -100000
                            width: parent.width
                            height: parent.height
                            sourceItem: maskDraw
                            hideSource: true
                        }
                    }
                }
                Wash {
                    anchors.fill: parent
                    radius: blk.join !== "" ? 0 : Math.max(0, face.r - rim.lineW)
                    mask: washMask.item ? washMask.item.copy : null
                    fill: face.shownFill
                }
            }
        }
        // Under the content: the press flash of a chrome without sink or shrink (line), and the material's relief (K59).
        Loader {
            id: under
            readonly property bool relief: blk.relief && blk.fill.a > 0 && Theme.texShell && !Theme.texText
            readonly property bool sheen: Theme.sheen > 0 && blk.fill.a > 0
            // W53.4: the look's ground pattern (Aqua's pinstripes) on a window-sized block with a fill of its own (cards,
            // panels, menus; ≥ 120 × 64 as a frame's card kind), never on keys and tiles.
            readonly property bool pattern: blk.fill.a > 0 && blk.width >= 120 && blk.faceH >= 64
                && Theme.decor("pattern.kind", "none") !== "none" && Theme.decor("pattern.strength", 0) > 0
            active: !blk.bare && !blk.painted && (blk.flashes || relief || sheen || pattern || blk.banded)
            anchors.fill: parent
            sourceComponent: Item {
                // W53.5: the fill in hard bands, top to bottom, inside the outer grid pixel (the frame's outline and the
                // rim's stepped corner stay the rim's).
                Column {
                    id: bands
                    visible: blk.banded
                    anchors.fill: parent
                    anchors.margins: Math.max(blk.inset, g)
                    readonly property int g: Theme.grid(Screen.height)
                    readonly property int n: blk.banded ? Theme.bandCount(height, g) : 0
                    Repeater {
                        model: bands.n
                        Rectangle {
                            required property int index
                            readonly property int n: bands.n
                            readonly property real h0: Math.round(index * parent.height / n)
                            width: parent.width
                            height: Math.round((index + 1) * parent.height / n) - h0
                            antialiasing: blk.smoothEdges
                            topLeftRadius: index === 0 ? face.innerR : 0
                            topRightRadius: index === 0 ? face.innerR : 0
                            bottomLeftRadius: index === n - 1 ? face.innerR : 0
                            bottomRightRadius: index === n - 1 ? face.innerR : 0
                            color: Qt.alpha(Qt.tint(Theme.bandTop, Qt.alpha(Theme.bandBottom, n > 1 ? index / (n - 1) : 0)),
                                            blk.fill.a)
                        }
                    }
                }
                Loader {
                    active: under.pattern
                    anchors.fill: parent
                    anchors.margins: blk.inset
                    sourceComponent: Pattern { radius: face.innerR }
                }
                // W53.0a: the sheen (Vista/7 glass buttons): a light gloss over the upper half of the fill, fading out.
                Rectangle {
                    visible: under.sheen
                    anchors { top: parent.top; left: parent.left; right: parent.right; margins: blk.inset }
                    height: (parent.height - 2 * blk.inset) / 2
                    radius: face.innerR
                    gradient: Gradient {
                        GradientStop { position: 0; color: Qt.rgba(1, 1, 1, 0.5 * Theme.sheen) }
                        GradientStop { position: 1; color: Qt.rgba(1, 1, 1, 0.12 * Theme.sheen) }
                    }
                }
                // The flash: the face lights at once and fades back on release.
                Rectangle {
                    anchors.fill: parent
                    anchors.margins: Theme.outlineW
                    radius: Math.max(0, face.r - Theme.outlineW)
                    color: Theme.fg
                    visible: blk.flashes && opacity > 0
                    opacity: blk.pressed && blk.flashes ? 0.16 : 0
                    Behavior on opacity {
                        enabled: blk.animate && !blk.pressed
                        NumberAnimation { duration: Theme.stdMs; easing.type: Easing.OutQuad }
                    }
                }
                // K59: the relief over the fill and under the content (the outline and ring stay flat). A picture or a
                // web page opts out (`relief: false`); nothing is made while the theme has no shell texture.
                Loader {
                    active: under.relief
                    anchors.fill: parent
                    anchors.margins: blk.inset
                    sourceComponent: Relief {
                        anchors.fill: parent
                        radius: face.innerR
                    }
                }
            }
        }
        Rectangle {
            id: fillRect
            anchors.fill: parent
            anchors.margins: blk.inset
            // A bevel's press moves the content (0 otherwise: the margins are the inset).
            anchors.topMargin: blk.inset + blk.shift
            anchors.leftMargin: blk.inset + blk.shift
            anchors.bottomMargin: blk.inset - blk.shift
            anchors.rightMargin: blk.inset - blk.shift
            radius: face.innerR
            color: blk.ringW > 0 && !blk.sq && !blk.bare ? face.shownFill : "transparent"
            antialiasing: true
            Loader {
                z: -1
                anchors.fill: parent
                active: blk.sq && blk.ringW > 0 && !blk.bare
                sourceComponent: SquircleRect { radius: face.innerR; refRadius: face.r; join: blk.join; color: face.shownFill }
            }
            // K62: the pen's text modifiers draw the content (text, icons) through one layer while any is in effect;
            // not over a picture or a web page (`relief: false`).
            layer.enabled: Theme.penText && blk.relief
            layer.smooth: true
            layer.effect: PenInk {
                anchor: blk
                seed: blk.penSeed
            }
        }
        // Over the content: the relief with `texture.text`, the pen's outline (K62) and the decor pack's frame (W25).
        Loader {
            id: over
            readonly property bool relief: blk.relief && blk.fill.a > 0 && Theme.texShell && Theme.texText
            active: !blk.bare && (relief || Theme.frame !== "" || (Theme.penOutline && blk.outlineWidth > 0) || Theme.bevelW > 0)
            anchors.fill: parent
            sourceComponent: Item {
                // The frame or the pen draws the outline: the rim leaves its straight line out.
                readonly property bool hidesOutline: frameHost.drawsOutline || pen.active
                // W53.0a (K80): the bevel's two pairs over the face's edge, swapped while pressed or sunken.
                Loader {
                    active: Theme.bevelW > 0
                    anchors.fill: parent
                    sourceComponent: BevelEdge {
                        sunk: blk.pressed || blk.sunken
                    }
                }
                // With `texture.text` the relief is drawn over the content too: ink and icons sink into the same sheet.
                Loader {
                    active: over.relief
                    anchors.fill: parent
                    anchors.margins: blk.inset
                    sourceComponent: Relief {
                        anchors.fill: parent
                        radius: face.innerR
                    }
                }
                // The pen draws the outline (a line style, fountain-pen modifiers) when one is in effect and the frame
                // does not draw its own; flat like the straight line it replaces.
                Loader {
                    id: pen
                    active: Theme.penOutline && !frameHost.drawsOutline && blk.outlineWidth > 0
                    anchors.fill: parent
                    sourceComponent: PenOutline {
                        radius: face.r
                        color: blk.outlineInk
                        lineWidth: blk.outlineWidth
                        seed: blk.penSeed
                        anchor: blk
                    }
                }
                // The decor pack's frame over the face's edge: nothing is made while the pack has none.
                FrameHost {
                    id: frameHost
                    visible: blk.framed
                    shaped: blk.join !== ""
                    anchors.fill: parent
                    radius: face.r
                    pressed: blk.pressed
                    animate: blk.animate
                    anchor: blk
                    penSeed: blk.penSeed
                }
            }
        }
    }
}
