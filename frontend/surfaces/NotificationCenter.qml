import QtQuick
import Quickshell
import Quickshell.Wayland
import "../core"
import "../components"
import "../components/launcher"
import "../components/decor" as Decor

// Notification center: content-sized overlay, shown while the daemon's runtime.ui.panel is "notifications" (opened by
// the island `notifications` face, `notifications.center`). Unmapped while closed: nothing is rendered.
//
// W34 (docs/ux/motion.md): under a top or bottom bar it grows out of the island pill — where the notifications face
// lives — as one shape (BarMorph: the island's MorphShape, two springs, the liquid neck, the pill's face in its head) and
// folds back into it; the card hangs under the bar's centre, like the island's own views, and the window covers the
// bar's strip above it while the shape is out. Without one (a side bar, no bar) it slides in at the top right, as before.
PanelWindow {
    // (the change of colour as a cross-fade: components/ColorFade.qml)
    ColorFade {}
    id: win

    readonly property bool open: (Store.docs["runtime.ui"] && Store.docs["runtime.ui"].panel) === "notifications"
    readonly property var doc: Store.docs["svc.notifications"] || ({})
    readonly property var items: doc.items || []
    readonly property int maxH: 520
    // K59: this window's tile set, shared by its reliefs, and the pointer light's sensor. K61: the card's carry while it
    // slides in (`texture.sheet = carried`); 0 in the morph, whose shape carries its own.
    property var tileSheet: tilesLoader.item
    readonly property point sheetCarry: morph.carry
    // Made while the window is mapped only: the sheet copies its tiles once (live for a moment), and an unmapped window
    // loses those copies — a centre reopened after the window had gone showed no relief.
    Loader { id: tilesLoader; active: Theme.texOn && Theme.texTilePx > 0 && win.visible; sourceComponent: TileSheet {} }
    LightSense {}
    readonly property bool shown: morph.shown
    visible: shown     // unmapped at idle: mapped-surface budget (docs/BENCH.md)

    // Ma (W90, B148): closed, the centre follows nothing and holds no card. It used to keep a card for every notification
    // in the history (200 at most, about 1.3 MiB each: the frontend grew by that with every notification, 270 MiB in
    // all) and made them all again whenever one arrived. `live` covers the closing motion.
    readonly property bool live: open || shown
    Watch { doc: "svc.notifications"; active: win.live }

    // Newest first, grouped by app in order of each app's newest notification.
    readonly property var groups: {
        if (!live) return []
        var order = [], by = {}
        var l = items.slice().sort(function (a, b) { return b.time - a.time })
        for (var i = 0; i < l.length; i++) {
            var k = l[i].app_name || ""
            if (!by[k]) { by[k] = { app: k, items: [] }; order.push(by[k]) }
            by[k].items.push(l[i])
        }
        return order
    }
    // The list's rows: every notification, flagged where its app's group starts, by its id (W119): one that arrives or goes
    // makes room and leaves it, where the whole list used to be made anew in one frame.
    KeyedRows { id: rows }
    onGroupsChanged: {
        var keys = [], map = ({})
        for (var g = 0; g < groups.length; g++)
            for (var i = 0; i < groups[g].items.length; i++) {
                var it = groups[g].items[i], k = "n" + it.id
                keys.push(k)
                map[k] = { app: groups[g].app, first: i === 0, item: it }
            }
        // (at its top it stays there, so a new one is seen; scrolled, it keeps its place)
        var top = list.atYBeginning
        rows.put(keys, map)
        if (top) Qt.callLater(list.positionViewAtBeginning)
    }

    // Clears this output's bar, as Toasts does (the slide); the morph hangs from it.
    BarConfig { id: bars; screen: win.screen }
    readonly property bool morphing: bars.atTop || bars.atBottom
    // The morph: one vertical edge (the compositor centres the window on the bar), margin 0. The slide: the top right.
    // (session 36: beside a left bar it stands at that bar, not across the screen from it)
    readonly property bool besideLeft: !morphing && bars.vertical && !bars.atRight
    anchors { top: !bars.atBottom; bottom: bars.atBottom; right: !morphing && !besideLeft; left: besideLeft }
    // Room for the soft chrome's shadow round the card (K45; 0 under every other chrome), taken out of the margins so the
    // card stays where it was. Floating chromes (bar groups) keep a gap from the bar.
    // (I435: and the card's elevation, or the window cuts its shadow off in a straight line)
    readonly property int shade: Math.max(Theme.softR, Theme.elevReach(3))
    // K67 (docs/ux/shadows.md, CONTRACT row 422): the shadow vector's reach past the card, per side (px): the hard shadow's
    // whole px and the soft shadow's offset. Where the reach is more than the room the look keeps (`shade`, and `shadowDy`
    // on the right and bottom), the window takes the slack on that side. The margins and the card's offset take the same
    // room, so the card stays where it was.
    readonly property real reachR: Math.max(0, Theme.sinkX, Theme.shadowX)
    readonly property real reachL: Math.max(0, -Theme.sinkX, -Theme.shadowX)
    readonly property real reachB: Math.max(0, Theme.sinkY, Theme.shadowY)
    readonly property real reachT: Math.max(0, -Theme.sinkY, -Theme.shadowY)
    readonly property int slackR: Math.max(0, Math.ceil(reachR - Theme.shadowDy - shade))
    readonly property int slackL: Math.max(0, Math.ceil(reachL - shade))
    readonly property int slackB: Math.max(0, Math.ceil(reachB - Theme.shadowDy - shade))
    readonly property int slackT: Math.max(0, Math.ceil(reachT - shade))
    readonly property int padL: shade + slackL
    readonly property int padR: Math.min(shade + slackR, bars.rightInset)
    readonly property int padT: bars.atBottom ? shade + slackT : Math.min(shade + slackT, bars.topInset)
    readonly property int padB: bars.atBottom ? Math.min(shade + slackB, bars.bottomInset) : shade + slackB
    readonly property int lead: Theme.groups ? Theme.gap : 0
    margins {
        top: morphing ? 0 : bars.topInset - padT
        bottom: morphing ? 0 : bars.bottomInset - padB
        right: morphing ? 0 : bars.rightInset - padR
        left: besideLeft ? Math.max(0, bars.insetOf("left") + Theme.barH + 4 - padL) : 0
    }
    // Room for the card's hard shadow (keycap chrome) and a gap from the screen edge.
    implicitWidth: morphing ? morph.width : padL + card.width + Theme.shadowDy + padR
    implicitHeight: morphing ? morph.height : padT + lead + card.height + Theme.shadowDy + padB
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    // (K171: a bind or a click opened it — Esc and Tab are the centre's at once, as in every card)
    WlrLayershell.keyboardFocus: open ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    WlrLayershell.namespace: "kurashi-notifications"
    color: "transparent"
    mask: shown ? cardRegion : emptyRegion
    // Behind the shape as drawn, every frame of its morph (I295, I296; BarMorph's blur box).
    BackgroundEffect.blurRegion: Theme.blur && morph.blurOn ? blurRegion : emptyRegion
    Region { id: cardRegion; item: morph.cardItem }
    // (rounded as the card is drawn: a square region showed the blur past its corners, I276)
    Region {
        id: blurRegion
        x: morph.x + morph.blurX
        y: morph.y + morph.blurY
        width: morph.blurW
        height: morph.blurH
        topLeftRadius: morph.blurRTop
        topRightRadius: morph.blurRTop
        bottomLeftRadius: morph.blurRBottom
        bottomRightRadius: morph.blurRBottom
    }
    Region { id: emptyRegion }

    onOpenChanged: if (open) Store.act("notify.mark_read", {})

    BarMorph {
        id: morph
        surface: "centre"
        // The slide keeps the card where it was: past the margins' room for the shadow.
        x: morph.morph ? 0 : win.padL - morph.shade
        y: morph.morph ? 0 : win.padT + win.lead - morph.shade
        outName: win.screen ? win.screen.name : ""
        onBar: win.morphing
        flip: bars.atBottom
        open: win.open
        cardW: card.width
        cardH: card.height
        slide: 12

        RoundBox {
            id: card
            sheet: true
            // I503: all text written in on opening, under `theme.typography.fx.scope = all` (components/TextSpawnAll.qml).
            TextSpawnAll { root: card; shown: win.shown }
            // 400 px, wider (up to 480) when the title and its two buttons need it (a monospaced or wide face).
            width: Math.min(480, Math.max(400, titleText.implicitWidth + dnd.width + clear.width + 2 * Theme.gap + 2 * Theme.pad + 2))
            height: Math.min(win.maxH, head.height + (win.items.length > 0 ? list.contentHeight : empty.height) + 3 * Theme.pad)
            radius: Theme.rLg
            // In the morph the shape is the card's chrome (fill, outline, shadows, material); this only holds the content.
            readonly property bool chrome: !morph.morph
            color: chrome ? morph.solid(Theme.panel) : "transparent"
            border.width: !chrome ? 0 : Theme.surfaceLineW
            border.color: Theme.surfaceLineColor
            SoftShadow { anchors.fill: parent; radius: card.radius; amount: card.chrome ? 1 : 0 }
            // (W119: only where the card draws itself — under the see-through card of the morph it lay on the paper as grey)
            Elevation { visible: card.chrome; anchors.fill: parent; radius: card.radius; level: 3 }
            // K59: the card is a material area; the relief lies under the content (over it with texture.text).
            Loader {
                z: Theme.texText ? 2 : 0
                anchors.fill: parent
                anchors.margins: Theme.outlineW
                active: Theme.texShell && card.chrome
                sourceComponent: Relief { anchors.fill: parent; radius: Math.max(0, card.radius - Theme.outlineW) }
            }
            // The hard shadow along the shadow vector (K67): none at strength 0 or in the morph (the shape casts its own).
            Rectangle {
                z: -1
                visible: (Theme.sinkX !== 0 || Theme.sinkY !== 0) && card.chrome
                x: Theme.sinkX
                y: Theme.sinkY
                width: card.width
                height: card.height
                radius: card.radius
                color: Theme.line
            }
            focus: true
            Keys.onEscapePressed: Store.act("ui.close")

            Row {
                id: head
                x: Theme.pad
                y: Theme.pad
                width: parent.width - 2 * Theme.pad
                height: 32
                spacing: Theme.gap
                Text {
                    id: titleText
                    renderType: Theme.pixelType ? Text.NativeRendering : Text.QtRendering
                    antialiasing: !Theme.pixelType
                    font.hintingPreference: Theme.pixelType ? Font.PreferFullHinting : Font.PreferDefaultHinting
                    width: parent.width - dnd.width - clear.width - 2 * parent.spacing
                    anchors.verticalCenter: parent.verticalCenter
                    color: Theme.fg
                    font.pixelSize: Theme.fsTitle
                    font.weight: Theme.wBold
                    font.family: Theme.fam(text, Theme.families)
                    elide: Text.ElideRight
                    text: I18n.tr("notifications.center.title")
                    TextFx { title: true }
                }
                Button {
                    id: dnd
                    anchors.verticalCenter: parent.verticalCenter
                    label: I18n.tr("notifications.dnd")
                    icon: win.doc.dnd === true ? "do_not_disturb_on" : "do_not_disturb_off"
                    primary: win.doc.dnd === true
                    onClicked: Store.act("notify.dnd", { on: !(win.doc.dnd === true) })
                }
                Button {
                    id: clear
                    anchors.verticalCenter: parent.verticalCenter
                    label: I18n.tr("notifications.center.clear_all")
                    icon: "clear_all"
                    enabled: win.items.length > 0
                    onClicked: Store.act("notify.dismiss", {})
                }
            }

            Column {
                id: empty
                visible: win.items.length === 0
                x: Theme.pad
                y: head.y + head.height + Theme.pad
                width: parent.width - 2 * Theme.pad
                spacing: Theme.xs
                Icon {
                    anchors.horizontalCenter: parent.horizontalCenter
                    name: "notifications_paused"
                    glyph: ""
                    size: 40
                    color: Theme.dim
                }
                Text {
                    renderType: Theme.pixelType ? Text.NativeRendering : Text.QtRendering
                    antialiasing: !Theme.pixelType
                    font.hintingPreference: Theme.pixelType ? Font.PreferFullHinting : Font.PreferDefaultHinting
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    color: Theme.dim
                    font.pixelSize: Theme.fs
                    font.family: Theme.fam(text, Theme.families)
                    text: I18n.tr("notifications.center.empty")
                }
            }

            // Scroll cue: a fade over the bottom of the list while more notifications lie below it.
            // Static (no animation, no timer); it only exists while the list overflows.
            Rectangle {
                z: 1
                visible: list.visible && !list.atYEnd
                anchors { left: list.left; right: list.right; bottom: list.bottom }
                height: Theme.pad * 2
                gradient: Gradient {
                    GradientStop { position: 0.0; color: "transparent" }
                    GradientStop { position: 1.0; color: Theme.container }
                }
            }

            // The look's scroll bar over the list's end edge (the `scroll` slot; nothing without a part, I332).
            Decor.ScrollHost {
                z: 1
                flick: list
                visible: shown && list.visible
                x: list.x + list.width - width
                y: list.y
                stepPx: 40
            }
            // I494: content cut by the view's edge blends out (components/ScrollEdge.qml).
            ScrollEdge { view: list }
            // W90 (B148): a list view, so only the cards in sight exist — the history holds up to 200, and a card is about
            // 1.3 MiB. One row is a notification, the first of an app with the app's name over it.
            ListView {
                id: list
                KineticWheel { view: list }
                FocusFollow { view: list }
                visible: win.items.length > 0
                x: Theme.pad
                y: head.y + head.height + Theme.pad
                width: parent.width - 2 * Theme.pad
                height: parent.height - y - Theme.pad
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                spacing: Theme.gap
                cacheBuffer: 240
                // Cards keep their focus across list updates; Tab walks the cards' own controls (as the sidebar's list).
                keyNavigationEnabled: false
                model: rows
                ListMotion { id: rowMotion; view: list; on: win.shown }
                add: rowMotion.add
                remove: rowMotion.remove
                move: rowMotion.move
                displaced: rowMotion.move
                delegate: Column {
                    id: row
                    required property string k
                    required property int index
                    // (latched: a card that leaves keeps its face while it fades)
                    property var modelData: ({ app: "", first: false, item: ({}) })
                    readonly property var fresh: rows.byKey[k]
                    onFreshChanged: if (fresh !== undefined) modelData = fresh
                    Component.onCompleted: if (fresh !== undefined) modelData = fresh
                    width: list.width
                    spacing: Theme.gap
                    // Groups stand a pad apart, a group's cards a gap.
                    topPadding: modelData.first && index > 0 ? Theme.pad - Theme.gap : 0
                    Text {
                        visible: row.modelData.first
                        renderType: Theme.pixelType ? Text.NativeRendering : Text.QtRendering
                        antialiasing: !Theme.pixelType
                        font.hintingPreference: Theme.pixelType ? Font.PreferFullHinting : Font.PreferDefaultHinting
                        color: Theme.dim
                        font.pixelSize: Theme.fs - 2
                        font.family: Theme.fam(text, Theme.families)
                        text: row.modelData.app
                    }
                    NotificationCard {
                        item: row.modelData.item
                        width: row.width - 2
                        // Concentric with the centre's card across its padding (I269).
                        radius: Theme.nested(card.radius, Theme.pad + 1)
                        swipeable: false
                        onDismissed: Store.act("notify.dismiss", { id: item.id })
                        onInvoked: key => Store.act("notify.invoke", { id: item.id, key: key })
                    }
                }
            }
        }
    }
}
