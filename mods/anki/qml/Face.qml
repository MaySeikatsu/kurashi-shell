import QtQuick
import qs.core
import qs.kit
import "Anki.js" as A

// The Island's face of the Anki mod (W101; raised by the daemon while a review runs, and once a day for a moment when
// `island_due` is on): the cards mark, the cards left in Anki's three colours and a hairline of the session's progress;
// the reminder says "12 due". Its expanded view is FaceExpanded.qml, the reviewer. It reads the documents only while it
// shows (Ma).
Item {
    required property var store
    required property var theme
    required property var i18n
    id: face

    Watch { doc: "mod.anki.review"; active: face.visible }
    Watch { doc: "mod.anki"; active: face.visible }
    readonly property var r: Store.docs["mod.anki.review"] || ({})
    readonly property var d: Store.docs["mod.anki"] || ({})
    readonly property bool session: r.state === "question" || r.state === "answer" || r.state === "loading"
    readonly property var remain: session ? (r.left || {}) : (d.due || {})
    readonly property real progress: session && (r.done + (remain.total || 0)) > 0 ? r.done / (r.done + remain.total) : 0

    implicitWidth: row.implicitWidth
    implicitHeight: row.implicitHeight + 3
    Accessible.role: Accessible.StaticText
    Accessible.name: I18n.tr("mod-anki.ui.name") + ", " + (face.session
        ? A.fill(I18n.tr("mod-anki.ui.left"), { n: face.remain.total || 0 })
        : A.fill(I18n.tr("mod-anki.ui.due"), { n: face.remain.total || 0 }))

    Row {
        id: row
        anchors.centerIn: parent
        spacing: face.theme.gap
        Icon { anchors.verticalCenter: parent.verticalCenter; name: "style"; glyph: "▤"; size: face.theme.fs + 2; color: face.theme.accent }
        Counts { visible: face.session; anchors.verticalCenter: parent.verticalCenter; counts: face.remain; current: face.r.card ? face.r.card.kind : ""; size: face.theme.fsLabel }
        Text {
            visible: !face.session
            anchors.verticalCenter: parent.verticalCenter
            text: A.fill(I18n.tr("mod-anki.ui.due"), { n: face.remain.total || 0 })
            color: face.theme.fg
            font.pixelSize: face.theme.fsLabel
            font.family: face.theme.fam(text, face.theme.families)
        }
    }
    Rectangle {
        visible: face.session
        anchors.bottom: parent.bottom
        x: row.x
        width: row.width
        height: 2
        radius: 1
        color: Qt.alpha(face.theme.outline, 0.5)
        Rectangle { width: Math.max(2, parent.width * face.progress); height: 2; radius: 1; color: face.theme.accent }
    }
}
