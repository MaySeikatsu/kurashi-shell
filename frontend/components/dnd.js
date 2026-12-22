.pragma library

// Do not disturb in words (svc.notifications), one place for the control centre's tile, the notification centre and the
// Island's list (I662). A mod can hold it on (W103: a focus, a meeting) while the user's own switch is off; then the
// holder is the reason, not "until you turn it off".

// The hold in effect ({label, …}), or null when the user's own switch has it on, or it is off.
function hold(n) {
    if (n.dnd !== true || n.dnd_own === true) return null
    var h = n.held_by || []
    for (var i = 0; i < h.length; i++) if (h[i].waived !== true) return h[i]
    return null
}

// The line under "Do not disturb": off, who holds it, until when, or on. `hm(ms)` writes a time of day.
function line(n, tr, hm) {
    if (n.dnd !== true) return tr("island.notifications.dnd.off")
    var h = hold(n)
    if (h) return tr("island.notifications.dnd.held").replace("{by}", String(h.label))
    return n.dnd_until !== undefined && n.dnd_until !== null
        ? tr("island.notifications.dnd.until").replace("{t}", hm(n.dnd_until)) : tr("island.notifications.dnd.on")
}
