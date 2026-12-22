local D = require("ui/daemon")
local L = require("ui/look")
local K = require("ui/kit")
local G = require("ui/mods")
local tr = D.tr

local GLYPH = {
    fog = "foggy", drizzle = "rainy", freezing_drizzle = "rainy", rain = "rainy", freezing_rain = "rainy", showers = "rainy",
    snow = "weather_snowy", snow_grains = "weather_snowy", snow_showers = "weather_snowy", thunder = "thunderstorm", thunder_hail = "thunderstorm",
}
local function symbol(code, light)
    if code == "clear" or code == "mainly_clear" then return light and "sunny" or "clear_night" end
    if code == "partly_cloudy" then return light and "partly_cloudy_day" or "partly_cloudy_night" end
    return GLYPH[code or ""] or "cloud"
end
local function now(d) return d.now or {} end
local function of(d) return symbol(now(d).code, now(d).is_day ~= false) end
local function deg(v) return type(v) == "number" and ("%d°"):format(math.round(v)) or "—" end
local function condition(d) return tr("mod-weather.condition." .. ((now(d).code or "") ~= "" and now(d).code or "unknown")) end
local function hm(iso) return (iso or ""):sub(12, 16) end
local function place(d) return (d.place or {}).name or "" end
local function age(d)
    local s = math.max(d.age_s or 0, 0)
    if s < 60 then return tr("mod-weather.age.now") end
    if s < 3600 then return tr("mod-weather.age.minutes", { n = s // 60 }) end
    return tr("mod-weather.age.hours", { n = s // 3600 })
end
-- Rain or a storm that is near: its glyph and its words.
local function alert(d)
    for i, h in d.hours or {} do
        if i > 4 then break end
        if (h.code or ""):sub(1, 7) == "thunder" then return "thunderstorm", i == 1 and tr("mod-weather.sky.storm_now") or tr("mod-weather.sky.storm", { time = hm(h.t) }) end
    end
    local rain = d.rain_soon
    if type(rain) ~= "table" or next(rain) == nil then return nil end
    local how = (rain.intensity == "moderate" or rain.intensity == "heavy") and rain.intensity or "light"
    return "umbrella", tr("mod-weather.sky.rain", { min = rain.in_min, intensity = tr("mod-weather.rain_intensity." .. how) })
end
local function stale(d) return d.tier == "stale" or d.tier == "very_stale" end
local function why(d) return tr((d.reason or "") ~= "" and d.reason or "mod-weather.loading") end
local function unset(d) return d.reason == "mod-weather.no_location" end
local function range(d)
    local day = (d.days or {})[1] or {}
    return tr("mod-weather.high_low", { max = deg(day.max), min = deg(day.min) })
end

local C = { width = 480 }
function C.glance()
    local d = G.own("weather")
    local g
    if d.available then
        local form = (d.template or "") ~= "" and d.template or "{glyph} {temp}"
        local values = { glyph = "", temp = deg(now(d).temp), feels = deg(now(d).feels), condition = condition(d), place = place(d) }
        local near = alert(d)
        g = {
            icon = near or form:find("{glyph}", 1, true) and of(d) or nil, ink = near and L.accent or nil, dim = stale(d), press = G.open("weather"),
            text = form:gsub("{(%w+)}", function(k) return values[k] end):match("^%s*(.-)%s*$"),
            label = tr("mod-weather.a11y.widget", { place = place(d), temp = values.temp, condition = values.condition, age = age(d) }),
        }
    elseif unset(d) then g = { icon = "location_on", text = tr("mod-weather.set_place"), label = tr("mod-weather.a11y.widget_none"), press = G.open("weather") }
    else g = { icon = "cloud_off", dim = true, label = tr("mod-weather.a11y.widget_state", { place = place(d), state = why(d) }), press = G.open("weather") } end
    g.middle = G.go("weather", "weather.refresh")
    if #(d.places or {}) > 1 then g.wheel = G.go("weather", "weather.place.next") end
    return g
end
function C.face(f)
    local d = G.own("weather")
    local icon, words = alert(d)
    if icon then f.icon, f.text, f.lit = icon, words, true
    elseif d.available then f.icon, f.text = of(d), deg(now(d).temp) .. " · " .. condition(d) end
end
function C.peek()
    local d = G.own("weather")
    if not d.available then return { why(d) } end
    local out = { place(d) .. " · " .. deg(now(d).temp) .. " · " .. condition(d), range(d) }
    local _, near = alert(d)
    out[#out + 1] = near
    out[#out + 1] = (stale(d) and tr("mod-weather.tier.stale") .. " · " or "") .. tr("mod-weather.updated", { age = age(d) })
    if #(d.places or {}) > 1 then out[#out + 1] = tr("mod-weather.scroll_hint") end
    return out
end
function C.days()
    local out = {}
    if (D.entry("mods.weather.daymarks") or {}).value ~= true then return out end
    for _, day in G.own("weather").days or {} do out[day.date] = { n = 1, ink = (day.pop or 0) >= 50 and L.secondary or L.dim } end
    return out
end

local function hero(s, d, size)
    s:line({
        K.icon(of(d), { is = size, iink = L.accent, filled = true, h = size + 8 }),
        K.text(deg(now(d).temp), { ts = size * 0.8, wt = L.bold, h = size + 8 }),
        K.cell({ t = condition(d), ts = L.title, wt = L.medium, sub = tr("mod-weather.feels", { temp = deg(now(d).feels) }) .. " · " .. range(d), ss = L.label, h = size + 8, grow = true, pad = 4 }),
    }, { gap = L.md })
end
local function none(s, d)
    s:empty(unset(d) and "location_on" or "cloud_off", why(d))
    if unset(d) then G.note(s, tr("mod-weather.no_location.help")) end
    if type(d.next_try_s) == "number" then G.note(s, tr("mod-weather.next_try", { n = math.ceil(d.next_try_s / 60) })) end
end
local function hours(s, d, n)
    local list = d.hours or {}
    n = math.min(n, #list)
    if n == 0 then return end
    local w = s.w / n
    local a, b, c, e = {}, {}, {}, {}
    for i = 1, n do
        local h = list[i]
        a[i] = K.text(i == 1 and tr("mod-weather.now") or hm(h.t), { ts = L.caption, tink = L.dim, w = w, h = 16, al = 0.5 })
        b[i] = K.icon(symbol(h.code, h.is_day ~= false), { w = w, h = 24, is = L.icon + 2 })
        b[i].ix = (w - b[i].is) / 2
        c[i] = K.text(deg(h.temp), { ts = L.label, wt = L.medium, w = w, h = 18, al = 0.5 })
        e[i] = K.text((h.pop or 0) >= 10 and ("%d%%"):format(h.pop) or "", { ts = L.caption, tink = L.secondary, w = w, h = 14, al = 0.5 })
    end
    for _, r in { a, b, c, e } do s:line(r, { gap = 0 }) end
end
-- The days with their range on one scale.
local function days(s, d, n)
    local list = d.days or {}
    n = math.min(n, #list)
    local low, high = math.huge, -math.huge
    for i = 1, n do low, high = math.min(low, list[i].min or low), math.max(high, list[i].max or high) end
    for i = 1, n do
        local day = list[i]
        local room = s.w - 56 - 24 - 36 - 34 - 34 - 5 * 6
        local from, to = ((day.min or low) - low) / math.max(high - low, 1), ((day.max or high) - low) / math.max(high - low, 1)
        s:line({
            K.text(i == 1 and tr("mod-weather.today") or G.weekday(day.date), { ts = L.label, w = 56, h = 22 }),
            K.icon(symbol(day.code, true), { w = 24, h = 22 }),
            K.text((day.pop or 0) >= 10 and ("%d%%"):format(day.pop) or "", { ts = L.caption, tink = L.secondary, w = 36, h = 22 }),
            K.text(deg(day.min), { ts = L.label, tink = L.dim, w = 34, h = 22 }),
            K.cell({ t = "", w = room, h = 22, bx = from * room, bw = math.max((to - from) * room, 6), bh = 6, bt = L.accent, bf = -1 }),
            K.text(deg(day.max), { ts = L.label, w = 34, h = 22 }),
        }, { gap = 6 })
    end
end
local function near(s, d)
    local icon, words = alert(d)
    if icon then s:line({ K.cell({ icon = icon, iink = L.accent, filled = true, t = words, ts = L.label, fill = L.selected, fa = 1, h = 34, grow = true }) }) end
end
local function saved(s, d)
    local list = d.places or {}
    if #list == 0 and not unset(d) then G.note(s, tr("mod-weather.saved.none")) end
    for i, p in list do
        local where = {}
        for _, v in { p.admin or "", p.country or "" } do if v ~= "" then where[#where + 1] = v end end
        local name = { name = p.name }
        s:line({
            K.cell({ t = p.name, sub = table.concat(where, ", "), value = p.id == d.default_id and tr("mod-weather.saved.default") or nil, vink = L.accent, h = 40, grow = true, pad = 0 }),
            G.key("keyboard_arrow_up", tr("mod-weather.saved.up", name), G.go("weather", "weather.place.move", { id = p.id, dir = "up" }), { side = 26, off = i == 1 }),
            G.key("keyboard_arrow_down", tr("mod-weather.saved.down", name), G.go("weather", "weather.place.move", { id = p.id, dir = "down" }), { side = 26, off = i == #list }),
            G.key("close", tr("mod-weather.saved.remove", name), G.go("weather", "weather.place.remove", { id = p.id }), { side = 26 }),
        }, { gap = 4 })
    end
    if #list > 1 then G.note(s, tr("mod-weather.saved.hint")) end
end
local function places(s, d)
    local st = G.state("weather")
    s:line({ G.field("weather", "search", "mod-weather.search.placeholder", function(words)
        G.put("weather", { asked = words, found = G.none, refused = G.none })
        D.act("weather.place.search", { query = words, lang = D.locale() }, function(ok, data)
            if ok then G.put("weather", { found = G.got(data, "results") or {} })
            else G.put("weather", { refused = G.refusal(data, "mod-weather.error.offline") }) end
        end)
    end, { icon = "search" }) })
    if st.refused then s:para(st.refused, { ts = L.label, tink = L.error })
    elseif st.found then
        if #st.found == 0 then G.note(s, tr("mod-weather.search.none", { query = st.asked or "" })) end
        for i, p in st.found do
            if i > 6 then break end
            local where = {}
            for _, v in { p.admin or "", p.country or "" } do if v ~= "" then where[#where + 1] = v end end
            s:add(K.item({ icon = "add_location", t = p.name, sub = table.concat(where, ", "), label = tr("mod-weather.search.save"), go = function()
                G.ask("weather", "weather.place.add", { place = p })
                G.put("weather", { asked = G.none, found = G.none })
            end }))
        end
    elseif st.asked then G.note(s, tr("mod-weather.search.searching")) end
    saved(s, d)
end
function C.panel(s)
    local d = G.own("weather")
    local st = G.state("weather")
    local shown = st.open or unset(d)
    local cells = {}
    if d.available then cells[1] = K.cell({ t = place(d), ts = L.title, wt = L.bold, sub = tr("mod-weather.updated", { age = age(d) }), sink = stale(d) and L.warning or L.dim, h = 40, grow = true, pad = 0 })
    else cells[1] = K.text(tr("mod-weather.title"), { ts = L.title, wt = L.bold, grow = true }) end
    cells[2] = G.key("refresh", "mod-weather.refresh", G.go("weather", "weather.refresh"))
    if not unset(d) then cells[3] = G.key("location_on", "mod-weather.places", G.putting("weather", { open = not st.open }), { side = 28, on = shown }) end
    cells[#cells + 1] = G.key("settings", "mod-weather.settings", G.settings("mods.weather.place"))
    s:line(cells, { gap = 4 })
    if shown then
        if unset(d) then none(s, d) end
        return places(s, d)
    end
    if not d.available then return none(s, d) end
    hero(s, d, 56)
    near(s, d)
    local n, units = now(d), d.units == "imperial" and "imperial" or "metric"
    local speed = tr("mod-weather.unit.wind." .. units)
    local uv = n.uv
    local level = type(uv) == "number" and tr("mod-weather.uv." .. (uv < 3 and "low" or uv < 6 and "moderate" or uv < 8 and "high" or uv < 11 and "very_high" or "extreme")) or ""
    local sun = d.sun or {}
    local polar = (sun.polar == "day" or sun.polar == "night") and tr("mod-weather.sun.polar_" .. sun.polar .. "_short") or nil
    G.facts(s, {
        { label = tr("mod-weather.fact.wind"), value = G.num(n.wind) .. " " .. speed, word = tr("mod-weather.chip.gust", { gust = G.num(n.gust), unit = speed }) },
        { label = tr("mod-weather.fact.humidity"), value = G.num(n.humidity) .. "%" },
        { label = tr("mod-weather.fact.uv"), value = G.num(uv), word = level },
        { label = tr("mod-weather.fact.sun"), value = polar or hm(sun.sunrise) .. " – " .. hm(sun.sunset), word = not polar and tr("mod-weather.fact.sun.word") or nil },
    }, 2)
    s:head(tr("mod-weather.hours"))
    hours(s, d, 10)
    s:head(tr("mod-weather.days"))
    days(s, d, 7)
    s:line({ K.text(tr("mod-weather.credit"), { ts = L.caption, tink = L.dim, h = 16 }) })
end
function C.slot(slot)
    if slot:sub(-5) ~= "aside" then return nil end
    return function(s)
        local d = G.own("weather")
        if not d.available then
            G.note(s, why(d))
            if unset(d) then s:line({ G.button("location_on", "mod-weather.set_place", G.open("weather")) }) end
            return
        end
        s:head(place(d))
        hero(s, d, 34)
        near(s, d)
    end
end
function C.desk()
    if not G.own("weather").available then return nil end
    return function(s)
        local d = G.own("weather")
        s:head(place(d))
        hero(s, d, 44)
        near(s, d)
        hours(s, d, 6)
        if stale(d) then s:line({ K.text(tr("mod-weather.updated", { age = age(d) }), { ts = L.caption, tink = L.warning, h = 16 }) }) end
    end
end
return C
