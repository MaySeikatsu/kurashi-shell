local D = require("ui/daemon")
local L = require("ui/look")
local K = require("ui/kit")
local G = require("ui/mods")
local tr = D.tr
local Day = G.Day

-- "1h 5m"
local function short(ms)
    local min = math.round(math.max(ms or 0, 0) / 60000)
    local h, m = min // 60, min % 60
    if min == 0 then return tr((ms or 0) > 0 and "mod-screentime.ui.dur.lt1" or "mod-screentime.ui.dur.zero") end
    return tr("mod-screentime.ui.dur." .. (h == 0 and "m" or m == 0 and "h" or "hm"), { h = h, m = m })
end
local function ago(ms)
    local min = math.max((D.now() - ms) // 60000, 0)
    if min >= 1440 then return tr("mod-screentime.ui.up.dh", { d = min // 1440, h = min % 1440 // 60 }) end
    return short(min * 60000)
end
local function nth(key, n)
    local i = 0
    for w in (tr(key) .. ","):gmatch("(.-),") do
        i += 1
        if i == n then return w end
    end
    return ""
end
local function weekday(iso)
    local d = Day.parse(iso or "")
    return d and nth("mod-screentime.ui.weekdays", Day.weekday(d) + 1) or ""
end
local function date(iso)
    local n = Day.parse(iso or "")
    if not n then return "" end
    local _, m, d = Day.date(n)
    return tr("mod-screentime.ui.date", { wd = weekday(iso), d = d, mon = nth("mod-screentime.ui.months", m) })
end
local function app(id) return id == "?" and tr("mod-screentime.ui.unnamed") or G.app_name(id) end
local function today(d) return d.today or {} end
local function show() return G.go("screentime", "screentime.show", { tab = "day" }) end
local function counting(d) return tr("mod-screentime.ui.state." .. ((d.state or "") ~= "" and d.state or "counting")) end

local C = { width = 480 }
function C.glance(at)
    local d = G.own("screentime")
    if not d.available then return { icon = "hourglass_top", dim = true, label = tr("mod-screentime.ui.off"), press = show() } end
    local of = d.glance == "app" and d.state == "counting" and (d.app or "") ~= "" and d.app or nil
    local ms = today(d).total_ms or 0
    if of then
        ms = 0
        for _, a in today(d).apps or {} do if a.app == of then ms = a.ms end end
    end
    local limit = ((d.limit or {}).daily_min or 0) * 60000
    local share = limit > 0 and (today(d).total_ms or 0) / limit or 0
    return {
        icon = d.state == "paused" and "pause_circle" or "hourglass_top", text = short(ms), press = show(), dim = d.state ~= "counting",
        lead = limit > 0 and K.ring(math.min(share, 1), L.icon + 4, { thick = 2.5, ink = share >= 1 and L.warning or L.accent, h = at.thick - 6 }) or nil,
        label = of and tr("mod-screentime.ui.glance.app", { app = app(of), t = short(ms) }) or tr("mod-screentime.ui.glance.total", { t = short(ms) }),
    }
end
function C.peek()
    local d = G.own("screentime")
    local out = { tr("mod-screentime.ui.glance.total", { t = short(today(d).total_ms) }) }
    if (d.avg7_ms or 0) > 0 then out[2] = tr("mod-screentime.ui.avg7", { t = short(d.avg7_ms) }) end
    for i, a in today(d).apps or {} do if i <= 4 then out[#out + 1] = app(a.app) .. " · " .. short(a.ms) end end
    local n = today(d).pickups or 0
    out[#out + 1] = n == 1 and tr("mod-screentime.ui.pickups.one") or tr("mod-screentime.ui.pickups", { n = n })
    return out
end
function C.days()
    local out = {}
    if D.set("mods.screentime.daymarks") ~= true then return out end
    for iso, min in G.own("screentime").daymarks or {} do out[iso] = { n = math.clamp(math.ceil(min / 160), 1, 3), ink = L.d1 } end
    return out
end

-- Which colour an app has: the week's four most used have one each.
local function ink_of(d, id)
    for i, a in (d.week or {}).top or {} do if i <= 4 and a == id then return G.data(i) end end
    return L.dim
end
local function row(s, d, a, most, limits)
    local st = G.state("screentime")
    local limit = (a.limit_min or 0) * 60000
    local over = limit > 0 and a.ms >= limit
    local id = a.app
    local pick = limits and id ~= "?"
    s:line({
        K.app(D, id == "?" and "" or id, app(id), 22, { h = 26 }),
        K.cell({ t = app(id), ts = L.label, value = limit > 0 and short(limit) or nil, vink = over and L.warning or L.dim, vs = L.caption, w = 170, h = 26, pad = 4, go = pick and G.putting("screentime", { open = st.open == id and G.none or id }) or nil }),
        K.meter(a.ms / math.max(most, 1), { ink = ink_of(d, id), h = 26 }),
        K.text(short(a.ms), { ts = L.label, w = 64, h = 26, al = 1 }),
    })
    if pick and st.open == id then
        local keys = { K.text(tr("mod-screentime.ui.limit"), { ts = L.caption, tink = L.dim, h = 28 }) }
        for _, min in { 0, 30, 60, 120 } do
            keys[#keys + 1] = K.chip(min == 0 and tr("mod-screentime.ui.limit.off") or short(min * 60000), (a.limit_min or 0) == min, G.go("screentime", "screentime.limit", { app = id, minutes = min }))
        end
        s:flow(keys, { x = 30 })
    end
end
local function list(s, d, day, limits)
    local apps = day.apps or {}
    if #apps == 0 then return G.note(s, tr("mod-screentime.ui.empty")) end
    for _, a in apps do row(s, d, a, apps[1].ms, limits) end
    if (day.others_ms or 0) > 0 then G.note(s, tr("mod-screentime.ui.others", { t = short(day.others_ms) }), { ts = L.caption }) end
end
-- A week's days as bars in the apps' colours, with the week's mean as a line.
local function bars(s, d, week, tall)
    local days = week.days or {}
    if #days == 0 then return end
    local most = math.max(week.avg_ms or 0, 60000)
    for _, x in days do most = math.max(most, x.total_ms or 0) end
    local step = s.w / #days
    local bw = math.min(step * 0.62, 40)
    local out = {}
    for i, x in days do
        local y = tall
        local function part(ms, ink, alpha)
            local h = (ms or 0) / most * tall
            if h < 0.5 then return end
            y -= h
            out[#out + 1] = ('<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" fill="%s" fill-opacity="%s"/>'):format((i - 0.5) * step - bw / 2, y, bw, h, L.hex(ink), alpha)
        end
        for k, a in x.apps or {} do part(a.ms, G.data(k), "1") end
        part(x.rest_ms, L.dim, "0.5")
    end
    if (week.avg_ms or 0) > 0 then out[#out + 1] = ('<rect y="%.1f" width="%d" height="1" fill="%s" fill-opacity="0.7"/>'):format(tall - week.avg_ms / most * tall, s.w, L.hex(L.dim)) end
    s:picture(K.svg(table.concat(out), math.ceil(s.w), tall), s.w, tall)
end
local function fetch(week, args)
    D.act(week and "screentime.week" or "screentime.day", args, function(ok, data)
        G.put("screentime", { [week and "past" or "other"] = ok and G.got(data, week and "week" or "day") or {} })
    end)
end
local function turn(week, to)
    return function()
        if week then
            G.put("screentime", { offset = to })
            if to ~= 0 then fetch(true, { offset = to }) end
        else
            G.put("screentime", { date = to or G.none, other = {}, week = false })
            if to then fetch(false, { date = to }) end
        end
    end
end
local function step(s, name, back, on)
    s:line({ G.key("chevron_left", "mod-screentime.ui.earlier", back, { side = 28, off = not back }), K.text(name, { wt = L.medium, grow = true, al = 0.5, h = 28 }), G.key("chevron_right", "mod-screentime.ui.later", on, { side = 28, off = not on }) })
end
local function figures(s, items)
    local list = {}
    for _, f in items do list[#list + 1] = { value = f[1], label = tr("mod-screentime.ui." .. f[2]) } end
    G.facts(s, list, 4)
end

local seen
function C.panel(s)
    local d = G.own("screentime")
    if not d.available then
        s:title(tr("mod-screentime.ui.name"))
        return G.note(s, tr("mod-screentime.ui.off"))
    end
    local st = G.state("screentime")
    local t = today(d)
    -- (what an action asked for shows once)
    local view = d.view or {}
    if seen ~= view.seq then
        seen = view.seq
        st.week, st.offset, st.date = view.tab == "week", 0, view.date ~= t.date and (view.date or "") ~= "" and view.date or nil
        if st.date and not st.week then fetch(false, { date = st.date }) end
    end
    local paused, hidden = d.state == "paused", d.hidden == "manual"
    s:title(tr("mod-screentime.ui.name"), nil,
        G.key(paused and "play_arrow" or "pause", paused and "mod-screentime.ui.resume" or "mod-screentime.action.pause", G.go("screentime", "screentime.pause")),
        G.key(hidden and "visibility" or "visibility_off", hidden and "mod-screentime.ui.show_names" or "mod-screentime.action.privacy", G.go("screentime", "screentime.privacy")),
        G.key("settings", "mod-screentime.ui.settings", G.settings("mods.screentime.daily_limit")))
    local line = counting(d)
    if d.state == "counting" and (d.app or "") ~= "" then line ..= " · " .. app(d.app) end
    if d.awake then line ..= " · " .. tr("mod-screentime.ui.awake_now") end
    local avg = (d.avg7_ms or 0) > 0 and tr("mod-screentime.ui.avg7", { t = short(d.avg7_ms) }) or nil
    s:line({ K.text(short(t.total_ms), { ts = L.display * 1.2, wt = L.bold, h = 52 }), K.cell({ t = avg or line, sub = avg and line or nil, ts = L.label, tink = L.dim, h = 52, grow = true }) }, { gap = L.md })
    local notes = {}
    for _, n in d.notes or {} do notes[#notes + 1] = n end
    if (d.history or {}).error then notes[#notes + 1] = "history" end
    if (d.hidden or "") ~= "" then notes[#notes + 1] = "hidden." .. d.hidden end
    for _, n in notes do G.note(s, tr("mod-screentime.ui.note." .. n)) end
    s:line(G.tabs({ { false, "mod-screentime.ui.tab.day" }, { true, "mod-screentime.ui.tab.week" } }, st.week == true, function(w) G.put("screentime", { week = w }) end))
    local first = (d.history or {}).first or ""
    if st.week then
        local offset = st.offset or 0
        local w = offset == 0 and d.week or st.past or {}
        step(s, tr("mod-screentime.ui.week_of", { from = date(w.from), to = date(w.to) }), (w.from or "") > first and w.from and turn(true, offset - 1), offset < 0 and turn(true, offset + 1))
        bars(s, d, w, 96)
        local names = {}
        for i, x in w.days or {} do
            local iso = x.date
            names[i] = K.button(weekday(iso), not x.future and turn(false, iso ~= t.date and iso or nil) or nil, { w = s.w / #w.days - 2, h = 24, ts = L.caption, tink = L.dim, fa = 0, pad = 0, label = date(iso) .. ": " .. short(x.total_ms) })
        end
        s:line(names, { gap = 2 })
        figures(s, { { short(w.total_ms), "fig.total" }, { short(w.avg_ms), "fig.avg" } })
        if w.change_pct then G.note(s, tr("mod-screentime.ui.change." .. (w.change_pct == 0 and "same" or w.change_pct < 0 and "less" or "more"), { n = G.num(math.abs(w.change_pct)) })) end
        list(s, d, w, false)
    else
        local here = st.date or t.date or ""
        local day = st.date and (st.other or {}) or t
        local n = Day.parse(here)
        step(s, st.date and date(here) or tr("mod-screentime.ui.today"), n and here > first and turn(false, Day.iso(n - 1)), st.date and n and turn(false, Day.iso(n + 1) ~= t.date and Day.iso(n + 1) or nil))
        if st.date then G.note(s, tr("mod-screentime.ui.day_total", { t = short(day.total_ms) })) end
        local hours = {}
        for i = 1, 24 do hours[i] = (day.hours or {})[i] or 0 end
        G.bars(s, hours, nil, 64, L.accent, nil, 60 * 60000)
        s:line({ K.text("0", { ts = L.caption, tink = L.dim, w = s.w / 4, h = 14 }), K.text("6", { ts = L.caption, tink = L.dim, w = s.w / 4, h = 14 }), K.text("12", { ts = L.caption, tink = L.dim, w = s.w / 4, h = 14 }), K.text("18", { ts = L.caption, tink = L.dim, w = s.w / 4, h = 14 }) }, { gap = 0 })
        local f = { { tostring(day.pickups or 0), "fig.pickups" }, { tostring(day.unlocks or 0), "fig.unlocks" } }
        if day.first_ms then f[#f + 1] = { G.hhmm(day.first_ms), "fig.first" } end
        if day.last_ms then f[#f + 1] = { G.hhmm(day.last_ms), "fig.last" } end
        for _, k in { "longest", "awake", "bare" } do if (day[k .. "_ms"] or 0) > 0 then f[#f + 1] = { short(day[k .. "_ms"]), "fig." .. k } end end
        if (day.private_ms or 0) > 0 then f[#f + 1] = { short(day.private_ms), "private" } end
        figures(s, f)
        list(s, d, day, true)
    end
    local parts, up = {}, d.uptime or {}
    if up.boot_ms then parts[1] = tr("mod-screentime.ui.up", { t = ago(up.boot_ms) }) end
    if up.session_ms then parts[#parts + 1] = tr("mod-screentime.ui.session", { t = ago(up.session_ms) }) end
    local keep = (d.history or {}).keep_days or 0
    parts[#parts + 1] = keep > 0 and tr("mod-screentime.ui.kept", { n = keep }) or tr("mod-screentime.ui.kept_all")
    G.note(s, table.concat(parts, " · "), { ts = L.caption })
    if st.forget then
        G.sure(s, tr("mod-screentime.action.forget"), tr("mod-screentime.ui.forget_sure"), tr("mod-screentime.ui.keep"), function()
            G.ask("screentime", "screentime.forget")
            G.put("screentime", { forget = G.none })
        end, G.putting("screentime", { forget = G.none }))
    else
        s:line({
            G.button("download", "mod-screentime.ui.export", function()
                D.act("screentime.export", { format = "csv" }, function(ok, data) G.put("screentime", { saved = ok and tr("mod-screentime.ui.exported", { path = G.got(data, "path") or "" }) or G.refusal(data, "quick.options.refused") }) end)
            end),
            G.button("delete", "mod-screentime.ui.forget", G.putting("screentime", { forget = true })),
        })
    end
    if st.saved then G.note(s, st.saved, { ts = L.caption }) end
end
function C.desk()
    local d = G.own("screentime")
    if not d.available or (today(d).total_ms or 0) <= 0 and ((d.week or {}).total_ms or 0) <= 0 then return nil end
    return function(s)
        s:line({ K.cell({ t = tr("mod-screentime.ui.name"), ts = L.title, wt = L.bold, h = 26, grow = true, pad = 0, value = counting(d), go = show() }) })
        s:line({ K.text(short(today(d).total_ms), { ts = L.display, wt = L.bold, h = 40 }) })
        bars(s, d, d.week or {}, 48)
        for i, a in today(d).apps or {} do if i <= 3 then row(s, d, a, today(d).apps[1].ms, false) end end
    end
end
return C
