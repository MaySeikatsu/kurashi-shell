-- The bars: every edge of every output, as `runtime.layout` says.
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local S = require("ui/screens")
local M = require("ui/modules")
local B = { places = {} }   -- places[output]["edge"]: the modules there with where they are, for the card that opens out of one

local MODEL = { top = "tops", bottom = "foots", left = "ports", right = "stars" }
local ZONES = { "start", "center", "end" }
local EDGE = {}
for i, e in S.EDGES do EDGE[e] = i - 1 end

local function length(cells, side, gap)
    local n = 0
    for _, c in cells do n += (side and c.h or K.guess(c)) + gap end
    return math.max(n - gap, 0)
end

-- One bar's record. What does not fit gives way from the inner end, and a cell says how many did.
local function bar(edge, k)
    local name = S.name(k)
    local o = S.layout(name)
    local e = S.edge(o, edge)
    if not e or k >= S.count() then return { there = false } end
    local r = S.rect(o, edge, k)
    local side = edge == "left" or edge == "right"
    local at = { edge = edge, side = side, thick = r.thick, k = k, output = name }
    local gap = L.num("bar.gap", 2) + 2
    local floating = e.draw == "floating" or not e.bar
    local round = side and 0 or ((o.frame or {}).screen_radius or 0) * 0.4
    local pad = floating and L.sm or math.max(L.xs, round)
    local whole = (side and r.h or r.w) - 2 * pad
    local built, long = {}, {}
    for z, zone in ZONES do
        built[z], long[z] = {}, 0
        for _, m in (e.zones or {})[zone] or {} do
            local cells = M.cells(m.id, at)
            if #cells > 0 then
                local n = length(cells, side, gap)
                table.insert(built[z], { id = m.id, cells = cells, long = n })
                long[z] += n + gap
            end
        end
    end
    local gone = { {}, {}, {} }
    local half = (whole - long[2]) / 2 - gap
    for _, z in { 1, 3 } do
        local room = long[2] > 0 and half or whole - long[4 - z] - gap
        while long[z] > room and #built[z] > 1 do
            local out = table.remove(built[z], z == 1 and #built[z] or 1)
            if #gone[z] == 0 then long[z] += 34 end
            long[z] -= out.long + gap
            table.insert(gone[z], z == 1 and 1 or #gone[z] + 1, out.id)
        end
    end
    B.gone = B.gone or {}
    B.gone[name .. edge] = gone
    local rec = {
        there = true, inset = r.inset, thick = r.thick, from = r.from, till = r.till, pad = pad, gap = gap,
        radius = floating and L.r_lg or 0, tone = L.bar_bg, last = L.bar_last, gloss = L.bar_gloss, alpha = L.alpha, glass = L.glass, own = not e.bar,
        hides = (e.visibility or "always") ~= "always",
        -- (the daemon is gone: what stands here is the last it said)
        dim = D.up and 1 or 0.6,
    }
    local places = {}
    for z, zone in ZONES do
        local cells = {}
        local x = z == 1 and pad or z == 2 and (side and r.h or r.w) / 2 - long[2] / 2 or (side and r.h or r.w) - pad - long[3] + gap
        if #gone[z] > 0 and z == 3 then x += 34 end
        for _, m in built[z] do
            places[m.id] = { at = x, long = m.long }
            x += m.long + gap
            for _, c in m.cells do if #cells < 13 then cells[#cells + 1] = c end end
        end
        if #gone[z] > 0 then
            local label = D.tr("frontend.bar.overflow", { n = #gone[z] })
            table.insert(cells, z == 1 and #cells + 1 or 1, K.key("more_horiz", label, function()
                H.set({ crowd = { output = name, edge = edge, zone = z, thick = r.thick } })
            end, { side = r.thick - 6, tink = L.bar_fg, tip = label }))
        end
        rec[zone] = K.strip(100 + EDGE[edge] * 10 + z - 1, k, cells)
    end
    B.places[name] = B.places[name] or {}
    B.places[name][edge] = places
    -- A card that hangs from it keeps it out, and so does a key.
    local target = e.bar and "bar:" .. edge
    local held = B.held and B.held(name, edge)
    local out = S.shown(edge .. k, e.visibility, target or "module:" .. edge .. ":center", name) or held
    if not e.bar then for _, zone in ZONES do out = out or S.asked("module:" .. edge .. ":" .. zone, name) end end
    rec.out = out == true
    return rec
end

-- (an edge is drawn on its own: the clock's minute does not lay out the others)
for _, edge in S.EDGES do
    D.view("bar " .. edge, function()
        local list = {}
        for k = 0, 3 do list[k + 1] = bar(edge, k) end
        model[MODEL[edge]] = list
    end)
end
function B.touch(edge) D.touch("bar " .. edge) end

-- What every edge reserves: the bar, the frame, a sidebar that keeps its room, the dock.
D.view("room", function()
    local list = {}
    for k = 0, 3 do
        local name = S.name(k)
        local o = S.layout(name)
        local rec = {}
        local ui = D.doc("runtime.ui")
        for _, edge in S.EDGES do
            local e = (o.edges or {})[edge] or {}
            local n = (e.holder == "bar" or e.holder == "frame") and e.reserve or 0
            local s = (o.sidebars or {})[edge]
            if s then
                local open = ui.sidebar == edge and ((ui.sidebar_output or "") == "" or ui.sidebar_output == name)
                n = math.max(n, open and s.reserve_open or 0, s.reserve or 0)
            end
            if (o.dock or {}).on and o.dock.edge == edge then n = math.max(n, o.dock.reserve or 0) end
            rec[edge] = n
        end
        list[k + 1] = rec
    end
    model.room = list
end)

-- The empty bar: the pointer over it, and its menu.
function B.tapped(p)
    local edge = S.EDGES[-p.sheet]
    if p.button == 1 then
        local e = S.edge(S.layout(S.name(p.id)), edge)
        H.press = { output = S.name(p.id), edge = edge, x = p.x, w = 1, at = os.clock() }
        D.act("tray.menu.open", { id = (e and e.bar and "bar:" or "desktop:") .. S.name(p.id) .. "/" .. edge })
    end
end
function B.hovered(p)
    local edge = S.EDGES[-p.sheet]
    S.hover(edge .. p.id, p.on == 1 or p.on == true, "bar " .. edge)
end

return B
