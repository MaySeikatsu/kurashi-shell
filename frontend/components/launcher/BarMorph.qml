import QtQuick
import QtQuick.Shapes
import Quickshell
import "../../core"
import ".."
import "../island"
import "../decor"
import "../motion"
import "../../core/motion"
import "../../core/motion/curves.js" as C

// One surface that grows out of the bar (W34, docs/ux/motion.md "the bar reaches out"): the launcher and the notification
// centre. The island's own machinery (Stage, W21/K42) — one MorphShape from the island pill's rect (IslandGeom) to the
// card's, the liquid neck at the bar's edge (strip) or the neck under the island's block (joined, keycap and soft chrome),
// the pill's face in the shape's head, the content cut to the shape and faded in late, out first — for a surface that is
// not the Stage. W36: its springs are the Stage's own (MorphSprings: the shape's centre, width and foot in px, each a
// spring from `motion.spring.*`; the travel and width lead on the way out, the foot on the way back; velocity kept across
// every retarget; the overshoot soft-limited, squash & stretch and the neck's wobble from `motion.spring.squash`), so the
// launcher and the centre move exactly as an island view does in every profile.
//
// The owner is a layer window that, while `layout` (the shape is out), anchors one bar edge only (the compositor centres it
// on its output, so the shape's box is centred on the bar: MorphShape opens the bar's rule from its own centre) with
// margin 0 on that edge, and takes this item's size: the window covers the bar's strip above the card only while the
// shape is out (K16; idle it keeps the card's size, or is unmapped). Its content goes in as children: they land in a
// `cardW` x `cardH` box where the grown card stands, cut to the shape while it moves. Without a top or bottom bar (`morph`
// false) the card slides in instead and the owner draws its own chrome (`morph` tells it which).
//
// While the shape is out it holds the island (IslandGeom.takenOn — set here imperatively, the Stage binds it: never both
// at once, and released only while it still names this output), so the bar hides its pill and opens its rule under the
// shape, and the shape's head shows the pill's face: one island on screen. A pill already held by the Stage is left alone
// (the shape then grows without a face). No pill on this output: the shape grows from the bar's centre.
// Theme.springOn false (motion none, reduce motion) cuts. Ma: nothing runs at rest; paths change only while it morphs.
Item {
    id: m

    // The output's name (IslandGeom's key), whether its bar is at the bottom (the shape mirrored), whether it is at the top
    // or bottom at all (else the slide).
    property string outName: ""
    // The surface class whose form it opens and closes in (K83: `launcher` or `centre`).
    property string surface: "launcher"
    property bool flip: false
    property bool onBar: false
    // Wanted open (the owner's state from the daemon).
    property bool open: false
    // The card at rest.
    property real cardW: 360
    property real cardH: 200
    // Sliding in: the height the window is to have room for while the card's own runs to it (0: the card's), and whether
    // the card keeps its foot in that room instead of its top.
    property real roomH: 0
    property bool foot: false
    readonly property real spare: morph ? 0 : Math.max(0, roomH - cardH)
    // The slide's travel and the window's room round the card in the fallback (the soft shadow).
    property int slide: 12
    property int shade: Theme.softR
    // The fallback's scale on the way in (the launcher's 0.96 → 1), 1 for none.
    property real slideScale: 1
    default property alias content: inner.data
    // The card's rest rect as an item (input mask and blur region).
    readonly property alias cardItem: card
    // The card's corners at rest, for the owner's blur region (it must not reach past the outline): round away from the
    // bar, square where it grows out of it (the fillets beyond are the bar's); round all round in the fallback.
    property real cardRNear: morph ? 0 : Theme.rLg
    readonly property real cardRFar: Theme.rLg

    // W53.5 (`[decor] surface.join = false`): the look keeps its cards apart from the bar (they slide in as blocks).
    readonly property bool morph: onBar && Theme.surfaceJoin
    // The look moves the sliding card in a form of its own (Entrance: slide, zoom, fade, flip): the slide here steps aside.
    // (W119: a shape form — stamp, iris, outline … — draws the morph's shape; this card has none, so it takes the
    // fallback's fade and settle: it stood there at once)
    readonly property bool formed: !morph && form.form !== "none" && (form.family === "sheet" || form.transformComp !== "")
    // (W119: such a form moves the whole card from the card-level host below, its shadow with it — in the content's own box
    // the shadow was cut off until the card stood; a sheet form keeps its own ways: `runSheet`, else the inner host)
    readonly property bool hostForms: formed && form.family !== "sheet"
    // On screen: opening, open or folding back.
    property bool shown: false
    property bool gate: false
    // The fallback's progress (0 hidden … 1 in), on today's curve — a Driver since K83 (row 655): scrubbed in tests too.
    readonly property real p: pDrv.value    // The content's fade (late in, first out).
    property real contentP: 0
    // W119: reduced motion (no springs, short fades): the whole card fades where it stands. Its paper used to stand there at
    // once with only its content fading on it, and it was cut away as soon as the content had half gone. The bar keeps its
    // pill meanwhile: the shape's head lies over it with the same face.
    readonly property bool fadesWhole: morph && !Theme.springOn && Theme.quickMs > 0
    // At rest open: the springs have arrived and the content is in (the owner turns its blur on only then: the shape
    // changes size every frame).
    readonly property bool settled: !morph ? (shown && p >= 1 && !run.busy)
        : (shown && open && !gate && springs.settled && contentWanted && !run.busy)
    // How far the card's body is from its rest place, in output axes (K61: the owner publishes it as its window's carry
    // while the card slides; the shape's own relief carries `shapeCarry`).
    readonly property point carry: morph ? Qt.point(0, 0) : Qt.point(0, -slide * (1 - p))
    // I180: and the card's scale, about its pivot at rest (this item's px).
    readonly property alias carryScale: card.scale
    readonly property point carryPivot: Qt.point(card.x + card.width / 2, card.y - carry.y + (flip ? card.height : 0))
    signal hidden()

    // ---- origin: the island pill on this output (read on open, followed only while shown, Ma), else the bar's centre.
    property var pillGeom: null
    Binding {
        target: m
        property: "pillGeom"
        value: IslandGeom.pillOf(m.outName)
        when: m.shown
        restoreMode: Binding.RestoreNone
    }
    readonly property real barHt: Theme.barH
    readonly property real pillW: pillGeom ? pillGeom.w : Math.min(96, cardW)
    readonly property real pillH: pillGeom ? pillGeom.h : barHt - 10
    readonly property real pillDx: pillGeom ? pillGeom.dx : 0
    readonly property real pillTop: (barHt - pillH - Theme.shadowDy) / 2 + (flip ? Theme.shadowDy : 0)
    readonly property real cardTop: barHt + 4
    readonly property bool lifted: Theme.shadowDy > 0 || Theme.softR > 0
    readonly property bool joined: Theme.groups && lifted
    readonly property bool boxed: Theme.outlineW > 0 && !lifted
    readonly property real neckR: joined ? 0 : Theme.rJoin
    // Room round the card for the springs: the width's soft-limited overshoot and the landing's bulge (squash) on each
    // side, the centre's overshoot past its travel, the neck's fillets and the soft shadow.
    readonly property int slackX: 16 + Theme.softR + Math.ceil(cardW * (springs.cap + springs.squash) / 2 + Math.abs(pillDx) * springs.cap)
    readonly property int slackY: 40
    readonly property real morphW: 2 * Math.ceil(Math.max(cardW / 2 + neckR + slackX, Math.abs(pillDx) + pillW / 2 + 8))
    readonly property real morphH: Math.ceil(cardTop + cardH + Theme.shadowDy + slackY)

    // ---- the springs (MorphSprings, the Stage's): in this item's px (its box is centred on the bar), towards the card
    // while the surface is open and has shown its first frame, else towards the pill. They stay towards the card while the
    // content fades out (it leaves first), then fold.
    readonly property real pillCx: morphW / 2 + pillDx
    readonly property real cardCx: morphW / 2
    readonly property real closedFoot: pillTop + pillH
    readonly property real cardFoot: cardTop + cardH
    readonly property bool extended: shown && !gate && (open || contentP > (fadesWhole ? 0 : 0.4))
    // K83 (W59.3, as the Stage): while a shape or sheet form moves the card the springs stand where it rests (the form
    // draws the shape) and take over once it is in; folding in a form they stand at the pill.
    readonly property bool formHolds: run.formed && (run.busy || !open)
    // S21 (the user: "opens fully, then jumps to a smaller width and back"): a form that has landed open hands the card to
    // the springs AT the card's rest — they stood still at the origin while the form drew it, and would grow it again.
    // (later: the springs come on in the same change and would restart from the spans they held)
    onFormHoldsChanged: if (!formHolds && open && run.formed) Qt.callLater(springs.snap)
    MorphSprings {
        id: springs
        on: Theme.springOn && m.shown && m.morph && !m.formHolds
        expanding: m.extended
        cxTo: m.extended ? m.cardCx : m.pillCx
        wTo: m.extended ? m.cardW : m.pillW
        hTo: m.extended ? m.cardFoot : m.closedFoot
    }
    // ---- K83 (W59.3): the form (SurfaceForm): `grow` and today's content forms keep the springs' morph; expand, iris,
    // stamp and outline draw the live shape from one progress; a sheet form runs the card-level FormHost below.
    SurfaceForm {
        id: run
        surface: m.surface
        // (session 29: sliding in, a sheet form is the card-level host's too — `entranceSheet`: its picture is then
        // taken from a layer the size and place of the window, as the morph's, so the material in it lies where it lies
        // at rest. The inner Entrance took the card's own box: the wash and the relief in that picture were another
        // part of the sheet, and the card changed its face the moment the form landed — the user: "a short flicker
        // afterwards".)
        want: m.open && m.shown && !m.gate && (m.morph || m.runSheet)
        // (B90: a sheet form and its picture are made before the travel starts, `cardHost.run`)
        warm: true
        // (a growth mid-way keeps its form through a reversal; from either rest a new form is taken)
        hold: !springs.settled && Math.abs(springs.h - m.closedFoot) > 1 && Math.abs(springs.h - m.cardFoot) > 1
        fromCx: m.pillCx
        fromW: m.pillW
        fromTop: m.pillTop
        fromFoot: m.closedFoot
        fromR: m.pillR
        pressX: m.pressAt.x
        pressY: m.pressAt.y
        toCx: m.cardCx
        toW: m.cardW
        toTop: m.cardTop
        toFoot: m.cardFoot
        toR: Theme.rLg
        edgeY: m.barHt
        onLanded: at => {
            if (!(at <= 0 && !m.open && m.shown)) return
            if (m.morph) { m.release(); handBack.start() }
            else if (m.runSheet) { pDrv.snap(0); m.shown = false; m.hidden() }
        }
    }
    readonly property bool useForm: run.mode === "shape" && run.busy && run.shape !== null
    readonly property QtObject sf: useForm ? run.shape : null
    readonly property real lift: sf ? sf.lift : 0
    onShownChanged: if (!shown) { run.reset(); runSheet = false }
    // Sliding in, this opening's form is a sheet form and `run` draws it (set on the first presented frame, with the form
    // the opening takes; until the card is gone). A close in a sheet form is then `run`'s too; a close in another form
    // is the slide's, as before.
    property bool runSheet: false
    function sheetFor(dir) {
        var f = Theme.motionForm(surface, dir), mt = f ? Theme.formMeta(f) : null
        return !!mt && mt.family === "sheet" && mt.available !== false
    }
    // This shape holds the island (see the header).
    property bool holds: false
    function take() {
        if (outName !== "" && IslandGeom.takenOn === "") { IslandGeom.takenOn = outName; holds = true }
    }
    function release() {
        if (holds && IslandGeom.takenOn === outName) IslandGeom.takenOn = ""
        holds = false
    }
    Component.onDestruction: release()

    // Test only (KURASHI_MORPH_DEBUG=1): when the growth starts, and the springs twice a second while the shape is out.
    readonly property bool debugLog: Quickshell.env("KURASHI_MORPH_DEBUG") === "1"
    property double openedAt: 0
    Timer {
        interval: 500
        repeat: true
        running: m.debugLog && m.shown
        onTriggered: console.log("bar-morph cx=" + springs.cx.toFixed(1) + " w=" + springs.w.toFixed(1) + " h=" + springs.h.toFixed(1)
            + " to=" + springs.cxTo.toFixed(1) + "," + springs.wTo.toFixed(1) + "," + springs.hTo.toFixed(1)
            + " content=" + m.contentP.toFixed(2) + " open=" + m.open + " gate=" + m.gate + " holds=" + m.holds
            + " card=" + m.cardW + "x" + m.cardH)
    }
    Connections {
        target: m.debugLog && m.shown ? m.Window.window : null
        function onFrameSwapped() {
            var t = Date.now() - m.openedAt
            if (t < 900) console.log("bar-morph frame +" + t + " ms w=" + springs.w.toFixed(1) + " h=" + springs.h.toFixed(1))
        }
    }
    onOpenChanged: {
        openedAt = Date.now()
        // W59.9a (row 658): the bar module pressed on this output just now opened it (iris opens from the press).
        var lp = IslandGeom.lastPress
        if (open) openedPress = lp.output === outName && openedAt - lp.t < 1500 ? lp : null
        follow()
    }
    property var openedPress: null
    // The press in the shape's frame (the box is centred on the output; y from the bar's screen edge); NaN: none.
    readonly property point pressAt: {
        var rev = IslandGeom.revision
        var q = shown && morph && openedPress ? IslandGeom.pressOf(openedPress) : null
        if (!q) return Qt.point(NaN, NaN)
        return Qt.point(q.x - (Screen.width - morphW) / 2, flip ? Screen.height - q.y : q.y)
    }
    function follow() {
        if (open) {
            pillGeom = IslandGeom.pillOf(outName)
            handBack.stop()
            if (morph) {
                // The shape starts as the pill (no spring yet) and grows from the first presented frame on; reopened while
                // it folds back, it grows again from where it is, with its velocity (the targets move, MorphSprings).
                if (!shown) { gate = true; shown = true; springs.place(pillCx, pillW, closedFoot) }
            } else {
                if (!shown) { pDrv.snap(0); gate = true; shown = true }
                else if (!runSheet) runP(1)
            }
        } else if (shown) {
            gate = false
            reached = false
            if (morph) Qt.callLater(checkFolded)
            // (a sheet form folds the card: `run`, which hides it when it has landed)
            else if (!(runSheet && sheetFor("close"))) runP(0)
        }
    }
    // The bar moved while the card is out: no morph across edges, the card goes and comes back in the new manner.
    onMorphChanged: if (shown) {
        handBack.stop(); release()
        shown = false; gate = false; pDrv.snap(0)
        springs.snap()
        if (open) follow(); else m.hidden()
    }
    // W53.5: a stepped look (`motion.kind = stepped`) moves on its own staircases and times: opening on the open curve,
    // folding on the close one (the profile's curves otherwise, W119).
    readonly property bool stepped: Theme.motionKind === "stepped"
    // S21 (the user: the launcher "flashes" before its animation): sliding in (no morph), a sheet form (genie, fold …) is
    // the whole reveal — the card's own slide, fade and scale stay out of it, and it runs on the profile's curves at the
    // form's pace, as every other surface's form does.
    readonly property bool entranceSheet: !morph && form.family === "sheet"
    // The fallback's own reveal: the card fades, slides and settles.
    readonly property bool fades: !morph && !formed && !entranceSheet
    readonly property var sheetCurves: {
        var c = Theme.motionCurves, mt = Theme.formMeta(form.form), f = mt && mt.pace > 0 ? mt.pace : 1
        return { open: C.stretch(c.open, f), close: C.stretch(c.close, f) }
    }
    // Where the surface was opened from, in this item's frame (the owner's: the start button of a start menu); a sheet form
    // pours out of it (genie's lamp, drop's well). Empty: none (the morph's own pill is used on a morph).
    property rect formOrigin: Qt.rect(0, 0, 0, 0)
    Driver {
        id: pDrv
        curves: m.stepped ? ({ open: { kind: "cubic", ms: Theme.openMs, points: Theme.openCurve },
                               close: { kind: "cubic", ms: Theme.closeMs, points: Theme.closeCurve } })
            : m.entranceSheet ? m.sheetCurves : Theme.motionCurves
        onLanded: if (m.p <= 0 && !m.open) { m.shown = false; m.hidden() }
    }
    function runP(t) { if (pDrv.to !== t) pDrv.to = t; else pDrv.go() }
    // The growth starts on the first presented frame (the window is mapped and sized by then), not on the request. The
    // start is read again then: the pill may have been reported after the request.
    Presented {
        waiting: m.gate
        wantW: m.width
        wantH: m.height
        onReady: {
            if (m.morph) springs.place(m.pillCx, m.pillW, m.closedFoot)
            m.gate = false
            if (m.debugLog) console.log("bar-morph gate " + m.outName + " +" + (Date.now() - m.openedAt) + " ms")
            if (m.morph && !m.fadesWhole) m.take()
            // (a sheet form opens the card standing at its rest: `run` starts with the gate's fall)
            else if (m.sheetFor("open")) { m.runSheet = true; pDrv.snap(1) }
            else m.runP(1)
        }
    }
    // Folded back: the pill goes back to the bar first and the shape a moment later, so the screen never shows no island.
    Connections {
        target: springs
        function onHChanged() { m.checkFolded() }
        function onWChanged() { m.checkFolded() }
    }
    function checkFolded() {
        if (open || !shown || !morph || handBack.running || Math.abs(springs.hTo - closedFoot) > 0.5) return
        if (run.formed && (run.busy || run.p > 0)) return   // (a form folding the card ends it itself: run.landed)
        if (Math.abs(springs.h - springs.hTo) <= 1.5 && Math.abs(springs.w - springs.wTo) <= 3) { release(); handBack.start() }
    }
    Timer {
        id: handBack
        interval: 80
        onTriggered: {
            if (m.open) return
            m.shown = false
            m.hidden()
        }
    }

    // ---- the shape's geometry, in a top bar's frame (the box is mirrored for a bottom bar), as the Stage's head mode.
    function lerp(a, b, t) { return a + (b - a) * t }
    function clamp01(v) { return v > 0 ? Math.min(1, v) : 0 }
    // How far the shape has grown out of the pill, 0..1 (the foot against the card's): corners, tint and ring follow it.
    // (a shape form: its own `grow`, and `tint` for fill, corners and ring)
    // (a sheet form: the card at rest, both ways — W59.9a, see `sheetOn`)
    readonly property real tgrow: sheetOn ? 1 : sf ? sf.grow : clamp01((springs.h - closedFoot) / Math.max(1, cardFoot - closedFoot))
    readonly property real ttint: sheetOn ? 1 : sf ? sf.tint : tgrow
    // The drawn shape: squash & stretch narrows it while its foot moves fast, and it bulges as it lands (I113); a shape
    // form's scale is about the bar's edge (the hinge).
    readonly property real shapeW: sheetOn ? cardW : sf ? Math.max(0, sf.w * sf.sx) : Math.max(0, springs.wOut * (1 - springs.squeeze))
    readonly property real shapeCx: sheetOn ? cardCx : sf ? sf.cx : springs.cxOut
    readonly property real shapeFoot: sheetOn ? cardFoot : sf ? barHt + (sf.foot - barHt) * sf.sy : springs.hOut
    // K83 (W59.4 handover, row 656; W59.9a seamless landing, as the Stage): while a sheet form warps the card, the shape
    // stands at its rest geometry both ways (solid) and keeps the island; the sheet captures the body's box below the hinge
    // (`sheetBody`, square where it meets the bar), SheetRest draws the rest (the bar's side as at rest, beside the body ×
    // the landing), the join's fillets grow back from 0 over the landing, so p = 1 is the rest frame.
    readonly property bool sheetOn: (morph || runSheet) && cardHost.sheetSolid
    readonly property real hingeY: joined ? cardTop : barHt
    readonly property rect sheetBody: {
        // (sliding in: the card's own box in the window; what lies round it — its fillets on a bar, its shadow — comes
        // in with the landing, SheetRest's `k`)
        if (!morph) return Qt.rect(shade, shade, cardW, cardH)
        var x0 = Math.round((morphW - cardW) / 2), y0 = Math.round(hingeY), y1 = Math.ceil(cardFoot)
        return flip ? Qt.rect(x0, morphH - y1, cardW, y1 - y0) : Qt.rect(x0, y0, cardW, y1 - y0)
    }
    readonly property real pillR: Math.min(Theme.rFull, pillH / 2)
    // The body: the whole shape on a strip (the head is its top); joined, what grows out from under the island's block.
    readonly property real bodyTop0: joined ? lerp(closedFoot, cardTop, tgrow) : pillTop
    readonly property real bodyTop: sf && bodyTop0 > barHt ? barHt + (bodyTop0 - barHt) * sf.sy : bodyTop0
    readonly property real bodyH: Math.max(0, shapeFoot - bodyTop)
    readonly property point shapeCarry: Qt.point(shapeCx - cardCx, (flip ? -1 : 1) * (shapeFoot - cardFoot))
    readonly property color shapeFill: {
        // (I277: the card is the sheet it grows out of — the bar's surface colour, not the container's)
        var c = Qt.tint(boxed ? Theme.surface : Theme.containerHigh, Qt.alpha(Theme.surface, ttint))
        return Qt.alpha(c, cardHost.solidA(Theme.panel.a))
    }
    // I160 (as the Stage): the head over the bar's translucent strip is made one layer with it as the card grows.
    readonly property real stripA: Theme.surfaceAlpha.a
    readonly property real headA: stripA >= 0.999 ? Theme.panel.a : Math.max(0, (Theme.panel.a - stripA) / (1 - stripA))
    readonly property color headFill: Qt.alpha(shapeFill, lerp(Theme.panel.a, headA, ttint))
    // The content comes in once the shape has nearly grown (fade + 0.98 → 1, ≤ 160 ms) and leaves first (90 ms); once in it
    // stays while the card only grows or shrinks a little (a list filling): `reached` latches until the surface closes.
    readonly property bool near: Math.abs(springs.hTo - cardFoot) < 1 && Math.abs(springs.wTo - cardW) < 1 && springs.pw > 0.92
        && springs.ph > 0.6 && (springs.pcx > 0.97 || Math.abs(springs.cx - springs.cxTo) < 16)
    property bool reached: false
    onNearChanged: if (near && open && shown && !gate) reached = true
    onGateChanged: reached = false
    // S21: a sheet form folds the card closed with its content on the pages (Stage's `sheetCloses`).
    readonly property bool sheetCloses: run.sheet && run.dir === "close" && run.busy
    readonly property bool contentWanted: morph ? ((open && shown && !gate && (reached || near)) || sheetCloses) : true
    onContentWantedChanged: contentP = contentWanted ? 1 : 0
    // (a shape form shows the content itself: no fade after it)
    Behavior on contentP {
        enabled: m.morph && m.shown && Theme.quickMs > 0 && !run.formed
        NumberAnimation { duration: m.contentWanted ? 160 : 90; easing.type: Easing.OutCubic }
    }

    // The box the blur stands behind (I295, I296), in this item's coordinates and on screen's orientation: the body as
    // drawn while it morphs (it follows the springs every frame, so the blur never stands ahead of the shape), the card as
    // it slides otherwise. Owners build their window's BackgroundEffect region from it.
    // (K83: off while a shape form fades the card in, draws only its outline, or opens an iris — a box of blur would
    // stand outside it; it returns as the card stands)
    // The card's fill as the form has it now (I694): an owner that draws the sliding card itself takes its colour from here.
    function solid(c) { return cardHost.solid(c) }
    readonly property bool blurOn: shown && !cardHost.sheetBlurOff && !(fadesWhole && contentP < 0.6)
        && (morph ? shapeW > 2 && bodyH > 2 && (!sf || (sf.below >= 0.999 && sf.irisR < 0)) : p >= 0.6)
    readonly property real blurX: morph ? shapeCx - shapeW / 2 : shade
    // (I309, as the Stage's `blurTop`: never over the bar's row — niri paints a layer's blur region over the layers under
    // it, and the head stood in the bar as a bare strip of blurred wallpaper)
    readonly property real blurTop: Math.max(bodyTop, barHt)
    readonly property real blurBodyH: Math.max(0, bodyTop + bodyH - blurTop)
    readonly property real blurY: morph ? (flip ? morphH - blurTop - blurBodyH : blurTop) : shade + (foot ? spare : 0) - (fades ? slide * (1 - p) : 0)
    readonly property real blurW: morph ? shapeW : cardW
    readonly property real blurH: morph ? blurBodyH : cardH
    readonly property real blurRTop: morph ? (flip ? shape.rBot : shape.rTop) : (flip ? cardRFar : cardRNear)
    readonly property real blurRBottom: morph ? (flip ? shape.rTop : shape.rBot) : (flip ? cardRNear : cardRFar)

    // The bar's strip and the slack only while the shape is out (K16); idle, the card's size (the owner's window keeps no strip).
    readonly property bool layout: morph && shown
    width: layout ? morphW : cardW + 2 * shade
    height: layout ? morphH : cardH + spare + 2 * shade

    // ---- K83 (W59.3): the card-level form host — the whole card as drawn (shape, material, head and face, content) in one
    // item, so a sheet form (W59.4) captures all of it while it moves; progress 1 (identity) unless a sheet form is
    // latched. `formLayer` draws through the shape forms' mask while one moves (FormMask: a layer only then).
    FormHost {
        id: cardHost
        surface: m.surface
        width: m.width
        height: m.height
        edge: m.flip ? "bottom" : "top"
        origin: m.morph ? Qt.rect(m.pillCx - m.pillW / 2, m.flip ? m.morphH - m.closedFoot : m.pillTop, m.pillW, m.pillH)
            : m.formOrigin
        direction: m.morph || run.sheet ? run.dir : m.open ? "open" : "close"
        progress: run.sheet ? run.p : m.hostForms ? m.p : 1
        // (W59.9a: the sheet captures the body's box of the card at rest — `bodySrc`; SheetRest draws the rest)
        source: run.sheet ? bodySrc : card
        aligned: true
        drawsSolid: true
        visible: !run.sheet || run.p > 0 || run.pending
        run: run
    LayerBox {
        id: formLayer
        width: m.width
        height: m.height
        // (W119: and the card that fades in the fallback, as one picture)
        opacity: m.fades ? Math.max(0, Math.min(1, m.p)) : m.fadesWhole ? m.contentP : 1
        layered: (run.masked && m.morph) || (opacity > 0 && opacity < 1)
        // (one effect for both, LayerBox)
        mask: Component {
            FormMask {
                form: run.masked && m.morph ? run.shape : null
                keep: m.barHt - (Theme.outlineW > 0 || m.joined ? 0 : 1)
                flipped: m.flip
                turned: formLayer.turned
            }
        }
    // W59.9a: the whole drawing (the shape, its material and face, the card); SheetRest takes it into one layer while a
    // sheet form warps the card, and the sheet captures the body's box of it (`bodySrc`).
    Item {
        id: fullDraw
        width: m.width
        height: m.height

    Item {
        id: shapeBox
        visible: m.shown && m.morph
        width: m.morphW
        height: m.morphH
        transform: Scale { yScale: m.flip ? -1 : 1; origin.y: m.morphH / 2 }
        SoftShadow {
            visible: m.joined
            x: m.pillCx - m.pillW / 2
            y: m.pillTop
            width: m.pillW
            height: m.pillH
            radius: m.pillR
            direction: m.flip ? -1 : 1
        }
        SoftShadow {
            visible: shape.h > 1
            opacity: cardHost.sheetShadow
            x: shape.x0
            y: shape.y0
            width: shape.w
            height: shape.h
            radius: Math.min(shape.rTop, shape.rBot)
            direction: m.flip ? -1 : 1
        }
        MorphShape {
            id: shape
            visible: shapeBox.visible
            anchors.fill: parent
            joined: m.joined
            opens: run.covers
            opensSoft: run.sheet
            hx0: m.pillCx - m.pillW / 2
            hy0: m.pillTop
            hw: m.pillW
            hh: m.pillH
            hr: m.pillR
            neckF: Theme.rJoin
            neckScale: m.sf ? 1 : springs.neckScale
            // (liquid's thread; under a sheet form the fillets grow back from 0 over the landing, W59.9a)
            stretch: m.sheetOn ? cardHost.sheetFillets : m.sf ? m.sf.neck : 1
            x0: m.shapeCx - m.shapeW / 2
            y0: m.bodyTop
            w: m.shapeW
            h: m.bodyH
            rTop: m.joined ? Theme.rLg : m.lerp(m.pillR, Theme.rLg, m.ttint)
            rBot: m.lerp(m.pillR, Theme.rLg, m.ttint)
            edgeY: m.barHt
            neck: m.neckR
            fill: m.shapeFill
            headFill: m.headFill
            ringScale: 0.5 + 0.5 * m.ttint
            flip: m.flip
            fade: 1
        }
        // The fill alone, in white, as the relief's mask (I168), redrawn only when the path changes.
        Shape {
            id: maskShape
            visible: reliefBox.on
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeWidth: -1
                strokeColor: "transparent"
                fillColor: "white"
                PathSvg { path: reliefBox.on ? shape.fillPath : "" }
            }
        }
        StillCopy {
            id: shapeMask
            x: -100000
            width: parent.width
            height: parent.height
            sourceItem: reliefBox.on ? maskShape : null
            hideSource: true
        }
        Connections {
            target: reliefBox.on ? shape : null
            function onFillPathChanged() { shapeMask.scheduleUpdate() }
        }
    }
    // K59/K61 (I168): the material over the shape's fill, the body carrying its sheet as it grows (as the Stage's).
    Item {
        id: reliefBox
        readonly property bool on: Theme.texShell && shape.visible && shape.w > 2 && shape.h > 2
        z: Theme.texText ? 2 : 0
        visible: on
        opacity: 1
        width: m.morphW
        height: m.morphH
        transform: Scale { yScale: m.flip ? -1 : 1; origin.y: m.morphH / 2 }
        Loader {
            anchors.fill: parent
            active: reliefBox.on
            sourceComponent: Relief {
                anchors.fill: parent
                mask: shapeMask
                carry: m.shapeCarry
                carryScale: 1
                bandEdge: m.joined ? shape.hy0 + shape.hh : shape.edgeY
                bandWeight: m.joined ? 1 : Theme.panel.a
            }
        }
    }
    // The island's face in the shape's head, where the pill was (only while this shape holds the island).
    CompactFace {
        id: headFace
        // (W119: from the shape's first frame to its last — the shape's fill covers the bar's pill before it is taken and
        // for the moment after it is given back; the pill stood empty there)
        active: m.shown && m.morph && (m.holds || IslandGeom.takenOn === "")
        visible: active
        face: m.pillGeom ? (m.pillGeom.face || "clock") : "clock"
        animate: m.shown
        x: Math.round((m.joined ? m.pillCx : m.shapeCx) - width / 2)
        y: m.flip ? m.morphH - m.pillTop - m.pillH : m.pillTop
        width: Math.max(m.pillW, wantW + 2 * Theme.pad)
        height: m.pillH
    }

    // ---- the card: where the grown shape stands (morph), or the sliding card (fallback). The content is cut to the shape.
    Item {
        id: card
        visible: m.shown
        width: m.cardW
        height: m.cardH
        x: m.morph ? Math.round((m.morphW - width) / 2) : m.shade
        y: m.morph ? (m.flip ? m.morphH - m.cardTop - height : m.cardTop)
            : m.shade + (m.foot ? m.spare : 0) - (m.fades ? m.slide * (1 - m.p) : 0)
        opacity: m.morph && !m.fadesWhole ? (m.sf ? m.sf.content : m.contentP) : 1
        scale: m.morph ? (m.sf || m.fadesWhole ? 1 : 0.98 + 0.02 * m.contentP)
            : (m.fades ? m.slideScale + (1 - m.slideScale) * m.p : 1)
        transformOrigin: m.flip ? Item.Bottom : Item.Top
        // K83 (stamp): the card scales with its shape about the bar's edge.
        transform: Scale {
            origin.x: m.shapeCx - card.x
            origin.y: (m.flip ? m.morphH - m.barHt : m.barHt) - card.y
            xScale: m.sf ? m.sf.sx : 1
            yScale: m.sf ? m.sf.sy : 1
        }
        Item {
            id: reveal
            readonly property real shapeTop: m.flip ? m.morphH - m.bodyTop - m.bodyH : m.bodyTop
            // (a stamp scales the card with its shape instead of cutting it)
            readonly property bool cuts: m.morph && (!m.sf || m.sf.clipsContent)
            readonly property real cutTop: cuts ? Math.max(0, Math.min(card.height, shapeTop - card.y)) : 0
            readonly property real cutBottom: cuts
                ? Math.max(cutTop, Math.min(card.height, shapeTop + m.bodyH - card.y)) : card.height
            readonly property real cutLeft: cuts
                ? Math.max(0, Math.min(card.width, m.shapeCx - m.shapeW / 2 - card.x)) : 0
            readonly property real cutRight: cuts
                ? Math.max(cutLeft, Math.min(card.width, m.shapeCx + m.shapeW / 2 - card.x)) : card.width
            x: cutLeft
            y: cutTop
            width: cutRight - cutLeft
            height: cutBottom - cutTop
            clip: cuts
            // The look's form (W53, row 591; decor/Entrance): sliding in, the content arrives as the look moves (slide,
            // zoom, fade, flip) on the card's own progress; `grow` (K74's, the default) leaves it to the slide above. The
            // morph is the shape's own motion: the form stays out of it.
            Entrance {
                id: form
                x: -reveal.cutLeft
                y: -reveal.cutTop
                width: card.width
                height: card.height
                surface: m.surface
                // (told, not derived from the progress: what the form is decides whether it gets one)
                direction: m.open ? "open" : "close"
                progress: m.morph || !m.entranceSheet ? 1 : m.p
                edge: m.flip ? "bottom" : "top"
                origin: m.formOrigin.width > 0 ? Qt.rect(m.formOrigin.x - card.x, m.formOrigin.y - card.y,
                    m.formOrigin.width, m.formOrigin.height) : Qt.rect(0, 0, 0, 0)
                Item {
                    id: inner
                    width: card.width
                    height: card.height
                }
            }
        }
    }
    }
    SheetRest {
        id: sheetRest
        width: m.width
        height: m.height
        on: m.sheetOn
        draw: fullDraw
        body: m.sheetBody
        // (sliding in there is no bar's side to keep: everything round the body comes in with the landing)
        hingeY: !m.morph ? (m.flip ? m.height : 0) : (m.flip ? m.morphH - m.hingeY : m.hingeY)
        barAbove: !m.flip
        k: cardHost.sheetFillets
        kEdge: cardHost.sheetShadow
    }
    Item {
        id: bodySrc
        x: m.sheetBody.x
        y: m.sheetBody.y
        width: m.sheetBody.width
        height: m.sheetBody.height
        clip: true
        SheetRest.Body { rest: sheetRest }
    }
    }
    }
    // K83 (outline): the stepped outline rects while the outline form moves the card (outside the masked layer).
    OutlineRects {
        width: m.morphW
        height: m.morphH
        rects: m.sf && m.sf.outline ? m.sf.rects : []
        transform: Scale { yScale: m.flip ? -1 : 1; origin.y: m.morphH / 2 }
    }
}
