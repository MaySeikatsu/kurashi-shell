-- The shell's logic: views over the daemon's documents. Order matters only for the first drawing of a round.
require("ui/look")
local H = require("ui/here")
local K = require("ui/kit")
local S = require("ui/screens")
local B = require("ui/bars")
local T = require("ui/stage")
require("ui/notes")

-- A press on a bar is remembered with its place: the card it opens grows out of it.
K.heard = function(p)
    if p.sheet < 0 then
        B.tapped(p)
    elseif p.sheet >= 100 then
        local edge = S.EDGES[(p.sheet - 100) // 10 + 1]
        local w, h = S.size(p.id)
        H.press = { output = S.name(p.id), edge = edge, x = edge == "right" and w - 128 + p.x or p.x, y = edge == "bottom" and h - 128 + p.y or p.y, at = os.clock() }
    end
end
K.over = function(p)
    if p.sheet < 0 then B.hovered(p) end
end
on("key_down", function(name)
    if name == "Escape" then T.escape() end
end)
