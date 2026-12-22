-- The terminal: its tabs, and the places its own window can stand in: the bar's card, a sidebar, the drop-down.
local G = require("ui/mods")
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local S = require("ui/screens")
local Q = require("ui/quick")
local Well = require("ui/well")
local tr = D.tr
local C = { width = 760 }

local DROP = 11
local function go(action, args) return G.go("terminal", action, args) end
local function tail(path) return (path or ""):gsub("/+$", ""):match("[^/]+$") or "/" end
local function where_of(t) return tail((t.cwd or "") ~= "" and t.cwd or t.dir) end
local function named(t) return (t.title or "") ~= "" and t.title or where_of(t) end
local function broken(d)
    local h = d.host or {}
    return h.state == "missing" or h.state == "failed" or h.crashed == true
end

function C.glance(at)
    local d = G.own("terminal")
    local set, out, bad = d.settings or {}, (d.dropdown or {}).open == true, broken(d)
    local status = ""
    for _, t in d.tabs or {} do if t.id == d.active then status = (t.program or "") ~= "" and t.program or where_of(t) end end
    return {
        icon = "terminal", text = (set.bar_mode or "icon") ~= "icon" and status or "", filled = out, ink = bad and L.error or out and L.accent or nil, press = G.open("terminal"), middle = go("terminal.toggle", { output = at.output }),
        label = tr(bad and "terminal.widget.broken" or "terminal.widget") .. (out and ", " .. tr("terminal.widget.out") or "") .. (status ~= "" and ", " .. status or ""),
    }
end

local function tabs(s, d, place)
    local st, list, set = G.state("terminal"), d.tabs or {}, d.settings or {}
    local cells = {}
    for i, t in list do
        local id = { tab = t.id }
        if st.naming == t.id then
            cells[#cells + 1] = K.field({ key = "terminal.name", value = st.title or named(t), hint = "", w = 160, h = 30, typed = function(words) st.title = words end, done = function(words)
                G.ask("terminal", "terminal.rename", { tab = t.id, title = words })
                D.act("terminal.hold", { on = false })
                G.put("terminal", { naming = G.none, title = G.none })
            end })
        elseif #cells < 9 then
            local on = t.id == d.active
            local last = 0
            cells[#cells + 1] = K.chip(K.cut(named(t), 24), on, function()
                -- (the drop-down takes no keys of its own, so a name is written in the card)
                if on and place == "card" and os.clock() - (st.pressed or 0) < 0.4 then
                    D.act("terminal.hold", { on = true })
                    G.put("terminal", { naming = t.id })
                    return H.set({ writing = "terminal.name" })
                end
                st.pressed = os.clock()
                G.ask("terminal", "terminal.select", id)
            end, { label = tr("terminal.tab.a11y", { n = i, of = #list, title = named(t) }) })
            cells[#cells].middle = go("terminal.close_tab", id)
            if on then cells[#cells + 1] = G.key("close", "terminal.tab.close", go("terminal.close_tab", id), { side = 24, is = L.body }) end
        end
    end
    cells[#cells + 1] = K.space()
    cells[#cells + 1] = G.key("add", "terminal.tab.new", go("terminal.new_tab"))
    local favourites = set.favourites or {}
    if #favourites > 0 then cells[#cells + 1] = G.key(st.menu and "expand_less" or "expand_more", "terminal.menu.favourites", function() G.put("terminal", { menu = not st.menu or G.none }) end) end
    if place == "dropdown" then
        local by = (d.forced or {}).pinned
        cells[#cells + 1] = G.key("push_pin", by and tr("terminal.pin.forced", { by = by }) or set.pinned and "terminal.pin.off" or "terminal.pin.on", function() H.write("mods.terminal.pinned", not set.pinned, "mod:terminal", "quick.options.refused") end, { side = 28, on = set.pinned, off = by ~= nil })
    end
    s:line(cells, { gap = 4 })
    if st.menu then
        local dirs = {}
        for i, f in favourites do
            local name = (f.label or "") ~= "" and f.label or tail(f.path)
            dirs[i] = K.chip(tr(f.missing and "terminal.menu.dir_missing" or "terminal.dir.open", { label = name }), false, function()
                G.ask("terminal", "terminal.open_dir", { path = f.path, output = Q.output })
                G.put("terminal", { menu = G.none })
            end, { off = f.missing })
        end
        s:flow(dirs)
    end
end

local TELL = {}
for _, place in { "card", "sidebar", "dropdown" } do
    TELL[place] = function(what, spot, fresh)
        if what == "rests" then D.act("terminal.place", { where = place, on = true, output = spot.output, x = spot.x, y = spot.y, width = spot.width, height = spot.height, fresh = fresh or nil })
        elseif what == "moves" then D.act("terminal.place", { where = place, on = false })
        else D.act("terminal.place", { where = place, closed = true }) end
    end
end
-- The tabs over the well.
local function body(s, place, tall)
    s.fixed = true
    local d = G.own("terminal")
    tabs(s, d, place)
    local notice, host = d.notice or {}, d.host or {}
    if notice.key then s:line({ K.cell({ icon = "folder_off", iink = L.error, t = tr(notice.key, { path = notice.path or "" }), ts = L.label, h = 28, grow = true }), G.key("close", "terminal.notice.dismiss", go("terminal.dismiss")) }) end
    local elsewhere = (d.shown_in or "") ~= "" and d.shown_in ~= place and table.find(d.open or {}, place) ~= nil
    local what = place == "" and "unplaced" or host.state == "missing" and "missing" or broken(d) and "crashed" or elsewhere and "elsewhere" or #(d.tabs or {}) == 0 and "exited" or host.state == "ready" and "" or "starting"
    if type(tall) == "function" then tall = tall(s.h) end
    if what == "" or what == "starting" then
        return s:well(tall, TELL[place], L.surface, math.clamp(((d.settings or {}).opacity or 60) / 100, 0, 1))
    end
    local alarm = what == "crashed" or what == "missing"
    s:gapped(L.lg)
    s:line({ K.space(), K.icon("terminal", { is = 28, iink = alarm and L.error or L.dim, h = 36 }), K.space() })
    s:para(tr("terminal.state." .. what, { place = tr("terminal.place." .. ((d.shown_in or "") ~= "" and d.shown_in or "dropdown")) }))
    G.note(s, what == "crashed" and (host.detail or "") or (what == "missing" or what == "exited") and tr("terminal.state." .. what .. ".detail") or "", { lines = 4 })
    local PRESS = {
        crashed = { "terminal.press.crashed", go("terminal.restart") }, elsewhere = { "terminal.press.elsewhere", go("terminal.bring", { where = place }) }, exited = { "terminal.press.exited", go("terminal.new_tab") },
        missing = { "terminal.press.missing", go("settings.open", { page = "mod:terminal" }) }, unplaced = { "terminal.press.dropdown", go("terminal.show") },
    }
    s:line({ K.space(), G.button("", PRESS[what][1], PRESS[what][2], what ~= "missing"), K.space() })
end
function C.panel(s) body(s, s.n == 0 and "card" or (s.n == 1 or s.n == 2) and "sidebar" or "", s.n == 0 and 380 or 420) end

-- ── the drop-down ───────────────────────────────────────────────────────

-- Under the main bar, at an edge, in the middle or in a corner (`mods.terminal.*`).
local function sheet(d, name)
    local k = S.index(name)
    local o, w, h = S.layout(name), S.size(k)
    local gap = D.doc("runtime.layout").gap or 8
    local left, top, right, bottom = S.free(o, k)
    local set = d.settings or {}
    local tall = ((set.sizes or {})[name] or set.height or 45) / 100
    local main = S.edge(o, "top") and "top" or S.edge(o, "bottom") and "bottom" or nil
    local mode, edge = set.place or "bar", set.edge or "top"
    if mode == "bar" then mode, edge = main and "bar" or "edge", main or "top" end
    local length, wide = (set.length or 100) / 100, (set.width or 60) / 100
    local r = {}
    if mode == "edge" and (edge == "left" or edge == "right") then r.w, r.h = w * tall, (bottom - top) * length
    elseif mode == "edge" then r.w, r.h = (right - left) * length, h * tall
    else r.w, r.h = w * wide, h * tall end
    r.x, r.y = (w - r.w) / 2, (h - r.h) / 2
    if mode == "position" then
        local at = set.anchor or "top-left"
        if at:find("left") then r.x = left + gap elseif at:find("right") then r.x = right - gap - r.w end
        if at:find("top") then r.y = top + gap elseif at:find("bottom") then r.y = bottom - gap - r.h end
        r.x += set.offset_x or 0
        r.y += set.offset_y or 0
    elseif mode ~= "center" then
        if edge == "top" then r.y = top elseif edge == "bottom" then r.y = bottom - r.h elseif edge == "left" then r.x = left else r.x = right - r.w end
    end
    for key, v in r do r[key] = math.round(v) end
    return r, mode ~= "center" and mode ~= "position" and edge or nil, w, h
end
function C.always(on)
    local d = on and G.own("terminal") or {}
    if not (d.dropdown or {}).open then
        Well.gone(DROP)
        return K.fold(DROP)
    end
    local name = (d.dropdown.output or "") ~= "" and d.dropdown.output or S.focused()
    local r, edge, w, h = sheet(d, name)
    local pad = 12
    local s = K.sheet(DROP, r.w - 2 * pad)
    body(s, "dropdown", function(used) return math.max(r.h - 2 * pad - used, 60) end)
    text.drop_on = name
    local rec = { there = true, up = true, w = r.w, tall = r.h, x = r.x, y = r.y, edge = 0, pad = pad, radius = L.num("popup.radius", L.r_lg), tone = L.popup_bg, alpha = L.alpha, glass = L.glass, most = r.h, host = d.keys == true, fade = true }
    -- Out of its edge; one that floats grows where it stands.
    rec.ox, rec.oy, rec.ow, rec.oh = r.x, r.y, r.w, edge == "top" and 0 or r.h
    if edge == "bottom" then rec.oy, rec.oh = r.y + r.h, 0 elseif edge == "left" then rec.ow = 0 elseif edge == "right" then rec.ox, rec.ow = r.x + r.w, 0 end
    if s.hole then Well.stands(DROP, s.hole.tell, { output = name, x = r.x + pad, y = math.round(r.y + pad + s.hole.y), width = r.w - 2 * pad, height = s.hole.h, screen = w }) else Well.gone(DROP) end
    K.put(DROP, s:show(rec))
end
return C
