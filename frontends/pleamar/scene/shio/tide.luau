-- The tide: one thing the daemon says, as how far the water has come along the bar. Which one is the setting of the mod
-- `shio` (showcase/mods/shio); its words are one hover away.
local D = require("ui/daemon")
local L = require("ui/look")
local S = require("ui/screens")
local N = require("ui/notes")
local tr = D.tr
local T = { words = {} }

local TIDE = {}
function TIDE.day()
    local d = D.doc("svc.clock")
    local h, m = tonumber(d.hh), tonumber(d.mm)
    if not (h and m) then return nil, {} end
    local past = h * 60 + m
    local left = 1440 - past
    return past / 1440, { tr("mods.shio.day", { n = math.floor(past / 14.4) }), tr("mods.shio.day.left", { h = left // 60, m = left % 60 }) }
end
function TIDE.battery()
    local d = D.doc("svc.power")
    if not (d.available and d.present and d.percent) then return nil, { tr("mods.shio.battery.none") } end
    return d.percent / 100, { tr("mods.shio.battery", { n = math.floor(d.percent + 0.5) }) }
end
function TIDE.timer()
    for _, t in D.doc("mod.timer").timers or {} do
        if (t.state == "running" or t.state == "paused") and (t.duration_ms or 0) > 0 then
            local left = t.state == "running" and math.max(t.ends_at_ms - D.now(), 0) or t.remaining_ms or 0
            local s = math.ceil(left / 1000)
            -- (a wave each few pixels, not one each frame)
            if t.state == "running" then D.tick(math.clamp(t.duration_ms / 400, 1000, 60000)) end
            local share = math.clamp(left / t.duration_ms, 0, 1)
            return share, { tr("mods.shio.timer", { n = math.ceil(share * 100) }), tr("mods.shio.timer.left", { m = s // 60, s = ("%02d"):format(s % 60) }) }
        end
    end
    return nil, { tr("mods.shio.timer.none") }
end

D.view("tide", function()
    local level, words = (TIDE[D.set("mods.shio.tide")] or TIDE.day)()
    -- Whole pixels of the bar: what cannot be seen moves nothing.
    local long = S.size(0)
    fact["tide.there"] = level ~= nil
    if level then fact["tide.level"] = math.round(level * long) / long end
    words[#words + 1] = tr("mods.shio.pick")
    T.words = words
    text["tide.words"] = table.concat(words, ". ")
    local open = L.token("motion.curve.open")
    fact["tide.still"] = type(open) == "table" and open.kind ~= "spring" and (open.ms or 0) <= 150
    -- The deep water is as strong as the bar's words allow, over the worst that can be behind it.
    local deep, behind = L.bar_bg, L.contrast(L.bar_fg, 0) > L.contrast(L.bar_fg, 0xffffff) and 0xffffff or 0
    for t = 0.05, 0.6, 0.05 do
        local try = L.mix(L.bar_bg, L.accent, t)
        if L.contrast(L.bar_fg, L.mix(behind, try, L.alpha)) < 4.5 then break end
        deep = try
    end
    fact["hue.deep"], fact["hue.foam"] = deep, L.accent
end)

-- The toasts slide as one. What comes in on top pushes the others down from where they are, what leaves the top lets them
-- rise; one that leaves from among them closes the gap at once, as in the plain frontend. With none left the last ones are
-- drawn back in.
local was, base, last = {}, 0, nil
local function depth(rec) local g = rec.grounds[#rec.grounds]; return g and g.y + g.h + 48 or 0 end
function T.rain(rec, ids)
    if not rec.up then
        if not last then return rec end
        fact["fall.to"] = base - depth(last)
        rec, was = table.clone(last), {}
        rec.up = false
        return rec
    end
    if not T.hangs(rec) then
        fact["fall.on"], last = -1, nil
        return rec
    end
    local gap = D.doc("runtime.layout").gap or 8
    rec.y += gap
    if not (last and was[1]) then base = fact["fall.to"] + depth(rec)
    else
        local at = table.find(ids, was[1].id)
        if at then base += rec.grounds[at].y
        else
            for _, w in was do if w.id == ids[1] then base -= w.y end end
        end
    end
    was, last = {}, rec
    for i, g in rec.grounds do was[i] = { id = ids[i], y = g.y } end
    fact["fall.on"], fact["fall.sea"], fact["fall.base"], fact["fall.to"], fact["fall.tone"] = S.index(N.output), rec.y - gap, base, base, L.note_bg
    return rec
end
-- Under a bar that is one piece, and where things may grow.
function T.hangs(rec)
    local bar = S.edge(S.layout(N.output), "top")
    return rec.edge == 0 and bar ~= nil and bar.bar == true and L.grows("toast")
end

return T
