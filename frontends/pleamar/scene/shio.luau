-- Shio, the showcase (showcase/README.md): the shell's own logic, and where its water comes from.
local K = require("ui/kit")
local L = require("ui/look")
local N = require("ui/notes")
local P = require("ui/peek")
local S = require("ui/screens")
local Tide = require("shio/tide")

-- What opens out of the bar is a drop of it: it does not fade in, it is poured. The launcher comes out of the bar's middle.
local put = K.put
K.put = function(n, rec)
    if n == 0 and rec.up then
        local pour = rec.edge_name == "top" and L.grows("panel")
        rec.fade = not pour
        fact.pour_on = pour and S.index(text.stage_on) or -1
        -- (without motion it fades in where it stands: shio/panel.plm)
        if not L.grows("panel") then rec.ox, rec.oy, rec.ow = rec.x, rec.y, rec.w end
    elseif n == 5 and rec.up then
        local k = S.index(text.finder_on)
        local bar = L.grows("launcher") and S.edge(S.layout(text.finder_on), "top")
        local r = bar and bar.bar and S.rect(S.layout(text.finder_on), "top", k)
        fact.seek_on = r and k or -1
        if r then rec.fade, rec.ox, rec.oy, rec.ow, rec.oh = false, S.size(k) / 2 - 60, r.y, 120, r.h end
    end
    put(n, rec)
end
local hang = N.put
N.put = function(rec) hang(Tide.rain(rec, N.ids)) end

require("shell")

-- The words of the tide, where the pointer rests on the water.
local lines = P.mod_lines
P.mod_lines = function(part) return part == "shio" and Tide.words or lines(part) end
local over = K.over
K.over = function(p, h)
    over(p, h)
    local edge = p.sheet == -1 and "top" or p.sheet == -2 and "bottom"
    if edge then P.rest("tide", p.on == 1 or p.on == true, { id = "mod:shio", output = S.name(p.id), edge = edge, at = p.x }) end
end
