-- The monitors, by the number of the scene's copy on them, and what the daemon's layout says for each.
local D = require("ui/daemon")
local M = {}
M.EDGES = { "top", "bottom", "left", "right" }

-- (what the renderer measured comes as an event, the names as texts)
local sizes, readers = {}, {}
local function changed() for view in readers do D.touch(view) end end
on("monitor", function(p)
    if p.w > 0 and p.h > 0 then
        sizes[p.k] = { p.w, p.h }
        changed()
    end
end)
-- (a logic started again has missed them)
on("shown", function() emit("measure_again") end)
for k = 0, 3 do on("text:screen." .. k .. ".name", changed) end

function M.count()
    D.reading(readers)
    local n = 0
    for k in sizes do n = math.max(n, k + 1) end
    return n
end
function M.name(k)
    D.reading(readers)
    return text["screen." .. k .. ".name"] or ""
end
function M.size(k)
    D.reading(readers)
    local s = sizes[k] or { 1920, 1080 }
    return s[1], s[2]
end
function M.index(name)
    for k = 0, M.count() - 1 do if M.name(k) == name then return k end end
    return 0
end
-- The output's own entry in a document kept by output, "*" for one the daemon does not know yet.
function M.pick(t, name) return t and (t[name] or t["*"]) end

local ALONE = { edges = { top = { bar = true, size = 32, draw = "dynamic", visibility = "always", reserve = 32, holder = "bar", inset = 0, zones = {} } } }
function M.layout(name) return M.pick(D.doc("runtime.layout").outputs, name) or ALONE end

-- What stands on an edge: a bar, or modules without one.
function M.edge(o, edge)
    local e = (o.edges or {})[edge]
    if not e then return nil end
    local z = e.zones or {}
    if e.bar or #(z.start or {}) + #(z.center or {}) + #(z["end"] or {}) > 0 then return e end
    return nil
end
function M.thick(e)
    local size = e.size or 0
    return size > 0 and size or D.doc("runtime.layout").bar_size or 32
end
-- Where the edge's bar stands on its output.
function M.rect(o, edge, k)
    local e = M.edge(o, edge)
    if not e then return nil end
    local w, h = M.size(k)
    local gap = D.doc("runtime.layout").gap or 8
    local thick, inset = M.thick(e), e.inset or 0
    local side = edge == "left" or edge == "right"
    local from, till = 0, 0
    if side then
        from, till = (e.span or {}).start or 0, (e.span or {})["end"] or 0
    elseif e.draw == "floating" then
        local band = (o.frame or {}).band or {}
        from, till = (band.left or 0) + gap, (band.right or 0) + gap
    end
    local r = { from = from, till = till, thick = thick, inset = inset }
    if side then
        r.x, r.y, r.w, r.h = edge == "left" and inset or w - inset - thick, from, thick, h - from - till
    else
        r.x, r.y, r.w, r.h = from, edge == "top" and inset or h - inset - thick, w - from - till, thick
    end
    return r
end
-- The output without what its bars cover.
function M.free(o, k)
    local w, h = M.size(k)
    local x, y, x2, y2 = 0, 0, w, h
    for _, edge in M.EDGES do
        local r = M.rect(o, edge, k)
        if r then
            if edge == "top" then y = math.max(y, r.y + r.h) elseif edge == "bottom" then y2 = math.min(y2, r.y)
            elseif edge == "left" then x = math.max(x, r.x + r.w) else x2 = math.min(x2, r.x) end
        end
    end
    local band = (o.frame or {}).band or {}
    return math.max(x, band.left or 0), math.max(y, band.top or 0), math.min(x2, w - (band.right or 0)), math.min(y2, h - (band.bottom or 0))
end

-- The output a card, a toast or the launcher belongs on: the one whose workspace has the focus.
function M.focused()
    local ui = D.doc("runtime.ui")
    if (ui.output or "") ~= "" then return ui.output end
    for name, list in D.doc("svc.workspaces").outputs or {} do
        for _, p in list do if p.focused and name ~= "*" then return name end end
    end
    return M.name(0)
end

-- ── coming and going ────────────────────────────────────────────────────

local over, out, wait = {}, {}, {}
-- The pointer came to a surface that hides, or left it: out after the layout's delay, back in 420 ms after it.
function M.hover(key, on, view)
    if over[key] == on then return end
    over[key] = on
    if wait[key] then cancel(wait[key]) end
    wait[key] = after(on and D.peek("runtime.layout").reveal_delay_ms or on and 250 or 420, function()
        wait[key] = nil
        if out[key] ~= on then
            out[key] = on
            D.touch(view)
        end
    end)
end
-- Shown by its key (`layout.toggle`).
function M.asked(target, name)
    for _, v in D.doc("runtime.ui").shown or {} do
        if v == target .. "@" .. name or v == target .. "@*" then return true end
    end
    return false
end
-- No window on the output's workspace. Not known is not empty.
function M.empty_desk(name)
    local t = M.pick(D.doc("svc.workspaces").tasks, name)
    return t ~= nil and #t == 0
end
function M.shown(key, visibility, target, name)
    if visibility == nil or visibility == "" or visibility == "always" then return true end
    if visibility == "hidden" then return M.asked(target, name) end
    if visibility == "empty_desktop" and M.empty_desk(name) then return true end
    return out[key] == true
end

return M
