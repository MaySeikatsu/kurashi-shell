import QtQuick
import "../core"
import "../components"
import "../components/quick"
import "../state"

// The controls: the tiles of `quick.tiles` (the desktop's list, in its order), the levels and what plays; or one control's
// page. The types behind them are the desktop's (components/quick): their state, their refusals and their reasons.
Item {
    id: pane
    property bool live: true
    property bool media: true
    property alias page: nav.page
    property int columns: Math.max(2, Math.min(4, Math.floor((width + Theme.gap) / 164)))
    readonly property string origin: "qs:mobile"
    readonly property real cellW: Math.floor((width - (columns - 1) * Theme.gap) / columns)
    implicitHeight: page === "" ? tiles.implicitHeight : (pageLd.item ? pageLd.item.implicitHeight : 0)
    QtObject { id: nav; property string page: "" }
    function open(p) { nav.page = p; if (Touch.keys && pageLd.item && pageLd.item.focusFirst) pageLd.item.focusFirst() }
    function back() { if (nav.page === "") return false; nav.page = ""; home.restart(); if (Touch.keys) Touch.move(tiles, Qt.Key_Down); return true }

    WifiControl { id: cWifi; live: pane.live }
    AirplaneControl { id: cAir; live: pane.live }
    BluetoothControl { id: cBt; live: pane.live }
    FocusControl { id: cFocus; live: pane.live }
    AudioControl { id: cAudio; live: pane.live }
    MicControl { id: cMic; live: pane.live }
    PowerControl { id: cPower; live: pane.live }
    BrightnessControl { id: cBright; live: pane.live }
    CaffeineControl { id: cCaffeine; live: pane.live }
    NightControl { id: cNight; live: pane.live }
    RecordControl { id: cRecord; live: pane.live }
    DarkControl { id: cDark; live: pane.live }
    Watch { doc: "config"; active: pane.live }
    readonly property var controls: ({
        wifi: cWifi, bluetooth: cBt, focus: cFocus, volume: cAudio, audio: cAudio, mic: cMic, power: cPower, brightness: cBright,
        caffeine: cCaffeine, nightlight: cNight, recorder: cRecord, darkmode: cDark, airplane: cAir
    })
    readonly property var chosen: {
        var v = ((Store.docs["config"] || ({})).values || ({}))["quick.tiles"]
        return v && Array.isArray(v.value) ? v.value : ["wifi", "bluetooth", "focus", "volume", "power", "brightness", "caffeine",
            "nightlight", "recorder", "darkmode", "volume_level", "brightness_level"]
    }
    property var ids: []
    onChosenChanged: pick()
    Component.onCompleted: pick()
    function pick() {
        var out = []
        for (var i = 0; i < chosen.length; i++) if (controls[chosen[i]] && out.indexOf(chosen[i]) < 0) out.push(chosen[i])
        if (out.join() !== ids.join()) ids = out
    }

    Column {
        id: tiles
        width: pane.width
        visible: pane.page === ""
        spacing: Theme.gap
        transform: Translate { id: shiftBack }
        NumberAnimation { id: home; target: shiftBack; property: "x"; from: Theme.springOn ? -40 : 0; to: 0; duration: Theme.quickMs; easing.type: Easing.OutCubic }
        Grid {
            width: parent.width
            columns: pane.columns
            spacing: Theme.gap
            Repeater {
                model: pane.ids
                delegate: ControlTile {
                    required property string modelData
                    width: pane.cellW
                    ctl: pane.controls[modelData]
                    enabled: Store.connected
                    opacity: Store.connected ? 1 : Theme.staleOpacity
                    onPageRequested: pane.open(ctl.page)
                    // (the shared tile's Right opens its page; in two columns it goes to the neighbour first, and the
                    // Menu key opens the page everywhere)
                    Keys.onRightPressed: if (!Touch.move(tiles, Qt.Key_Right) && hasPage) pane.open(ctl.page)
                    onSecondaryRequested: Store.act("settings.open", { page: ctl.settingsPage }, function (d, e) { if (!e) Nav.closeAll() })
                }
            }
            Repeater { model: slot.entries; delegate: slot.cell }
        }
        SlotHost { id: slot; slot: "quick.tiles"; layout: "cells"; cellWidth: pane.cellW; cellHeight: 56 + Theme.shadowDy }
        LevelRow {
            visible: pane.chosen.indexOf("volume_level") >= 0 && cAudio.ok
            width: parent.width
            height: Touch.bar + Theme.shadowDy
            icon: cAudio.glanceIcon; glyph: "♪"
            value: cAudio.level
            readout: cAudio.muted ? I18n.tr("island.quick.status.muted") : cAudio.pct + "%"
            a11y: I18n.tr("island.quick.level.volume")
            unavailable: !Store.connected
            opacity: Store.connected ? 1 : Theme.staleOpacity
            onMoved: v => Store.intent("audio.volume", v, pane.origin)
        }
        LevelRow {
            visible: pane.chosen.indexOf("brightness_level") >= 0 && cBright.ok
            width: parent.width
            height: Touch.bar + Theme.shadowDy
            icon: cBright.glanceIcon; glyph: "☀"
            value: cBright.level
            readout: Math.round(cBright.level * 100) + "%"
            a11y: I18n.tr("island.quick.tile.display")
            unavailable: !Store.connected
            opacity: Store.connected ? 1 : Theme.staleOpacity
            onMoved: v => cBright.set(v, pane.origin)
        }
        MediaRow { width: parent.width; live: pane.live && pane.media; visible: pane.media && some }
    }
    Loader {
        id: pageLd
        width: pane.width
        active: pane.page !== ""
        sourceComponent: ({ wifi: wifiC, bluetooth: btC, focus: focusC, audio: audioC, power: powerC, display: displayC,
                            night: nightC, caffeine: caffeineC, dark: darkC, recorder: recorderC })[pane.page] || null
        onLoaded: slide.restart()
        transform: Translate { id: shift }
        NumberAnimation { id: slide; target: shift; property: "x"; from: Theme.springOn ? 40 : 0; to: 0; duration: Theme.quickMs; easing.type: Easing.OutCubic }
    }
    Component { id: wifiC; WifiPage { width: pane.width; live: pane.live; wifiReq: cWifi.req; airReq: cAir.req; joinReq: cWifi.joinReq; onBackRequested: pane.back() } }
    Component { id: btC; BluetoothPage { width: pane.width; onBackRequested: pane.back() } }
    Component { id: focusC; FocusPage { width: pane.width; dndReq: cFocus.req; onBackRequested: pane.back() } }
    Component { id: audioC; AudioPage { width: pane.width; soundReq: cAudio.req; sinkReq: cAudio.sinkReq; micReq: cMic.req; srcReq: cMic.sourceReq; onBackRequested: pane.back() } }
    Component { id: powerC; PowerPage { width: pane.width; profReq: cPower.profileReq; onBackRequested: pane.back() } }
    Component { id: displayC; DisplayPage { width: pane.width; onBackRequested: pane.back() } }
    Component { id: nightC; NightPage { width: pane.width; nightReq: cNight.req; onBackRequested: pane.back() } }
    Component { id: caffeineC; CaffeinePage { width: pane.width; ctl: cCaffeine; onBackRequested: pane.back() } }
    Component { id: darkC; ControlPage { width: pane.width; ctl: cDark; onBackRequested: pane.back() } }
    Component { id: recorderC; RecorderPage { width: pane.width; ctl: cRecord; onBackRequested: pane.back() } }
}
