pragma ComponentBehavior: Bound
import QtQuick
import qs.core
import qs.kit
import "format.js" as F

// The apps that matter (W111, docs/ux/sysmon.md "The apps"): the processes summed by their app (its systemd scope, else its
// program), the busiest eight by CPU or by memory. A row is the app's icon, its name, how many processes and the busiest of
// them when that is another program ("3 processes · stress"), its share as a hairline meter, and its figures. Return or a
// click opens the row: its processes, each with End, and End / Force quit for the whole app — every signal asked first,
// naming what ends and the signal. A row the list may not end (the shell's own, another user's) says why. The launcher's
// `> kill <app>` arrives as a question on top (`ask` in the document) and is answered here.
// Rows are updated in place every refresh, so the keyboard focus, an open row and an open question survive it.
Column {
    id: list
    property var doc: undefined
    // The app open now (its id), the question open now ({kind: "app"|"proc", id, pid, start, sig, name, n}), and the last
    // refusal ({id, msg}).
    property string open: ""
    property var pending: null
    property var refusal: null
    spacing: Theme.xs

    readonly property bool byMem: doc !== undefined && doc.sort === "mem"
    readonly property var ask: doc !== undefined && doc.ask ? doc.ask : null
    // The launcher's question takes the keys when the panel opens on it (the panel's `focusTarget`, K171): Return answers.
    readonly property Item askTarget: askConfirm.visible ? askConfirm.answer : null

    function tr(k) { return I18n.tr(k) }

    ListModel { id: rows }
    function sync() {
        var apps = list.doc !== undefined && list.doc.apps ? list.doc.apps : []
        for (var i = 0; i < apps.length; i++) {
            var a = apps[i]
            var row = {
                id: a.id, name: a.name, icon: a.icon || "", n: a.n || 1, cpu: F.has(a.cpu) ? a.cpu : -1, mem: a.mem,
                mem_bytes: a.mem_bytes, can_end: a.can_end === true, end_reason: a.end_reason || "",
                members: JSON.stringify(a.members || [])
            }
            if (i < rows.count) rows.set(i, row)
            else rows.append(row)
        }
        while (rows.count > apps.length) rows.remove(rows.count - 1)
    }
    onDocChanged: sync()
    Component.onCompleted: sync()

    function send(p) {
        if (!p) return
        var done = function (ok, err) {
            list.pending = null
            list.refusal = err ? { id: p.kind === "app" ? p.id : String(p.pid), msg: err.msg || "sysmon.error.failed" } : null
        }
        if (p.kind === "app") Store.act("sysmon.app.end", p.program ? { app: p.id, signal: p.sig, program: p.program } : { app: p.id, signal: p.sig }, done)
        else Store.act(p.sig === "kill" ? "sysmon.process.kill" : "sysmon.process.term", { pid: p.pid, start: p.start }, done)
    }
    function question(p) {
        if (!p) return ""
        if (p.kind === "app")
            return F.fill(tr(p.sig === "kill" ? "sysmon.apps.confirm_force" : "sysmon.apps.confirm_end"), { name: p.name, n: p.n })
        return F.fill(tr(p.sig === "kill" ? "sysmon.panel.confirm_force" : "sysmon.panel.confirm_end"), { name: p.name })
    }

    // ---- the heading: the title, how many processes, the sort
    Item {
        width: list.width
        height: Math.max(heading.implicitHeight, sorts.implicitHeight)
        Row {
            id: heading
            anchors.verticalCenter: parent.verticalCenter
            spacing: Theme.gap
            Label {
                anchors.baseline: parent.verticalCenter
                text: list.tr("sysmon.apps.title")
                font.weight: Theme.wBold
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            Label {
                visible: list.doc !== undefined && list.doc.total > 0
                dim: true
                font.pixelSize: Theme.fsCaption
                text: list.doc !== undefined ? F.fill(list.tr("sysmon.apps.total"), { n: list.doc.total }) : ""
            }
        }
        Row {
            id: sorts
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: Theme.xs
            Pill {
                text: list.tr("sysmon.panel.sort_cpu")
                on: !list.byMem
                onPicked: Store.act("sysmon.sort", { by: "cpu" })
            }
            Pill {
                text: list.tr("sysmon.panel.sort_mem")
                on: list.byMem
                onPicked: Store.act("sysmon.sort", { by: "mem" })
            }
        }
    }

    // ---- the launcher's question (`> kill firefox`)
    Alert {
        visible: list.ask !== null
        width: list.width
        Label {
            width: parent.width
            wrapMode: Text.Wrap
            font.weight: Theme.wBold
            text: !list.ask ? "" : list.ask.id
                ? F.fill(list.tr("sysmon.apps.ask_title"), { name: list.ask.name })
                : F.fill(list.tr("sysmon.apps.ask_none"), { query: list.ask.query })
        }
        Note {
            visible: !!list.ask && !!list.ask.id && list.ask.can_end === false
            text: list.ask && list.ask.end_reason ? list.tr(list.ask.end_reason) : ""
        }
        Confirm {
            id: askConfirm
            visible: !!list.ask && !!list.ask.id && list.ask.can_end !== false
            width: parent.width
            readonly property string who: !list.ask || !list.ask.id ? "" : list.ask.program && list.ask.app_name && list.ask.app_name !== list.ask.name ? list.ask.name + " (" + list.ask.app_name + ")" : list.ask.name
            question: !list.ask || !list.ask.id ? "" : (list.ask.n || 1) > 1 ? F.fill(list.tr("sysmon.apps.confirm_end"), { name: who, n: list.ask.n }) : F.fill(list.tr("sysmon.panel.confirm_end"), { name: who })
            yes: list.tr("sysmon.panel.end")
            onAnswered: list.send({ kind: "app", id: list.ask.id, sig: "term", name: list.ask.name, n: list.ask.n, program: list.ask.program || "" })
            onCancelled: Store.act("sysmon.app.ask", { app: "" })
        }
        Button {
            visible: !!list.ask && (!list.ask.id || list.ask.can_end === false)
            label: list.tr("sysmon.apps.ask_dismiss")
            onClicked: Store.act("sysmon.app.ask", { app: "" })
        }
    }

    Note {
        visible: rows.count === 0 && list.doc !== undefined && list.doc.loading !== true
        text: list.tr("sysmon.panel.no_procs")
    }

    // ---- the apps
    Repeater {
        model: rows
        delegate: Column {
            id: row
            required property var model
            required property int index
            readonly property bool opened: list.open === model.id
            readonly property var members: JSON.parse(model.members)
            readonly property real share: list.byMem ? model.mem / 100 : Math.max(0, model.cpu) / 100
            readonly property bool refused: list.refusal !== null && list.refusal.id === model.id
            width: list.width
            spacing: Theme.xs

            // The app's processes, updated in place like the rows: a refresh every 2 s must not rebuild the End button
            // that holds the keyboard.
            ListModel { id: mrows }
            // By identity (pid and start): a process keeps its place while the row is open, so the key on its End never moves
            // to another process when the order by CPU changes; new ones join at the end, gone ones leave.
            function syncMembers() {
                var ms = row.members
                var want = {}
                for (var i = 0; i < ms.length; i++) want[ms[i].pid + ":" + ms[i].start] = ms[i]
                for (var j = mrows.count - 1; j >= 0; j--) {
                    var key = mrows.get(j).pid + ":" + mrows.get(j).start
                    if (want[key] === undefined) mrows.remove(j)
                }
                var have = {}
                for (var k = 0; k < mrows.count; k++) have[mrows.get(k).pid + ":" + mrows.get(k).start] = k
                for (var n = 0; n < ms.length; n++) {
                    var m = ms[n]
                    var r = { pid: m.pid, start: m.start, name: m.name, cmd: m.cmd || "", cpu: F.has(m.cpu) ? m.cpu : -1,
                              mem_bytes: m.mem_bytes, can_end: m.can_end === true, end_reason: m.end_reason || "" }
                    var at = have[m.pid + ":" + m.start]
                    if (at !== undefined) mrows.set(at, r)
                    else mrows.append(r)
                }
            }
            onMembersChanged: syncMembers()
            Component.onCompleted: syncMembers()

            Item {
                id: line
                width: row.width
                height: Math.max(32, nameCol.implicitHeight + 10)
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: F.fill(list.tr("sysmon.apps.row_a11y"), {
                    name: row.model.name, n: row.model.n,
                    cpu: row.model.cpu >= 0 ? F.pct(row.model.cpu) : "—", mem: F.bytes(row.model.mem_bytes) })
                Accessible.description: list.tr(row.opened ? "sysmon.apps.close_hint" : "sysmon.apps.open_hint")
                Keys.onReturnPressed: list.open = row.opened ? "" : row.model.id
                Keys.onEnterPressed: list.open = row.opened ? "" : row.model.id
                Keys.onSpacePressed: list.open = row.opened ? "" : row.model.id
                Rectangle {
                    anchors.fill: parent
                    radius: Theme.rSm
                    color: row.opened || hover.hovered ? Qt.alpha(Theme.fg, 0.06) : "transparent"
                }
                HoverHandler { id: hover }
                TapHandler { onTapped: list.open = row.opened ? "" : row.model.id }
                AppIcon {
                    id: icon
                    x: Theme.xs
                    anchors.verticalCenter: parent.verticalCenter
                    width: 22
                    height: 22
                    appId: row.model.icon
                }
                Column {
                    id: nameCol
                    anchors.left: icon.right
                    anchors.leftMargin: Theme.gap
                    anchors.right: figs.left
                    anchors.rightMargin: Theme.gap
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 3
                    // The name, then (dim) how many processes and the busiest of them when that is another program.
                    Item {
                        width: parent.width
                        height: nameL.implicitHeight
                        Label {
                            id: nameL
                            width: Math.min(implicitWidth, parent.width - (capL.text !== "" ? capL.width + Theme.gap : 0))
                            elide: Text.ElideRight
                            text: row.model.name
                            font.weight: Theme.wMedium
                        }
                        Label {
                            id: capL
                            anchors.left: nameL.right
                            anchors.leftMargin: Theme.gap
                            anchors.baseline: nameL.baseline
                            width: Math.min(implicitWidth, parent.width / 2)
                            elide: Text.ElideRight
                            dim: true
                            font.pixelSize: Theme.fsCaption
                            text: {
                                var parts = []
                                if (row.model.n > 1) parts.push(F.fill(list.tr("sysmon.apps.n"), { n: row.model.n }))
                                var top = row.members.length > 0 ? row.members[0] : null
                                if (top && top.name.toLowerCase() !== row.model.name.toLowerCase() && row.model.n > 1) parts.push(top.name)
                                return parts.join(" · ")
                            }
                        }
                    }
                    // The app's share of the machine, the sort's figure.
                    Rectangle {
                        width: parent.width
                        height: 2
                        radius: 1
                        color: Qt.alpha(Theme.outline, 0.4)
                        Rectangle {
                            width: Math.max(2, parent.width * Math.min(1, row.share))
                            height: 2
                            radius: 1
                            color: Theme.secondary
                        }
                    }
                }
                Row {
                    id: figs
                    anchors.right: chevron.left
                    anchors.rightMargin: Theme.xs
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: Theme.gap
                    Label {
                        width: cpuM.width
                        horizontalAlignment: Text.AlignRight
                        text: row.model.cpu >= 0 ? F.pct(row.model.cpu) : "…"
                        font.features: { "tnum": 1 }
                        font.weight: list.byMem ? Theme.wRegular : Theme.wBold
                        dim: list.byMem
                    }
                    Label {
                        width: memM.width
                        horizontalAlignment: Text.AlignRight
                        text: F.bytes(row.model.mem_bytes)
                        font.features: { "tnum": 1 }
                        font.weight: list.byMem ? Theme.wBold : Theme.wRegular
                        dim: !list.byMem
                    }
                }
                Icon {
                    id: chevron
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    name: row.opened ? "expand_less" : "expand_more"
                    glyph: row.opened ? "▴" : "▾"
                    color: Theme.dim
                }
                FocusRing { anchors.fill: parent; shown: line.activeFocus; corner: Theme.rSm }
            }

            // ---- the open row: its processes, then End for the whole app
            Column {
                visible: row.opened
                x: Theme.gap + 22
                width: row.width - x
                spacing: Theme.xs
                Repeater {
                    model: row.opened ? mrows : null
                    delegate: Column {
                        id: mem
                        required property var model
                        width: row.width - Theme.gap - 22
                        spacing: Theme.xs
                        Item {
                            width: mem.width
                            height: Math.max(memName.implicitHeight, endBtn.implicitHeight)
                            Label {
                                id: memName
                                anchors.left: parent.left
                                anchors.right: memFigs.left
                                anchors.rightMargin: Theme.gap
                                anchors.verticalCenter: parent.verticalCenter
                                elide: Text.ElideRight
                                font.pixelSize: Theme.fsLabel
                                text: mem.model.name + "  " + mem.model.pid
                                Accessible.name: mem.model.name + ", pid " + mem.model.pid
                                Accessible.description: mem.model.cmd ? F.fill(list.tr("sysmon.panel.command"), { cmd: mem.model.cmd }) : ""
                            }
                            Label {
                                id: memFigs
                                anchors.right: endBtn.left
                                anchors.rightMargin: Theme.gap
                                anchors.verticalCenter: parent.verticalCenter
                                dim: true
                                font.pixelSize: Theme.fsCaption
                                font.features: { "tnum": 1 }
                                text: (mem.model.cpu >= 0 ? F.pct(mem.model.cpu) : "…") + " · " + F.bytes(mem.model.mem_bytes)
                            }
                            IconButton {
                                id: endBtn
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                icon: "close"
                                glyph: "×"
                                enabled: mem.model.can_end === true
                                a11y: mem.model.can_end === true
                                    ? F.fill(list.tr("sysmon.apps.end_process"), { name: mem.model.name })
                                    : list.tr(mem.model.end_reason || "sysmon.error.protected")
                                onClicked: list.pending = { kind: "proc", pid: mem.model.pid, start: mem.model.start,
                                    sig: "term", name: mem.model.name, id: row.model.id }
                            }
                        }
                        // The question stands under the process it is about (a long list keeps it in view).
                        Confirm {
                            visible: list.pending !== null && list.pending.kind === "proc" && list.pending.pid === mem.model.pid
                            width: mem.width
                            question: visible ? list.question(list.pending) : ""
                            yes: list.tr("sysmon.panel.end")
                            onAnswered: list.send(list.pending)
                            onCancelled: list.pending = null
                        }
                    }
                }
                Note {
                    visible: !row.model.can_end && row.model.end_reason !== ""
                    text: row.model.end_reason !== "" ? list.tr(row.model.end_reason) : ""
                }
                Row {
                    visible: row.model.can_end && !(list.pending && list.pending.id === row.model.id)
                    spacing: Theme.gap
                    Button {
                        label: F.fill(list.tr("sysmon.apps.end"), { name: F.name(row.model.name, 18) })
                        primary: true
                        onClicked: { list.refusal = null; list.pending = { kind: "app", id: row.model.id, sig: "term", name: row.model.name, n: row.model.n } }
                    }
                    Button {
                        label: list.tr("sysmon.panel.force")
                        onClicked: { list.refusal = null; list.pending = { kind: "app", id: row.model.id, sig: "kill", name: row.model.name, n: row.model.n } }
                    }
                }
                Confirm {
                    visible: list.pending !== null && list.pending.kind === "app" && list.pending.id === row.model.id
                    width: parent.width
                    question: list.question(list.pending)
                    yes: list.tr(list.pending && list.pending.sig === "kill" ? "sysmon.panel.force" : "sysmon.panel.end")
                    onAnswered: list.send(list.pending)
                    onCancelled: list.pending = null
                }
            }
            Note {
                visible: row.refused || (list.refusal !== null && row.members.some(function (m) { return String(m.pid) === list.refusal.id }))
                error: true
                text: list.refusal !== null ? list.tr(list.refusal.msg) : ""
                Accessible.role: Accessible.AlertMessage
            }
        }
    }
    TextMetrics { id: cpuM; text: "100%"; font.pixelSize: Theme.fs; font.family: Theme.fam(text, Theme.families); font.features: { "tnum": 1 } }
    TextMetrics { id: memM; text: "999 MiB"; font.pixelSize: Theme.fs; font.family: Theme.fam(text, Theme.families); font.features: { "tnum": 1 } }
}
