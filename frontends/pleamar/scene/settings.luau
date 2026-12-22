-- Settings' logic: the window's size, its keys, and the pages of ui/settings.luau.
require("ui/look")
local K = require("ui/kit")
local P = require("ui/settings")

on("window", function(p) P.sized(p.w, p.h) end)
on("shown", function() emit("measure_again") end)
on("key_down", P.key)
K.heard = function(p, h) if p.cell < 0 or p.id == -1 or not h then P.left() end end
