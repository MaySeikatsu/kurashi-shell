import QtQuick
import "../core"
import "../components"
import "groups.js" as Groups
import "rowlayout.js" as Columns

// One schema row (DESIGN-SYSTEM §7; UX brief, settings "Design"; docs/ux/settings-rework.md §7). The label and its help
// sit on the left, and under them one quiet line: where the value comes from, "per output", "needs restart", and "More"
// when the help is longer than three lines. The control sits on the right with Reset beside it once the user set it (or,
// while a preview is open, Keep and Put back under it). Then the reasons the row is inert, each with a link to the setting
// that controls it, and any refusal. Generated from one schema row: nothing here knows a particular setting (rule 3),
// except the preview policy in Changes.
Item {
    id: r
    // The key of the schema row this one shows. The row itself is read live from the schema (Store.rowOf), so a value
    // change the daemon publishes updates the row in place, without a rebuild that would lose the focus (SettingsPages).
    property string rowKey: ""
    readonly property var row: { Store.schema; var h = Store.rowOf(r.rowKey); return h ? h.row : r.noRow }
    // Before the schema is here (the app starting on a page with a row of its own: the motion preview's speed).
    readonly property var noRow: ({ key: "", label: "", help: "", control: "", choices: [], couplings: [] })
    // The selected output (per_output rows); "" = all outputs.
    property string output: ""
    // A link to the setting that controls this row (a reason's "open").
    signal openKey(string key)
    // The hairline under the row; a section card leaves it off its last row.
    property bool divider: true
    // The page's column is given to the control, under the label (a gallery: the motion profiles).
    property bool full: false
    // A reason the card says once for all its rows (SettingsPages, `note`): the row leaves it out. "" = none.
    property string saidAbove: ""
    // What the card folds away until this row's value calls for it (SettingsPages, `fold`): the lines naming it.
    property var unfolds: []
    // The help's whole text is shown (it is cut after three lines, its first sentence saying what the setting does).
    property bool helpOpen: false

    // The offers of a choice control, replaced only when their content changes: the daemon re-publishes the schema after
    // a change, and an open dropdown must keep its highlight when the offers it shows are the same.
    readonly property var liveOffers: r.autoOffers(r.row.choices ?? [])
    property var offers: []
    property string offersSig: ""
    function refreshOffers(): void {
        const sig = JSON.stringify(r.liveOffers)
        if (sig !== r.offersSig) {
            r.offersSig = sig
            r.offers = r.liveOffers
        }
    }
    // The `auto` offer says what it resolved to (runtime.layout, Store.autoLabel): "Automatic (dynamic)". A row the layout
    // does not resolve keeps its offers as the schema gives them.
    function autoOffers(list: var): var {
        const word = Store.autoLabel(r.row.key, r.out)
        if (word === "") return list
        return list.map(function (c) { return c.value === "auto" ? Object.assign({}, c, { label: word }) : c })
    }
    onLiveOffersChanged: refreshOffers()
    Component.onCompleted: {
        refreshOffers()
        if (r.wantsPreviews) Store.watch("theme.previews")
        if (Store.readsLayout(r.rowKey)) Store.watch("runtime.layout")
        if (r.userSet && r.layersBelow === undefined) Store.explain(r.row.key, r.out)
    }
    // The block layout of the Appearance page (W29): the row's name is the card's title, so the left column gives way to
    // one line saying what the setting is (its kind's `settings.appearance.<source>.what`), and the control takes the
    // whole width under it.
    property bool stacked: false
    // W77 (a sidebar's dock, a narrow window): too narrow for the label column beside the control — the label and help
    // stay, the control goes under them across the whole width.
    readonly property bool below: stacked || full || (width > 0 && width < Columns.NARROW)
    // A picker of the row's own (material cards, ink or light swatches; the page's `pickers`) takes the place of the generic
    // control: the provenance line, Reset and the reasons stay under it, and a jump's keyboard focus lands in it. It reads
    // and sets the value itself (it knows its key).
    property Component picker: null

    readonly property string out: row.per_output ? output : ""
    readonly property var prov: Store.prov(row.key, out)
    readonly property bool previewing: Changes.activeFor(row.key, out)
    readonly property bool previewable: Changes.previewable(row.key)
    // What the control shows: the value a preview moved to while one is open, else the daemon's.
    readonly property var value: previewing ? Changes.session.shown : (prov === undefined ? row.default : prov.value)
    readonly property var ownReasons: { Store.config; Store.docs; return Store.inertReasons(row, out) }
    // The reasons of the setting this one hangs on, when that one has no effect itself (SettingsPages, `carried`): a night
    // light's hours do nothing while the night light is off, though the daemon only names the schedule.
    property var carried: []
    readonly property var reasons: ownReasons.length > 0 ? ownReasons : carried
    // A pending restart, an offer that is gone (I9) and a mod that is off (K22) are not inertness: the value can still be
    // changed, and reset, meanwhile.
    readonly property bool inert: reasons.some(function (x) {
        return x.kind !== "pending" && x.kind !== "unavailable" && x.kind !== "mod_off"
    })
    readonly property bool editable: !inert && Store.live
    // A select with offers from the daemon (or more than four fixed ones) is a dropdown; two fixed ones are a switch;
    // three to four stay pills (BACKLOG I9, UX brief "Controls").
    // A row whose offers are appearance packs (K53: offers from `styles`, `looks` or `palettes`, the keys of
    // `theme.previews`). The previews are watched only while a row that shows them exists (Ma).
    readonly property bool wantsPreviews: Store.isPackRow(row)
    // Picking a style or a look is its action (it resets that kind's settings), not a value: no preview on arrows.
    readonly property bool packAction: Store.packActions[row.choices_from] !== undefined
    Component.onDestruction: {
        if (r.wantsPreviews) Store.unwatch("theme.previews")
        if (Store.readsLayout(r.rowKey)) Store.unwatch("runtime.layout")
    }
    // Offers with a look of their own (K45, I104, K53) are preview cards: name -> {tokens, frame?}, from `theme.previews`.
    readonly property var looks: {
        var pv = Store.docs["theme.previews"]
        var m = {}, list = (pv && r.wantsPreviews && pv[row.choices_from]) || []
        for (var i = 0; i < list.length; i++) m[list[i].name] = list[i]
        return m
    }
    readonly property bool cards: row.control === "select" && (row.choices ?? []).filter(function (c) {
        return r.looks[c.value] !== undefined
    }).length >= 2
    readonly property bool dropdown: !cards && row.control === "select"
        && !!(row.choices_from || (row.choices ?? []).length > 4 || (row.choices ?? []).length >= 2 && !pillsFit)
    // (its two halves are as wide as the longer name; names too long for the column make it a dropdown too)
    readonly property bool switchChoice: row.control === "select" && !dropdown && (row.choices ?? []).length === 2
    // Pills stand in one line or not at all: names too long for it make the row a dropdown (W117).
    readonly property bool pillsFit: !(slot.width > 0) || pillsW <= slot.width
    readonly property real pillsW: {
        if (row.control !== "select" || row.choices_from) return 0
        const list = r.offers
        let w = 0, most = 0
        for (let i = 0; i < list.length; i++) {
            const name = I18n.tr(list[i].label)
            const one = (Theme.fam(name, Theme.families) === latin.font.family ? latin : kana).advanceWidth(name) + 2 * Theme.pad
            w += one
            most = Math.max(most, one)
        }
        return Math.ceil(list.length === 2 ? 2 * most + 4 : w + (list.length - 1) * Theme.gap / 2 + 2)
    }
    FontMetrics { id: latin; font.family: Theme.fam("a", Theme.families); font.pixelSize: Theme.fs; font.weight: Theme.wBold }
    FontMetrics { id: kana; font.family: Theme.fam("あ", Theme.families); font.pixelSize: Theme.fs; font.weight: Theme.wBold }
    readonly property string error: Store.rowErrors[row.key] || ""
    // I351: a value the user set can be reset while its row is inert too (reduce motion makes every motion row inert;
    // the override is the user's whether it is in effect or not). A forced row's source is not the user's: no Reset there.
    readonly property bool userSet: prov !== undefined && prov.source && prov.source.kind === "user"
    // I505 (session 30, the user: no Reset where the option already is what it would reset to). What a reset gives is
    // the layer under the user's (profile, style or default: cfg.why's layers, lowest first), not the schema's default.
    // Asked only for rows the user set (the cache is cleared on every config change); until the answer is there, Reset
    // shows as before. The provenance chip still names the user's layer: the override stays until it is reset.
    readonly property var layersBelow: userSet ? Store.explained[row.key + "|" + out] : undefined
    onLayersBelowChanged: if (userSet && layersBelow === undefined) Store.explain(row.key, out)
    onUserSetChanged: if (userSet && layersBelow === undefined) Store.explain(row.key, out)
    readonly property bool resetChangesNothing: {
        var ls = layersBelow
        if (!Array.isArray(ls) || prov === undefined) return false
        var below = null
        for (var i = 0; i < ls.length; i++) {
            if (ls[i].source && ls[i].source.kind === "user") break
            below = ls[i]
        }
        return below !== null && JSON.stringify(below.value) === JSON.stringify(prov.value)
    }
    readonly property bool canReset: userSet && !resetChangesNothing
    readonly property real labelW: Columns.labelW(width)
    readonly property bool wide: row.control === "slider" || row.control === "pick_list" || row.control === "list"
        || row.control === "font" || row.control === "action_binding" || row.control === "text" || row.control === "number"
        || row.control === "color" || dropdown || row.control === "records"
    // Every pill in one line: the control takes what the column has.
    readonly property bool pills: row.control === "select" && !cards && !dropdown && !switchChoice
    // A records row (K38) shows a refusal of one of its fields at that field; the row's own line keeps the rest.
    readonly property bool fieldRefusal: row.control === "records" && Store.fieldErrors[row.key] !== undefined

    implicitHeight: body.implicitHeight + Theme.gap * 2
    implicitWidth: 600

    // A value the control picked (Enter, a click, Keep): the open preview is kept, or the value is one change.
    function setValue(v) {
        if (packAction) { if (JSON.stringify(v) !== JSON.stringify(value) || r.overridden) Store.pickPack(row, v); return }
        if (previewing) {
            if (JSON.stringify(v) !== JSON.stringify(value)) Changes.show(row.key, out, v, prov)
            Changes.keep()
            return
        }
        if (JSON.stringify(v) === JSON.stringify(value)) return
        if (previewable) { Changes.show(row.key, out, v, prov); Changes.keep(); return }
        Store.setValue(row.key, v, out)
    }
    // A move by key (arrows, type-ahead): a previewable row shows it; any other row takes it as a change, as radio
    // groups do.
    function moveTo(v) {
        if (JSON.stringify(v) === JSON.stringify(value)) return
        if (previewable) Changes.show(row.key, out, v, prov)
        else Store.setValue(row.key, v, out)
    }
    // A pack picked again while settings differ from it applies it again (the reset to the style; W29).
    readonly property bool overridden: { Store.theme; return r.row.choices_from === "styles"
        && !!Store.theme.appearance && (Store.theme.appearance.overrides || []).length > 0 }
    // Escape: the preview goes back to the value it started from.
    function cancel() { if (previewing) Changes.putBack() }
    // Opens the row's dropdown (a select) without a pointer: the settings test hook uses it, as Enter does.
    function openControl(): void { if (ctl.item && ctl.item.open) ctl.item.open() }
    // Search jump target: one short glow, then nothing runs. Only a jump calls this, and a hidden row
    // skips it (Ma: no timer, no animation while the row is not on screen).
    function flash() { if (r.visible) flashAnim.restart() }
    // The keyboard focus goes to the row's control: a search hit or a breadcrumb reached by the keyboard lands on the setting.
    function focusControl(): void {
        // A control may name where a jump lands (PackCards: its cards, past the category tabs in front of them).
        const first = ctl.item && ctl.item.focusTarget ? ctl.item.focusTarget : r.firstTabStop(ctl.item ? ctl.item : slot)
        if (first) first.forceActiveFocus()
    }
    function firstTabStop(item) {
        if (!item) return null
        if (item.activeFocusOnTab && item.visible && item.enabled !== false) return item
        const kids = item.children || []
        for (var i = 0; i < kids.length; i++) {
            const f = r.firstTabStop(kids[i])
            if (f) return f
        }
        return null
    }

    Item {
        id: body
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        readonly property real textH: labels.implicitHeight + (meta.implicitHeight > 0 ? meta.implicitHeight + 3 : 0)
        implicitHeight: r.below ? textH + Theme.gap + ctlCol.implicitHeight : Math.max(textH, ctlCol.implicitHeight)

        // --- label and help ----------------------------------------------------------------------
        Column {
            id: labels
            width: r.below ? body.width : r.labelW
            spacing: 2
            Label {
                visible: r.stacked
                width: parent.width
                dim: true
                wrapMode: Text.WordWrap
                text: I18n.tr("settings.appearance." + (r.row.choices_from || "") + ".what")
            }
            Label {
                id: title
                visible: !r.stacked
                width: parent.width - (from.beside ? from.width + Theme.gap : 0)
                color: r.inert ? Theme.dim : Theme.fg
                wrapMode: Text.WordWrap
                text: I18n.tr(r.row.label)
            }
            Label {
                id: helpText
                visible: text !== "" && !r.stacked
                width: parent.width
                dim: true
                wrapMode: Text.WordWrap
                maximumLineCount: r.helpOpen ? 99 : 3
                elide: Text.ElideRight
                font.pixelSize: Theme.fs - 2
                text: r.row.help ? I18n.tr(r.row.help) : ""
            }
            // What this row's value brings with it: "When on: Gradient colours, Pattern, Angle".
            Repeater {
                model: r.unfolds
                delegate: Label {
                    required property string modelData
                    objectName: "unfolds:" + r.row.key
                    width: labels.width
                    topPadding: 2
                    wrapMode: Text.WordWrap
                    maximumLineCount: 2
                    elide: Text.ElideRight
                    font.pixelSize: Theme.fs - 2
                    text: "+ " + modelData
                }
            }
        }

        // --- control, then its provenance line and the reasons ------------------------------------
        Column {
            id: ctlCol
            x: r.below ? 0 : r.labelW + Theme.pad
            y: r.below ? body.textH + Theme.gap : 0
            width: body.width - x
            spacing: Theme.gap / 2

            Item {
                id: slot
                width: parent.width
                readonly property real ctlH: Math.max(ctl.item ? ctl.item.implicitHeight : 0, Theme.controlH)
                // Reset stands beside its control while there is room for it, so a changed value moves nothing under it;
                // its plan (the diff and the two keys) always opens under the control.
                readonly property bool resetBeside: reset.phase === "idle" && ctl.width + Theme.gap + reset.buttonWidth <= slot.width
                height: slot.ctlH + (reset.visible && !slot.resetBeside ? Theme.gap / 2 + reset.height : 0)
                Loader {
                    id: ctl
                    y: (slot.ctlH - (item ? item.implicitHeight : 0)) / 2
                    // A picker of its own dims itself while inert.
                    opacity: r.inert && r.picker === null ? 0.5 : 1
                    width: r.row.control === "toggle" ? 40
                        : (r.cards || r.picker !== null ? slot.width : r.pills ? Math.min(slot.width, r.pillsW)
                            : (r.wide ? Math.min(slot.width, 360) : ctl.implicitWidth))
                    // A picker shared by many rows (the shortcut recorder, K64) learns its row's key, and its links open
                    // rows as the reasons' do.
                    onLoaded: {
                        if (r.picker === null || !item) return
                        if (item.rowKey !== undefined) item.rowKey = Qt.binding(function () { return r.rowKey })
                        if (item.openKey !== undefined) item.openKey.connect(r.openKey)
                    }
                    sourceComponent: {
                        if (r.picker !== null) return r.picker
                        switch (r.row.control) {
                        case "toggle": return cToggle
                        case "slider": return cSlider
                        case "select": return r.cards ? cCards : (r.dropdown ? cDropdown : (r.switchChoice ? cSwitch : cSegmented))
                        case "pick_list": return cPickList
                        case "records": return cRecords
                        case "list": return cFreeList
                        case "font": return cList
                        default: return cText   // number, text, color, action_binding
                        }
                    }
                }
                ResetFlow {
                    id: reset
                    x: slot.resetBeside ? ctl.width + Theme.gap : 0
                    y: slot.resetBeside ? 0 : slot.ctlH + Theme.gap / 2
                    visible: r.canReset && !r.previewing
                    enabled: Store.live
                    ops: [Store.resetOp(r.row.key, r.out)]
                    tag: r.row.key + (r.out !== "" ? "@" + r.out : "")
                    width: slot.resetBeside ? buttonWidth : Math.min(slot.width, 420)
                }
            }

            Flow {
                visible: r.previewing
                width: parent.width
                spacing: Theme.gap
                Label {
                    height: Theme.controlH
                    verticalAlignment: Text.AlignVCenter
                    dim: true
                    font.pixelSize: Theme.fs - 2
                    text: I18n.tr("settings.preview.hint")
                }
                Button {
                    primary: true
                    label: I18n.tr("settings.preview.keep")
                    onClicked: Changes.keep()
                }
                Button {
                    label: I18n.tr("settings.preview.put_back")
                    onClicked: Changes.putBack()
                }
            }

            // Why the control is inert, or its value is not in effect yet: one line each, with the link to the setting
            // that controls it (UX brief: "Controlled by High contrast → open").
            Repeater {
                model: r.reasons
                delegate: ReasonLine {
                    required property var modelData
                    // The settings test reads which reasons a row shows (W59.6).
                    objectName: "reason:" + r.row.key + ":" + modelData.kind
                    visible: r.saidAbove === "" || modelData.text !== r.saidAbove
                    reason: modelData
                    maxWidth: ctlCol.width
                    onOpenKey: key => r.openKey(key)
                }
            }
            Label {
                visible: r.error !== "" && !r.fieldRefusal
                width: ctlCol.width
                wrapMode: Text.WordWrap
                color: Theme.error
                font.pixelSize: Theme.fs - 2
                text: "✕ " + I18n.tr("settings.ui.rejected") + ": " + r.error
            }
        }

        // --- where the value comes from; after the control, so Tab comes to the control first. A value nobody touched says so
        // at the end of the row's name, beside the control; any other source has the line under the text (its room is kept there).
        ProvenanceChip {
            id: from
            readonly property bool beside: !r.stacked && visible && !forced && kind === "default"
            visible: !r.previewing
            x: !beside ? 0 : r.below ? title.contentWidth + Theme.gap : labels.width - width
            y: beside ? (title.height / Math.max(1, title.lineCount) - height) / 2 : meta.y
            prov: r.prov ?? ({})
            key: r.row.key
            output: r.out
        }
        // --- what the row is, in one quiet line under its text -------------------------------------------------------
        Flow {
            id: meta
            // (a link's words start 2 px in, for its focus ring: alone on the line it lines up with the help)
            x: from.beside ? -2 : 0
            y: labels.implicitHeight + 3
            width: labels.width
            spacing: Theme.gap
            Item { visible: from.visible && !from.beside; width: from.width; height: from.height }
            // (with one monitor there is nothing to tell apart)
            Chip { visible: r.row.per_output === true && (r.output !== "" || Store.outputNames().length > 1); plain: true; text: I18n.tr("settings.ui.per_output") }
            Chip { visible: r.row.restart === true; plain: true; fg: Theme.fg; text: "↻ " + I18n.tr("settings.ui.restart") }
            LinkText {
                objectName: "help:" + r.row.key
                visible: !r.stacked && (helpText.truncated || r.helpOpen)
                implicitHeight: from.implicitHeight
                text: I18n.tr(r.helpOpen ? "settings.ui.help_less" : "settings.ui.help_more")
                Accessible.role: Accessible.Button
                Accessible.name: text + " — " + I18n.tr(r.row.label)
                Accessible.description: helpText.text
                onActivated: r.helpOpen = !r.helpOpen
            }
        }
    }

    Rectangle {
        id: glow
        anchors.fill: parent
        anchors.margins: -Theme.gap / 2
        radius: Theme.rSm
        color: Theme.accent
        opacity: 0
        z: -1
    }
    NumberAnimation {
        id: flashAnim
        target: glow
        property: "opacity"
        from: 0.35
        to: 0
        duration: 900
    }

    Rectangle {
        visible: r.divider
        anchors.bottom: parent.bottom
        width: parent.width
        height: 1
        color: Theme.containerHigh
    }

    Component {
        id: cToggle
        Toggle {
            objectName: "toggle:" + r.row.key
            label: I18n.tr(r.row.label)
            checked: r.value === true
            enabled: r.editable
            onToggled: v => r.setValue(v)
        }
    }
    Component {
        id: cSlider
        Slider {
            objectName: "slider:" + r.row.key
            label: I18n.tr(r.row.label)
            value: Number(r.value)
            from: r.row.min ?? 0
            to: r.row.max ?? 1
            step: r.row.step ?? 0
            integer: r.row.type === "int"
            unit: r.row.unit ?? ""
            restWord: (r.row.min ?? 0) === -1 ? I18n.tr("settings.slider.auto") : ""
            enabled: r.editable
            onCommitted: v => r.setValue(v)
            onPreviewed: v => r.moveTo(v)
            cancellable: r.previewing
            onCancelled: r.cancel()
        }
    }
    // Three or four fixed options: one pill each.
    Component {
        id: cSegmented
        Segmented {
            objectName: "segment:" + r.row.key
            choices: r.offers
            current: r.value
            enabled: r.editable
            onPicked: v => r.setValue(v)
            onPreviewed: v => r.moveTo(v)
            cancellable: r.previewing
            onCancelled: r.cancel()
        }
    }
    // Offers with looks of their own: preview cards (K45, I104), by category where the offers have one (W29).
    Component {
        id: cCards
        PackCards {
            objectName: "cards:" + r.row.key
            choices: r.offers
            looks: r.looks
            current: r.value
            enabled: r.editable
            previewOnMove: !r.packAction
            onPicked: v => r.setValue(v)
            onPreviewed: v => r.moveTo(v)
            cancellable: r.previewing
            onCancelled: r.cancel()
            // I453: the user's own palettes, with their editor (docs/ux/palettes.md "Custom palettes").
            ownCategory: r.row.choices_from === "palettes" ? "custom" : ""
            ownView: r.row.choices_from === "palettes" ? cCustomPalettes : null
        }
    }
    Component {
        id: cCustomPalettes
        CustomPalettes {
            choices: r.offers.filter(function (c) { return c.group === "custom" })
            looks: r.looks
            current: r.value
            enabled: Store.live
            onPicked: v => r.setValue(v)
        }
    }
    // Two fixed options: a switch with both names visible.
    Component {
        id: cSwitch
        ChoiceSwitch {
            objectName: "switch:" + r.row.key
            label: I18n.tr(r.row.label)
            choices: r.offers
            current: r.value
            enabled: r.editable
            onPicked: v => r.setValue(v)
            onPreviewed: v => r.moveTo(v)
            cancellable: r.previewing
            onCancelled: r.cancel()
        }
    }
    // Offers from the daemon (or more than four): a dropdown. Moving the highlight in it changes nothing, unless the row
    // previews (then the value is shown); a pick is the change.
    Component {
        id: cDropdown
        Select {
            objectName: "select:" + r.row.key
            label: I18n.tr(r.row.label)
            choices: r.offers
            current: r.value
            enabled: r.editable
            onPicked: v => r.setValue(v)
            onPreviewed: v => { if (r.previewable) r.moveTo(v) }
            cancellable: r.previewing
            onCancelled: r.cancel()
        }
    }
    // K68: at the default, the island's faces list shows every face the island has (no list of its own is in effect, and
    // the island offers each registered face), so the rows show the offers, not the stored default (Shōjiki). A list the
    // user chose restricts the island, and its rows show that list.
    readonly property bool everyFace: r.row.key === "island.main.faces" && r.prov !== undefined && !!r.prov.source
        && r.prov.source.kind === "default"
    // An ordered subset of the offers (a string list with choices_from): one row per item, in order.
    Component {
        id: cPickList
        PickList {
            objectName: "pick:" + r.row.key
            label: I18n.tr(r.row.label)
            choices: r.offers
            items: r.everyFace ? r.offers.map(function (o) { return o.value }) : (Array.isArray(r.value) ? r.value : [])
            // The entries runtime.layout cannot draw (K72), each with its reason (a zone's `problems`).
            reasons: { Store.docs; return Store.problemReasons(r.row.key, r.out) }
            enabled: r.editable
            refused: r.error !== ""
            onEdited: v => Store.setValue(r.row.key, v, r.out)
            // A bar zone's or a sidebar's list holds the named groups (I502, W80): drag, Ctrl+arrows and the group rows
            // edit `layout.groups` and this list in one apply. Other lists of modules (the hover lists, "open the other
            // way") take no groups, so the zones are told by their key until the schema marks them (CONTRACT-CHANGE 765).
            groupable: r.row.choices_from === "modules" && /^edges\.[a-z]+\.(start|center|end)$/.test(r.row.key)
                || ["sidebar.sections", "sidebar.tabs"].indexOf(r.row.choices_from) >= 0
            groups: { var g = groupable ? Store.valueOf("layout.groups") : null; return Array.isArray(g) ? g : [] }
            onRegrouped: res => Store.apply(Groups.ops(res, r.row.key, r.out))
        }
    }
    // A list of records (K38): rows named by their item_label, a form with one control per declared field. Its changes are
    // one value each, like a pick list's; a refused field shows at the field (fieldRefusal).
    Component {
        id: cRecords
        RecordsEdit {
            objectName: "records:" + r.row.key
            label: I18n.tr(r.row.label)
            spec: r.row.record ?? ({})
            items: Array.isArray(r.value) ? r.value : []
            enabled: r.editable
            refusal: Store.fieldErrors[r.row.key] ?? null
            onEdited: v => Store.setValue(r.row.key, v, r.out)
            onCancelled: Store.clearRefusal(r.row.key)
        }
    }
    // A free string list (I54: a mod's `list` without choices, the launcher's command, the dock's pins): the pick list's
    // ordered rows with a text field to add; a path list (`unit = "path"`) hints at the form, the daemon refuses non-paths.
    Component {
        id: cFreeList
        PickList {
            objectName: "freelist:" + r.row.key
            free: true
            paths: r.row.unit === "path"
            label: I18n.tr(r.row.label)
            items: Array.isArray(r.value) ? r.value : []
            enabled: r.editable
            refused: r.error !== ""
            onEdited: v => Store.setValue(r.row.key, v, r.out)
        }
    }
    // The font chain as chips (a list too; its edits are previews, UX brief settings 3).
    Component {
        id: cList
        ListEdit {
            objectName: "list:" + r.row.key
            label: I18n.tr(r.row.label)
            items: Array.isArray(r.value) ? r.value : []
            enabled: r.editable
            onEdited: v => { if (r.previewable) Changes.show(r.row.key, r.out, v, r.prov); else Store.setValue(r.row.key, v, r.out) }
            onKeepRequested: Changes.keep()
            cancellable: r.previewing
            onCancelled: r.cancel()
        }
    }
    Component {
        id: cText
        TextField {
            objectName: "text:" + r.row.key
            readonly property bool numeric: r.row.type === "int" || r.row.type === "float"
            readonly property bool isColor: r.row.control === "color"
            label: I18n.tr(r.row.label)
            width: Math.min(slot.width, 360)
            value: r.value === undefined ? "" : String(r.value)
            enabled: r.editable
            invalid: r.error !== ""
            mono: isColor || r.row.control === "action_binding"
            showSwatch: isColor
            swatch: isColor ? Qt.color(value) : "transparent"
            onAccepted: t => {
                var n = Number(t)
                r.setValue(numeric && t.trim() !== "" && !isNaN(n) ? n : t)
            }
        }
    }
}
