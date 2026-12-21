import QtQuick
import "../core"
import "../core/mods.js" as Mods
import "../components"
import "../components/expanded"
import "../parts"
import "../state"

// A mod's panel, the island's expanded view or a tray item's menu on a sheet: what the desktop shell shows in its card.
// A panel wider than the screen can be moved sideways; it is never scaled.
Sheet {
    id: sheet
    st: Nav.card
    title: I18n.tr("frontend.stage.title")
    full: false
    Item {
        id: body
        implicitHeight: view.contentHeight + 4
        readonly property var ref: Mods.panelOf(Nav.cardPanel)
        readonly property string kind: ref !== null ? "mod" : Nav.cardPanel === "tray" ? "tray" : ({ media: "media", clock: "clock", volume: "volume", brightness: "brightness" })[Nav.cardFace] || (Nav.cardFace !== "" ? "face" : "clock")
        Flickable {
            id: view
            x: sheet.side
            width: parent.width - 2 * sheet.side
            height: parent.height
            contentWidth: Math.max(width, ld.item ? ld.item.implicitWidth : 0)
            contentHeight: ld.item ? Math.max(ld.item.implicitHeight, ld.item.height) : 0
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            Loader {
                id: ld
                width: view.width
                sourceComponent: ({ mod: modC, tray: trayC, media: mediaC, clock: clockC, volume: volumeC, brightness: brightC, face: faceC })[body.kind]
            }
        }
        ScrollEdge { view: view; anchors.fill: view }
        Component { id: modC; ModLoader { provide: "panel:" + body.ref.panel; mod: body.ref.mod; width: view.width } }
        Component { id: faceC; ModLoader { provide: "island-face:" + Nav.cardFace + ":expanded"; width: view.width } }
        Component { id: mediaC; MediaView { width: view.width } }
        Component { id: clockC; ClockView { width: view.width } }
        Component { id: volumeC; VolumeView { width: view.width } }
        Component { id: brightC; BrightnessView { width: view.width } }
        Component {
            id: trayC
            TrayMenu {
                id: tray
                width: view.width
                readonly property string item: String((Nav.ui || ({})).tray || "")
                Component.onCompleted: Store.act("tray.menu", { id: item }, function (d, e) { if (e) tray.errText = Nav.errorText(e); else tray.tree = d.data || ({ children: [] }) })
                onChosen: n => { Store.act("tray.menu_event", { id: item, item: n }); Nav.closeAll() }
            }
        }
    }
}
