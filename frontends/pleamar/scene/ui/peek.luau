-- What only shows: the preview of the module under the pointer, a tile's name, and the level that was changed.
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local C = require("ui/controls")
local S = require("ui/screens")
local tr = D.tr
local T = { mod_lines = nil }   -- mod_lines(part): what a mod says of its module

local WIDTH, HEIGHT = 340, 230
local shown, over, wait = nil, nil, nil

local function lines(id)
    local part = id:match("^mod:(.+)$")
    if part then return T.mod_lines and T.mod_lines(part) or {} end
    if id == "clock" then
        local d = D.doc("svc.clock")
        return { d.weekday or "", d.date or "" }
    end
    local c = C.read(id)
    if c then return { c.label, c.value ~= c.line and c.value or "", c.line } end
    return { tr("layout.module." .. id) }
end

D.view("peek", function()
    if not shown then return K.fold(8) end
    local list = shown.id and lines(shown.id) or { shown.tip }
    if #list == 0 and shown.tip then list = { shown.tip } end
    local words = {}
    for _, l in list do if l and l ~= "" then words[#words + 1] = l end end
    if #words == 0 then return K.fold(8) end
    local long = 0
    for i, l in words do long = math.max(long, K.wide(l, i == 1 and L.body or L.label, i == 1 and L.medium or L.regular)) end
    local w = math.min(math.ceil(long) + 34, WIDTH)
    -- (a sheet that only shows takes no press: its ground is one of its rows')
    local s = K.sheet(8, w - 24, { gap = 2 })
    s:ground(function()
        for i, l in words do s:para(l, { ts = i == 1 and L.body or L.label, tink = i == 1 and L.fg or L.dim, lines = i == 1 and 1 or 3 }) end
    end, L.popup_bg, 8)
    s.grounds[1].y, s.grounds[1].h = 4, s.h - 8
    local k = S.index(shown.output)
    local sw, sh = S.size(k)
    local r = S.rect(S.layout(shown.output), shown.edge, k) or { x = 0, y = 0, w = sw, h = sh }
    if shown.rect then r = shown.rect end
    local gap = D.doc("runtime.layout").gap or 8
    local x, y
    local tall = s.h + 24
    if shown.edge == "top" then x, y = shown.at - w / 2, r.y + r.h + gap
    elseif shown.edge == "bottom" then x, y = shown.at - w / 2, r.y - gap - tall
    elseif shown.edge == "left" then x, y = r.x + r.w + gap, shown.at - tall / 2
    else x, y = r.x - gap - w, shown.at - tall / 2 end
    x, y = math.clamp(x, gap, sw - w - gap), math.clamp(y, gap, sh - tall - gap)
    fact.tip_x, fact.tip_y = math.round(x), math.round(y)
    text.tip_on = shown.output
    K.put(8, s:show({ there = true, up = true, bare = true, fade = true, w = w, x = 0, y = 0, ox = 0, oy = 4, ow = w, oh = 60, pad = 12, radius = L.r_md, most = HEIGHT, alpha = 1 }))
end)

local function set(what)
    if shown == what then return end
    shown = what
    D.touch("peek")
end
function T.hide()
    over = nil
    if wait then cancel(wait) end
    wait = nil
    set(nil)
end
-- The pointer came onto something with a preview, or left it. `what`: { id | tip, output, edge, at, rect? }.
function T.rest(key, on, what)
    if not on then
        if over == key then T.hide() end
        return
    end
    over = key
    if wait then cancel(wait) end
    -- Once one is up, the next module's comes without the wait.
    wait = after(shown and 60 or 450, function()
        wait = nil
        local ui = D.peek("runtime.ui")
        if over == key and (ui.panel or "") == "" and not ui.popup then set(what) end
    end)
end

-- ── the level that was changed ──────────────────────────────────────────

local seen, up, hold = nil, false, nil
D.view("osd", function()
    local d = D.doc("runtime.osd")
    -- The number there at the start is an old one's; there is none before the first.
    if seen == nil and D.has("runtime.osd") then seen = d.seq or -1 end
    if d.seq and d.seq ~= seen and d.seq >= 0 then
        seen, up = d.seq, true
        if hold then cancel(hold) end
        hold = after(math.max(d.timeout_ms or 1500, 600), function()
            hold, up = nil, false
            D.touch("osd")
        end)
    end
    if not up then return K.fold(10) end
    local kind, muted, title = d.kind, d.muted == true, nil
    if kind == "volume" then title = tr(muted and "osd.muted" or "osd.volume")
    elseif kind == "mic" then title = tr(muted and "osd.mic_muted" or "osd.mic_on")
    elseif kind == "brightness" then title = tr("osd.brightness")
    else title = d.label or "" end
    local sub = (d.sub or "") ~= "" and d.sub or (kind == "volume" or kind == "mic") and d.label or kind == "layout" and tr("osd.layout") or ""
    local level = d.value and math.clamp(d.value, 0, 1)
    local icon = (d.icon or "") ~= "" and d.icon or "circle"
    local ink = muted and L.dim or L.accent
    local edge = d.place == "edge" and (d.edge or "right")
    local upright = edge == "left" or edge == "right"
    local name = S.focused()
    local k = S.index(name)
    local w, h = S.size(k)
    local s, wide
    if upright then
        wide = 96
        s = K.sheet(10, wide - 24, { gap = 6 })
        s:line({ level and K.ring(level, 72, { ink = ink, t = ("%d"):format(math.round(level * 100)), ts = L.title }) or K.cell({ t = (d.short or title):sub(1, 4), ts = L.title, wt = L.bold, w = 72, h = 40, al = 0.5 }) })
        s:line({ K.space(), K.icon(icon, { is = 24, filled = true }), K.space() })
    else
        wide = kind == "layout" and 280 or 340
        s = K.sheet(10, wide - 36, { gap = 4 })
        local cells = { K.cell({ icon = icon, is = kind == "layout" and 30 or 24, filled = true, t = title, ts = kind == "layout" and L.title or L.body, wt = L.bold, sub = sub, h = 40, grow = true, pad = 0, near = 14 }) }
        if level then cells[2] = K.text(("%d"):format(math.round(level * 100)), { ts = L.title, wt = L.bold }) end
        s:line(cells)
        if level then s:line({ K.meter(level, { ink = ink, thick = 6, h = 8 }) }) end
    end
    local pad = upright and 12 or 18
    local tall = s.h + 2 * pad - s.gap
    local x, y = (w - wide) / 2, h - 72 - tall
    if upright then x, y = edge == "left" and 16 or w - 16 - wide, (h - tall) / 2
    elseif d.place == "top" or edge == "top" then y = 48
    elseif d.place == "center" then y = (h - tall) / 2 end
    fact.osd_x, fact.osd_y = math.round(x) - 16, math.round(y) - 16
    text.osd_on = name
    local dx = edge == "left" and -24 or edge == "right" and 24 or 0
    local dy = (d.place == "top" or edge == "top") and -12 or upright and 0 or 12
    local r = L.num("osd.radius", L.r_lg)
    K.put(10, s:show({
        there = true, up = true, fade = true, w = wide, x = 16, y = 16, tall = tall, ox = 16 + dx, oy = 16 + dy, ow = wide, oh = tall, pad = pad, radius = r, most = 200, tone = L.osd_bg, alpha = L.alpha, glass = L.glass,
    }))
end)

return T
