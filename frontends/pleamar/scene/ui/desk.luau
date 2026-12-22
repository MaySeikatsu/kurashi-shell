-- The cards on the desktop, a column a side, and the frame round each monitor.
local D = require("ui/daemon")
local L = require("ui/look")
local K = require("ui/kit")
local S = require("ui/screens")
local A = require("ui/cards")

local CARD, SIDE = 300, 32

local BODY = {}
function BODY.clock(s)
    local d = D.doc("svc.clock")
    s:line({ K.text(("%s:%s"):format(d.hh or "--", d.mm or "--"), { ts = L.display * 2, wt = L.bold, h = L.display * 2.3 }) })
    s:line({ K.text(d.weekday or "", { ts = L.title, h = 22 }) })
    s:line({ K.text(d.date or "", { tink = L.dim, h = 20 }) })
end
BODY.calendar = A.calendar
BODY.media = A.media

local function list(side, name)
    if D.set("desktop.enabled", name) ~= true then return {} end
    local hidden, out = {}, {}
    for _, id in D.set("desktop.hidden", name) or {} do hidden[id] = true end
    for _, id in D.set("desktop." .. side, name) or {} do
        if not hidden[id] and (id:sub(1, 4) == "mod:" or D.set("desktop." .. id, name) ~= false) then out[#out + 1] = id end
    end
    return out
end

for side, n in { left = 6, right = 7 } do
    local model_text = side == "left" and "deskl_on" or "deskr_on"
    D.view("desk " .. side, function()
        local on, first = {}, nil
        for k = 0, S.count() - 1 do
            if #list(side, S.name(k)) > 0 then
                on[#on + 1] = S.name(k)
                first = first or k
            end
        end
        if not first then return K.fold(n) end
        local s = K.sheet(n, CARD - 24)
        for _, id in list(side, S.name(first)) do
            local write = BODY[id]
            -- Nothing plays: no card, as nothing stands in the bar.
            if id == "media" and not D.doc("svc.media").available then write = nil end
            if id:sub(1, 4) == "mod:" then write = A.mod_desk and A.mod_desk(id:sub(5)) end
            if write and #s.grounds < 6 then s:ground(function() write(s) end, L.card_bg) end
        end
        if #s.rows == 0 then return K.fold(n) end
        local w, h = S.size(first)
        local x1, _, x2 = S.free(S.layout(S.name(first)), first)
        -- (beside a bar on that edge, as far from it as from the bare edge; the surface has room for 36 more)
        local beside = math.min(side == "left" and x1 or w - x2, 36)
        local x = side == "left" and SIDE - 4 + beside or 372 - SIDE - CARD - 4 - beside
        text[model_text] = table.concat(on, ", ")
        K.put(n, s:show({
            there = true, up = true, bare = true, fade = true, w = CARD + 8, x = x, y = h / 2, ox = x, oy = h / 2 - s.h / 2, ow = CARD + 8, oh = s.h, edge = 2, pad = 16, most = h - 80,
            radius = L.num("radius.widget", L.r_lg), alpha = L.alpha, glass = L.glass,
        }))
    end)
end

-- ── the frame ───────────────────────────────────────────────────────────

-- A bar that stands flush in the frame is the band of its edge.
local function side(o, edge)
    local e = S.edge(o, edge)
    local n = ((o.frame or {}).band or {})[edge] or 0
    if e and e.bar and e.draw ~= "floating" and e.visibility ~= "hidden" then n += (e.inset or 0) + S.thick(e) end
    return n
end
D.view("frame", function()
    local out = {}
    for k = 0, 3 do
        local name = S.name(k)
        local o = S.layout(name)
        local f = o.frame or {}
        local rec = { there = k < S.count() and f.on == true, r = f.radius or 0, tone = L.bar_bg, alpha = L.alpha, corner = k < S.count() and f.screen_radius or 0 }
        for _, edge in S.EDGES do rec[edge] = side(o, edge) end
        if L.token("frame.outline") == true or L.num("frame.outline", 0) > 0 then
            rec.line, rec.ink = math.max(L.num("chrome.outline", 0), 1), L.color("frame.outline_color", L.rule)
        end
        local function feels(edge)
            local s = (o.sidebars or {})[edge]
            if s and (s.visibility == "hover" or s.visibility == "empty_desktop") and #(D.set("sidebar." .. edge .. ".sections", name) or {}) > 0 then return true end
            local d = o.dock or {}
            return d.on == true and d.edge == edge and d.visibility ~= "always" and d.visibility ~= "hidden" and (d.visibility or "") ~= ""
        end
        if k < S.count() then rec.feel_l, rec.feel_r, rec.feel_t, rec.feel_b = feels("left"), feels("right"), feels("top"), feels("bottom") end
        out[k + 1] = rec
    end
    model.frames = out
end)
