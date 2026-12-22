-- The sidebars: sections one under another, or a page each, along any edge.
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local S = require("ui/screens")
local A = require("ui/cards")
local Q = require("ui/quick")
local N = require("ui/notes")
local Well = require("ui/well")
local tr = D.tr
local W = {}

local SHEET = { left = 1, right = 2, top = 3, bottom = 3 }
local STRIP = 640

-- (the output the daemon names, or the one that had the focus as it opened)
local opened = {}
local function open_on(edge, name)
    local ui = D.doc("runtime.ui")
    local want = ui.sidebar_output or ""
    if ui.sidebar ~= opened.edge or want ~= opened.want then
        opened = { edge = ui.sidebar, want = want, on = want ~= "" and want or S.focused() }
    end
    return ui.sidebar ~= nil and ui.sidebar == edge and (opened.on == "*" or opened.on == name)
end
local function sections(edge, name) return D.set("sidebar." .. edge .. ".sections", name) or {} end
-- It stays: pinned, or set to be always there.
local function stays(edge, name, s) return s.visibility == "always" or D.set("sidebar." .. edge .. ".pinned", name) == true end

local function title(id)
    local m = id:match("^mod:([^:]+)")
    if m then return A.mod_name and A.mod_name(m) or m end
    local key = "config.choice.sidebar_section." .. id
    return D.has_word(key) and tr(key) or (id:gsub("^group:", ""))
end
local function pin(edge, stay)
    return K.key("push_pin", tr(stay and "sidebar.unpin" or "sidebar.pin"), function() H.write("sidebar." .. edge .. ".pinned", not stay) end, { side = 32, on = stay })
end
-- The user, and the three keys of the session.
local function header(s, edge, stay)
    local user = D.doc("daemon").user or {}
    local name = (user.full_name or "") ~= "" and user.full_name or (user.name or "") ~= "" and user.name or tr("sidebar.header.user")
    local face = K.file(user.icon)
    local function ask(action) return function() H.request("side-header", action, {}, "sidebar.header.failed") end end
    local cells = {
        face ~= "" and K.pic(face, 40) or K.cell({ icon = "person", filled = true, is = 22, w = 40, h = 40, fill = L.high, fa = 1, rad = 20, t = "" }),
        K.text(name, { ts = L.title, wt = L.bold, h = 40, grow = true }),
        pin(edge, stay),
        K.key("settings", tr("sidebar.header.settings"), ask("settings.open"), { side = 32 }),
    }
    if D.doc("svc.session").available then cells[#cells + 1] = K.key("lock", tr("island.quick.session.lock"), ask("session.lock"), { side = 32 }) end
    cells[#cells + 1] = K.key("power_settings_new", tr("island.quick.session.power_menu"), ask("session.menu"), { side = 32 })
    s:line(cells)
    Q.error(s, "side-header")
end
local function section(s, id, edge, stay)
    if id == "header" then header(s, edge, stay)
    elseif id == "toggles" then Q.toggles(s)
    elseif id == "sliders" then
        Q.level(s, "volume_level")
        Q.level(s, "brightness_level")
    elseif id == "notifications" then N.center(s)
    elseif id == "calendar" then A.calendar(s)
    elseif id == "media" then A.media(s)
    elseif id == "settings" then s:add(K.item({ icon = "settings", t = tr("sidebar.header.settings"), go = function() D.act("settings.open") end }))
    elseif id == "launcher" then s:add(K.item({ icon = "search", t = tr("launcher.placeholder"), fill = L.field_bg, fa = 1, go = function() D.act("launcher.toggle") end }))
    elseif id:sub(1, 4) == "mod:" and A.mod_panel then
        local _, write = A.mod_panel(id:sub(5))
        write(s)
    else s:para(title(id), { ts = L.label, tink = L.dim }) end
end
local function body(s, edge, name, stay)
    local list = sections(edge, name)
    if #list == 0 then
        s:empty("view_sidebar", tr("sidebar.left.empty"))
        s:line({ K.space(), K.button(tr("sidebar.left.settings"), function() D.act("settings.open", { page = "sidebar" }) end), K.space() })
        return
    end
    if #list > 1 and D.set("sidebar." .. edge .. ".mode", name) == "pages" then
        local at = math.min(H.of().tabs[edge] or 1, #list)
        local chips = {}
        for i, id in list do
            chips[i] = K.chip(title(id), i == at, function()
                H.of().tabs[edge] = i
                H.set({})
            end)
        end
        s:flow(chips)
        s:gapped(L.sm)
        return section(s, list[at], edge, stay)
    end
    local has = false
    for i, id in list do
        if i > 1 then s:gapped(L.sm) end
        section(s, id, edge, stay)
        has = has or id == "header"
    end
    -- (a column without the header still says how to keep it open)
    if not has then s:line({ K.space(), pin(edge, stay) }) end
end

local function draw(edge, n)
    local on, first, stay_first = {}, nil, false
    for k = 0, S.count() - 1 do
        local name = S.name(k)
        local s = (S.layout(name).sidebars or {})[edge]
        if s then
            local stay = stays(edge, name, s)
            local hides = s.visibility == "hover" or s.visibility == "empty_desktop"
            local some = #sections(edge, name) > 0
            if open_on(edge, name) or some and (stay or hides and S.shown("side" .. edge .. k, s.visibility, "sidebar:" .. edge, name)) then
                on[#on + 1] = name
                if not first then first, stay_first = k, stay end
            end
        end
    end
    if not first then
        Well.gone(n)
        return false
    end
    local name = S.name(first)
    local lay = S.layout(name).sidebars[edge]
    local w, h = S.size(first)
    local span, inset, floating = lay.span or {}, lay.inset or 0, lay.draw == "floating"
    local r = floating and L.num("popup.radius", L.r_lg) or lay.radius or L.r_lg
    local joins = lay.joins or {}
    local rec = { there = true, up = true, pad = L.lg, tone = L.popup_bg, alpha = L.alpha, glass = L.glass, radius = r, most = 9999, to = K.last[n] and K.last[n].to }
    Q.output = name
    -- Joined to its edge, or to what stands at its ends, it reaches past them: only its free corners are round.
    local past = floating and 0 or r
    local a, b = span.start or 0, span["end"] or 0
    if edge == "left" or edge == "right" then
        local wide = math.min(lay.width or 380, STRIP - 20)
        rec.w, rec.tall = wide + past, h - a - b
        rec.y, rec.edge = a, 0
        rec.x = edge == "left" and inset - past or STRIP - inset - wide
        if joins.start then rec.y, rec.tall = rec.y - past, rec.tall + past end
        if joins["end"] then rec.tall += past end
        rec["from"], rec.till = a, h - b
        rec.ox, rec.oy = edge == "left" and -rec.w - 8 or STRIP + 8, rec.y
        local s = K.sheet(n, wide - 2 * L.lg)
        body(s, edge, name, stay_first)
        -- (one that scrolls has no place for a window: it would stay where the page was)
        if s.hole and s.h <= rec.tall - 2 * L.lg then
            Well.stands(n, s.hole.tell, { output = name, side = edge, x = math.round((edge == "left" and inset or w - inset - wide) + L.lg), y = math.round(rec.y + (joins.start and past or 0) + L.lg + s.hole.y), width = wide - 2 * L.lg, height = s.hole.h, screen = w })
        else Well.gone(n) end
        for _, row in s.rows do row.x = (row.x or 0) + (edge == "left" and past or 0) end
        for _, g in s.grounds do g.x = nil end
        rec.head = joins.start and past or 0
        rec.ow, rec.oh = rec.w, rec.tall
        text[edge .. "_on"] = table.concat(on, ", ")
        K.put(n, s:show(rec))
    else
        local tall = math.min(math.round(h * (lay.height or 45) / 100), STRIP - inset - 8)
        local room = w - a - b
        local wide = room * math.clamp(lay.length or 100, 20, 100) / 100
        rec.w, rec.tall, rec.x = wide, tall + past, a + (room - wide) / 2
        rec.edge = 0
        rec.y = edge == "top" and inset - past or STRIP - inset - tall
        rec.head = edge == "top" and past or 0
        rec["from"], rec.till = edge == "top" and inset or 0, edge == "top" and STRIP or STRIP - inset
        rec.ox, rec.oy, rec.ow, rec.oh = rec.x, edge == "top" and -rec.tall - 8 or STRIP + 8, wide, rec.tall
        fact.flat_y = edge == "top" and 0 or h - STRIP
        local s = K.sheet(n, wide - 2 * L.lg)
        body(s, edge, name, stay_first)
        text.flat_on = table.concat(on, ", ")
        K.put(n, s:show(rec))
    end
    -- What is pressed beside one that does not stay closes it.
    return not stay_first and open_on(edge, name) and name or nil
end

local beside = {}
local function away()
    local name = beside.left or beside.right or beside.flat
    if name then text.away_on = name end
    fact.away_up = name and 1 or 0
end
for _, edge in { "left", "right" } do
    D.view("side " .. edge, function()
        local got = draw(edge, SHEET[edge])
        if got == false then K.fold(SHEET[edge]) end
        beside[edge] = got or nil
        away()
    end)
end
D.view("side flat", function()
    local got = draw("top", 3)
    if got == false then got = draw("bottom", 3) end
    if got == false then K.fold(3) end
    beside.flat = got or nil
    away()
end)
on("shut", function(p)
    if (type(p) == "table" and p.sheet or p) == 1 then D.act("sidebar.close") end
end)
-- The sheet the keyboard is on, of those that are open.
function W.open()
    local edge = D.peek("runtime.ui").sidebar or ""
    return SHEET[edge]
end
return W
