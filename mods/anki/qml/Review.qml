import QtQuick
import qs.core
import qs.kit
import "Anki.js" as A

// The reviewer (W101, docs/ux/anki.md "Review tab" — the heart of the mod): the panel's Review tab and the Island's
// expanded card. It draws `mod.anki.review` and sends intents; the queue, the intervals and the answers are Anki's,
// through the daemon. Keys, as Anki's: Space or Enter shows the answer, then is Good; 1–4 grade (Again, Hard, Good,
// Easy); U or Ctrl+Z undo; R replay the sound; E edit the note in place (Return saves, Esc goes back); @ suspend (twice);
// Esc ends the session. Before a session: the due counts and the deck to review, Space starts. Every state is drawn:
// Anki closed, starting, not installed, the key, too old, loading, nothing due, done, an error with its words.
FocusScope {
    id: rv
    property real base: Theme.fs + 8
    property bool compact: false
    // The panel hands the room it has; the card scrolls in the host when taller.
    implicitHeight: body.implicitHeight
    width: parent ? parent.width : 480

    Watch { doc: "mod.anki"; active: rv.visible }
    Watch { doc: "mod.anki.review"; active: rv.visible }
    readonly property var d: Store.docs["mod.anki"] || ({})
    readonly property var r: Store.docs["mod.anki.review"] || ({})
    readonly property var anki: d.anki || ({})
    readonly property bool ready: anki.state === "ready"
    readonly property string st: r.state || "idle"
    readonly property var card: r.card || null
    readonly property bool asking: st === "question"
    readonly property bool shown: st === "answer"
    property bool editing: false
    property bool suspendArmed: false
    property string errorKey: ""
    property real now: Date.now()
    Timer { interval: 30000; repeat: true; running: rv.visible && rv.st === "done" && !!rv.r.next_learn_ms; onTriggered: rv.now = Date.now() }

    function tr(k) { return I18n.tr(k) }
    function act(name, args) {
        Store.act(name, args || {}, function (ok, err) { rv.errorKey = err ? (err.msg || "mod-anki.error.anki") : "" })
    }
    function start() { act("anki.review", { open: false }) }
    function reveal() { act("anki.reveal", typeIn.visible ? { typed: typeIn.text } : {}); rv.forceActiveFocus() }
    function grade(e) { suspendArmed = false; act("anki.answer", { ease: e }) }
    function end() { act("anki.end"); editing = false }
    // Every key of the reviewer; a field that has the keys keeps its own (typing a 1 into the type-in box is a 1).
    Keys.onPressed: event => {
        if (rv.editing) {
            if (event.key === Qt.Key_Escape) { rv.editing = false; rv.forceActiveFocus(); event.accepted = true }
            return
        }
        var k = event.key, ctrl = event.modifiers & Qt.ControlModifier
        if (k === Qt.Key_Escape) {
            if (rv.st !== "idle") rv.end()
            Store.act("ui.close", {}, function () {})
            event.accepted = true
            return
        }
        if (rv.st === "idle" || rv.st === "done" || rv.st === "error") {
            if (k === Qt.Key_Space || k === Qt.Key_Return || k === Qt.Key_Enter) { rv.start(); event.accepted = true }
            else if ((k === Qt.Key_U || (ctrl && k === Qt.Key_Z)) && rv.r.undo) { rv.act("anki.undo"); event.accepted = true }
            return
        }
        if (k === Qt.Key_U || (ctrl && k === Qt.Key_Z)) { if (rv.r.undo) rv.act("anki.undo"); event.accepted = true; return }
        if (k === Qt.Key_R) { rv.act("anki.replay"); event.accepted = true; return }
        if (k === Qt.Key_E && rv.card) { rv.editing = true; event.accepted = true; return }
        if (event.text === "@" && rv.card) {
            if (rv.suspendArmed) { rv.suspendArmed = false; rv.act("anki.suspend") } else rv.suspendArmed = true
            event.accepted = true
            return
        }
        if (rv.asking && (k === Qt.Key_Space || k === Qt.Key_Return || k === Qt.Key_Enter)) { rv.reveal(); event.accepted = true; return }
        if (rv.shown) {
            if (k === Qt.Key_Space || k === Qt.Key_Return || k === Qt.Key_Enter) { rv.grade(3); event.accepted = true; return }
            if (k >= Qt.Key_1 && k <= Qt.Key_4) { rv.grade(k - Qt.Key_0); event.accepted = true; return }
        }
    }
    onCardChanged: { editing = false; suspendArmed = false; typeIn.text = ""; if (card && card.typein && asking) typeIn.input.forceActiveFocus() }

    Column {
        id: body
        width: rv.width
        spacing: Theme.pad

        // ---- What stands before a review: Anki's state, the counts, the deck.
        Column {
            visible: rv.st === "idle" || rv.st === "error"
            width: parent.width
            spacing: Theme.gap + 2
            AnkiState { width: parent.width; doc: rv.d; review: rv.r; visible: !rv.ready || rv.st === "error" }
            Row {
                visible: rv.ready && rv.st === "idle"
                spacing: Theme.pad
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: (rv.d.due || {}).total > 0 ? A.fill(rv.tr("mod-anki.ui.due"), { n: rv.d.due.total })
                        : rv.tr("mod-anki.ui.nothing_due")
                    color: Theme.fg
                    font.pixelSize: Theme.fsTitle
                    font.weight: Theme.wMedium
                    font.family: Theme.fam(text, Theme.families)
                }
                Counts { anchors.verticalCenter: parent.verticalCenter; counts: rv.d.due || ({}); visible: (rv.d.due || {}).total > 0 }
            }
            Flow {
                visible: rv.ready && rv.st === "idle" && !rv.compact
                width: parent.width
                spacing: Theme.xs + 2
                Pill {
                    text: rv.tr("mod-anki.deck.all")
                    on: (rv.d.deck || "") === ""
                    onPicked: rv.act("anki.deck", { deck: "" })
                }
                Repeater {
                    model: (rv.d.decks || []).filter(function (x) { return x.depth === 0 || x.new + x.learn + x.review > 0 }).slice(0, 8)
                    Pill {
                        required property var modelData
                        text: modelData.depth > 0 ? "› " + modelData.short : modelData.name
                        count: modelData.new + modelData.learn + modelData.review
                        on: rv.d.deck === modelData.name
                        onPicked: rv.act("anki.deck", { deck: modelData.name })
                    }
                }
            }
            Row {
                visible: rv.ready && rv.st === "idle"
                spacing: Theme.gap
                Button {
                    primary: true
                    icon: "play_arrow"
                    label: rv.tr("mod-anki.ui.start")
                    enabled: (rv.d.due || {}).total > 0
                    onClicked: rv.start()
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    text: rv.tr("mod-anki.ui.key.start")
                    color: Theme.dim
                    font.pixelSize: Theme.fsCaption
                }
            }
            Streak { visible: rv.ready && rv.st === "idle"; doc: rv.d; width: parent.width }
        }

        LoadingText {
            visible: rv.st === "loading"
            loading: visible
            words: rv.anki.state === "starting" ? rv.tr("mod-anki.state.starting") : rv.tr("mod-anki.ui.loading")
        }

        // ---- Under review.
        Item {
            visible: rv.card !== null && (rv.asking || rv.shown)
            width: parent.width
            height: head.implicitHeight
            Row {
                id: head
                spacing: Theme.pad
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: rv.card ? rv.card.deck.split("::").pop() : ""
                    color: Theme.dim
                    font.pixelSize: Theme.fsCaption
                    font.family: Theme.fam(text, Theme.families)
                }
                Counts { anchors.verticalCenter: parent.verticalCenter; counts: rv.r.left || ({}); current: rv.card ? rv.card.kind : ""; size: Theme.fsLabel }
            }
            Row {
                anchors.right: parent.right
                anchors.verticalCenter: head.verticalCenter
                spacing: Theme.xs
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    text: A.fill(rv.tr("mod-anki.ui.done_n"), { n: rv.r.done || 0 })
                    color: Theme.dim
                    font.pixelSize: Theme.fsCaption
                }
                IconButton { icon: "undo"; glyph: "↶"; enabled: rv.r.undo === true; a11y: rv.tr("mod-anki.action.undo"); onClicked: rv.act("anki.undo") }
                IconButton { icon: "edit"; glyph: "✎"; a11y: rv.tr("mod-anki.ui.edit"); lit: rv.editing; onClicked: rv.editing = !rv.editing }
                IconButton { icon: "close"; glyph: "×"; a11y: rv.tr("mod-anki.action.end"); onClicked: rv.end() }
            }
        }

        // The card: the question, or the answer (Anki's answer side carries the question above its rule).
        Item {
            id: cardArea
            visible: rv.card !== null && !rv.editing && (rv.asking || rv.shown)
            width: parent.width
            height: side.implicitHeight + Theme.pad * 2
            Rectangle {
                anchors.fill: parent
                radius: Theme.rSm
                color: Qt.alpha(Theme.fg, 0.03)
                border.width: 1
                border.color: Qt.alpha(Theme.outline, 0.5)
            }
            CardView {
                id: side
                x: Theme.pad
                y: Theme.pad
                width: parent.width - 2 * Theme.pad
                base: rv.base
                blocks: rv.card ? (rv.shown ? rv.card.a : rv.card.q) : []
                typein: rv.card ? (rv.card.typein || null) : null
                answerSide: rv.shown
                onPlay: n => rv.act("anki.replay", { n: n })
            }
        }
        Input {
            id: typeIn
            visible: rv.asking && rv.card !== null && !!rv.card.typein && !rv.editing
            width: Math.min(parent.width, 420)
            anchors.horizontalCenter: parent.horizontalCenter
            placeholder: rv.tr("mod-anki.ui.type.field")
            onAccepted: rv.reveal()
        }
        Edit {
            visible: rv.editing && rv.card !== null
            width: parent.width
            note: rv.card ? rv.card.note : 0
            fields: rv.card ? rv.card.fields : []
            onDone: { rv.editing = false; rv.forceActiveFocus() }
        }

        // The buttons: Show answer, or the four grades with Anki's intervals.
        Item {
            visible: rv.asking && !rv.editing
            width: parent.width
            height: showBtn.implicitHeight
            Button {
                id: showBtn
                anchors.horizontalCenter: parent.horizontalCenter
                primary: true
                label: rv.tr("mod-anki.ui.show_answer")
                onClicked: rv.reveal()
            }
        }
        Row {
            id: grades
            visible: rv.shown && !rv.editing
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: Theme.gap
            readonly property var iv: rv.card ? (rv.card.intervals || []) : []
            readonly property real each: Math.floor((body.width - 3 * Theme.gap) / 4)
            Grade { width: Math.min(140, grades.each); label: rv.tr("mod-anki.grade.again"); interval: grades.iv[0] || ""; key: 1; hue: 4; onPressed: rv.grade(1) }
            Grade { width: Math.min(140, grades.each); label: rv.tr("mod-anki.grade.hard"); interval: grades.iv[1] || ""; key: 2; onPressed: rv.grade(2) }
            Grade { width: Math.min(140, grades.each); label: rv.tr("mod-anki.grade.good"); interval: grades.iv[2] || ""; key: 3; hue: 2; primary: true; onPressed: rv.grade(3) }
            Grade { width: Math.min(140, grades.each); label: rv.tr("mod-anki.grade.easy"); interval: grades.iv[3] || ""; key: 4; hue: 1; onPressed: rv.grade(4) }
        }
        Text {
            visible: (rv.asking || rv.shown) && !rv.editing && !rv.compact
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            text: rv.suspendArmed ? rv.tr("mod-anki.ui.suspend.again")
                : rv.asking ? rv.tr("mod-anki.ui.key.question") : rv.tr("mod-anki.ui.key.answer")
            color: rv.suspendArmed ? Theme.warning : Theme.dim
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
        }

        // ---- Done for now.
        Column {
            visible: rv.st === "done"
            width: parent.width
            spacing: Theme.gap
            Text {
                text: rv.tr("mod-anki.ui.all_done")
                color: Theme.fg
                font.pixelSize: Theme.fsTitle
                font.weight: Theme.wMedium
                font.family: Theme.fam(text, Theme.families)
            }
            Text {
                width: parent.width
                wrapMode: Text.Wrap
                text: A.fill(rv.tr("mod-anki.ui.session"), { n: rv.r.done || 0, again: rv.r.again || 0 })
                    + (rv.r.next_learn_ms ? " · " + A.fill(rv.tr("mod-anki.ui.next_learn"), { when: A.inMin(rv.r.next_learn_ms, rv.now, rv.tr) }) : "")
                color: Theme.dim
                font.pixelSize: Theme.fs
                font.family: Theme.fam(text, Theme.families)
            }
            Streak { doc: rv.d; width: parent.width }
            Row {
                spacing: Theme.gap
                Button { label: rv.tr("mod-anki.ui.finish"); primary: true; onClicked: rv.end() }
                Button { visible: rv.r.undo === true; icon: "undo"; label: rv.tr("mod-anki.action.undo"); onClicked: rv.act("anki.undo") }
            }
        }

        Text {
            visible: rv.errorKey !== "" || (rv.r.reason !== undefined && rv.card !== null)
            width: parent.width
            wrapMode: Text.Wrap
            text: rv.tr(rv.errorKey !== "" ? rv.errorKey : (rv.r.reason || ""))
            color: Theme.error
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
        }
    }
}
