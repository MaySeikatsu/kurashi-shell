-- The shell's logic: views over the daemon's documents, and where a press, a key and the pointer go.
require("ui/look")
local D = require("ui/daemon")
local H = require("ui/here")
local K = require("ui/kit")
local S = require("ui/screens")
local B = require("ui/bars")
local T = require("ui/stage")
local Y = require("ui/menus")
local P = require("ui/peek")
local W = require("ui/launcher")
local E = require("ui/sidebar")
require("ui/notes")
require("ui/dock")
require("ui/desk")
require("ui/mods")
require("ui/polkit")
local U = require("ui/lock")
Y.close = T.close

local EDGE = { "top", "bottom", "left", "right" }
-- Where on its output a bar's strip counts from.
local function spot(p, edge)
    local w, h = S.size(p.id)
    return edge == "right" and w - 128 + p.x or p.x, edge == "bottom" and h - 128 + (p.y or 0) or p.y or 0
end
K.heard = function(p)
    P.hide()
    if p.sheet < 0 then return B.tapped(p) end
    if p.sheet < 100 then return end
    -- A press on a bar is remembered with its place: the card it opens grows out of it.
    local edge = EDGE[(p.sheet - 100) // 10 + 1]
    local x, y = spot(p, edge)
    H.press = { output = S.name(p.id), edge = edge, x = x, y = y, at = os.clock() }
end

local function felt(edge, k, on)
    S.hover("side" .. edge .. k, on, (edge == "left" or edge == "right") and "side " .. edge or "side flat")
    local d = S.layout(S.name(k)).dock
    if d and d.edge == edge then S.hover("dock" .. k, on, "dock") end
end
K.over = function(p, h)
    local on = p.on == 1 or p.on == true
    if p.sheet <= -10 then return felt(EDGE[-p.sheet - 9], p.id, on) end
    if p.sheet < 0 then return B.hovered(p) end
    if p.id == -1 then
        -- (over the open surface itself: it stays while the pointer is on it)
        local rec = K.last[p.sheet]
        if not rec then return end
        if p.sheet == 9 then for k = 0, S.count() - 1 do S.hover("dock" .. k, on, "dock") end end
        if p.sheet >= 1 and p.sheet <= 3 then
            for _, edge in p.sheet == 1 and { "left" } or p.sheet == 2 and { "right" } or { "top", "bottom" } do
                for k = 0, S.count() - 1 do S.hover("side" .. edge .. k, on, (edge == "left" or edge == "right") and "side " .. edge or "side flat") end
            end
        end
        return
    end
    if p.sheet == 9 and h and h.tip then
        local rec = K.last[9]
        local name = text.dock_on:match("^[^,]*")
        local k = S.index(name)
        local d = S.layout(name).dock
        local w, hh = S.size(k)
        local side = d.edge == "left" or d.edge == "right"
        local rect = side and { x = d.edge == "left" and 0 or w - rec.w, y = 0, w = rec.w, h = hh } or { x = 0, y = d.edge == "top" and 0 or hh - rec.tall, w = w, h = rec.tall }
        return P.rest("dock" .. p.id .. "/" .. p.cell, on, { tip = h.tip, output = name, edge = d.edge, at = side and hh / 2 or p.x, rect = rect })
    end
    if p.sheet >= 100 and h and (h.module or h.tip) then
        local edge = EDGE[(p.sheet - 100) // 10 + 1]
        local side = edge == "left" or edge == "right"
        local place = ((B.places[S.name(p.id)] or {})[edge] or {})[h.module or ""]
        local at = side and (place and place.at + place.long / 2 or 0) or p.x
        P.rest(p.sheet .. "/" .. p.id .. "/" .. p.cell, on, { id = h.module, tip = h.tip, output = S.name(p.id), edge = edge, at = at })
    end
end

on("key_down", function(name)
    if U.key(name) then return end
    if W.up() then return end
    local n = D.peek("runtime.ui").sidebar ~= "" and E.open() or 0
    if K.last[0] and K.last[0].up then n = 0 end
    if K.key_down(n, name) then return end
    if name == "Escape" then
        if n == 0 then T.escape() elseif not require("ui/cards").back() then D.act("sidebar.close") end
    end
end)
on("key", function(name) if W.up() then W.key(name) end end)
