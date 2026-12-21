import QtQuick
import "../core"
import "../components"
import "../state"

// The big clock and the date under it.
Column {
    id: k
    property int digits: 4 * Theme.fsTitle
    property bool centred: false
    property bool live: true
    Watch { doc: "svc.clock"; active: k.live }
    Accessible.role: Accessible.StaticText
    Accessible.name: time.text + " " + date.text
    Label {
        id: time
        width: parent.width
        horizontalAlignment: k.centred ? Text.AlignHCenter : Text.AlignLeft
        font.pixelSize: k.digits
        fontSizeMode: Text.HorizontalFit
        minimumPixelSize: Theme.fsTitle
        font.weight: Theme.wBold
        font.features: { "tnum": 1 }
        lineHeight: 0.95
        text: Clock.time || " "
    }
    Label {
        id: date
        width: parent.width
        horizontalAlignment: k.centred ? Text.AlignHCenter : Text.AlignLeft
        dim: true
        wrapMode: Text.WordWrap
        font.pixelSize: Theme.fsTitle
        text: Clock.date
    }
}
