import QtQuick
import qs.core
import qs.kit

// The voice panel (docs/ux/voice.md "Surfaces"): Talk · Recordings · Setup as pills over the open tab. Opened from
// the glance, the tile's arrow, the face, `> voice`, a bind or the module menu (`voice.open {tab}` picks the tab). Only
// the open tab is made (Ma); the recordings' document is followed only while that tab is open. The keys go to the open
// tab's first control (`focusTarget`, K171); Left/Right on the pills switch tabs.
Item {
    // Handed in by ModLoader (K26 loader contract; the core singletons are imported too).
    required property var store
    required property var theme
    required property var i18n
    id: p

    Watch { doc: "mod.voice"; active: p.visible }
    Watch { doc: "mod.voice.recordings"; active: p.visible && p.tab === "recordings" }

    property real fillHeight: 0
    property int cardWidth: 560
    implicitWidth: cardWidth - 2 * (Theme.pad + 4)
    width: parent ? parent.width : implicitWidth
    implicitHeight: body.implicitHeight
    readonly property Item focusTarget: page.item && page.item.keys ? page.item.keys : (tabRep.itemAt(0) || null)

    readonly property var d: Store.docs["mod.voice"] || ({})
    readonly property var rd: Store.docs["mod.voice.recordings"] || ({})
    property string tab: "talk"
    readonly property var tabs: ["talk", "recordings", "setup"]
    function tr(k) { return I18n.tr(k) }
    function act(name, args, cb) { Store.act(name, args || {}, cb || function () {}) }
    function show(t) {
        p.tab = t
        Qt.callLater(function () { if (page.item && page.item.keys) page.item.keys.forceActiveFocus() })
    }
    // `voice.open {tab}`: the document's counter moves, the tab follows.
    readonly property int askedN: d.tab ? d.tab.n : 0
    onAskedNChanged: if (d.tab && tabs.indexOf(d.tab.name) >= 0) show(d.tab.name)
    // Not ready: the panel opens on Setup, which says what is missing.
    onVisibleChanged: if (visible && d.ready === false && !(d.mic && d.mic.live)) p.tab = "setup"

    Column {
        id: body
        width: p.width - Theme.pad - Theme.xs
        spacing: Theme.pad

        LoadingText {
            visible: p.d.available !== true
            loading: visible
            words: p.tr("mod-voice.ui.loading")
        }

        Row {
            visible: p.d.available === true
            spacing: Theme.xs
            Repeater {
                id: tabRep
                model: p.tabs
                delegate: Button {
                    required property string modelData
                    required property int index
                    icon: modelData === "talk" ? "mic" : modelData === "recordings" ? "graphic_eq" : "tune"
                    label: p.tr("mod-voice.ui.tab." + modelData)
                    primary: p.tab === modelData
                    Accessible.role: Accessible.PageTab
                    Accessible.name: label + (primary ? ": " + p.tr("mod-voice.ui.tab.open") : "")
                    onClicked: p.show(modelData)
                    Keys.onRightPressed: p.show(p.tabs[(index + 1) % p.tabs.length])
                    Keys.onLeftPressed: p.show(p.tabs[(index + p.tabs.length - 1) % p.tabs.length])
                }
            }
        }

        Loader {
            id: page
            width: body.width
            active: p.d.available === true
            sourceComponent: p.tab === "recordings" ? recC : p.tab === "setup" ? setupC : talkC
        }
    }

    Component { id: talkC; TalkTab { panel: p; width: page.width } }
    Component { id: recC; RecordingsTab { panel: p; width: page.width; fillHeight: p.fillHeight > 0 ? Math.max(240, p.fillHeight - page.y) : 0 } }
    Component { id: setupC; SetupTab { panel: p; width: page.width } }
}
