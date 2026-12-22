local D = require("ui/daemon")
local L = require("ui/look")
local K = require("ui/kit")
local G = require("ui/mods")
local tr = D.tr
local Day = G.Day

local function hm(seconds) return G.hhmm(seconds * 1000) end
local function now() return os.time() end
local function ink(ev) return L.rgb(ev.color) or L.accent end
local function name(ev) return (ev.title or "") ~= "" and ev.title or tr("mod-calendar.untitled") end
local function running(ev) return not ev.all_day and ev.start <= now() and now() < ev["end"] end

-- What is on and what comes, each once, without whole days.
local function upcoming(d)
    local out, seen, today = {}, {}, Day.iso(G.today())
    for iso, list in d.days or {} do
        if iso >= today then
            for _, ev in list do
                local ahead = ev["end"] > now() or ev["end"] == ev.start and ev.start >= now()
                if not ev.all_day and ahead and not seen[ev.id] then
                    seen[ev.id] = true
                    out[#out + 1] = ev
                end
            end
        end
    end
    table.sort(out, function(a, b) return a.start < b.start end)
    return out
end
-- The event that runs, or the next one within the hour.
local function next_one(d)
    local list = upcoming(d)
    for _, ev in list do if running(ev) then return ev end end
    return list[1] and list[1].start - now() <= 3600 and list[1] or nil
end
local function away(ev) return math.max(math.ceil((ev.start - now()) / 60), 0) end
local function relative(ev)
    if running(ev) then return tr("mod-calendar.now_until", { time = hm(ev["end"]) }) end
    local min, on = away(ev), G.day_of(ev.start)
    if on == G.today() then return min < 60 and tr("mod-calendar.in_min", { n = min }) or tr("mod-calendar.in_h_min", { h = min // 60, n = min % 60 }) end
    if on == G.today() + 1 then return tr("mod-calendar.tomorrow_at", { time = hm(ev.start) }) end
    return G.weekday(on) .. " " .. hm(ev.start)
end
-- The time of an event as a day's list has it.
local function time(ev, on)
    local before, past = G.day_of(ev.start) < on, G.day_of(ev["end"] - 1) > on
    if ev.all_day or before and past then return tr("mod-calendar.all_day") end
    if before then return tr("mod-calendar.until", { time = hm(ev["end"]) }) end
    if past then return tr("mod-calendar.from", { time = hm(ev.start) }) end
    if ev["end"] <= ev.start then return hm(ev.start) end
    return hm(ev.start) .. "–" .. hm(ev["end"])
end
-- When an event is, in full.
local function span(ev)
    local last = ev.all_day and ev["end"] - 1 or ev["end"]
    local a, b = G.day_of(ev.start), G.day_of(last)
    local A, B = G.short_day(a), G.short_day(b)
    if ev.all_day then return (b <= a and A or A .. " – " .. B) .. " · " .. tr("mod-calendar.all_day") end
    if b <= a then return A .. " · " .. hm(ev.start) .. (ev["end"] > ev.start and "–" .. hm(ev["end"]) or "") end
    return A .. " " .. hm(ev.start) .. " – " .. B .. " " .. hm(ev["end"])
end
-- A calendar that cannot be read says so, with how old its copy is.
local function notes(s, d)
    for _, c in d.sources or {} do
        if c.state ~= "ready" and c.state ~= "loading" then
            local line = c.name .. ": " .. tr((c.reason or "") ~= "" and c.reason or "mod-calendar.state." .. c.state)
            if c.fetched_at then
                local old = now() - c.fetched_at
                local k, n = "d", math.round(old / 86400)
                if old < 3600 then k, n = "min", math.max(math.round(old / 60), 1) elseif old < 172800 then k, n = "h", math.round(old / 3600) end
                line ..= " · " .. tr("mod-calendar.copy_from", { age = tr("mod-calendar.age." .. k, { n = n }) })
            end
            s:para(line, { ts = L.caption, lines = 2, tink = (c.state == "error" or c.state == "missing") and L.error or L.dim })
        end
    end
end
-- The document's own state, when there is no list to show for it. True when that is all there is.
local function stands(s, d)
    if d.state == "none" then
        G.note(s, tr("mod-calendar.no_source"))
        s:line({ G.button("add", "mod-calendar.add", G.settings("mods.calendar.sources")) })
    elseif d.state == "error" then
        s:para(tr("mod-calendar.error.all"), { ts = L.label, tink = L.error })
        notes(s, d)
    elseif d.state == nil or d.state == "loading" then G.note(s, tr("mod-calendar.loading"))
    else return false end
    return true
end
local function dot(ev, h) return K.cell({ w = 4, h = h, fill = ink(ev), fa = 1, rad = 2 }) end

local C = {}
function C.glance()
    local d = G.own("calendar")
    G.minute()
    local ev = next_one(d)
    if not ev then return nil end
    local on = running(ev)
    local when = on and tr("mod-calendar.now") or tr("mod-calendar.min_short", { n = away(ev) })
    return {
        icon = "event", ink = L.accent, text = when .. " · " .. name(ev), press = G.go("calendar", "island.expand", { face = "clock" }),
        label = tr(on and "mod-calendar.a11y.widget_now" or "mod-calendar.a11y.widget", { title = name(ev), n = away(ev) }),
    }
end
function C.face(f)
    local d = G.own("calendar")
    G.minute()
    f.icon = "event"
    local ev = next_one(d)
    if ev then f.text = name(ev) .. " · " .. relative(ev) end
end
function C.peek()
    local d = G.own("calendar")
    G.minute()
    local out = {}
    for i, ev in upcoming(d) do if i <= 3 then out[i] = name(ev) .. " · " .. relative(ev) end end
    return out
end
function C.days()
    local out = {}
    for iso, list in G.own("calendar").days or {} do if #list > 0 then out[iso] = { n = #list, ink = ink(list[1]) } end end
    return out
end
function C.slot(slot, about)
    local on = Day.parse(about)
    if not on or slot ~= "clock.expanded.day" then return nil end
    return function(s)
        local d = G.own("calendar")
        G.minute()
        if stands(s, d) then return end
        local list = (d.days or {})[about] or {}
        local shown = G.state("calendar").open
        for _, ev in list do
            if ev.id == shown then
                s:line({ G.key("arrow_back", "mod-calendar.details.back", G.putting("calendar", { open = G.none })), K.text(name(ev), { ts = L.title, wt = L.medium, grow = true }) })
                for _, l in { { "schedule", span(ev) }, { "location_on", ev.location }, { "event_note", ev.description }, { "calendar_month", ev.calendar } } do
                    if (l[2] or "") ~= "" then
                        if K.wide(l[2], L.label) < s.w - 40 and not l[2]:find("\n") then s:line({ K.icon(l[1], { iink = L.dim, h = 22 }), K.text(l[2], { ts = L.label, h = 22, grow = true }) })
                        else s:para(l[2], { ts = L.label, lines = 8 }) end
                    end
                end
                return
            end
        end
        s:head(on == G.today() and tr("mod-calendar.title") or G.weekday(on) .. " " .. G.short_day(on))
        if #list == 0 then G.note(s, tr("mod-calendar.empty_day")) end
        for i, ev in list do
            if i > 6 then break end
            local past = ev["end"] <= now()
            s:line({ dot(ev, 32), K.cell({ t = name(ev), sub = time(ev, on), tink = past and L.dim or L.fg, sink = running(ev) and L.accent or L.dim, h = 38, grow = true, pad = 6, go = G.putting("calendar", { open = ev.id }) }) }, { gap = 4 })
        end
        if #list > 6 then G.note(s, tr("mod-calendar.more", { n = #list - 6 })) end
        notes(s, d)
    end
end
function C.desk() return function(s)
    local d = G.own("calendar")
    G.minute()
    local today = G.today()
    s:line({ K.text(tr("mod-calendar.title"), { ts = L.title, wt = L.bold, grow = true, h = 26 }), K.text(G.weekday(today) .. " " .. G.short_day(today), { ts = L.label, tink = L.dim, h = 26 }) })
    if stands(s, d) then return end
    local whole = {}
    for _, ev in (d.days or {})[Day.iso(today)] or {} do if ev.all_day then whole[#whole + 1] = K.cell({ t = name(ev), ts = L.caption, h = 22, hug = true, fill = L.mix(L.card_bg, ink(ev), 0.3), fa = 1 }) end end
    s:flow(whole)
    local list, before = upcoming(d), today
    if not list[1] or G.day_of(list[1].start) > today then G.note(s, tr("mod-calendar.nothing_else")) end
    for i, ev in list do
        if i > 5 then break end
        local on = math.max(G.day_of(ev.start), today)
        if on ~= before then
            before = on
            s:head(on == today + 1 and tr("mod-calendar.tomorrow") or G.weekday(on) .. " " .. G.short_day(on))
        end
        local hero = i == 1 and on == today
        local line = hero and relative(ev) or time(ev, on)
        if (ev.location or "") ~= "" then line ..= " · " .. ev.location end
        s:line({ dot(ev, hero and 38 or 32), K.cell({ t = name(ev), ts = hero and L.title or L.body, wt = hero and L.bold or L.medium, sub = line, sink = hero and L.accent or L.dim, h = hero and 44 or 38, grow = true, pad = 4 }) }, { gap = 6 })
    end
    notes(s, d)
end end
return C
