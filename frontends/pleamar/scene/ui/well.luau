-- The empty place in a sheet that a program's own window fills. The mod is told where it stands once it rests, and when
-- it moves or goes.
local W = {}

local at = {}
-- `n`: the sheet. `tell(what, spot, fresh)`: "rests", "moves" or "closed".
function W.stands(n, tell, spot, settle)
    local key = ("%s %d %d %d %d"):format(spot.output, spot.x, spot.y, spot.width, spot.height)
    local w = at[n]
    if w and w.tell ~= tell then
        W.gone(n)
        w = nil
    end
    if w and w.key == key then return end
    if w then
        cancel(w.later)
        if w.told then tell("moves", w.spot) end
    end
    w = { key = key, tell = tell, spot = spot, fresh = w == nil or w.fresh }
    at[n] = w
    -- (it stands still once the spring that opened its sheet does)
    w.later = after(settle or 380, function()
        w.told = true
        tell("rests", spot, w.fresh)
        w.fresh = false
    end)
end
function W.gone(n)
    local w = at[n]
    if not w then return end
    at[n] = nil
    cancel(w.later)
    if not w.fresh then w.tell("closed", w.spot) end
end
return W
