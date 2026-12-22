import QtQuick
import QtQuick.Layouts
import Quickshell
import "../../core"
import "../../core/mods.js" as Mods
import ".."
import "../expanded"
import "../decor" as Decor
import "../island"

// The right sidebar's column (docs/ux/sidebar.md): `sidebar.right.sections`, its sections, top to bottom — `header`, `toggles`,
// `sliders`, `notifications`, `calendar` (ClockView: the month grid and the agenda slot), `media` (MediaView, while
// something plays) and mod panels `mod:<id>:<panel>` (a section takes no space while its mod is off). The notifications
// take the free height (ii's centre group); when the output is too short for their least height the whole column scrolls,
// so it never overflows (a 720 px output too). A tile's page covers the sections and slides in; `back()` (Esc) closes it
// and gives the focus back to the tile. Tab order is the visual order. Each section watches its own documents, and the
// column exists only while the sidebar is open (Ma).
Item {
    id: rc
    property var sections: []
    // Session 30 (I500 c): the side whose `sections` the "+" under the last section edits; "" (a page of the pages
    // layout) shows no "+".
    property string side: ""
    // Session 30 (I502): a named group in the list stands for its members, under the group's name (`heading:<name>`); a
    // group that is not there (removed, misspelt) is skipped.
    readonly property var shownSections: {
        var out = []
        for (var i = 0; i < sections.length; i++) {
            var g = Groups.of(sections[i])
            if (g === null) { if (String(sections[i]).indexOf("group:") !== 0) out.push(sections[i]); continue }
            if (g.members.length === 0) continue
            if (sections.length > 1) out.push("heading:" + g.name)
            out = out.concat(g.members)
        }
        return out
    }
    // K84: the sidebar whose pin the header carries, when the header tops the column ("" = no pin there).
    property string pinSide: ""
    property string outName: ""
    // W77: something of the host lies over the column (the left sidebar's "+" picker): a docked Settings withdraws.
    property bool covered: false
    // W53.3 (`[decor] centre.form = flyouts`, while the column floats; the window says so): every section is a flyout of
    // its own — the panel's material in the look's radius with its hairline and elevation — 12 px apart and stacked at the
    // column's foot (11's notification centre over its calendar); the column itself draws nothing. `flyItems`: their
    // plates, for the window's blur.
    readonly property bool flyouts: QsWindow.window ? QsWindow.window.flyouts === true : false
    // W53.4: the flyouts stand at the end nearer the bar — at the foot over a bottom bar (11's), at the head under a top one
    // (macOS's Notification Centre under its menu bar). The Sidebar says which.
    property bool fromTop: false
    property var flyItems: []
    function noteFly() {
        var out = []
        for (var i = 0; i < secRep.count; i++) { var s = secRep.itemAt(i); if (s && s.visible && s.plate) out.push(s.plate) }
        flyItems = out
    }

    // B102: a column kept after its sidebar closed opens again as a fresh one — no page left over, scrolled to its top.
    readonly property var qsw: Window.window ? QsWindow.window : null
    readonly property bool live: !qsw || qsw.live !== false
    onLiveChanged: if (!live) { slideAnim.stop(); slide = 0; pageC = null; pageFrom = null; flick.contentY = 0 }

    // ---- a tile's page over the sections ----
    property Component pageC: null
    property Item pageFrom: null
    property real slide: 0
    function openPage(c, from) {
        pageFrom = from
        pageC = c
        slideAnim.stop(); slideAnim.to = 1; slideAnim.start()
    }
    // Esc: a page goes back first; with none, the sidebar closes (Sidebar.qml).
    function back() {
        if (pageC === null) return false
        slideAnim.stop(); slideAnim.to = 0; slideAnim.start()
        var f = pageFrom
        pageFrom = null
        if (f !== null) f.forceActiveFocus()
        return true
    }
    NumberAnimation {
        id: slideAnim
        target: rc; property: "slide"
        duration: Theme.emphMs + (Theme.springOn ? 60 : 0)
        easing.type: Theme.springOn ? Easing.OutBack : Easing.BezierSpline
        easing.overshoot: Theme.overshoot
        easing.bezierCurve: Theme.enterCurve
        onFinished: if (rc.slide <= 0) rc.pageC = null
    }
    clip: !flyouts

    // I494: content cut by the view's edge blends out (components/ScrollEdge.qml).
    ScrollEdge { view: flick }
    Flickable {
        id: flick
        KineticWheel { view: flick }
        FocusFollow { view: flick }
        x: -rc.slide * rc.width
        width: rc.width
        height: rc.height
        visible: rc.slide < 1
        contentWidth: width
        contentHeight: lay.height
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height + 1
        ColumnLayout {
            id: lay
            width: flick.width
            height: Math.max(flick.height, implicitHeight)
            spacing: rc.flyouts ? 12 + 2 * Theme.pad : Theme.pad
            // (flyouts: the room left over stands above them, so they stack at the foot — or below them under a top bar)
            Item { Layout.fillHeight: true; visible: rc.flyouts && !rc.fromTop }
            Repeater {
                id: secRep
                model: rc.shownSections
                onItemAdded: Qt.callLater(rc.noteFly)
                onItemRemoved: Qt.callLater(rc.noteFly)
                delegate: Loader {
                    id: sec
                    required property var modelData
                    readonly property string sid: String(modelData)
                    readonly property var modRef: Mods.panelOf(sid)
                    // (W77: Settings takes the free height too; with the notifications they share it)
                    readonly property bool fills: (sid === "notifications" || sid === "settings") && !rc.flyouts
                    // The flyout's plate, `Theme.pad` round the section (made only under flyouts).
                    property Item plate: plateLoader.item
                    onVisibleChanged: if (rc) Qt.callLater(rc.noteFly)
                    Loader {
                        id: plateLoader
                        z: -1
                        active: rc.flyouts
                        anchors.fill: parent
                        anchors.margins: -Theme.pad
                        onLoaded: if (rc) Qt.callLater(rc.noteFly)
                        sourceComponent: Item {
                            Elevation { anchors.fill: parent; radius: Theme.rLg; level: 3 }
                            Rectangle {
                                anchors.fill: parent
                                radius: Theme.rLg
                                color: Theme.panel
                                border.width: 1
                                border.color: Theme.color("color.outline_variant", "#e5e5e5")
                            }
                        }
                    }
                    Layout.fillWidth: true
                    Layout.fillHeight: fills
                    Layout.preferredHeight: fills ? (item ? item.minHeight : 0) : (item ? item.implicitHeight : 0)
                    Layout.minimumHeight: fills && item ? item.minHeight : 0
                    // A section that shows nothing (nothing plays, its mod is off) takes no space and no spacing.
                    visible: status === Loader.Ready && item !== null && item.shown !== false
                    sourceComponent: sid.indexOf("heading:") === 0 ? headingC
                        : sid === "header" ? headerC
                        : sid === "toggles" ? togglesC
                        : sid === "sliders" ? slidersC
                        : sid === "notifications" ? notesC
                        : sid === "calendar" ? calendarC
                        : sid === "media" ? mediaC
                        : sid === "launcher" ? launcherC
                        : sid === "settings" ? settingsC
                        : modRef !== null ? modC : null
                    onLoaded: {
                        if (item && modRef !== null) { item.mod = modRef.mod; item.panel = modRef.panel }
                        if (item && sid.indexOf("heading:") === 0) item.text = sid.substring(8)
                        // (W77: the docked Settings is withdrawn while something lies over its well)
                        if (item && sid === "settings") item.covered = Qt.binding(function () { return rcPicker.open || rc.pageC !== null || rc.covered })
                    }
                }
            }
            // "+": what this sidebar shows, chosen in place (SectionPicker over the column).
            KeyButton {
                visible: rc.side !== "" && !rc.flyouts
                Layout.alignment: Qt.AlignHCenter
                side: 30
                icon: "add"
                glyph: "+"
                label: I18n.tr("sidebar.sections.add")
                a11y: I18n.tr("sidebar.sections.add")
                primary: rcPicker.open
                onClicked: rcPicker.open = !rcPicker.open
            }
            // Without a section that fills (notifications), the room left over stays below the sections, not between them.
            Item { Layout.fillHeight: true; visible: (rc.shownSections.indexOf("notifications") < 0 && rc.shownSections.indexOf("settings") < 0 && !rc.flyouts) || (rc.flyouts && rc.fromTop) }
        }
    }
    Component { id: headerC; HeaderSection { pinSide: rc.sections.length > 0 && rc.sections[0] === "header" ? rc.pinSide : "" } }
    Component {
        id: togglesC
        TogglesSection { onPageRequested: (c, from) => rc.openPage(c, from) }
    }
    Component { id: slidersC; SlidersSection {} }
    Component { id: launcherC; LauncherSection {} }
    Component { id: settingsC; SettingsSection {} }
    SectionPicker {
        id: rcPicker
        z: 10
        side: rc.side !== "" ? rc.side : "right"
        width: rc.width
        height: Math.min(rc.height, 460)
        y: rc.height - height
    }
    // A group's name over its members (I502).
    Component {
        id: headingC
        Text {
            readonly property bool shown: true
            renderType: Theme.pixelType ? Text.NativeRendering : Text.QtRendering
            color: Theme.dim
            font.pixelSize: Theme.fsCaption
            font.weight: Theme.wBold
            font.family: Theme.fam(text, Theme.families)
            elide: Text.ElideRight
            Accessible.role: Accessible.Heading
            Accessible.name: text
            TextFx { title: true }
        }
    }
    Component { id: notesC; NotificationsSection {} }
    Component {
        id: calendarC
        Card { ClockView { width: parent.width } }
    }
    Component {
        id: mediaC
        Card {
            id: mc
            Watch { doc: "svc.media" }
            readonly property var md: Store.docs["svc.media"] || ({})
            shown: md.available !== false && String(md.title || "") !== ""
            Loader { width: parent.width; active: mc.shown; sourceComponent: MediaView {} }
        }
    }
    Component { id: modC; ModSection {} }

    // The look's scroll bar over the list's end edge (the `scroll` slot; nothing without a part, I332).
    Decor.ScrollHost {
        z: 1
        flick: flick
        visible: shown && flick.visible
        x: flick.x + flick.width - width
        y: flick.y
        stepPx: 40
    }
    // The look's scroll bar over the list's end edge (the `scroll` slot; nothing without a part, I332).
    Decor.ScrollHost {
        z: 1
        flick: pageFlick
        visible: shown && pageFlick.visible
        x: pageFlick.x + pageFlick.width - width
        y: pageFlick.y
        stepPx: 40
    }
    // The page: the quick card's page component, made while it is shown; a long list scrolls.
    // I494: content cut by the view's edge blends out (components/ScrollEdge.qml).
    ScrollEdge { view: pageFlick }
    Flickable {
        id: pageFlick
        KineticWheel { view: pageFlick }
        FocusFollow { view: pageFlick }
        x: (1 - rc.slide) * rc.width
        width: rc.width
        height: rc.height
        visible: rc.pageC !== null
        contentWidth: width
        contentHeight: pageLoader.height
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height + 1
        Loader {
            id: pageLoader
            width: pageFlick.width
            active: rc.pageC !== null
            sourceComponent: rc.pageC
            onLoaded: {
                item.width = Qt.binding(function () { return pageLoader.width })
                item.backRequested.connect(function () { rc.back() })
                Qt.callLater(function () { if (pageLoader.item) pageLoader.item.focusFirst() })
            }
        }
    }
}
