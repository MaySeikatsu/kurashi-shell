-- The bundled mods' own drawings: a widget, a card, a tile, a face of the island, a card on the desk and what they set into
-- the shell's own cards. Each lives in mods/<id>.luau and is read when its mod is on. A mod is a table with any of:
--   width · glance() -> { icon, text, label, ink, filled, lead, dim, press, middle, wheel }, or nil for nothing
--   panel(s) · expanded(s) · desk(card) -> function(s), or nil · face(f) · tile() -> { icon, label, line, on, press, page }
--   peek() -> lines · slot(name, about) -> function(s), or nil · days() -> { [iso] = { n, ink } }
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local C = require("ui/controls")
local A = require("ui/cards")
local I = require("ui/island")
local M = require("ui/modules")
local Q = require("ui/quick")
local T = require("ui/peek")
local tr = D.tr
local Day = A.Day
local G = { Day = Day, hhmm = C.hhmm }

local HAS = {}
for _, id in {
    "ai", "anki", "automations", "calendar", "handwriting", "health", "lyrics", "screentime", "sessions", "sysmon", "tasks", "terminal", "timer", "voice", "wallpaper", "weather", "webdock",
} do HAS[id] = true end
local loaded = {}
local function native(id)
    if not HAS[id] then return nil end
    if loaded[id] == nil then
        local ok, got = pcall(require, "mods/" .. id)
        if not ok then log("mod", id, got) end
        loaded[id] = ok and got or false
        if ok and got.always then D.view("mod " .. id, function() got.always(G.enabled(id)) end) end
    end
    return loaded[id] or nil
end

function G.entry(id)
    for _, m in D.doc("mods").mods or {} do if m.id == id then return m end end
    return nil
end
D.view("mods", function() for id in HAS do if G.enabled(id) then native(id) end end end)
local function enabled(id)
    local e = G.entry(id)
    return e ~= nil and e.state == "enabled"
end
G.enabled = enabled
function G.name(id)
    local key = "mod-" .. id .. ".name"
    if D.has_word(key) then return tr(key) end
    local e = G.entry(id)
    return e and (e.name or "") ~= "" and tr(e.name) or id
end

-- ── what the mods share ─────────────────────────────────────────────────

function G.own(id) return D.doc("mod." .. id) end
-- An action of a mod; what it refuses stands in its card.
function G.ask(id, action, args, back) H.request("mod:" .. id, action, args, "quick.options.refused", back) end
G.refusal = H.refusal
function G.go(id, action, args) return function() G.ask(id, action, args) end end
function G.open(id) return G.go(id, "mod.panel.open", { id = id, panel = id }) end
function G.settings(key) return function() D.then_open({ key = key }) end end
function G.state(id)
    local own = H.of().own
    own[id] = own[id] or {}
    return own[id]
end
function G.put(id, what)
    local s = G.state(id)
    for k, v in what do
        if v == G.none then s[k] = nil else s[k] = v end
    end
    H.set({})
end
G.none = {}
function G.putting(id, what) return function() G.put(id, what) end end

-- A field whose text goes away once it is sent.
function G.field(id, key, hint, on, o)
    o = o or {}
    o.key, o.hint, o.value = id .. "." .. key, tr(hint, o.hint_of), G.state(id)[key] or ""
    o.done = function(t)
        t = t:match("^%s*(.-)%s*$")
        if t == "" then return end
        G.state(id)[key] = nil
        if o.always then text["ask_card"] = "" end
        on(t)
    end
    o.typed = function(t) G.state(id)[key] = t end
    return K.field(o)
end
function G.key(icon, label, go, o) return K.key(icon, D.has_word(label) and tr(label) or label, go, o or { side = 28 }) end
function G.button(icon, label, go, primary)
    return K.button(D.has_word(label) and tr(label) or label, go, { icon = icon ~= "" and icon or nil, primary = primary, iink = primary and L.on_accent or nil, h = 32, ts = L.label })
end
function G.tabs(list, at, pick)
    local cells = {}
    for i, t in list do cells[i] = K.chip(tr(t[2]), t[1] == at, function() pick(t[1]) end) end
    return cells
end
function G.check(on, label, go, off)
    return K.key(on and "check_box" or "check_box_outline_blank", label, go, { side = 24, is = 19, filled = on, tink = on and L.accent or L.dim, off = off })
end
function G.note(s, t, o)
    o = o or {}
    o.ts, o.tink = o.ts or L.label, o.tink or L.dim
    return s:para(t, o)
end
-- Figures with their names, some in a row.
function G.facts(s, list, n)
    n = n or #list
    for i = 1, #list, n do
        local cells = {}
        for j = i, math.min(i + n - 1, #list) do
            local f = list[j]
            cells[#cells + 1] = K.cell({
                t = f.value, ts = L.title, wt = L.bold, sub = f.word and f.word ~= "" and f.label .. " · " .. f.word or f.label, tink = f.ink, h = 50, grow = true, fill = L.low, fa = 1, rad = L.r_md, pad = 10,
            })
        end
        s:line(cells)
    end
end
local function hex(n) return L.hex(n) end
-- Bars side by side with their names under them; the one that is `lit` is full.
function G.bars(s, values, names, tall, ink, lit, most)
    local n = #values
    if n == 0 then return end
    local top = most or 0
    for _, v in values do top = math.max(top, v) end
    local w = s.w
    local step = w / n
    local bw = math.min(step * 0.62, 34)
    local out = {}
    for i, v in values do
        local h = top > 0 and math.max(v / top * (tall - 2), v > 0 and 2 or 1) or 1
        out[i] = ('<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" rx="%.1f" fill="%s" fill-opacity="%s"/>'):format((i - 0.5) * step - bw / 2, tall - h, bw, h, math.min(3, h / 2), hex(ink), (lit == nil or lit == i) and "1" or "0.45")
    end
    s:picture(K.svg(table.concat(out), math.ceil(w), tall), w, tall)
    if names and n <= 12 then
        local cells = {}
        for i, t in names do cells[i] = K.text(t, { ts = L.caption, tink = L.dim, w = step, h = 16, al = 0.5 }) end
        s:line(cells, { gap = 0 })
    end
end
-- A line through values; those that are nil leave a gap. `lines`: { { values, ink, fill } }.
function G.graph(s, lines, tall, lo, hi, o)
    o = o or {}
    local w = o.w or s.w
    local out = { ('<rect width="%d" height="%d" rx="6" fill="%s"/>'):format(w, tall, hex(L.low)) }
    for _, l in lines do
        local n = l.n or #l.values
        local path, first, x = {}, nil, 0
        for i = 1, n do
            local v = l.values[i]
            if type(v) == "number" then
                x = (i - 1) / math.max(n - 1, 1) * (w - 8) + 4
                local y = tall - 4 - math.clamp((v - lo) / math.max(hi - lo, 1e-6), 0, 1) * (tall - 8)
                path[#path + 1] = ("%s%.1f %.1f"):format(#path == 0 and "M" or "L", x, y)
                first = first or x
            end
        end
        if #path > 1 then
            local d = table.concat(path)
            if l.fill then out[#out + 1] = ('<path d="%sL%.1f %dL%.1f %dZ" fill="%s" fill-opacity="0.18"/>'):format(d, x, tall - 4, first, tall - 4, hex(l.ink)) end
            out[#out + 1] = ('<path d="%s" fill="none" stroke="%s" stroke-width="2" stroke-linejoin="round" stroke-linecap="round"/>'):format(d, hex(l.ink))
        end
    end
    local pic = K.svg(table.concat(out), math.ceil(w), tall, o.bare)
    if o.bare then return pic end
    s:picture(pic, w, tall)
end
-- A share of the whole in one line of parts: { { share, ink } }.
function G.parts(s, parts, tall)
    local out, x, w = {}, 0, s.w
    for _, p in parts do
        local n = p.share * w
        if n > 0.5 then out[#out + 1] = ('<rect x="%.1f" width="%.1f" height="%d" rx="3" fill="%s" fill-opacity="%s"/>'):format(x, math.max(n - 2, 1), tall, hex(p.ink), p.dim and "0.25" or "1") end
        x += n
    end
    s:picture(K.svg(table.concat(out), math.ceil(w), tall), w, tall)
end
local function xml(s) return (s:gsub("&", "&amp;"):gsub("<", "&lt;"):gsub('"', "&quot;")) end
-- Pictures in a grid, each with its name under it: { path, name, lit, go, label, ink, colors }.
function G.shots(s, list, per, tall)
    local gap = 8
    local w = (s.w - (per - 1) * gap) / per
    for i = 1, #list, per do
        local out, keys, names = {}, {}, {}
        for j = 0, per - 1 do
            local p = list[i + j]
            if p then
                local x = j * (w + gap)
                out[#out + 1] = ('<clipPath id="c%d"><rect x="%.1f" y="1" width="%.1f" height="%.1f" rx="8"/></clipPath><rect x="%.1f" y="1" width="%.1f" height="%.1f" rx="8" fill="%s"/>'):format(j, x + 1, w - 2, tall - 2, x + 1, w - 2, tall - 2, hex(L.high))
                if K.file(p.path) ~= "" then out[#out + 1] = ('<image href="%s" x="%.1f" y="1" width="%.1f" height="%.1f" preserveAspectRatio="xMidYMid slice" clip-path="url(#c%d)"/>'):format(xml(K.file(p.path)), x + 1, w - 2, tall - 2, j) end
                for n, c in p.colors or {} do if n <= 4 then out[#out + 1] = ('<circle cx="%.1f" cy="%.1f" r="4" fill="%s" stroke="#000" stroke-opacity="0.3"/>'):format(x + w - 8 - (n - 1) * 10, tall - 9, xml(c)) end end
                if p.lit then out[#out + 1] = ('<rect x="%.1f" y="1.5" width="%.1f" height="%.1f" rx="8" fill="none" stroke="%s" stroke-width="3"/>'):format(x + 1.5, w - 3, tall - 3, hex(L.accent)) end
            end
            keys[j + 1] = K.cell({ t = "", w = w, h = tall, rad = 8, go = p and p.go, label = p and (p.label or p.name) })
            names[j + 1] = K.text(p and p.name or "", { ts = L.caption, tink = p and p.ink or L.dim, w = w, h = 16 })
        end
        s:picture(K.svg(table.concat(out), math.ceil(s.w), tall), s.w, tall, { cells = keys, gap = gap })
        s:line(names, { gap = gap })
    end
end
-- One of the four colours of data, by rank from 1.
function G.data(rank) return L["d" .. ((rank - 1) % 4 + 1)] end

-- What an action answered, under its name.
function G.got(v, key)
    if type(v) ~= "table" then return nil end
    return type(v.data) == "table" and v.data[key] or v[key]
end
-- What a mod asks in the middle of the screen, whatever is open.
A.modal = function()
    for id in HAS do
        local m = enabled(id) and native(id)
        local on = m and m.asking and m.asking()
        if on then return { panel = "ask:" .. id, face = "", tray = "", output = on.output } end
    end
    return nil
end
A.menus.ask = function(open)
    local id = open.panel:sub(5)
    local m = native(id)
    return m.ask_width or 420, function(s)
        m.ask_card(s)
        Q.error(s, "mod:" .. id)
    end
end
A.dismiss = function(panel) native(panel:sub(5)).dismiss() end
-- The mod whose card is open, for its keys.
local function shown()
    local ui = D.peek("runtime.ui")
    local p = ui.panel or ""
    if p == "island" then return (ui.face or "") end
    return p:match("^mod:([^:]+)")
end
A.mod_back = function()
    local id = shown()
    local m = id and loaded[id]
    return m and m.back and m.back() or false
end
K.first_key = function(name)
    local ask = A.modal()
    if ask then return native(ask.panel:sub(5)).ask_key(name) end
    local id = shown()
    local m = id and loaded[id]
    return m and m.key and m.key(name) or false
end

function G.today() return Day.parse(os.date("%Y-%m-%d")) end
function G.weekday(iso)
    local n = type(iso) == "number" and iso or Day.parse(iso)
    return n and tr("clock.weekday." .. (Day.weekday(n) + 1)) or ""
end
-- "22 Dec", or "12月22日".
function G.short_day(n)
    local y, m, d = Day.date(n)
    if D.locale():sub(1, 2) == "ja" then return ("%d月%d日"):format(m, d) end
    return ("%d %s"):format(d, os.date("%b", os.time({ year = y, month = m, day = 15, hour = 12 })))
end
function G.day_of(seconds) return Day.parse(os.date("%Y-%m-%d", math.floor(seconds))) end
-- "1 h 15 min"
function G.length(minutes, h, min)
    local m = math.round(math.max(minutes or 0, 0))
    h, min = tr(h), tr(min)
    if m < 60 then return ("%d %s"):format(m, min) end
    if m % 60 == 0 then return ("%d %s"):format(m // 60, h) end
    return ("%d %s %d %s"):format(m // 60, h, m % 60, min)
end
-- An app's id as a name: "org.gnome.Nautilus" is Nautilus.
function G.app_name(id)
    local parts = {}
    for p in (id:gsub("%.desktop$", "")):gmatch("[^.]+") do parts[#parts + 1] = p end
    local last = parts[#parts] or ""
    local small = last:lower()
    if #parts > 1 and (small == "desktop" or small == "app" or small == "client" or small == "bin") then last = parts[#parts - 1] end
    last = last:gsub("[-_]", " ")
    return last:sub(1, 1):upper() .. last:sub(2)
end
function G.num(v, digits)
    if type(v) ~= "number" then return "—" end
    return digits and ("%." .. digits .. "f"):format(v) or ("%d"):format(math.round(v))
end
-- A question that a key asked, with the answer that does it.
function G.sure(s, question, yes, no, on, cancel)
    s:para(question, { ts = L.label, lines = 4 })
    s:line({ K.button(yes, on, { primary = true, h = 32, ts = L.label }), K.button(no, cancel, { h = 32, ts = L.label }) })
end
-- Drawn again at the next whole second, or at the next minute.
function G.tick() D.tick(1000) end
function G.minute() D.tick(60050 - os.time() % 60 * 1000) end

-- ── where the shell asks ────────────────────────────────────────────────

local function split(part)
    local id, rest = part:match("^([^:]+):?(.*)$")
    return id or part, rest or ""
end

M.mods = function(part, at)
    local id = split(part)
    if not enabled(id) then return {} end
    local m = native(id)
    local g = m and m.glance and m.glance(at)
    if not g then return {} end
    local open = (D.doc("runtime.ui").panel or ""):sub(1, #id + 5) == "mod:" .. id .. ":"
    local words = g.text or ""
    if at.side and (utf8.len(words) or 0) > 6 then words = "" end
    local h = at.thick - 6
    local ink = g.dim and L.mix(L.bar_fg, L.bar_bg, 0.4) or L.bar_fg
    local cells = {}
    for i, c in g.leads or { g.lead } do
        c.go, c.middle, c.label = g.press, g.middle, g.label
        cells[i] = c
    end
    if #cells > 0 and words == "" then return cells end
    local icon = #cells == 0 and (g.icon or "") ~= "" and g.icon or nil
    if not icon and words == "" then return cells end
    cells[#cells + 1] = K.cell({
        icon = icon, filled = g.filled, iink = g.ink or ink, t = words, ts = at.side and L.caption or L.body, tink = ink, h = h, pad = words ~= "" and 6 or 0, near = 5, hug = words ~= "", w = words == "" and h or nil, most = 260,
        rad = L.r_sm, fill = L.selected, fa = open and 1 or 0, go = g.press, middle = g.middle, wheel = g.wheel and function(by) g.wheel(by > 0) end or nil, label = g.label or words,
    })
    return cells
end
setmetatable(I.mods, { __index = function(_, id)
    local e = G.entry(id)
    if not e then return nil end
    local m = native(id)
    return function(f)
        f.icon = (e.icon or "") ~= "" and e.icon or "extension"
        if m and m.face then m.face(f) end
    end
end })
local function width(m)
    local w = m and m.width
    return type(w) == "function" and w() or w or 420
end
A.mod_name = G.name
A.mod_face = function(id)
    local m = native(id)
    local draw = m and (m.expanded or m.panel)
    if not draw then return nil end
    return width(m), function(s)
        draw(s)
        Q.error(s, "mod:" .. id)
    end
end
A.mod_panel = function(part)
    local id = split(part)
    local m = native(id)
    return width(m), function(s)
        s.large = m and m.large
        if enabled(id) and m and m.panel then
            m.panel(s, part)
            return Q.error(s, "mod:" .. id)
        end
        local why = not G.entry(id) and "unknown" or not enabled(id) and "off" or "no_panel"
        s:empty("extension", tr("sidebar.left.missing." .. why, { name = G.name(id) }))
    end
end
A.mod_desk = function(part)
    local id, card = split(part)
    local m = enabled(id) and native(id)
    return m and m.desk and m.desk(card) or nil
end
-- The mods that fill a place, in the daemon's order: it knows which are on and ready.
local function filled(slot)
    local out = {}
    for _, e in D.doc("runtime.slots")[slot] or {} do
        local m = native(e.mod)
        if m then out[#out + 1] = m end
    end
    return out
end
A.slot = function(name, s, about)
    for _, m in filled(name) do
        local write = m.slot and m.slot(name, about)
        if write then
            s:gapped(4)
            write(s)
        end
    end
end
A.marks = function()
    local out = {}
    for _, m in filled("clock.expanded.daymark") do
        if m.days then for iso, mark in m.days() do out[iso] = out[iso] or mark end end
    end
    return out
end
Q.mod_tiles = function()
    local out = {}
    for _, m in filled("quick.tiles") do
        local t = m.tile and m.tile()
        if t then out[#out + 1] = t end
    end
    return out
end
T.mod_lines = function(part)
    local id = split(part)
    local m = enabled(id) and native(id)
    local lines = m and m.peek and m.peek() or {}
    return #lines > 0 and lines or { G.name(id) }
end

return G
