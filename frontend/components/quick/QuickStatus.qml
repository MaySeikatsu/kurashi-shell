import QtQuick
import "../../core"
import ".."

// The status sentence on top of the card (docs/ux/quick-settings.md, Design 1): the values in effect in one line, each
// segment a link to its page, wrapping onto a second line when it must. `segments` is [{text, page}], made by QuickPanel.
// A segment is a Tab stop: Enter or a click opens its page; the focused one is underlined and ringed.
Flow {
    id: st
    property var segments: []
    signal opened(string page, var from)
    spacing: 0

    Repeater {
        id: rep
        model: st.segments
        delegate: Item {
            id: seg
            required property var modelData
            required property int index
            width: row.width + 6
            height: row.height + 2

            activeFocusOnTab: true
            Keys.onReturnPressed: st.opened(seg.modelData.page, seg)
            Keys.onEnterPressed: st.opened(seg.modelData.page, seg)
            Keys.onSpacePressed: st.opened(seg.modelData.page, seg)
            Accessible.role: Accessible.Link
            Accessible.name: seg.modelData.text

            // The separator follows its segment, so a wrapped line never starts with one, nor ends with one.
            Row {
                id: row
                anchors.centerIn: parent
                spacing: 6
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    font.underline: seg.activeFocus || hover.hovered
                    text: seg.modelData.text
                }
                Label {
                    visible: seg.index < st.segments.length - 1
                    // (none at a line's end: it keeps its room, so the wrap does not depend on it)
                    readonly property Item next: seg.index + 1 < rep.count ? rep.itemAt(seg.index + 1) : null
                    opacity: next !== null && next.y === seg.y ? 1 : 0
                    anchors.verticalCenter: parent.verticalCenter
                    dim: true
                    text: "·"
                }
            }
            HoverHandler { id: hover }
            MouseArea {
                anchors.fill: parent
                onClicked: st.opened(seg.modelData.page, seg)
            }
            FocusRing {
                anchors.fill: parent
                shown: seg.activeFocus
                corner: Theme.rSm
            }
        }
    }
}
