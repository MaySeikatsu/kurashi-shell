-- The cards the stage shows: the island's faces, quick settings, the notification centre and the power menu.
-- Each has a width and a function that writes its rows on a sheet.
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local C = require("ui/controls")
local I = require("ui/island")
local Q = require("ui/quick")
local N = require("ui/notes")
local tr = D.tr
local A = { slot = function() end, marks = function() return {} end }   -- slot(name, sheet, day): what mods set there; marks(): by date

-- ── days ────────────────────────────────────────────────────────────────
-- A day as a number (0: 1970-01-01), so that weeks and months need no clock.

local Day = {}
A.Day = Day
function Day.of(y, m, d)
    y = m <= 2 and y - 1 or y
    local era = y // 400
    local yoe = y - era * 400
    local doy = (153 * (m + (m > 2 and -3 or 9)) + 2) // 5 + d - 1
    return era * 146097 + yoe * 365 + yoe // 4 - yoe // 100 + doy - 719468
end
function Day.date(n)
    n += 719468
    local era = n // 146097
    local doe = n - era * 146097
    local yoe = (doe - doe // 1460 + doe // 36524 - doe // 146096) // 365
    local doy = doe - (365 * yoe + yoe // 4 - yoe // 100)
    local mp = (5 * doy + 2) // 153
    local m = mp < 10 and mp + 3 or mp - 9
    return yoe + era * 400 + (m <= 2 and 1 or 0), m, doy - (153 * mp + 2) // 5 + 1
end
function Day.parse(s)
    local y, m, d = (s or ""):match("^(%d+)-(%d+)-(%d+)")
    return y and Day.of(tonumber(y), tonumber(m), tonumber(d)) or nil
end
function Day.iso(n) return ("%04d-%02d-%02d"):format(Day.date(n)) end
-- 0 is Monday.
function Day.weekday(n) return (n + 3) % 7 end
function Day.week(n)
    local thursday = n - Day.weekday(n) + 3
    local y = Day.date(thursday)
    return (thursday - Day.of(y, 1, 1)) // 7 + 1
end
function Day.month_title(n)
    local y, m = Day.date(n)
    if D.locale():sub(1, 2) == "ja" then return ("%d年%d月"):format(y, m) end
    return os.date("%B %Y", os.time({ year = y, month = m, day = 15, hour = 12 }))
end

-- One month, turned by its keys; today is marked.
function A.calendar(s)
    local today = Day.parse(D.doc("svc.clock").date)
    if not today then return end
    local here = H.of()
    local y, m = Day.date(today)
    local at = (y * 12 + m - 1) + here.month
    y, m = at // 12, at % 12 + 1
    local first = Day.of(y, m, 1)
    -- (`clock.week_start`: its automatic follows the language)
    local start = D.set("clock.week_start") or "auto"
    local lead = start == "sunday" and 1 or start == "saturday" and 2 or start == "auto" and D.locale():sub(1, 2) == "ja" and 1 or 0
    local numbers = D.set("clock.week_numbers") ~= false
    local from = first - (Day.weekday(first) + lead) % 7
    local function turn(by) return function() H.set({ month = H.of().month + by }) end end
    s:line({
        K.text(Day.month_title(first), { wt = L.bold, grow = true, h = 28 }),
        here.month ~= 0 and K.chip(tr("island.clock.today"), false, function() H.set({ month = 0, day = "" }) end) or K.space(1),
        K.key("chevron_left", tr("island.clock.prev_month"), turn(-1), { side = 28 }),
        K.key("chevron_right", tr("island.clock.next_month"), turn(1), { side = 28 }),
    })
    local side = (s.w - (numbers and 24 or 0)) / 7
    local cells = {}
    if numbers then cells[1] = K.space(24) end
    for i = 0, 6 do cells[#cells + 1] = K.text(tr("clock.weekday." .. ((i - lead) % 7 + 1)), { ts = L.caption, tink = L.dim, w = side, h = 18, al = 0.5 }) end
    s:line(cells, { gap = 0 })
    local marks = A.marks()
    for week = 0, 5 do
        cells = {}
        local a = from + week * 7
        if numbers then cells[1] = K.text(tostring(Day.week(a + lead)), { ts = L.caption, tink = L.dim, w = 24, h = 30 }) end
        for i = 0, 6 do
            local n = a + i
            local _, month, d = Day.date(n)
            local iso = Day.iso(n)
            local now = n == today
            local lit = here.day == "" and now or here.day == iso
            local wd = Day.weekday(n)
            local mark = marks[iso]
            local c = K.cell({
                t = tostring(d), ts = L.label, wt = now and L.bold or L.regular, w = side, h = 30, al = 0.5, pad = 0, rad = math.min(15, L.r_full),
                tink = now and L.on_accent or month ~= m and L.mix(L.dim, L.popup_bg, 0.5) or wd >= 5 and L.dim or L.fg,
                fill = L.accent, fa = now and 1 or 0, line = lit and not now and L.accent or 0, label = iso, on = lit,
                go = function() H.set({ day = iso }) end,
            })
            -- (what the mods know of a day: dots under its number)
            if mark then c.s, c.sub, c.ss, c.sy, c.sink = ("·"):rep(math.min(mark.n, 3)), true, 15, 25, mark.ink end
            cells[#cells + 1] = c
        end
        s:line(cells, { gap = 0 })
    end
end

-- ── the cards ───────────────────────────────────────────────────────────

local FACE = {}
function FACE.clock(s)
    local d = D.doc("svc.clock")
    s:line({
        K.text(("%s:%s"):format(d.hh or "--", d.mm or "--"), { ts = L.display * 1.5, wt = L.bold, h = 48 }),
        K.cell({ t = d.weekday or "", wt = L.medium, sub = d.date or "", ss = L.label, h = 48, grow = true, pad = 4 }),
    }, { gap = L.md })
    A.calendar(s)
    local day = H.of().day
    A.slot("clock.expanded.day", s, day ~= "" and day or d.date or "")
end

local function span(sec)
    sec = math.floor(math.max(sec, 0))
    if sec >= 3600 then return ("%d:%02d:%02d"):format(sec // 3600, sec // 60 % 60, sec % 60) end
    return ("%d:%02d"):format(sec // 60, sec % 60)
end
K.span = span
-- Where the player is now, in seconds: the daemon reads it only when something about it changes.
function A.position(d)
    if not d.position_us then return nil end
    local since = d.playing and (D.now() - (d.position_at_ms or D.now())) * 1000 * (d.rate or 1) or 0
    return math.clamp(d.position_us + since, 0, d.length_us or math.huge) / 1e6
end
function A.media(s)
    local d = D.doc("svc.media")
    if not d.available then return s:empty("music_off", tr("island.media.unavailable")) end
    if (d.title or "") == "" then return s:empty("music_note", tr("island.media.idle")) end
    local art = K.file(d.art_url)
    local lead = art ~= "" and K.pic(art, 84) or K.cell({ icon = "music_note", is = 38, iink = L.accent, filled = true, w = 84, h = 84, fill = L.high, fa = 1, rad = L.r_md, t = "" })
    s:line({ lead, K.cell({ t = d.title, ts = L.title, wt = L.bold, sub = (d.album or "") ~= "" and (d.artist or "") .. " · " .. d.album or d.artist, ss = L.label, h = 84, grow = true, pad = 0 }) }, { gap = L.md })
    local at, long = A.position(d), (d.length_us or 0) / 1e6
    if at and long > 0 then
        if d.playing then D.tick(1000) end
        s:line({
            K.text(span(at), { ts = L.caption, tink = L.dim, w = 38 }),
            K.slider(at / long, function(v, done) if done then D.act("media.set_position", { us = math.floor(v * long * 1e6) }) end end, { off = not (d.can or {}).seek, label = tr("island.media.position") }),
            K.text(span(long), { ts = L.caption, tink = L.dim, w = 38, al = 1 }),
        })
    else
        s:para(tr(at and "island.media.live" or "island.media.position.none"), { ts = L.caption, tink = L.dim })
    end
    local keys = Q.transport(d, 34)
    table.insert(keys, 1, K.space())
    keys[#keys + 1] = K.space()
    s:line(keys)
    Q.error(s, "media")
    if #(d.players or {}) > 1 then
        local chips = {}
        for i, p in d.players do chips[i] = K.chip(p.name or p.id, p.active == true, function() D.act("media.player.select", { id = p.id }) end) end
        s:flow(chips)
    end
    A.slot("media.expanded.below", s, "")
    local sink
    for _, k in D.doc("svc.audio").sinks or {} do if k.default then sink = k.description end end
    s:add(K.item({ icon = "speaker", t = sink and tr("island.media.output", { name = sink }) or tr("island.media.output.none"), go = function() H.open_page("audio", "") end }))
end
FACE.media = A.media
function FACE.volume(s)
    s:title(tr("island.volume.heading"), "volume_up")
    Q.level(s, "volume_level")
    Q.error(s, "volume")
    Q.sound(s)
end
function FACE.brightness(s)
    s:title(tr("island.brightness.heading"), "light_mode")
    s:head(tr("island.brightness.builtin"))
    Q.level(s, "brightness_level")
    Q.switch(s, C.read("nightlight"))
    s:para(tr("island.brightness.others"), { ts = L.caption, tink = L.dim, lines = 3 })
end
FACE.notifications = N.center
function FACE.power(s) Q.page(s, "power") end
function FACE.bluetooth(s) Q.page(s, "bluetooth") end

function A.session(s)
    local gated = D.doc("svc.session").available == false
    local cells = {}
    local w = (s.w - 4 * L.sm) / 5
    for i, k in {
        { "lock", "lock" }, { "suspend", "bedtime" }, { "logout", "logout" }, { "reboot", "restart_alt" }, { "poweroff", "power_settings_new" },
    } do
        local action = "session." .. k[1]
        local armed = H.of().armed == action
        cells[i] = K.cell({
            below = true, icon = k[2], is = 26, filled = true, t = tr(armed and "frontend.session.confirm." .. k[1] or "action.session." .. k[1]), ts = L.caption,
            w = w, h = 92, rad = L.r_md, fill = armed and L.error or L.low, fa = 1, tink = armed and L.on_accent or L.fg, off = gated,
            go = function()
                if k[1] == "lock" then H.request("session", action, {}, "frontend.session.failed")
                elseif H.sure(action) then H.request("session", action, { confirm = true }, "frontend.session.failed") end
            end,
        })
    end
    s:line(cells)
    Q.error(s, "session")
    s:para(tr(gated and "frontend.session.unavailable" or "frontend.session.hint"), { ts = L.caption, tink = L.dim, lines = 2 })
end

-- The open card: its width, and what writes it.
function A.card(open)
    local face = open.face == "" and "clock" or open.face
    if open.panel == "island" then
        local wide = { clock = 340, media = 400, volume = 380, brightness = 360, notifications = 420, power = 360, bluetooth = 360 }
        if FACE[face] then return wide[face], FACE[face] end
        if A.mod_face then
            local w, f = A.mod_face(face)
            if w then return w, f end
        end
        -- A face without a card of its own: what the daemon says of it.
        return 340, function(s)
            local f = I.face(face)
            s:title(I.name(face), f.icon ~= "" and f.icon or nil)
            s:para(f.text, { tink = L.dim })
        end
    elseif open.panel == "quick" then return 400, Q.panel
    elseif open.panel == "notifications" then return 420, N.center
    elseif open.panel == "session" then return 540, A.session
    elseif open.panel:sub(1, 4) == "mod:" and A.mod_panel then return A.mod_panel(open.panel:sub(5))
    elseif A.menus and A.menus[open.panel:match("^[^:]*")] then return A.menus[open.panel:match("^[^:]*")](open) end
    return 300, function(s) s:title(tr("frontend.stage.title")) end
end

-- Escape inside a card: one step back, before it closes. True when there was one.
function A.back()
    local h = H.of()
    if h.edit then H.clear("edit") return true end
    if h.unfolded ~= "" then H.set({ unfolded = "" }) return true end
    if h.page ~= "" and h.by == "" then H.set({ page = "" }) return true end
    if A.mod_back and A.mod_back() then return true end
    return false
end

return A
