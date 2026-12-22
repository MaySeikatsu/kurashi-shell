-- Health: the figures of a watch, by day, night, training and week; what the daemon says to it on the island.
local G = require("ui/mods")
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local tr = D.tr
local C = { width = 560 }

local DOTS = "•••"
local function k(part, values) return tr("mod-health." .. part, values) end
local function go(action, args) return G.go("health", action, args) end
local function docs()
    local d, live = G.own("health"), G.own("health.live")
    return d, live, (live.privacy or {}).hidden == true
end
local SYMBOL = {
    hr = "favorite", resting_hr = "ecg_heart", body_battery = "battery_charging_full", stress = "psychology", sleep_score = "bedtime", sleep_duration = "bedtime", steps = "footprint", vo2max = "sprint", spo2 = "water_drop",
    respiration = "air", training_status = "exercise", last_activity = "directions_run",
}
local HUE = { hr = 4, resting_hr = 4, stress = 3, body_battery = 2, steps = 2, vo2max = 2, training_status = 2, last_activity = 2 }
local function hue(id) return G.data(HUE[id] or 1) end
local function group(v)
    local s, out = ("%.0f"):format(math.abs(v)), ""
    for i = 1, #s do out ..= (i > 1 and (#s - i + 1) % 3 == 0 and "\u{202f}" or "") .. s:sub(i, i) end
    return out
end
local function num(v) return v == nil and "—" or v == math.floor(v) and ("%d"):format(v) or ("%.1f"):format(v) end
local function long(min)
    local m = math.round(math.max(min or 0, 0))
    return m < 60 and k("ui.dur.m", { m = m }) or k("ui.dur.hm", { h = m // 60, m = m % 60 })
end
local function clock(sec)
    local t = math.round(math.max(sec or 0, 0))
    return t >= 3600 and ("%d:%02d:%02d"):format(t // 3600, t // 60 % 60, t % 60) or ("%d:%02d"):format(t // 60, t % 60)
end
local function minutes(v)
    local m = math.round(math.max(v or 0, 0))
    return ("%02d:%02d"):format(m // 60 % 24, m % 60)
end
local function date(n)
    local y, m, day = G.Day.date(n)
    return k(y == tonumber(os.date("%Y")) and "ui.date" or "ui.date.year", { d = day, month = k("ui.month." .. m), year = y })
end
local function date_of(iso)
    local n = G.Day.parse(iso or "")
    return n and date(n) or ""
end
local function ago(ms)
    if (ms or 0) <= 0 then return "" end
    local min = math.max((D.now() - ms) // 60000, 0)
    if min == 0 then return k("ui.age.now") end
    if min < 60 then return k("ui.age.min", { n = min }) end
    if min < 720 then return k("ui.age.h", { n = min // 60 }) end
    local on = G.day_of(ms / 1000)
    local back = G.today() - on
    if back == 0 then return k("ui.age.today", { time = G.hhmm(ms) }) end
    if back == 1 then return k("ui.age.yesterday", { time = G.hhmm(ms) }) end
    return date(on)
end

-- ── a figure ────────────────────────────────────────────────────────────

-- Its own document; a running heart rate comes from the watch itself.
local function metric(id, d, live)
    local l = live.live or {}
    if id == "hr" and l.on then return l.state == "on" and { v = l.hr, zone = l.zone, at_ms = l.at_ms } or {} end
    return (d.metrics or {})[id] or {}
end
local function value(id, m)
    local v = m.v
    if v == nil then return "—" end
    if id == "sleep_duration" then return ("%d:%02d"):format(v // 60, v % 60) end
    if id == "steps" then return group(v) end
    if id == "vo2max" or id == "respiration" then return ("%.1f"):format(v) end
    if id == "training_status" then return k("ui.training." .. v) end
    if id == "last_activity" then return k("ui.kind." .. v) end
    return num(v)
end
local UNIT = { hr = "bpm", resting_hr = "bpm", hrv = "ms", spo2 = "pct", respiration = "brpm", sleep_duration = "h", vo2max = "vo2" }
local function unit(id) return UNIT[id] and k("ui.unit." .. UNIT[id]) or "" end
local function zone(n) return (n or 0) > 0 and k("ui.zone", { n = math.floor(n) }) or k("ui.zone.rest") end
local BAND = { stress = "stress", body_battery = "battery", sleep_score = "sleep" }
local function word(id, m)
    if BAND[id] then return (m.band or "") ~= "" and k("band." .. BAND[id] .. "." .. m.band) or "" end
    if id == "hrv" and m.status then return k("hrv." .. m.status) end
    if id == "hr" and m.zone then return zone(m.zone) end
    if id == "steps" and (m.goal or 0) > 0 then return k("ui.of_goal", { pct = math.round(100 * (m.v or 0) / m.goal) }) end
    if id == "last_activity" and (m.distance_m or 0) > 0 then return k("ui.km", { km = ("%.1f"):format(m.distance_m / 1000) }) end
    return ""
end
local function share(id, m)
    if not m.v then return nil end
    if id == "body_battery" or id == "stress" or id == "sleep_score" then return m.v / 100 end
    if id == "steps" and (m.goal or 0) > 0 then return m.v / m.goal end
    if id == "hr" and m.zone then return math.max(m.zone / 5, 0.08) end
    return id == "sleep_duration" and m.v / 540 or nil
end
-- Pairs of a minute and a value over a day, or plain values, as an even row of samples.
local function samples(list, most)
    list = list or {}
    if not most or type(list[1]) ~= "table" then
        local out = {}
        for i, v in list do out[i] = type(v) == "number" and v or false end
        return out
    end
    local n, out = 96, {}
    for i = 1, n do out[i] = false end
    for _, p in list do if type(p[2]) == "number" then out[math.min(math.floor(p[1] / most * n) + 1, n)] = p[2] end end
    -- (what lies between two near samples is on their line)
    local last = nil
    for i = 1, n do
        if out[i] then
            if last and i - last <= 8 then for j = last + 1, i - 1 do out[j] = out[last] + (out[i] - out[last]) * (j - last) / (i - last) end end
            last = i
        end
    end
    return out
end
local function known(values)
    local n, low, high, last = 0, math.huge, -math.huge, nil
    for _, v in values do if v then n, low, high, last = n + 1, math.min(low, v), math.max(high, v), v end end
    return n, low, high, last
end
local function trace(s, values, tall, ink, w)
    local n, low, high = known(values)
    if n < 2 then return end
    local pad = math.max((high - low) * 0.08, 0.5)
    G.graph(s, { { values = values, ink = ink, n = #values } }, tall, low - pad, high + pad, { w = w })
end
local IN_DAY = { hr = true, stress = true, body_battery = true, steps = true }
local function series(id, d)
    if IN_DAY[id] then return samples((d.today or {})[id], 1440) end
    local t = d.trends or {}
    return id == "sleep_duration" and samples(t.sleep_hours) or samples(t[id])
end
-- The figures, some in a row: the name, the value, what it means, how much of its scale.
local function figures(s, ids, d, live, n)
    for i = 1, #ids, n do
        local top, bars = {}, {}
        for j = i, i + n - 1 do
            local id = ids[j]
            if not id then
                top[#top + 1], bars[#bars + 1] = K.space(), K.space()
                continue
            end
            local m = metric(id, d, live)
            local words = m.v == nil and k("ui.no_data") or m.stale and k("ui.from", { age = ago(m.at_ms) }) or word(id, m)
            local u = unit(id)
            top[#top + 1] = K.cell({
                icon = SYMBOL[id] or "monitor_heart", iink = hue(id), t = value(id, m) .. (u ~= "" and m.v ~= nil and " " .. u or ""), ts = L.title, wt = L.bold, sub = k("metric." .. id) .. (words ~= "" and " · " .. words or ""), h = 46, grow = true, pad = 0,
            })
            local part = share(id, m)
            bars[#bars + 1] = part and K.meter(part, { ink = hue(id), thick = 3, h = 6 }) or K.space()
        end
        s:line(top)
        s:line(bars)
        s:gapped(4)
    end
end
-- A sentence the daemon found worth saying, with its values in the user's words.
local function sentence(n)
    local values = {}
    for name, v in n.a or {} do
        if name == "band" then values[name] = k("band." .. (n.k:find("battery") and "battery" or n.k:find("stress") and "stress" or "sleep") .. "." .. v)
        elseif name == "weekday" then values[name] = k("ui.weekday." .. v)
        elseif name == "what" then values[name] = k("ui.what." .. v)
        elseif name == "steps" then values[name] = group(v)
        else values[name] = type(v) == "number" and num(v) or v end
    end
    return tr(n.k, values)
end
local function notes(s, list)
    for _, n in list or {} do s:para("• " .. sentence(n), { ts = L.label }) end
end
local function head(s, name, aside)
    s:line({ K.text(k(name), { ts = L.label, wt = L.medium, tink = L.dim, h = 20, grow = true }), K.text(aside or "", { ts = L.caption, tink = L.dim, h = 20 }) }, { top = 6 })
end
local function live_row(s, live, hide)
    local l = live.live or {}
    local st = l.state or "off"
    local on = st == "on"
    local words = on and k("ui.unit.bpm") .. " · " .. zone(l.zone) or st == "pending" and tr(l.reason or "mod-health.source.pending") or k("ui.live.state." .. st)
    s:line({
        K.cell({ icon = "favorite", filled = on, iink = on and G.data(4) or L.dim, t = on and (hide and DOTS or tostring(l.hr or "—")) or "—", ts = L.title, wt = L.bold, sub = words, h = 44, grow = true, pad = 0 }),
        K.switch(l.on == true, go("health.live", { on = not l.on }), { label = k("action.live") }),
    })
    if on and not hide then trace(s, samples(l.beats), 32, G.data(4)) end
end

-- ── the bar, the island, the tile ───────────────────────────────────────

local function mode(live)
    return (live.breath or {}).active and "breath" or (live.brk or {}).due and "break" or (live.brief or {}).due and "brief" or (live.walk or {}).due and "walk" or (live.winddown or {}).due and "winddown" or "live"
end
-- Where a guided breath is: the phase, its seconds left, the round, and how full the disc is.
local function breath(b)
    local phases = #(b.phases or {}) > 0 and b.phases or { 5, 0, 6, 0 }
    local rounds, cycle = b.rounds or 6, 0
    for _, p in phases do cycle += p end
    local t = math.max((D.clock() - (b.started_ms or 0)) / 1000, 0)
    local round = cycle > 0 and t // cycle or rounds
    if round >= rounds then return { phase = 3, left = 0, round = rounds, done = true, fill = 0 } end
    local x = t - round * cycle
    for i, len in phases do
        if len > 0 and x < len then
            local e = 0.5 - 0.5 * math.cos(math.pi * x / len)
            return { phase = i - 1, left = math.ceil(len - x), round = round + 1, fill = ({ e, 1, 1 - e, 0 })[i] or 0 }
        end
        x -= len
    end
    return { phase = 0, left = 0, round = round + 1, fill = 0 }
end
local function phase(b) return b.done and k("ui.breath.done") or k("ui.breath.phase." .. b.phase) end
function C.glance()
    local d, live, hide = docs()
    local ids = d.glance or {}
    local name = k("ui.name")
    if not d.available or #ids == 0 then return { icon = "monitor_heart", dim = not d.available, label = name, press = G.open("health") } end
    local leads, said = {}, { name }
    for i, id in ids do
        if i > 3 then break end
        local m = metric(id, d, live)
        local t = hide and DOTS or value(id, m)
        said[#said + 1] = hide and k("ui.a11y.hidden", { name = k("metric." .. id) }) or k("metric." .. id) .. " " .. t .. " " .. unit(id)
        leads[i] = K.cell({ icon = SYMBOL[id] or "monitor_heart", iink = hue(id), t = t, tink = m.stale and L.dim or L.bar_fg, h = 26, pad = 4, near = 4, hug = true, rad = L.r_sm })
    end
    -- (invented figures are marked wherever they show)
    if d.demo then
        said[#said + 1] = k("ui.demo")
        leads[#leads + 1] = K.cell({ w = 6, h = 6, rad = 1, line = L.dim })
    end
    return { leads = leads, label = table.concat(said, ", "), press = G.open("health") }
end
function C.face(f)
    local _, live, hide = docs()
    local m = mode(live)
    if m == "breath" then
        local b = breath(live.breath)
        D.tick(math.max(b.left - 1, 0) * 1000 + 120)
        f.icon, f.text = "self_improvement", phase(b)
    elseif m == "break" then f.icon, f.text = "self_improvement", k("ui.face.break." .. (live.brk.signal or "stress"), { minutes = live.brk.minutes or 0 })
    elseif m == "brief" then
        local score = (live.brief.sleep or {}).score
        f.icon, f.text = "wb_twilight", score and not hide and k("ui.face.brief", { score = score }) or k("ui.face.brief.plain")
    elseif m == "walk" then f.icon, f.text = "directions_walk", k("ui.face.walk", { steps = hide and DOTS or group(live.walk.steps or 0) })
    elseif m == "winddown" then f.icon, f.text = "bedtime", k("ui.face.winddown", { lead = live.winddown.lead_min or 0 })
    else
        local l = live.live or {}
        f.icon = "favorite"
        if l.state == "on" then f.text = hide and DOTS or tostring(l.hr or "") elseif l.state and l.state ~= "off" then f.text = k("ui.live.state." .. l.state) end
    end
end
function C.tile()
    local _, live, hide = docs()
    local l = live.live or {}
    local on = l.on == true
    return { icon = "favorite", label = k("action.live"), on = on, press = go("health.live", { on = not on }), page = G.open("health"),
        line = l.state == "on" and (hide and DOTS or k("ui.tile.bpm", { n = l.hr or 0 })) or k("ui.live.state." .. (l.state or "off")) }
end
function C.peek()
    local d, live, hide = docs()
    if hide then return { k("ui.hidden") } end
    local out = {}
    for _, id in d.card or {} do
        local m = metric(id, d, live)
        local w = word(id, m)
        out[#out + 1] = k("metric." .. id) .. " " .. value(id, m) .. (w ~= "" and " · " .. w or "")
    end
    local synced = k("ui.synced", { age = ago((d.source or {}).synced_ms) })
    out[#out + 1] = d.demo and k("ui.demo") .. " · " .. synced or synced
    return out
end
function C.days()
    local d, _, hide = docs()
    if hide or D.set("mods.health.daymarks") ~= true then return {} end
    local out = {}
    for iso, m in d.daymarks or {} do out[iso] = { n = 1, ink = m.band == "poor" and L.warning or m.band == "fair" and L.mix(G.data(1), L.popup_bg, 0.5) or G.data(1) } end
    return out
end
function C.desk()
    local d, live, hide = docs()
    if not d.available or hide then return nil end
    return function(s)
        local src = d.source or {}
        local status = src.state == "loading" and k("ui.state.loading") or src.state == "error" and k("ui.state.error.short") or ago(src.synced_ms)
        s:line({
            K.cell({ t = k("ui.name"), ts = L.title, wt = L.bold, h = 28, grow = true, pad = 0, go = G.open("health"), value = d.demo and k("ui.demo") .. " · " .. status or status, vink = src.state == "error" and L.error or L.dim, vs = L.caption }),
        })
        figures(s, d.card or {}, d, live, 2)
    end
end

-- ── the island's cards ──────────────────────────────────────────────────

function C.expanded(s)
    local _, live, hide = docs()
    local m = mode(live)
    local timer = G.enabled("timer")
    local keys = {}
    local function key(label, on, primary) keys[#keys + 1] = G.button("", "mod-health." .. label, on, primary) end
    local breathe = go("health.breath.start", { pattern = "even", rounds = 6 })
    if m == "breath" then
        local b = breath(live.breath)
        D.tick(250)
        s:line({ K.space(), K.ring(b.fill, 132, { thick = 10, ink = G.data(1), t = b.left > 0 and tostring(b.left) or "", ts = L.display }), K.space() })
        s:line({ K.text(phase(b), { ts = L.title, wt = L.medium, w = s.w, al = 0.5 }) })
        s:line({ K.text(k("ui.breath.round", { n = b.round, of = live.breath.rounds or 6 }), { ts = L.label, tink = L.dim, w = s.w, al = 0.5 }) })
        key("action.breath_stop", go("health.breath.stop"))
    elseif m == "break" then
        local b = live.brk
        s:title(k("notice.break_stress.title"))
        s:para(k("ui.break." .. (b.signal or "stress"), { minutes = num(b.minutes), value = hide and DOTS or num(b.value), resting = num(b.resting) }))
        if b.next_free_ms then G.note(s, k("ui.break.next_free", { time = G.hhmm(b.next_free_ms) })) end
        key("notice.break_stress.breathe", breathe, true)
        if timer then key("notice.break_stress.pause", go("health.break.pause")) end
        key("notice.break_stress.later", go("health.break.snooze", { minutes = 60 }))
        key("notice.break_stress.off", go("health.break.off"))
    elseif m == "brief" then
        local b = live.brief
        s:title(k("ui.brief.title"))
        local function line(icon, words) s:line({ K.icon(icon, { iink = L.accent, h = 26 }), K.text(words, { h = 26, grow = true }) }) end
        if (b.sleep or {}).score then line("bedtime", hide and DOTS or k("ui.brief.sleep", { score = num(b.sleep.score), band = k("band.sleep." .. b.sleep.band), time = long(b.sleep.asleep_min) })) end
        if (b.hrv or {}).last then line("monitor_heart", hide and DOTS or k("ui.brief.hrv", { v = num(b.hrv.last), status = k("hrv." .. b.hrv.status) })) end
        if (b.battery or {}).v then line("battery_charging_full", hide and DOTS or k("ui.brief.battery", { v = num(b.battery.v), band = k("band.battery." .. b.battery.band) })) end
        if (b.weather or {}).temp then line("partly_cloudy_day", k("ui.brief.weather", { temp = math.round(b.weather.temp), unit = b.weather.units == "imperial" and "°F" or "°C", what = tr("mod-weather.condition." .. b.weather.code) })) end
        if (b.event or {}).title then line("event", k("ui.brief.event", { time = G.hhmm(b.event.start_ms), title = b.event.title })) end
        if (b.note or {}).k and not hide then notes(s, { b.note }) end
        key("ui.brief.dismiss", go("health.brief.dismiss"), true)
        key("ui.open", go("health.show", { tab = "today" }))
    elseif m == "walk" then
        local w = live.walk
        local steps = hide and DOTS or group(w.steps or 0)
        s:title(k("notice.walk.title"))
        s:para(w.dry_until_min and k("ui.walk.dry", { ["until"] = minutes(w.dry_until_min), steps = steps }) or k("ui.walk.plain", { steps = steps }))
        if timer then key("notice.walk.go", go("health.walk.go"), true) end
        key("notice.walk.dismiss", go("health.walk.dismiss"))
    elseif m == "winddown" then
        local w = live.winddown
        s:title(k("notice.winddown.title", { lead = num(w.lead_min) }))
        s:para(k("notice.winddown.body", { bedtime = w.bedtime or "" }))
        if not w.warm_light then key("notice.winddown.warm", go("health.winddown.warm"), true) end
        key("notice.winddown.dismiss", go("health.winddown.dismiss"))
    else
        key("ui.open", go("health.show", { tab = "today" }))
        key("action.breath", breathe)
    end
    local after_it = (live.breath or {}).last or {}
    if m ~= "breath" and (after_it.hr_from or 0) > 0 and (after_it.hr_to or 0) > 0 and not hide then G.note(s, k("ui.breath.after", { from = num(after_it.hr_from), to = num(after_it.hr_to) })) end
    s:flow(keys, { gap = L.sm })
    s:rule()
    live_row(s, live, hide)
end

-- ── the card ────────────────────────────────────────────────────────────

local function dot(label, ink) return K.cell({ icon = "fiber_manual_record", filled = true, is = 9, iink = ink, t = label, ts = L.caption, tink = L.dim, hug = true, h = 18, pad = 0, near = 4 }) end
local function ribbon(s, d)
    local t = d.today or {}
    local w = s.w
    G.graph(s, {
        { values = samples(t.stress, 1440), ink = G.data(3), n = 96 }, { values = samples(t.body_battery, 1440), ink = G.data(2), n = 96 },
    }, 48, 0, 100)
    local out = { ('<rect width="%d" height="12" rx="4" fill="%s"/>'):format(w, L.hex(L.track)) }
    local function part(a, b, ink, o) out[#out + 1] = ('<rect x="%.1f" width="%.1f" height="12" rx="3" fill="%s" fill-opacity="%s"/>'):format(a / 1440 * w, math.max((b - a) / 1440 * w, 1), L.hex(ink), o or "1") end
    if t.wake_min then part(0, t.wake_min, G.data(1)) end
    for _, p in t.busy or {} do part(p[1], p[2], L.dim, "0.6") end
    part(os.date("*t").hour * 60 + os.date("*t").min, os.date("*t").hour * 60 + os.date("*t").min + 3, L.fg)
    s:picture(K.svg(table.concat(out), math.ceil(w), 12), w, 12)
    local hours = {}
    for i, h in { "0", "6", "12", "18", "24" } do hours[i] = K.text(h, { ts = L.caption, tink = L.dim, h = 14, w = i < 5 and (w - 16) / 4 or 16 }) end
    s:line(hours, { gap = 0 })
    s:flow({ dot(k("ui.ribbon.sleep"), G.data(1)), dot(k("ui.ribbon.busy"), L.dim), dot(k("ui.ribbon.stress"), G.data(3)), dot(k("ui.ribbon.battery"), G.data(2)) }, { gap = L.md or L.sm })
end
local TAB = {}
function TAB.today(s, d, live)
    ribbon(s, d)
    s:gapped(6)
    figures(s, d.card or {}, d, live, 3)
    local list = (d.today or {}).notes or {}
    if #list > 0 then
        head(s, "ui.notes.today")
        notes(s, list)
    end
    local l = live.live or {}
    head(s, "action.live", l.why == "hours" and #(l.hours or {}) == 2 and k("ui.live.hours", { from = minutes(l.hours[1]), to = minutes(l.hours[2]) }) or "")
    live_row(s, live, false)
end
-- Bars for days or nights: a value over each, its name under it.
local function days(s, values, names, ink)
    local over, plain = {}, {}
    for i, v in values do
        plain[i] = v or 0
        over[i] = K.text(v and num(v) or "—", { ts = L.caption, w = s.w / #values, h = 16, al = 0.5 })
    end
    if #plain == 0 then return end
    s:line(over, { gap = 0 })
    G.bars(s, plain, names, 48, ink, nil, 100)
end
function TAB.sleep(s, d, live)
    local z = d.sleep
    if not z then return G.note(s, k("ui.no_sleep")) end
    local ink = G.data(1)
    s:line({
        K.text(tostring(z.score or "—"), { ts = L.display * 1.4, wt = L.bold, h = 52 }),
        K.cell({ t = k("band.sleep." .. (z.band or "fair")), ts = L.title, wt = L.medium, tink = ink, sub = k("ui.sleep.line", { time = long(z.asleep_min), from = G.hhmm(z.start_ms or 0), to = G.hhmm(z.end_ms or 0) }), h = 52, grow = true }),
    })
    -- The night on four lanes.
    local color = { awake = G.data(3), rem = G.data(2), light = L.mix(ink, L.popup_bg, 0.4), deep = ink }
    local stages = z.stages or {}
    local all = math.max(#stages > 0 and stages[#stages][3] or 1, 1)
    local w = s.w - 64
    for _, kind in { "awake", "rem", "light", "deep" } do
        local out = { ('<rect width="%d" height="14" rx="3" fill="%s" fill-opacity="0.6"/>'):format(w, L.hex(L.track)) }
        for _, p in stages do if p[1] == kind then out[#out + 1] = ('<rect x="%.1f" width="%.1f" height="14" rx="3" fill="%s"/>'):format(p[2] / all * w, math.max((p[3] - p[2]) / all * w, 1), L.hex(color[kind])) end end
        s:line({ K.text(k("ui.stage." .. kind), { ts = L.caption, tink = L.dim, w = 56, h = 16 }) })
        s.h -= 16 + s.gap
        s.rows[#s.rows].h = 0
        s:picture(K.svg(table.concat(out), math.ceil(w), 14), w, 14, { x = 64 })
    end
    local total, facts = 0, {}
    for _, kind in { "deep", "light", "rem", "awake" } do total += (z.totals or {})[kind] or 0 end
    for i, kind in { "deep", "light", "rem", "awake" } do
        local min = (z.totals or {})[kind] or 0
        facts[i] = { value = long(min), label = k("ui.stage." .. kind), word = ("%d %%"):format(math.round(100 * min / math.max(total, 1))), ink = color[kind] }
    end
    s:gapped(4)
    G.facts(s, facts, 4)
    local nights = z.week or {}
    if #nights > 0 then
        head(s, "ui.sleep.week")
        local values, names = {}, {}
        for i, v in nights do values[i], names[i] = type(v) == "number" and v or false, G.weekday(G.today() - (#nights - i)) end
        days(s, values, names, ink)
    end
    s:gapped(4)
    figures(s, { "resting_hr", "spo2", "respiration" }, d, live, 3)
end
local function zone_ink(z) return z == 0 and L.dim or z >= 5 and L.error or G.data(z) end
local function zone_of(zones, bpm)
    local n = 0
    for i = 1, 5 do if zones[i] and bpm >= zones[i] then n += 1 end end
    return n
end
local KIND = { run = "directions_run", ride = "directions_bike" }
local function km(m) return (m >= 10000 and "%.1f" or "%.2f"):format(m / 1000) end
function TAB.training(s, d, _, st)
    local t = d.training
    if t then
        local delta = t.vo2max_delta and k("ui.vo2." .. (t.vo2max_delta > 0 and "up" or t.vo2max_delta < 0 and "down" or "same"), { d = ("%.1f"):format(math.abs(t.vo2max_delta)) }) or ""
        local rest = k("ui.recovered")
        if (t.recovery_until_ms or 0) > D.now() then
            local on = G.day_of(t.recovery_until_ms / 1000)
            rest = k("ui.recovery", { when = (on ~= G.today() and G.weekday(on) .. " " or "") .. G.hhmm(t.recovery_until_ms) })
        end
        G.facts(s, {
            { value = t.vo2max and ("%.1f"):format(t.vo2max) or "—", label = k("metric.vo2max"), word = delta }, { value = t.status and k("ui.training." .. t.status) or "—", label = k("metric.training_status"), word = rest },
        }, 2)
        trace(s, samples(t.vo2_series), 32, G.data(2))
    end
    local list = d.activities or {}
    head(s, "ui.activities", #list > 0 and tostring(#list) or "")
    if #list == 0 then return G.note(s, k("ui.no_activities")) end
    local u = { km = k("ui.unit.km"), pace = k("ui.unit.pace"), bpm = k("ui.unit.bpm") }
    local a = list[1]
    for _, x in list do if x.id == st.picked then a = x end end
    for _, x in list do
        local parts = {}
        if (x.distance_m or 0) > 0 then parts[1] = km(x.distance_m) .. " " .. u.km end
        parts[#parts + 1] = clock(x.duration_s)
        if x.kind == "run" and (x.pace_s or 0) > 0 then parts[#parts + 1] = clock(x.pace_s) .. " " .. u.pace end
        if (x.avg_hr or 0) > 0 then parts[#parts + 1] = ("%d %s"):format(x.avg_hr, u.bpm) end
        s:add(K.item({
            icon = KIND[x.kind] or "directions_walk", t = k("ui.kind." .. (x.kind or "other")) .. "  " .. date(G.day_of((x.start_ms or 0) / 1000)), value = table.concat(parts, "  ·  "), on = x == a, h = 32,
            go = G.putting("health", { picked = x.id }),
        }))
    end
    s:gapped(6)
    s:line({
        K.text(k("ui.kind." .. (a.kind or "other")) .. " · " .. date(G.day_of((a.start_ms or 0) / 1000)) .. " " .. G.hhmm(a.start_ms or 0), { wt = L.bold, grow = true }), K.text(k("ui.effect", { v = ("%.1f"):format(a.effect or 0) }), { ts = L.caption, tink = L.dim }),
    })
    G.facts(s, {
        { value = km(a.distance_m or 0), label = k("ui.f.distance"), word = u.km }, { value = clock(a.duration_s), label = k("ui.f.time") }, { value = (a.pace_s or 0) > 0 and clock(a.pace_s) or "—", label = k("ui.f.pace"), word = u.pace },
        { value = ("%d / %d"):format(a.avg_hr or 0, a.max_hr or 0), label = k("ui.f.hr"), word = u.bpm }, { value = tostring(a.calories or 0), label = k("ui.f.kcal") },
    }, 5)
    local zones = d.zones or {}
    if #(a.route or {}) == 0 then G.note(s, k("ui.route.kept")) else
        local out, hr = {}, a.hr or {}
        for i = 2, #a.route do
            local p, q = a.route[i - 1], a.route[i]
            local bpm = hr[(i - 1) * #hr // #a.route + 1]
            out[#out + 1] = ('<path d="M%.4f %.4fL%.4f %.4f" stroke="%s" stroke-width="0.018" stroke-linecap="round"/>'):format(p[1], p[2], q[1], q[2], L.hex(zone_ink(zone_of(zones, type(bpm) == "number" and bpm or 0))))
        end
        s:picture(K.svg('<g transform="scale(170)">' .. table.concat(out) .. "</g>", 170, 170), 170, 170, { x = (s.w - 170) / 2 })
    end
    local splits = a.splits or {}
    if #splits > 0 then
        head(s, "ui.splits", u.pace)
        local fast = math.huge
        for _, p in splits do fast = math.min(fast, p[1]) end
        for i, p in splits do
            if i > 14 then break end
            s:line({ K.text(tostring(i), { ts = L.caption, tink = L.dim, w = 18, h = 16 }), K.meter(fast / math.max(p[1], 1), { ink = zone_ink(zone_of(zones, p[2] or 0)), h = 16 }), K.text(clock(p[1]), { ts = L.caption, h = 16, w = 40 }) })
        end
    end
    if #(a.hr or {}) > 0 then
        head(s, "ui.hr_along", k("ui.avg_max", { avg = a.avg_hr or 0, max = a.max_hr or 0 }))
        trace(s, samples(a.hr), 48, G.data(4))
        local legend = {}
        for i = 1, math.min(#zones, 5) do legend[i] = dot(k("ui.zone.range", { n = i, from = num(zones[i]) }), zone_ink(i)) end
        s:flow(legend, { gap = L.sm })
    end
end
local function shown(id, v)
    if type(v) ~= "number" then return "—" end
    return id == "steps" and group(v) or (id == "sleep_hours" or id == "vo2max") and ("%.1f"):format(v) or num(math.round(v))
end
function TAB.trends(s, d)
    local t = d.trends or {}
    head(s, "ui.trends.title", date_of(t.from) .. " – " .. date_of(t.to))
    for _, one in { { "sleep_score", 1 }, { "sleep_hours", 1 }, { "resting_hr", 4 }, { "hrv", 1 }, { "stress", 3 }, { "body_battery", 2 }, { "steps", 2 }, { "vo2max", 2 } } do
        local id, values = one[1], samples(t[one[1]])
        local n, low, high, last = known(values)
        s:line({
            K.text(k("ui.trend." .. id), { ts = L.label, h = 20, grow = true }), K.text(k("ui.trends.range", { low = shown(id, n > 0 and low or nil), high = shown(id, n > 0 and high or nil) }), { ts = L.caption, tink = L.dim, h = 20 }),
            K.text(shown(id, last), { wt = L.bold, h = 20 }),
        })
        trace(s, values, 34, G.data(one[2]))
    end
end
-- Sends an action and keeps what it answered in the card.
local function told(action, args, say)
    return function()
        D.act(action, args, function(ok, got)
            G.put("health", { said = ok and say(got) or H.refusal(got, "mod-health.error.args") })
        end)
    end
end
function TAB.week(s, d, _, st)
    local w = d.week or {}
    head(s, "ui.week.title", date_of(w.from) .. " – " .. date_of(w.to))
    local function row(a, b, c, e, ink, quiet)
        s:line({ K.text(a, { ts = L.label, grow = true, h = 20 }), K.text(b, { ts = quiet and L.caption or L.label, tink = quiet and L.dim or L.fg, w = 96, h = 20 }), K.text(c, { ts = quiet and L.caption or L.label, tink = L.dim, w = 80, h = 20 }), K.text(e, { ts = L.label, tink = ink, w = 120, h = 20 }) })
    end
    row("", k("ui.week.now"), k("ui.week.before"), "", L.dim, true)
    for _, r in w.rows or {} do
        local v = (r.verdict == "better" or r.verdict == "worse") and r.verdict or "same"
        row(k("ui.what." .. r.id), shown(r.id, r.now) .. " " .. (r.unit or ""), shown(r.id, r.before), (v == "same" and "=" or (r.now or 0) > (r.before or 0) and "↑" or "↓") .. " " .. k("ui.week." .. v), v == "better" and L.success or v == "worse" and L.warning or L.dim)
    end
    if w.km then G.note(s, k(w.runs == 1 and "ui.week.runs.one" or "ui.week.runs", { n = w.runs or 0, km = num(w.km), before = num(w.km_before) })) end
    local function bars(name, list, ink)
        if #list == 0 then return end
        head(s, name)
        local values, names = {}, {}
        for i, x in list do values[i], names[i] = x[1], x[2] end
        days(s, values, names, ink)
    end
    local stress, nights = {}, {}
    for i, v in w.stress_by_weekday or {} do stress[i] = { type(v) == "number" and v or false, tr("clock.weekday." .. i) } end
    for i, n in w.sleep or {} do nights[i] = { n.score or false, G.weekday(n.date) } end
    bars("ui.week.stress", stress, G.data(3))
    bars("ui.week.nights", nights, G.data(1))
    notes(s, w.notes)
    local p = d.patterns or {}
    head(s, "ui.patterns", k("ui.patterns.days", { n = p.days or 0 }))
    if p.state == "few_days" then G.note(s, k("ui.patterns.few", { need = p.need or 0, observed = p.observed or 0 })) else
        for _, it in p.items or {} do
            s:para(sentence(it), { ts = L.label })
            G.note(s, k("ui.patterns.n", { na = (it.a or {}).na or 0, nb = (it.a or {}).nb or 0 }), { ts = L.caption })
        end
        G.note(s, k("ui.patterns.caveat"), { ts = L.caption })
    end
    head(s, "action.ask")
    s:line({ G.field("health", "ask", "mod-health.ui.ask.placeholder", function(words) told("health.ask", { text = words }, function() return k("ui.ask.sent") end)() end) })
    head(s, "ui.data", k("ui.history.short", { n = (d.history or {}).days or 0 }))
    local function save(format) return told("health.export", { format = format }, function(v) return k("ui.export.saved", { path = G.got(v, "path") or "" }) end) end
    if st.forget then
        G.sure(s, k("ui.forget.confirm", { n = (d.history or {}).days or 0 }), k("ui.forget.yes"), k("ui.cancel"), function()
            G.ask("health", "health.forget")
            G.put("health", { forget = G.none })
        end, G.putting("health", { forget = G.none }))
    else
        s:line({ G.button("", "mod-health.ui.export.csv", save("csv")), G.button("", "mod-health.ui.export.json", save("json")), G.button("", "mod-health.ui.forget", G.putting("health", { forget = true })) })
    end
    G.note(s, st.said or "", { ts = L.caption })
end

-- The key of Garmin Connect, which the daemon keeps in the keyring.
local function connect(s, d)
    local src = d.source or {}
    local set = (src.garmin or {}).key == "set" and src.reason ~= "mod-health.garmin.key_rejected"
    s:ground(function()
        s:line({ K.text(k("ui.garmin.title"), { wt = L.medium, grow = true }), K.text(k("ui.garmin.wip"), { ts = L.caption, tink = L.dim }) })
        if set then
            G.note(s, k("ui.garmin.key_set"))
            s:line({ G.button("", "mod-health.ui.garmin.test", go("health.garmin.test")), G.button("", "mod-health.ui.garmin.forget", go("health.garmin.forget_key")) })
        else G.note(s, k("ui.garmin.steps"), { lines = 6 }) end
        s:line({ G.field("health", "key", "mod-health.ui.garmin.placeholder", function(words) G.ask("health", "health.garmin.key", { key = words }) end, { secret = true }) })
        G.note(s, k("ui.garmin.unverified"), { ts = L.caption })
        s:line({ G.button("", "mod-health.ui.garmin.close", G.putting("health", { garmin = G.none })) })
    end, L.low)
    s:gapped(10)
end
local KEYS = { ["mod-health.garmin.no_key"] = true, ["mod-health.garmin.key_rejected"] = true, ["mod-health.garmin.keyring"] = true, ["mod-health.garmin.no_secret_tool"] = true }
local TABS = { { "today", "mod-health.ui.tab.today" }, { "sleep", "mod-health.ui.tab.sleep" }, { "training", "mod-health.ui.tab.training" }, { "trends", "mod-health.ui.tab.trends" }, { "week", "mod-health.ui.tab.week" } }
function C.panel(s)
    local d, live, hide = docs()
    local st, src, view = G.state("health"), d.source or {}, live.view or {}
    local asked = (view.tab or "") .. "/" .. (view.activity or "")
    if st.seen ~= asked then
        st.seen = asked
        if TAB[view.tab or ""] then st.tab = view.tab end
        if (view.activity or "") ~= "" then st.picked = view.activity end
    end
    local ok, garmin = d.available == true, src.id == "garmin"
    local needs = ok and garmin and ((src.garmin or {}).key == "missing" or KEYS[src.reason or ""] == true)
    local function wrong() return k("ui.state.error", { reason = tr(src.reason or "mod-health.ui.state.unknown") }) end
    local top = {}
    if d.demo then top[1] = K.cell({ t = k("ui.demo"), ts = L.caption, tink = L.dim, line = L.line, hug = true, h = 22 }) end
    if ok and garmin then top[#top + 1] = G.key("key", "mod-health.ui.garmin.title", function() G.put("health", { garmin = not st.garmin or G.none }) end) end
    top[#top + 1] = G.key("sync", "mod-health.action.refresh", go("health.refresh"))
    top[#top + 1] = G.key(hide and "visibility" or "visibility_off", hide and "mod-health.ui.show_figures" or "mod-health.action.privacy", go("health.privacy", { on = not hide }))
    s:title(k("ui.name"), nil, table.unpack(top))
    local h = d.history or {}
    local line = { not ok and k("ui.state.off") or src.state == "error" and wrong() or src.state == "loading" and k("ui.state.loading") or k("ui.synced", { age = ago(src.synced_ms) }) }
    if (h.days or 0) > 0 then line[2] = k("ui.history", { n = h.days, from = date_of(h.from) }) end
    if (h.backfill_left or 0) > 0 then line[#line + 1] = k("ui.backfill", { n = h.backfill_left }) end
    s:para(table.concat(line, " · "), { ts = L.caption, tink = src.state == "error" and L.error or L.dim, lines = 3 })
    local p = live.privacy or {}
    if p.auto and p.sharing_known == false and not hide then G.note(s, k("ui.sharing_unknown")) end
    if ok and d.demo and not st.garmin then s:line({ G.button("watch", "mod-health.ui.garmin.use", G.putting("health", { garmin = true })) }) end
    if st.garmin or needs then connect(s, d) end
    local tab = st.tab or "today"
    s:line(G.tabs(TABS, tab, function(t) G.put("health", { tab = t }) end))
    s:gapped(L.sm)
    if not ok then return G.note(s, k("ui.state.off")) end
    if hide then
        G.note(s, k(p.reason == "sharing" and "ui.hidden.sharing" or "ui.hidden"))
        return s:line({ G.button("", "mod-health.ui.show_figures", go("health.privacy", { on = false })) })
    end
    if tab == "today" and not (d.today or {}).date then
        G.note(s, src.state == "loading" and k("ui.state.loading") or needs and k("ui.garmin.first") or src.state == "error" and wrong() or k("ui.no_today"))
        return s:line({ G.button("", "mod-health.ui.retry", go("health.refresh")) })
    end
    TAB[tab](s, d, live, st)
end
return C
