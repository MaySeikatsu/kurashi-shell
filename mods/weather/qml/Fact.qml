import QtQuick
import qs.core
import qs.components

// One of the card's quiet facts (W110; the health mod's figure tiles are the family's model): its name under a small
// icon, the value, a word, and a hairline meter where the fact has a scale (UV against 11, humidity against 100 %). No
// box: the facts stand on the card's ground, so the hero stays the one loud thing.
Item {
    id: f
    property string icon: ""
    property string glyph: ""
    property string name: ""
    property string value: ""
    property string word: ""
    property real share: -1
    property color ink: Theme.secondary
    implicitHeight: col.implicitHeight
    Accessible.role: Accessible.StaticText
    Accessible.name: f.name + ": " + f.value + (f.word !== "" ? ", " + f.word : "")

    Column {
        id: col
        width: f.width
        spacing: 2
        Row {
            spacing: Theme.xs
            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: f.icon
                glyph: f.glyph
                size: Theme.fsLabel + 2
                color: f.ink
            }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, f.width - Theme.fsLabel - 2 - Theme.xs)
                elide: Text.ElideRight
                dim: true
                font.pixelSize: Theme.fsCaption
                text: f.name
            }
        }
        Label {
            width: f.width
            elide: Text.ElideRight
            font.pixelSize: Theme.fsTitle
            font.weight: Theme.wMedium
            font.features: { "tnum": 1 }
            text: f.value
        }
        Rectangle {
            visible: f.share >= 0
            width: f.width
            height: 2
            radius: 1
            color: Qt.alpha(Theme.outline, 0.45)
            Rectangle {
                width: Math.max(2, parent.width * Math.min(1, Math.max(0, f.share)))
                height: parent.height
                radius: 1
                color: f.ink
            }
        }
        Label {
            width: f.width
            visible: f.word !== ""
            elide: Text.ElideRight
            dim: true
            font.pixelSize: Theme.fsCaption
            text: f.word
        }
    }
}
