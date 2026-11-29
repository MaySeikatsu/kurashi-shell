import QtQuick
import qs.core
import qs.kit
import "Voice.js" as V

// Setup (docs/ux/voice.md "States"): what the voice needs and whether it has it, each in words with the one step that
// fixes it — the recognizer (whisper.cpp and its model: the models with their sizes, Download asks first and shows its
// progress, Use, Remove; or the cloud's host), speech (Piper and its voice), typing (wtype, else the clipboard), the
// microphone (the sound server's default input, muted or missing), and the way to every setting.
Column {
    id: s
    required property var panel
    spacing: Theme.pad
    readonly property var d: panel.d
    readonly property var su: d.setup || ({})
    readonly property var recog: su.recognizer || ({})
    readonly property Item keys: first
    property string consent: ""     // the model (or "voice:<name>") the user is asked about
    function tr(k) { return I18n.tr(k) }

    component Status: Row {
        id: st
        property string icon: ""
        property string title: ""
        property string line: ""
        property bool ok: true
        width: s.width
        spacing: Theme.gap
        Icon {
            anchors.verticalCenter: parent.verticalCenter
            name: st.ok ? "check_circle" : "error"
            glyph: st.ok ? "✓" : "!"
            color: st.ok ? Theme.tertiary : Theme.warning
        }
        Column {
            width: parent.width - Theme.iconSize - Theme.gap
            spacing: 2
            Text { text: st.title; color: Theme.fg; font.pixelSize: Theme.fs; font.weight: Theme.wMedium; font.family: Theme.fam(text, Theme.families) }
            Text { width: parent.width; wrapMode: Text.Wrap; text: st.line; color: Theme.dim; font.pixelSize: Theme.fsCaption; font.family: Theme.fam(text, Theme.families) }
        }
    }

    // ---- The recognizer.
    Status {
        title: s.tr("mod-voice.ui.setup.recognizer")
        ok: s.recog.state === "ready"
        line: s.recog.kind === "cloud" ? V.put(s.tr("mod-voice.ui.setup.cloud"), { host: s.recog.host || "" })
            : s.recog.state === "no_program" ? s.tr("mod-voice.error.no_whisper")
            : s.recog.state === "fetching" ? V.put(s.tr("mod-voice.ui.setup.fetching"), { model: s.recog.model, pct: s.recog.progress || 0 })
            : s.recog.state === "failed" ? s.tr(s.recog.reason || "mod-voice.error.fetch") + (s.recog.detail ? " (" + s.recog.detail + ")" : "")
            : s.recog.state === "no_model" ? V.put(s.tr("mod-voice.ui.setup.no_model"), { model: s.recog.model, mb: s.recog.mb || 0 })
            : V.put(s.tr("mod-voice.ui.setup.local"), { model: s.recog.model })
    }
    // The consent, asked once per download: what, how big, from where.
    Block {
        visible: s.consent !== ""
        width: s.width
        implicitHeight: cc.implicitHeight + 2 * Theme.pad
        Column {
            id: cc
            x: Theme.pad
            y: Theme.pad
            width: parent.width - 2 * Theme.pad
            spacing: Theme.gap
            Text {
                width: parent.width
                wrapMode: Text.Wrap
                text: {
                    if (s.consent.indexOf("voice:") === 0) return V.put(s.tr("mod-voice.ui.setup.consent_voice"), { voice: s.consent.slice(6) })
                    var m = (s.d.models || []).filter(function (x) { return x.id === s.consent })[0] || {}
                    return V.put(s.tr("mod-voice.ui.setup.consent"), { model: s.consent, mb: m.mb || 0 })
                }
                color: Theme.fg
                font.pixelSize: Theme.fsLabel
                font.family: Theme.fam(text, Theme.families)
            }
            Row {
                spacing: Theme.gap
                Button {
                    id: yes
                    primary: true
                    icon: "download"
                    label: s.tr("mod-voice.ui.setup.download")
                    onClicked: {
                        if (s.consent.indexOf("voice:") === 0) s.panel.act("voice.fetch", { kind: "voice", name: s.consent.slice(6) })
                        else s.panel.act("voice.fetch", { kind: "model", name: s.consent })
                        s.consent = ""
                    }
                }
                Button { label: s.tr("mod-voice.ui.setup.not_now"); onClicked: s.consent = "" }
            }
        }
    }
    Column {
        visible: s.recog.kind !== "cloud"
        width: s.width
        spacing: Theme.xs
        Repeater {
            model: s.d.models || []
            delegate: Row {
                id: mrow
                required property var modelData
                required property int index
                width: s.width
                spacing: Theme.gap
                Text {
                    width: parent.width - act.width - Theme.gap
                    anchors.verticalCenter: parent.verticalCenter
                    text: mrow.modelData.id + "  ·  " + mrow.modelData.mb + " " + s.tr("mod-voice.ui.unit.mb")
                        + (mrow.modelData.english ? "  ·  " + s.tr("mod-voice.ui.setup.english") : "")
                        + (mrow.modelData.active ? "  ·  " + s.tr("mod-voice.ui.setup.in_use") : "")
                        + (mrow.modelData.progress !== undefined ? "  ·  " + mrow.modelData.progress + " %" : "")
                    color: mrow.modelData.active ? Theme.fg : Theme.dim
                    font.pixelSize: Theme.fsLabel
                    font.weight: mrow.modelData.active ? Theme.wMedium : Theme.wRegular
                    font.family: Theme.fam(text, Theme.families)
                }
                Row {
                    id: act
                    spacing: Theme.xs
                    Button {
                        id: mainBtn
                        visible: mrow.modelData.progress === undefined
                        icon: mrow.modelData.have ? (mrow.modelData.active ? "check" : "done") : "download"
                        label: s.tr(mrow.modelData.have ? (mrow.modelData.active ? "mod-voice.ui.setup.in_use" : "mod-voice.ui.setup.use") : "mod-voice.ui.setup.get")
                        enabled: !(mrow.modelData.have && mrow.modelData.active)
                        onClicked: {
                            if (!mrow.modelData.have) s.consent = mrow.modelData.id
                            else s.panel.act("voice.model", { name: mrow.modelData.id })
                        }
                    }
                    Button {
                        visible: mrow.modelData.progress !== undefined
                        icon: "close"
                        label: s.tr("mod-voice.ui.cancel")
                        onClicked: s.panel.act("voice.fetch.cancel", { kind: "model", name: mrow.modelData.id })
                    }
                    IconButton {
                        visible: mrow.modelData.have && !mrow.modelData.active
                        icon: "delete"
                        a11y: s.tr("mod-voice.ui.setup.remove") + ": " + mrow.modelData.id
                        onClicked: s.panel.act("voice.forget", { kind: "model", name: mrow.modelData.id })
                    }
                }
            }
        }
    }

    // ---- Speech, typing, the microphone.
    Status {
        title: s.tr("mod-voice.ui.setup.speech")
        ok: (s.su.speech || {}).state === "ready"
        line: {
            var sp = s.su.speech || {}
            if (sp.state === "no_program") return s.tr("mod-voice.error.no_piper")
            if (sp.state === "fetching") return V.put(s.tr("mod-voice.ui.setup.fetching"), { model: sp.voice, pct: sp.progress || 0 })
            if (sp.state === "no_voice" || sp.state === "failed") return V.put(s.tr("mod-voice.ui.setup.no_voice"), { voice: sp.voice })
            return V.put(s.tr("mod-voice.ui.setup.voice"), { voice: sp.voice })
        }
    }
    Button {
        visible: (s.su.speech || {}).state === "no_voice" || (s.su.speech || {}).state === "failed"
        icon: "download"
        label: s.tr("mod-voice.ui.setup.get_voice")
        onClicked: s.consent = "voice:" + (s.su.speech || {}).voice
    }
    Status {
        title: s.tr("mod-voice.ui.setup.typing")
        ok: (s.su.typing || {}).state === "ready"
        line: s.tr("mod-voice.ui.setup.typing." + ((s.su.typing || {}).state || "ready"))
    }
    Status {
        title: s.tr("mod-voice.ui.setup.microphone")
        ok: (s.su.microphone || {}).state === "ready" || (s.su.microphone || {}).state === "unknown"
        line: {
            var m = s.su.microphone || {}
            var st = m.state || "unknown"
            if ((st === "ready" || st === "muted") && !m.name) st = st === "ready" ? "unknown" : "none"
            return V.put(s.tr("mod-voice.ui.setup.mic." + st), { name: m.name || "" })
        }
    }
    Text {
        width: s.width
        wrapMode: Text.Wrap
        text: s.tr("mod-voice.ui.setup.privacy")
        color: Theme.dim
        font.pixelSize: Theme.fsCaption
        font.family: Theme.fam(text, Theme.families)
    }
    Button {
        id: first
        icon: "settings"
        label: s.tr("mod-voice.ui.setup.settings")
        onClicked: Store.act("settings.open", { key: "mods.voice.language" }, function () {})
    }
}
