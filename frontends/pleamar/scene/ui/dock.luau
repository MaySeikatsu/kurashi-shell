-- The dock: pinned and running applications along an edge.
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local S = require("ui/screens")
local P = require("ui/apps")
local T = require("ui/peek")
local tr = D.tr
local EDGE = { top = 0, bottom = 1, left = 2, right = 3 }
local PAD, DEEP = 8, 144

local function press(t)
    if #t.windows == 0 then return P.launch(t.id) end
    -- (the app's window, or the next one of several)
    local at = 1
    for i, w in t.windows do if w.focused then at = i % #t.windows + 1 end end
    D.act("window.focus", { id = t.windows[at].id })
end

local function tile(t, size, name, edge, k)
    local urgent, focused = false, false
    for _, w in t.windows do urgent, focused = urgent or w.urgent, focused or w.focused end
    local side = size + 8
    local failed = H.failed("dock-" .. t.key)
    local c = K.app(D, t.icon, t.name, size, { w = side, h = side + 4 })
    c.ix, c.iy, c.rad, c.ty = 4, size / 2 + 3, L.r_md, size / 2 + 3
    if c.fa ~= 1 then c.fill, c.fa = L.selected, focused and 0.8 or 0 end
    if #t.windows > 0 then
        c.s, c.sub, c.ss, c.sy, c.sink = ("•"):rep(math.min(#t.windows, 3)), true, 11, side, urgent and L.error or focused and L.accent or L.dim
        c.tx, c.tw, c.al = 0, side, 0.5
    end
    c.label = #t.windows > 0 and t.name .. ", " .. tr("dock.a11y.windows", { n = #t.windows }) or t.name
    c.go = function() press(t) end
    c.middle = function() P.launch(t.id) end
    c.tip = failed and t.name .. "  !" or t.name
    c.also = function(p)
        H.press = { output = name, edge = edge, x = edge == "right" and p.x + S.size(k) - DEEP or p.x, y = edge == "bottom" and p.y + select(2, S.size(k)) - DEEP or p.y, at = os.clock(), dock = side + 2 * PAD + 8 }
        H.set({ dock = { output = name, key = t.key } })
    end
    return c
end

D.view("dock", function()
    local on, first = {}, nil
    for k = 0, S.count() - 1 do
        local name = S.name(k)
        local d = S.layout(name).dock
        if d and d.on and EDGE[d.edge] then
            local menu = H.of().dock and H.of().dock.output == name
            local up = S.shown("dock" .. k, d.visibility, "dock", name) or menu
            if up then
                on[#on + 1] = name
                first = first or k
            end
        end
    end
    if not first then return K.fold(9) end
    local name = S.name(first)
    local d = S.layout(name).dock
    local edge = d.edge
    local w, h = S.size(first)
    local size = math.clamp(D.set("dock.icon_size", name) or 44, 24, 96)
    local cells, split = {}, false
    for i, t in P.tiles(name) do
        if not t.pinned and not split and i > 1 then
            split = true
            cells[#cells + 1] = K.cell({ w = 1, h = size * 0.6, fill = L.line, fa = 1, rad = 0 })
        end
        if #cells < 31 then cells[#cells + 1] = tile(t, size, name, edge, first) end
    end
    cells[#cells + 1] = K.key("apps", tr("dock.empty.name"), function() D.act("launcher.toggle") end, { side = size, is = size * 0.52, fill = L.high, fa = 1, rad = L.r_md })
    local side = edge == "left" or edge == "right"
    local s = K.sheet(9, 0, { gap = 4 })
    local long
    if side then
        s.w = size + 8
        for _, c in cells do s:line({ c }) end
        long = s.h - s.gap
    else
        local n = -4
        for _, c in cells do n += c.w + 4 end
        s.w = n
        s:line(cells, { gap = 4 })
        long = n
    end
    local thick = size + 12 + 2 * PAD
    local floating = d.draw == "floating"
    local r = L.num("decor.dock.radius", -1)
    if r < 0 then r = L.num("radius.dock", L.r_lg) end
    -- Joined to its edge it reaches past it, so only the corners inside the screen are round.
    local past = floating and 0 or r
    local inset = d.inset or 0
    local rec = { there = true, up = true, pad = PAD, radius = r, tone = L.dock_bg, alpha = L.alpha, glass = L.glass, most = 9999, edge = EDGE[edge] }
    if side then
        rec.w, rec.tall = thick, long + 2 * PAD
        rec.edge = edge == "left" and 2 or 3
        rec.x = edge == "left" and inset or DEEP - inset - thick
        rec.y = h / 2
        rec.ox, rec.oy, rec.ow, rec.oh = edge == "left" and -thick - 8 or DEEP + 8, rec.y - rec.tall / 2, thick, rec.tall
        fact.shelf_x = edge == "left" and 0 or w - DEEP
    else
        rec.w, rec.tall = long + 2 * PAD, thick
        rec.x = (w - rec.w) / 2
        rec.y = edge == "top" and inset or DEEP - inset
        rec.ox, rec.ow, rec.oh = rec.x, rec.w, thick
        rec.oy = edge == "top" and -thick - 8 or DEEP + 8
        fact.shelf_y = edge == "top" and 0 or h - DEEP
    end
    if past > 0 then
        -- (the tiles stay where they are; only the ground goes on)
        if edge == "bottom" then rec.tall, rec.y, rec.oh = thick + past, rec.y + past, thick + past
        elseif edge == "top" then rec.tall, rec.y, rec.oh, rec.head = thick + past, rec.y - past, thick + past, past end
        -- (and it ends where the bar begins that it joins)
        if not side and inset > 0 then
            rec.from, rec.till = edge == "top" and inset or 0, edge == "top" and DEEP or DEEP - inset
        end
    end
    text.dock_on = table.concat(on, ", ")
    K.put(9, s:show(rec))
end)
