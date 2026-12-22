import QtQuick
import "../core"
import "../components"
import "../state"

// A button for a fingertip: an icon, words, or both, at least 48 px high. `tone`: "plain", "accent" (the one thing to do),
// "bare" (no ground until pressed), "error".
Item {
    id: b
    property string text: ""
    property string icon: ""
    property string glyph: ""
    property string a11y: text
    property string tone: "plain"
    property bool filled: false
    property bool stacked: false        // the icon above the words
    property bool round: true
    property int iconSize: 22
    property bool holds: false
    property string why: ""             // why it does nothing now; it stays readable
    readonly property bool inert: why !== "" || !enabled
    signal clicked()
    signal held()
    readonly property color ink: tone === "accent" ? Theme.fgOnAccent : tone === "error" ? Theme.error : Theme.fg
    implicitWidth: Math.max(Touch.key, words.visible && !stacked ? line.implicitWidth + 2 * Theme.pad : stacked ? line2.implicitWidth + Theme.gap : 0)
    implicitHeight: (stacked ? Touch.row : Touch.key) + Theme.shadowDy
    activeFocusOnTab: !inert
    opacity: inert ? Theme.staleOpacity : 1
    function press() { if (!inert) clicked() }
    Keys.onReturnPressed: press()
    Keys.onEnterPressed: press()
    Keys.onSpacePressed: press()
    Keys.onMenuPressed: if (holds && !inert) held()
    Accessible.role: Accessible.Button
    Accessible.name: a11y
    Accessible.description: why
    Accessible.onPressAction: press()

    Block {
        id: blk
        anchors.fill: parent
        bare: b.tone === "bare" && !area.pressed
        radius: b.stacked ? Theme.rLg : b.round ? Theme.rFull : Theme.rSm
        fill: b.tone === "accent" ? Theme.accent : b.tone === "bare" ? (area.pressed ? Theme.containerHigh : "transparent") : Theme.containerHigh
        pressed: area.pressed
        softScale: 0.5
        Item {
            width: blk.width - 2 * blk.inset
            height: blk.faceH - 2 * blk.inset
            Row {
                id: line
                visible: !b.stacked
                anchors.centerIn: parent
                spacing: Theme.gap
                Icon {
                    visible: b.icon !== ""
                    anchors.verticalCenter: parent.verticalCenter
                    name: b.icon; glyph: b.glyph; size: b.iconSize; filled: b.filled; color: b.ink
                }
                Label {
                    id: words
                    visible: b.text !== ""
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(implicitWidth, b.width - 2 * Theme.gap - (b.icon !== "" ? b.iconSize + Theme.gap : 0))
                    elide: Text.ElideRight
                    text: b.text
                    color: b.ink
                    font.weight: Theme.wBold
                }
            }
            Column {
                id: line2
                visible: b.stacked
                anchors.centerIn: parent
                spacing: 2
                Icon {
                    anchors.horizontalCenter: parent.horizontalCenter
                    name: b.icon; glyph: b.glyph; size: b.iconSize; filled: b.filled; color: b.ink
                }
                Label {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: b.width - 8
                    horizontalAlignment: Text.AlignHCenter
                    // (large text in a fifth of a phone: smaller before cut)
                    fontSizeMode: Text.HorizontalFit
                    minimumPixelSize: 9
                    elide: Text.ElideRight
                    text: b.text
                    color: b.ink
                    font.pixelSize: Theme.fsCaption
                }
            }
        }
    }
    Focus { corner: b.stacked ? Theme.rLg : b.round ? height / 2 : Theme.rSm; anchors.bottomMargin: Theme.shadowDy }
    Press { id: area; enabled: !b.inert; holds: b.holds; onHit: b.press(); onHeld: b.held() }
}
