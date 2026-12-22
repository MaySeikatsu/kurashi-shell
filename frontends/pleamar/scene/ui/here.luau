-- What only this frontend knows: which page is shown, what was pressed where, which request is still waiting. Everything
-- else is a document.
local D = require("ui/daemon")
local H = {}

local readers = {}
local function fresh()
    return {
        page = "", by = "",   -- the page of quick settings, and the module that opened it there
        edit = nil,           -- the tiles while they are edited
        month = 0, day = "",  -- the clock's card: months turned by, the day chosen
        unfolded = "",        -- the list that is open
        menu = nil,           -- a tray item's menu: { id, tree | why }
        dock = nil,           -- the dock tile whose menu is open: { output, key }
        crowd = nil,          -- the modules a bar had no room for: { output, edge, zone }
        armed = "",           -- what waits for its second press
        own = {},             -- what each mod's card remembers while it is open
        writing = "",         -- the field that is written in
    }
end
local S = fresh()
S.tabs, S.scope, S.requests = {}, "", {}   -- a sidebar's section; the output Settings is on; what waits
H.press = nil                 -- the last press on a module: { output, edge, x, y, w, h, at }

-- Read in a view, it draws the view again when something of it changes.
function H.of()
    D.reading(readers)
    return S
end
function H.set(what)
    for k, v in what do S[k] = v end
    for view in readers do D.touch(view) end
end
function H.clear(...)
    for _, k in { ... } do S[k] = nil end
    H.set({})
end
-- The card closed: its page, its edit and what failed in it are over.
function H.closed()
    for _, k in { "edit", "menu", "dock", "crowd" } do S[k] = nil end
    for key, r in S.requests do
        if r ~= true then S.requests[key] = nil end
    end
    H.set(fresh())
end

function H.recent(ms)
    local p = H.press
    return p and os.clock() - p.at < (ms or 1500) / 1000 and p or nil
end

-- ── requests: pending until the daemon answers, then nothing, or why not ──

function H.pending(key) return H.of().requests[key] == true end
function H.failed(key)
    local r = H.of().requests[key]
    return type(r) == "string" and r or nil
end

function H.refusal(err, fallback)
    local msg = err and err.msg or ""
    if msg ~= "" and D.has_word(msg) then return D.tr(msg) end
    if msg ~= "" and D.has_word("settings.err." .. msg) then return D.tr("settings.err." .. msg) end
    return D.tr(fallback or "settings.err.internal")
end
local function settle(key, fallback, after_it)
    return function(ok, got)
        S.requests[key] = nil
        if not ok then S.requests[key] = H.refusal(got, fallback) end
        H.set({})
        if after_it then after_it(ok, got) end
    end
end
function H.request(key, action, args, fallback, after_it)
    if S.requests[key] == true then return end
    S.requests[key] = true
    H.set({})
    D.act(action, args, settle(key, fallback, after_it))
end

-- Settings: only the last edit of a key waits for the one that is on its way (a slider that is dragged).
local waiting = {}
function H.apply(ops, key, fallback)
    if S.requests[key] == true then
        waiting[key] = ops
        return
    end
    S.requests[key] = true
    H.set({})
    D.apply(ops, settle(key, fallback, function()
        local next_one = waiting[key]
        waiting[key] = nil
        if next_one then H.apply(next_one, key, fallback) end
    end))
end
function H.write(setting, value, key, fallback, output)
    H.apply({ { set = setting, value = value, output = output } }, key or setting, fallback)
end

-- A destructive press: the first arms it for 3 s, the second within them is it.
function H.sure(key)
    if S.armed == key then
        H.set({ armed = "" })
        return true
    end
    H.set({ armed = key })
    after(3000, function()
        if S.armed == key then H.set({ armed = "" }) end
    end)
    return false
end

-- Opens quick settings on a page, or closes them where that page is the one shown for the same module.
function H.open_page(page, by)
    local open = D.peek("runtime.ui").panel == "quick"
    if open and S.page == page and S.by == by then
        D.act("ui.close")
        return
    end
    H.set({ page = page, by = by })
    if not open then D.act("quick.toggle") end
end

return H
