-- The daemon's documents, through the bridge. A view says how it is drawn; the documents it read while it was drawn are the
-- ones it is drawn again for, and the ones nobody reads are let go (nothing is polled, nothing is held for a closed view).
local D = { up = false }

local docs = {}      -- name -> { is = value, readers = { [view] = true }, asked = bool }
local waiting = {}   -- request -> function
local next_id = 0
local views, dirty, order = {}, {}, {}
local now, flushing = nil, false
local icons = {}     -- name -> path, false where there is none, or "" while it is looked for
local masks = {}     -- name -> the drawing of a symbolic one
local bridge

local function say(msg) write(bridge, json.encode(msg) .. "\n") end

local function merge(old, patch)
    if type(patch) ~= "table" then return patch end
    -- (a list replaces a list: a patch only has members)
    if patch[1] ~= nil or type(old) ~= "table" or old[1] ~= nil then
        if patch[1] ~= nil or next(patch) == nil then return patch end
        old = {}
    end
    for k, v in patch do
        if v == D.null then old[k] = nil else old[k] = merge(old[k], v) end
    end
    return old
end

-- ── views ───────────────────────────────────────────────────────────────

local function drop(name, view)
    local d = docs[name]
    if not d then return end
    d.readers[view] = nil
    if next(d.readers) == nil then
        docs[name] = nil
        say({ unwatch = name })
    end
end

local function draw(view)
    local had = view.docs
    view.docs = {}
    if view.tick then
        cancel(view.tick)
        view.tick = nil
    end
    now = view
    -- (everything drawn has the theme in it)
    D.doc("theme")
    local ok, why = pcall(view.draw)
    now = nil
    if not ok then log(view.name, why) end
    for name in had do
        if not view.docs[name] then drop(name, view) end
    end
end

local function flush()
    flushing = false
    -- (a view drawn may ask for another: a few turns, not for ever)
    for _ = 1, 4 do
        if next(dirty) == nil then return end
        local todo = dirty
        dirty = {}
        for _, view in order do
            if todo[view] then draw(view) end
        end
    end
end

function D.touch(view)
    if type(view) == "string" then view = views[view] end
    if not view then return end
    dirty[view] = true
    if not flushing then
        flushing = true
        after(1, flush)
    end
end

-- A view: `draw` reads documents and writes facts; it is drawn when one of them changed, or when it is touched.
function D.view(name, fn)
    local view = { name = name, draw = fn, docs = {} }
    views[name] = view
    order[#order + 1] = view
    D.touch(view)
    return view
end

local NONE = {}
-- For state that is no document: `readers` gets the view that is being drawn.
function D.reading(readers)
    if now then readers[now] = true end
end
-- Draws the view that is being drawn again in `ms`; once, whatever it asked before.
function D.tick(ms)
    local view = now
    if not view then return end
    if view.tick then cancel(view.tick) end
    view.tick = after(ms, function()
        view.tick = nil
        D.touch(view)
    end)
end

function D.doc(name)
    local d = docs[name]
    if not d then
        d = { readers = {}, is = nil }
        docs[name] = d
        say({ watch = name })
    end
    if now then
        d.readers[now] = true
        now.docs[name] = true
    end
    return d.is or NONE
end

-- Whether it is here at all.
function D.has(name) return docs[name] ~= nil and docs[name].is ~= nil end

-- The document outside a view: what was last heard, without holding it.
function D.peek(name) return docs[name] and docs[name].is or NONE end

-- ── asking ──────────────────────────────────────────────────────────────

local function ask(msg, back)
    if back then
        next_id += 1
        msg.id = next_id
        waiting[next_id] = back
    end
    say(msg)
end

function D.act(action, args, back) ask({ act = action, args = args or {} }, back) end
-- Closes the card, then: the page of Settings, or another thing that must not open under it.
function D.after_close(fn) D.act("ui.close", {}, fn) end
function D.then_open(page) D.after_close(function() D.act("settings.open", page) end) end
function D.query(kind, q, back) ask({ query = kind, q = q }, back) end
function D.undo(back) ask({ undo = true }, back) end
function D.redo(back) ask({ redo = true }, back) end
function D.polkit(what, more)
    local msg = more or {}
    msg.polkit = what
    say(msg)
end
function D.apply(ops, back) ask({ apply = ops }, back) end
function D.intent(key, value) say({ intent = key, value = value }) end

function D.mask(name) return masks[name or ""] end
-- The file of an icon's name: "" until it is known, and where there is none.
function D.icon(name)
    if not name or name == "" then return "" end
    local path = icons[name]
    if path == nil then
        icons[name] = ""
        say({ icon = name })
        path = ""
    end
    if path == "" and now then
        icons[0] = icons[0] or {}
        icons[0][now] = true
    end
    return path or ""
end

-- ── words ───────────────────────────────────────────────────────────────

function D.has_word(key) return (D.doc("i18n").strings or NONE)[key] ~= nil end
function D.locale() return D.doc("i18n").locale or "en" end

function D.tr(key, values)
    if not key or key == "" then return "" end
    local s = (D.doc("i18n").strings or NONE)[key] or key
    if values then
        s = s:gsub("{([%w_]+)}", function(k) return values[k] ~= nil and tostring(values[k]) or nil end)
    end
    return s
end

-- A sentence as the daemon composes them: a key, or a key with its values.
function D.sentence(v)
    if type(v) ~= "table" then return D.tr(v) end
    local args = {}
    for k, a in v.args or NONE do args[k] = type(a) == "string" and D.tr(a) or a end
    return D.tr(v.key, args)
end

-- A setting in effect, an output's own first.
function D.entry(key, output)
    local c = D.doc("config")
    local own = output and c.outputs and c.outputs[output]
    return own and own[key] or (c.values or NONE)[key]
end
function D.set(key, output)
    local e = D.entry(key, output)
    return e and e.value
end

-- ── the line to the bridge ──────────────────────────────────────────────

local function heard(line)
    -- (what the bridge says of itself comes the same way)
    local ok, m = pcall(json.decode, line)
    if not ok or type(m) ~= "table" then return log("bridge", line) end
    if m.doc then
        local d = docs[m.doc]
        if d then
            if m.to ~= nil then d.is = merge(d.is, m.to) else d.is = m.is end
            for view in d.readers do D.touch(view) end
            if D.changed[m.doc] then D.changed[m.doc](d.is or NONE) end
        end
    elseif m.re then
        local back = waiting[m.re]
        waiting[m.re] = nil
        if back then back(m.err == nil, m.err or m.ok) end
    elseif m.icon then
        icons[m.icon] = m.path or false
        masks[m.icon] = m.mask
        if m.path and icons[0] then
            for view in icons[0] do D.touch(view) end
            icons[0] = nil
        end
    elseif m.polkit or m.open then
        local on_it = D.told[m.polkit and "polkit" or "open"]
        if on_it then on_it(m.open or m) end
    elseif m.link ~= nil then
        D.up = m.link
        for _, view in order do D.touch(view) end
    end
end

-- Now, in milliseconds.
function D.now() return os.time() * 1000 end
-- The same to the millisecond: the system's clock counts seconds here, the steady one tells how far into it we are.
local ahead = 0
function D.clock()
    ahead = math.max(ahead, os.time() - os.clock())
    return (ahead + os.clock()) * 1000
end

D.changed = {}
D.told = {}   -- what the bridge says that is no document: polkit's questions, the page Settings opens at
-- (a null is not told from "not there", so the bridge has a word for "taken away")
D.null = "\1"

bridge = spawn("kurashi-pleamar", { "bridge" }, heard, function(_, code)
    log("the bridge ended", code)
    D.up = false
    for _, view in order do D.touch(view) end
end, { stdin = "open", errors = true })

return D
