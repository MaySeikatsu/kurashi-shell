-- The stage: one card over an output, opened by the daemon's `runtime.ui.panel`. It grows out of the module that was
-- pressed and folds back into it.
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local S = require("ui/screens")
local A = require("ui/cards")
local B = require("ui/bars")
local Q = require("ui/quick")
local Well = require("ui/well")
local T = { entered = nil }   -- entered(open): a card that asks for something when it opens

-- What is open: the panel with the parts that make it another card.
local function open_now()
    local ui, here = D.doc("runtime.ui"), H.of()
    local ask = A.modal and A.modal()
    if ask then return ask end
    local panel = ui.panel or ""
    if here.crowd then return { panel = "crowd", face = "", tray = here.crowd.edge .. here.crowd.zone } end
    if panel == "" then
        if here.dock then return { panel = "dock", face = "", tray = here.dock.key } end
        if ui.popup then return { panel = "popup", face = "", tray = "" } end
        return nil
    end
    return { panel = panel, face = ui.face or "", tray = ui.tray or "" }
end

function T.close()
    local ask = A.modal and A.modal()
    if ask then return A.dismiss(ask.panel) end
    if H.of().dock or H.of().crowd then H.clear("dock", "crowd") end
    D.act("ui.close")
end

local function belongs(open, id)
    if open.panel == "island" or open.panel == "notifications" then return id == "island" end
    if open.panel == "quick" then return id == "quick" end
    if open.panel == "tray" then return open.tray == "module:" .. id or id == "tray" and not open.tray:find(":", 1, true) end
    local m = open.panel:match("^mod:([^:]+)")
    return m ~= nil and id:sub(1, #m + 4) == "mod:" .. m
end

-- Where the card comes from, and which edge it hangs from: the pressed module, else the module it belongs to; a card of
-- neither stands free.
local function origin(open, output, k)
    local o = S.layout(output)
    local w, h = S.size(k)
    local press = open.panel:sub(1, 4) ~= "ask:" and H.recent() or nil
    local function on_bar(edge, at)
        local r = S.rect(o, edge, k)
        if not r then return nil end
        if edge == "left" or edge == "right" then return { edge = edge, x = r.x, y = at - 20, w = r.w, h = 40 } end
        return { edge = edge, x = at - 20, y = r.y, w = 40, h = r.h }
    end
    if press and press.output == output then
        if not press.edge then return { x = press.x, y = press.y, w = 10, h = 10, free = true } end
        if press.dock then
            local side, deep = press.edge == "left" or press.edge == "right", press.dock
            local low = press.edge == "bottom" and h - deep or press.edge == "right" and w - deep or 0
            if side then return { edge = press.edge, x = low, y = press.y - 20, w = deep, h = 40 } end
            return { edge = press.edge, x = press.x - 20, y = low, w = 40, h = deep }
        end
        local there = on_bar(press.edge, (press.edge == "left" or press.edge == "right") and press.y or press.x)
        if there then return there end
    end
    if open.panel == "session" or open.panel == "popup" or open.panel:sub(1, 4) == "ask:" then return { x = w / 2, y = h / 2, w = 0, h = 0, free = true } end
    local bar = open.tray:match("^bar:.*/(%a+)$")
    if bar then
        local r = S.rect(o, bar, k)
        if r then return on_bar(bar, (bar == "left" or bar == "right") and r.y + r.h / 2 or r.x + r.w / 2) end
    end
    for edge, places in B.places[output] or {} do
        for id, p in places do
            if belongs(open, id) then
                local r = S.rect(o, edge, k)
                if r then return on_bar(edge, ((edge == "left" or edge == "right") and r.y or r.x) + p.at + p.long / 2) end
            end
        end
    end
    return { x = w / 2, y = h / 2, w = 0, h = 0 }
end

local was, from, output, last = nil, nil, "", {}
-- A bar whose card is open stays out.
B.held = function(name, edge) return was ~= nil and from ~= nil and from.edge == edge and output == name end

local PAD = 16
D.view("stage", function()
    local open = open_now()
    if not open then
        if was then
            was = nil
            K.fold(0)
            fact.stage_dim = 0
            Well.gone(0)
            if last.edge_name then B.touch(last.edge_name) end
            after(1, H.closed)
        end
        return
    end
    local key = open.panel .. "|" .. open.face .. "|" .. open.tray
    local new = key ~= was
    if new then
        output = S.focused()
        local press = H.recent()
        if press then output = press.output end
        if (open.output or "") ~= "" then output = open.output end
        was = key
        from = origin(open, output, S.index(output))
        if from.edge then B.touch(from.edge) end
        if T.entered then T.entered(open) end
        Q.output = output
    end
    -- (at the start the bars, and with them the modules' places, are drawn after this)
    if not new and not from.edge and not from.free then from = origin(open, output, S.index(output)) end
    local k = S.index(output)
    local w, h = S.size(k)
    local gap = D.doc("runtime.layout").gap or 8
    local width, write = A.card(open)
    -- (the island's faces and the mods' panels keep to the settings' share of the screen)
    local limited = open.panel == "island" or open.panel == "notifications" or open.panel:sub(1, 4) == "mod:"
    local share = function(key, all, least) return math.max(math.round(all * (D.set("bar." .. key) or 100) / 100), least) end
    if limited then width = math.min(width, share(width > 700 and "card_large_width" or "card_max_width", w, 400)) end
    width = math.min(width, w - 2 * gap)
    local s = K.sheet(0, width - 2 * PAD)
    write(s)
    local most = h - 2 * gap - 60
    if limited and not s.hole then most = math.min(most, share(s.large and "card_large_height" or "card_max_height", h, 160)) end
    local rec = {
        there = true, up = true, w = width, pad = PAD, radius = L.num("popup.radius", L.r_lg), tone = L.popup_bg, alpha = L.alpha, glass = L.glass,
        most = most, edge_name = from.edge,
    }
    -- (between the bars at the sides)
    local x1, _, x2 = S.free(S.layout(output), k)
    local hold = function(v, len) return math.max(math.min(v, x2 - len - gap), x1 + gap) end
    local cx, cy = from.x + from.w / 2, from.y + from.h / 2
    if from.edge == "top" then rec.x, rec.y, rec.edge = hold(cx - width / 2, width), from.y + from.h + gap, 0
    elseif from.edge == "bottom" then rec.x, rec.y, rec.edge = hold(cx - width / 2, width), from.y - gap, 1
    elseif from.edge == "left" then rec.x, rec.y, rec.edge = from.x + from.w + gap, cy, 2
    elseif from.edge == "right" then rec.x, rec.y, rec.edge = from.x - gap - width, cy, 3
    elseif H.press and from.w == 10 then rec.x, rec.y, rec.edge = hold(from.x, width), from.y, 2
    else rec.x, rec.y, rec.edge = (w - width) / 2, h / 2, 2 end
    -- "none" and "fade" stand where they are; the others grow out of where they were pressed.
    rec.fade = true
    if from.edge and L.grows("popup") then rec.ox, rec.oy, rec.ow, rec.oh = from.x, from.y, from.w, from.h
    else rec.ox, rec.oy, rec.ow, rec.oh = rec.x + width * 0.04, rec.edge == 2 and rec.y - s.h * 0.45 or rec.y, width * 0.92, s.h * 0.9 end
    text.stage_on = output
    fact.stage_dim = open.panel:sub(1, 4) == "ask:" and 1 or 0
    if s.hole then
        local tall = math.min(s.h - s.gap + 2 * PAD, rec.most)
        local top = rec.edge == 0 and rec.y or rec.edge == 1 and rec.y - tall or math.clamp(rec.y - tall / 2, 8, math.max(h - tall - 8, 8))
        rec.host = true
        Well.stands(0, s.hole.tell, { output = output, x = math.round(rec.x + PAD), y = math.round(top + PAD + s.hole.y), width = width - 2 * PAD, height = s.hole.h, screen = w })
    else Well.gone(0) end
    last = s:show(rec)
    K.put(0, last)
end)

on("shut", function(p)
    local n = type(p) == "table" and p.sheet or p
    local ask = n == 0 and A.modal()
    if ask and ask.firm then return end
    if n == 0 then T.close() elseif n == 11 then D.act("terminal.blur") elseif n == 5 then D.act("ui.close") end
end)
function T.escape() if A.modal() or not A.back() then T.close() end end

return T
