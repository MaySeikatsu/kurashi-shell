.pragma library
// The screen time views' small helpers (W104, docs/ux/screen-time.md): words with their `{name}`s filled, a duration
// short ("3h 12m") and spoken ("3 hours 12 minutes"), a clock time, and the colour rank of an app (its place among the
// week's top apps, the same on every surface). Nothing that decides: the daemon counted.

function fill(text, args) {
    var out = String(text)
    for (var k in args) out = out.split("{" + k + "}").join(String(args[k]))
    return out
}

function parts(ms) {
    var min = Math.round(Math.max(0, ms || 0) / 60000)
    return { h: Math.floor(min / 60), m: min % 60, min: min }
}

// "3h 12m", "45m", "2h"; under a minute "<1m" (or "0m" for none at all).
function short(ms, tr) {
    var p = parts(ms)
    if (p.min === 0) return tr((ms || 0) > 0 ? "mod-screentime.ui.dur.lt1" : "mod-screentime.ui.dur.zero")
    if (p.h === 0) return fill(tr("mod-screentime.ui.dur.m"), { m: p.m })
    if (p.m === 0) return fill(tr("mod-screentime.ui.dur.h"), { h: p.h })
    return fill(tr("mod-screentime.ui.dur.hm"), { h: p.h, m: p.m })
}

// The words a screen reader says.
function spoken(ms, tr) {
    var p = parts(ms)
    if (p.min === 0) return tr("mod-screentime.ui.say.zero")
    var out = []
    if (p.h > 0) out.push(fill(tr(p.h === 1 ? "mod-screentime.ui.say.hour" : "mod-screentime.ui.say.hours"), { n: p.h }))
    if (p.m > 0) out.push(fill(tr(p.m === 1 ? "mod-screentime.ui.say.minute" : "mod-screentime.ui.say.minutes"), { n: p.m }))
    return out.join(" ")
}

// "09:41" of epoch ms, local.
function clock(ms) {
    if (!ms) return ""
    var d = new Date(ms)
    function two(n) { return (n < 10 ? "0" : "") + n }
    return two(d.getHours()) + ":" + two(d.getMinutes())
}

// "3 d 4 h" / "4 h 10 m" since `since` (uptime).
function since(since, now, tr) {
    if (!since) return ""
    var min = Math.max(0, Math.floor((now - since) / 60000))
    var d = Math.floor(min / 1440), h = Math.floor((min % 1440) / 60), m = min % 60
    if (d > 0) return fill(tr("mod-screentime.ui.up.dh"), { d: d, h: h })
    return short(min * 60000, tr)
}

// The colour rank of `app`: 1..4 for the week's top four (Theme.dataColor), 0 for every other.
function rank(app, top) {
    var i = (top || []).indexOf(app)
    return i >= 0 && i < 4 ? i + 1 : 0
}

// The weekday's short name of a yyyy-mm-dd date, from the i18n list "Mon,Tue,…".
function weekday(date, tr) {
    var d = new Date(date + "T12:00:00")
    var names = String(tr("mod-screentime.ui.weekdays")).split(",")
    return names[(d.getDay() + 6) % 7] || ""
}

// "Thu 26 Nov" style through the i18n pattern ("{wd} {d} {mon}").
function dayName(date, tr) {
    var d = new Date(date + "T12:00:00")
    var months = String(tr("mod-screentime.ui.months")).split(",")
    return fill(tr("mod-screentime.ui.date"), { wd: weekday(date, tr), d: d.getDate(), mon: months[d.getMonth()] || "" })
}

// yyyy-mm-dd of a Date.
function iso(d) {
    function two(n) { return (n < 10 ? "0" : "") + n }
    return d.getFullYear() + "-" + two(d.getMonth() + 1) + "-" + two(d.getDate())
}

// The date `n` days from `date` (yyyy-mm-dd).
function shift(date, n) {
    var d = new Date(date + "T12:00:00")
    d.setDate(d.getDate() + n)
    return iso(d)
}

// A day's 24 hours as bars (one accent segment each).
function hourBars(day, tr) {
    var out = []
    var hours = (day && day.hours) || []
    for (var h = 0; h < 24; h++) {
        var ms = hours[h] || 0
        out.push({
            label: h % 6 === 0 ? String(h) : "",
            say: fill(tr("mod-screentime.ui.hour.say"), { h: h, t: spoken(ms, tr) }),
            total: ms,
            segs: ms > 0 ? [{ ms: ms, rank: 5 }] : []
        })
    }
    return out
}

// A week's seven days as bars stacked by its top apps, the rest on top.
function weekBars(week, tr) {
    var out = []
    var days = (week && week.days) || []
    for (var i = 0; i < days.length; i++) {
        var d = days[i]
        var segs = []
        for (var j = 0; j < (d.apps || []).length; j++) if (d.apps[j].ms > 0) segs.push({ ms: d.apps[j].ms, rank: j + 1 })
        if (d.rest_ms > 0) segs.push({ ms: d.rest_ms, rank: 0 })
        out.push({
            label: weekday(d.date, tr),
            say: fill(tr("mod-screentime.ui.day.say"), { day: dayName(d.date, tr), t: d.future ? tr("mod-screentime.ui.future") : spoken(d.total_ms, tr) }),
            total: d.total_ms || 0,
            segs: segs,
            future: d.future === true,
            date: d.date
        })
    }
    return out
}

// The change against before, as "12% less than last week" words key and number.
function change(pct) {
    if (pct === undefined || pct === null) return null
    if (pct === 0) return { key: "mod-screentime.ui.change.same", n: 0 }
    return { key: pct < 0 ? "mod-screentime.ui.change.less" : "mod-screentime.ui.change.more", n: Math.abs(pct) }
}
