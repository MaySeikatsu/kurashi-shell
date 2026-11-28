import QtQuick
import qs.core
import qs.kit
import "Anki.js" as A

// One side of a card, drawn from the daemon's blocks (W101, docs/ux/anki.md "Card formatting"): never HTML. A paragraph
// with a reading draws each base with its ruby centred over it — the reading's height kept on every piece, so the line
// keeps one baseline — and wraps between characters (Japanese) or words (Latin); one without is a single styled text.
// Images come from the collection's media folder (`file://`), a sound is a chip that plays it, the type-in box is the
// comparison on the answer (the field itself is the reviewer's, under the card), a dropped part is said in words. Colours are the theme's: a
// cloze in the accent, a field's own colour as a data colour. It runs nothing (Ma).
Column {
    id: cv
    property var blocks: []
    // The card's base size in px (the panel's, the island card's, the desk's).
    property real base: Theme.fs + 6
    property var typein: null
    property bool answerSide: false
    signal play(int n)
    spacing: Math.round(cv.base * 0.35)

    Accessible.role: Accessible.StaticText
    Accessible.name: A.spoken(cv.blocks)

    function inkHex(i) { return String(Theme.dataColor(i)) }
    function inkOf(run) { return run.cz ? Theme.accent : run.c ? Theme.dataColor(run.c) : Theme.fg }
    function align(a) { return a === "l" ? Text.AlignLeft : a === "r" ? Text.AlignRight : Text.AlignHCenter }

    Repeater {
        model: cv.blocks
        Loader {
            required property var modelData
            width: cv.width
            sourceComponent: modelData.k === "p" ? (modelData.ruby ? rubyPara : plainPara)
                : modelData.k === "img" ? image : modelData.k === "hr" ? rule
                : modelData.k === "sound" ? sound : modelData.k === "type" ? typeBox : note
            property var block: modelData
        }
    }

    Component {
        id: plainPara
        Text {
            width: cv.width
            wrapMode: Text.Wrap
            textFormat: Text.RichText
            horizontalAlignment: cv.align(parent.block.a)
            color: Theme.fg
            font.pixelSize: cv.base
            font.family: Theme.fam(parent.block.runs.map(function (r) { return r.t }).join(""), Theme.families)
            text: A.rich(parent.block.runs, cv.base, cv.inkHex, String(Theme.accent))
        }
    }

    Component {
        id: rubyPara
        Item {
            id: rp
            readonly property var block: parent.block
            readonly property var parts: A.pieces(block.runs)
            readonly property real maxPx: block.runs.reduce(function (m, r) { return Math.max(m, A.px(cv.base, r.s, r.sm)) }, 0)
            readonly property real rubyH: Math.round(maxPx * 0.5) + 2
            width: cv.width
            height: flow.height
            Flow {
                id: flow
                width: parent.width
                x: rp.block.a === "l" ? 0 : rp.block.a === "r" ? parent.width - childrenRect.width
                    : Math.round((parent.width - childrenRect.width) / 2)
                Repeater {
                    model: rp.parts
                    Item {
                        id: piece
                        required property var modelData
                        readonly property real size: A.px(cv.base, modelData.run.s, modelData.run.sm)
                        width: Math.max(baseText.implicitWidth, rt.implicitWidth)
                        height: rp.rubyH + Math.round(rp.maxPx * 1.3)
                        Text {
                            id: rt
                            visible: piece.modelData.r !== ""
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: rp.rubyH - implicitHeight + 1
                            text: piece.modelData.r
                            color: Qt.alpha(cv.inkOf(piece.modelData.run), 0.85)
                            font.pixelSize: Math.max(9, Math.round(rp.maxPx * 0.48))
                            font.family: Theme.fam(text, Theme.families)
                        }
                        Text {
                            id: baseText
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: rp.rubyH + Math.round((rp.maxPx - piece.size) * 0.85)
                            text: piece.modelData.t
                            color: cv.inkOf(piece.modelData.run)
                            font.pixelSize: piece.size
                            font.weight: piece.modelData.run.b || piece.modelData.run.cz ? Theme.wBold : Theme.wRegular
                            font.italic: !!piece.modelData.run.i
                            font.underline: !!piece.modelData.run.u
                            font.family: Theme.fam(text, Theme.families)
                        }
                    }
                }
            }
        }
    }

    Component {
        id: image
        Item {
            width: cv.width
            height: img.status === Image.Error ? broken.implicitHeight : img.height
            Image {
                id: img
                anchors.horizontalCenter: parent.horizontalCenter
                source: parent.parent.block.src
                asynchronous: true
                fillMode: Image.PreserveAspectFit
                width: Math.min(cv.width, implicitWidth > 0 ? implicitWidth : cv.width)
                height: Math.min(Math.round(cv.base * 12), implicitWidth > 0 ? width * implicitHeight / implicitWidth : 0)
                sourceSize.width: Math.round(cv.width * 2)
            }
            Text {
                id: broken
                visible: img.status === Image.Error
                width: cv.width
                horizontalAlignment: Text.AlignHCenter
                text: I18n.tr("mod-anki.card.missing_image")
                color: Theme.dim
                font.pixelSize: Theme.fsCaption
            }
        }
    }

    Component {
        id: rule
        Item {
            width: cv.width
            height: Math.round(cv.base * 0.6)
            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width
                height: 1
                color: Qt.alpha(Theme.outline, 0.8)
            }
        }
    }

    Component {
        id: sound
        Item {
            width: cv.width
            height: chip.implicitHeight
            IconButton {
                id: chip
                anchors.horizontalCenter: parent.horizontalCenter
                icon: "volume_up"
                glyph: "♪"
                a11y: A.fill(I18n.tr("mod-anki.ui.play"), { n: parent.parent.block.n + 1 })
                onClicked: cv.play(parent.parent.block.n)
            }
        }
    }

    Component {
        id: note
        Text {
            width: cv.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            text: I18n.tr(parent.block.key || "")
            color: Theme.dim
            font.pixelSize: Theme.fsCaption
            font.family: Theme.fam(text, Theme.families)
        }
    }

    // The type-in box on the answer: what was typed against the answer (nothing on the question: the field is below).
    Component {
        id: typeBox
        Column {
            width: cv.width
            Text {
                visible: cv.answerSide && cv.typein !== null
                width: cv.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                readonly property var t: cv.typein || ({})
                text: t.typed === undefined || t.typed === ""
                    ? A.fill(I18n.tr("mod-anki.ui.type.answer"), { answer: t.expected || "" })
                    : A.fill(I18n.tr(t.ok ? "mod-anki.ui.type.right" : "mod-anki.ui.type.wrong"), { typed: t.typed, answer: t.expected || "" })
                color: t.ok ? Theme.dataColor(2) : t.typed ? Theme.dataColor(4) : Theme.dim
                font.pixelSize: Theme.fs
                font.family: Theme.fam(text, Theme.families)
            }
        }
    }

}
