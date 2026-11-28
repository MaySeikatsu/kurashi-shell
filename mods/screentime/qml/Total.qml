import QtQuick
import qs.core
import qs.kit
import "ScreenTime.js" as S

// A total, large, with a line of context on its baseline (the daily average; W104). Said as "3 hours 12 minutes today".
Item {
    id: t
    property real ms: 0
    property string aside: ""
    implicitWidth: big.implicitWidth + (aside !== "" ? Theme.pad + side.implicitWidth : 0)
    implicitHeight: big.implicitHeight
    Accessible.role: Accessible.StaticText
    Accessible.name: S.fill(I18n.tr("mod-screentime.ui.glance.total"), { t: S.spoken(t.ms, I18n.tr) }) + (t.aside !== "" ? ", " + t.aside : "")
    Label {
        id: big
        text: S.short(t.ms, I18n.tr)
        font.pixelSize: Theme.fsDisplay
        font.weight: Theme.wMedium
        font.features: ({ "tnum": 1 })
    }
    Label {
        id: side
        visible: t.aside !== ""
        x: big.implicitWidth + Theme.pad
        anchors.baseline: big.baseline
        dim: true
        font.pixelSize: Theme.fsCaption
        text: t.aside
    }
}
