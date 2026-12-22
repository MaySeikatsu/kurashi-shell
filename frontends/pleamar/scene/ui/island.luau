-- The island: the face the daemon says is relevant now, and what else runs beside it.
local D = require("ui/daemon")
local L = require("ui/look")
local K = require("ui/kit")
local C = require("ui/controls")
local tr = D.tr
local I = { mods = {} }   -- mods[name](face): what a mod's own document says about its face

function I.name(name)
    for _, key in { "island.face." .. name, "mod-" .. name .. ".name" } do
        if D.has_word(key) then return tr(key) end
    end
    return name
end

local FACE = {}
function FACE.clock(f)
    local d = D.doc("svc.clock")
    f.text = ("%s:%s · %s"):format(d.hh or "--", d.mm or "--", d.weekday or "")
end
function FACE.media(f)
    local d = D.doc("svc.media")
    local title = d.available and d.title or ""
    f.icon, f.lit = title ~= "" and not d.playing and "pause" or "music_note", title ~= ""
    f.text = title == "" and tr("island.media.idle") or (d.artist or "") == "" and title or title .. " — " .. d.artist
    f.art = d.art_url
end
function FACE.notifications(f)
    local d = D.doc("svc.notifications")
    local n = d.unread or 0
    f.icon, f.lit = d.dnd and "notifications_off" or n > 0 and "notifications_active" or "notifications", n > 0
    f.text = n > 0 and tr("island.notifications.unread", { n = n }) or tr("island.notifications.none")
end
function FACE.volume(f)
    local d = D.doc("svc.audio")
    f.icon, f.level = d.muted and "volume_off" or "volume_up", d.muted and 0 or d.volume or 0
    if f.text == "" then f.text = d.muted and tr("island.volume.muted") or C.percent(d.volume) end
end
function FACE.brightness(f)
    local v = (D.doc("svc.brightness").percent or 0) / 100
    f.icon, f.level = "light_mode", v
    if f.text == "" then f.text = C.percent(v) end
end
function FACE.power(f)
    local d = D.doc("svc.power")
    f.icon, f.lit = C.battery_icon(d), d.state == "charging"
    if f.text == "" then f.text = C.percent((d.percent or 0) / 100) end
end
function FACE.bluetooth(f)
    f.icon, f.lit = "bluetooth_connected", true
    if f.text == "" then f.text = tr("island.face.bluetooth") end
end

-- A face's line, from its own document; a face only a mod knows has the daemon's line for it.
function I.face(name)
    local f = { icon = "", text = (D.doc("runtime.island.main").detail or {})[name] or "", lit = false }
    if FACE[name] then FACE[name](f) else
        f.lit = true
        if f.text == "" then f.text = I.name(name) end
        if I.mods[name] then I.mods[name](f) end
    end
    return f
end

local function dispatch(slot) D.act("input.dispatch", { component = "island.main", slot = slot }) end

-- The pill, as cells beside each other on one ground.
function I.cells(at)
    local d = D.doc("runtime.island.main")
    local name = d.face or ""
    if name == "" then return {} end
    local f = I.face(name)
    local open = D.doc("runtime.ui").panel == "island"
    local h = at.thick - 6
    local pic = K.file(f.art)
    local extra = ""
    local second = d.secondary or ""
    if (d.overflow or 0) > 0 then extra = "+" .. d.overflow end
    local glyph = f.icon == "" and at.side and "schedule" or f.icon
    local c = {
        icon = pic == "" and f.ring == nil and glyph or nil, pic = pic ~= "" and pic or nil, ps = h - 8,
        iink = f.lit and L.accent or L.dim, filled = f.lit,
        t = at.side and "" or f.text, wt = L.medium, tink = L.island_fg, most = 320, pad = L.md,
        h = h, rad = math.min(h / 2, L.r_full, L.num("island.radius", 999)), fill = open and L.selected or L.island_bg, fa = 1,
        label = I.name(name) .. ": " .. f.text, go = function() dispatch("left") end, middle = function() dispatch("middle") end,
        wheel = function(by) dispatch(by > 0 and "scroll_up" or "scroll_down") end,
        value = extra,
    }
    if at.side then c.w, c.pad = h, 0 else c.hug = true end
    if second ~= "" and not at.side and extra == "" then
        local s = I.face(second)
        c.trail, c.vink, c.trail_on = s.icon == "" and "circle" or s.icon, L.secondary, true
    end
    -- (what a face shows may be older than now: it says so)
    local stale = (d.stale_at or {})[name]
    if stale and not at.side then c.t = c.t .. "  " .. tr("island.stale", { t = C.hhmm(stale) }) end
    if f.level and not at.side then c.t = c.t == "" and C.percent(f.level) or c.t end
    local cells = { K.cell(c) }
    if f.ring then
        c.tx = c.pad + L.icon + L.sm
        c.ring_ink = f.ring_ink
        cells = { K.ring(f.ring, h, { ink = f.ring_ink or L.accent, thick = 3, go = c.go, label = c.label }), cells[1] }
    end
    return cells
end

return I
