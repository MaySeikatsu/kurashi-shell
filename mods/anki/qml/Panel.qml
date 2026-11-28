import QtQuick
import qs.core
import qs.kit
import "Anki.js" as A

// The Anki panel (W101, docs/ux/anki.md "panel:anki"): a Stage card, a sidebar section, or a card of its own on the screen
// (`panel_place`, K102), large when asked (`large`, K164). On top, where Anki is and how fresh (started by the shell or
// by you, hidden or shown, synced when), with Sync now and Show Anki. Then the tabs Review · Decks · Browse · Add: Tab
// reaches the row, Left and Right move along it, Return or Space opens one. The panel opens on the tab an action asked
// for (`mod.anki.view`: `anki.review`, `anki.find`, `anki.compose`), and the keys go at once to what that tab is for
// (`focusTarget`, K171): the reviewer, the search field, Add's field. Only the open tab is made (Ma).
Item {
    // Handed in by ModLoader (K26 loader contract; the core singletons are imported too).
    required property var store
    required property var theme
    required property var i18n
    id: p

    Watch { doc: "mod.anki"; active: p.visible }
    Watch { doc: "mod.anki.review"; active: p.visible }

    property real fillHeight: 0
    property int cardWidth: 640
    readonly property bool cardLarge: ((d.view || {}).large) === true
    implicitWidth: cardWidth - 2 * (Theme.pad + 4)
    width: parent ? parent.width : implicitWidth
    implicitHeight: body.implicitHeight
    // K171: what takes the keyboard when the panel opens.
    readonly property Item focusTarget: page.item ? page.item.keys : null

    readonly property var d: Store.docs["mod.anki"] || ({})
    readonly property var r: Store.docs["mod.anki.review"] || ({})
    readonly property var anki: d.anki || ({})
    readonly property var sync: d.sync || ({})
    readonly property var tabs: ["review", "decks", "browse", "add"]
    readonly property var view: d.view || ({})
    property string tab: view.tab || "review"
    property int seenSeq: -1
    property real now: Date.now()
    Timer { interval: 60000; repeat: true; running: p.visible; onTriggered: p.now = Date.now() }
    function tr(k) { return I18n.tr(k) }
    function act(name, args) { Store.act(name, args || {}, function () {}) }
    // An action asked for a tab (and a search, a word to add): follow it once per ask.
    function follow() {
        if (view.seq === undefined || view.seq === p.seenSeq) return
        p.seenSeq = view.seq
        p.tab = view.tab || "review"
        Qt.callLater(function () {
            if (!page.item) return
            if (p.tab === "browse" && view.query !== undefined) page.item.ask(view.query)
            if (p.tab === "add" && view.text !== undefined) page.item.prefill(view.text)
            if (page.item.keys) page.item.keys.forceActiveFocus()
        })
    }
    onViewChanged: follow()
    Component.onCompleted: follow()
    function select(i) {
        var n = (i + p.tabs.length) % p.tabs.length
        p.tab = p.tabs[n]
        var it = tabRep.itemAt(n)
        if (it) it.forceActiveFocus()
    }

    Column {
        id: body
        width: p.width - Theme.pad - Theme.xs
        spacing: Theme.pad

        // ---- Where Anki is.
        Item {
            width: parent.width
            height: Math.max(where.implicitHeight, tools.implicitHeight)
            Column {
                id: where
                width: parent.width - tools.width - Theme.gap
                spacing: 2
                Text {
                    width: parent.width
                    wrapMode: Text.Wrap
                    text: p.anki.state !== "ready" ? p.tr("mod-anki.state." + (p.anki.state || "closed"))
                        : p.tr("mod-anki.ui.where." + (p.anki.by || "user") + (p.anki.by === "shell" ? "." + (p.anki.window || "hidden") : ""))
                    color: p.anki.state === "error" || p.anki.state === "old" ? Theme.error : Theme.fg
                    font.pixelSize: Theme.fsLabel
                    font.family: Theme.fam(text, Theme.families)
                }
                Text {
                    width: parent.width
                    wrapMode: Text.Wrap
                    visible: text !== ""
                    text: {
                        var parts = []
                        if (p.sync.state === "syncing") parts.push(p.tr("mod-anki.ui.syncing"))
                        else if (p.sync.state === "failed") parts.push(p.tr(p.sync.reason || "mod-anki.sync.failed"))
                        else if (p.sync.at_ms) parts.push(A.fill(p.tr("mod-anki.ui.synced"), { age: A.ago(p.sync.at_ms, p.now, p.tr) }))
                        if (p.anki.closes_ms) parts.push(A.fill(p.tr("mod-anki.ui.closes"), { when: A.inMin(p.anki.closes_ms, p.now, p.tr) }))
                        if (p.anki.state !== "ready" && (p.d.due || {}).at_ms) parts.push(A.fill(p.tr("mod-anki.ui.counts_from"), { age: A.ago(p.d.due.at_ms, p.now, p.tr) }))
                        return parts.join(" · ")
                    }
                    color: p.sync.state === "failed" ? Theme.error : Theme.dim
                    font.pixelSize: Theme.fsCaption
                    font.family: Theme.fam(text, Theme.families)
                }
            }
            Row {
                id: tools
                anchors.right: parent.right
                spacing: Theme.xs
                IconButton {
                    icon: "sync"
                    glyph: "↻"
                    lit: p.sync.state === "syncing"
                    a11y: p.tr("mod-anki.action.sync")
                    onClicked: p.act("anki.sync")
                }
                IconButton {
                    icon: "open_in_new"
                    glyph: "⧉"
                    a11y: p.tr("mod-anki.menu.show_anki")
                    onClicked: p.act("anki.start", { window: "shown" })
                }
            }
        }

        // ---- The tabs.
        Item {
            width: parent.width
            height: tabRow.height + 1
            Rectangle {
                anchors.bottom: parent.bottom
                width: parent.width
                height: 1
                color: Qt.alpha(Theme.outline, 0.6)
            }
            Row {
                id: tabRow
                spacing: Theme.pad + Theme.xs
                Repeater {
                    id: tabRep
                    model: p.tabs
                    Item {
                        id: tabItem
                        required property var modelData
                        required property int index
                        readonly property bool on: p.tab === modelData
                        width: tabText.implicitWidth
                        height: tabText.implicitHeight + Theme.gap + 3
                        activeFocusOnTab: true
                        Accessible.role: Accessible.PageTab
                        Accessible.name: tabText.text
                        Accessible.selected: on
                        Keys.onLeftPressed: p.select(index - 1)
                        Keys.onRightPressed: p.select(index + 1)
                        Keys.onReturnPressed: p.tab = modelData
                        Keys.onEnterPressed: p.tab = modelData
                        Keys.onSpacePressed: p.tab = modelData
                        Text {
                            id: tabText
                            y: Theme.xs
                            text: p.tr("mod-anki.ui.tab." + tabItem.modelData)
                                + (tabItem.modelData === "review" && (p.d.due || {}).total > 0 ? "  " + p.d.due.total : "")
                            color: tabItem.on ? Theme.fg : Theme.dim
                            font.pixelSize: Theme.fsLabel
                            font.weight: tabItem.on ? Theme.wMedium : Theme.wRegular
                            font.family: Theme.fam(text, Theme.families)
                        }
                        Rectangle {
                            visible: tabItem.on
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: -1
                            width: parent.width
                            height: 2
                            radius: 1
                            color: Theme.fg
                        }
                        FocusRing { anchors.fill: parent; anchors.margins: -Theme.xs; shown: tabItem.activeFocus; corner: Theme.rSm }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: p.tab = tabItem.modelData
                        }
                    }
                }
            }
        }

        Text {
            visible: p.d.available !== true
            text: p.tr("mod-anki.ui.off")
            color: Theme.dim
            font.pixelSize: Theme.fs
        }
        Loader {
            id: page
            width: parent.width
            active: p.d.available === true
            sourceComponent: p.tab === "decks" ? decksTab : p.tab === "browse" ? browseTab : p.tab === "add" ? addTab : reviewTab
            onLoaded: if (p.visible && item.keys) Qt.callLater(function () { if (page.item && page.item.keys) page.item.keys.forceActiveFocus() })
        }
    }

    Component {
        id: reviewTab
        Review {
            id: reviewer
            readonly property Item keys: reviewer
            base: p.cardLarge ? Theme.fs + 14 : Theme.fs + 8
        }
    }
    Component {
        id: decksTab
        Decks {
            readonly property Item keys: null
            doc: p.d
        }
    }
    Component {
        id: browseTab
        Browse {
            readonly property Item keys: field
            doc: p.d
        }
    }
    Component {
        id: addTab
        AddTab {
            readonly property Item keys: null
            doc: p.d
        }
    }
}
