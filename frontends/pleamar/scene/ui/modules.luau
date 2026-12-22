-- What stands on a bar: one function per module of `runtime.layout`, each giving its cells. A module draws from its document
-- and sends its action; which modules there are, and where, is the daemon's.
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local C = require("ui/controls")
local S = require("ui/screens")
local I = require("ui/island")
local tr = D.tr
local M = { mods = nil }   -- mods(id, at): a mod's widget (ui/mods.luau)

-- `at`: { edge, side, thick, k (the screen), output }
local function key(icon, label, lit, at, go, o)
    o = o or {}
    o.side = at.thick - 6
    o.on = lit
    o.fill = lit and L.selected or nil
    o.tink = L.bar_fg
    o.tip = label
    return K.key(icon, label, go, o)
end

local function value_cell(icon, value, at, o)
    o.icon, o.h, o.rad = icon, at.thick - 6, o.rad or L.r_sm
    o.is = o.is or L.icon
    o.ts, o.wt, o.tink = L.caption, L.bold, o.tink or L.bar_fg
    o.pad, o.near = (at.thick - 6 - L.icon) / 2, L.xs
    if value ~= "" and not at.side then
        o.t, o.hug, o.most = value, true, 140
    else
        o.w = at.thick - 6
    end
    return K.cell(o)
end

local function wheel(intent, v)
    return function(by) D.intent(intent, math.clamp(v + (by > 0 and 0.05 or -0.05), 0, 1)) end
end

-- A switch or a page of quick settings as a glyph with its value.
local function switch(id, at)
    local c = C.read(id)
    if not c then return {} end
    local mode = D.set("quick.click." .. c.id) or (c.id == "volume" and "switch" or "card")
    local toggles = mode == "switch" and c.toggles and c.able
    local value = ""
    if D.set("quick.value." .. c.id) ~= false and not c.inert then
        if c.id == "volume" then value = C.percent(D.doc("svc.audio").volume)
        elseif c.id == "power" and D.doc("svc.power").present then value = c.value
        elseif c.id == "wifi" and c.on then value = c.value end
    end
    local here = H.of()
    local open = D.doc("runtime.ui").panel == "quick" and here.page == c.page and here.by == id
    local fg = open and L.on_accent or c.failed and L.error or c.inert and L.dim or L.bar_fg
    local o = {
        fill = L.accent, fa = open and 1 or 0, tink = fg, filled = c.on and not c.inert or open, label = c.label .. ": " .. c.line, tip = c.label .. ": " .. c.line,
        go = toggles and c.press or function() H.open_page(c.page, id) end, on = c.on,
    }
    if c.id == "volume" and not c.inert then o.wheel = wheel("audio.volume", C.level(D.doc("svc.audio"))) end
    if c.id == "brightness" and not c.inert then o.wheel = wheel("brightness.set", (D.doc("svc.brightness").percent or 0) / 100) end
    return { value_cell(c.glance, value, at, o) }
end

-- The level itself on the bar: a glyph and its slider (in a column the glyph takes the wheel).
local function level(id, at)
    local sound = id == "volume_level"
    if at.side then return switch(sound and "volume" or "brightness", at) end
    local c = C.read(sound and "volume" or "brightness")
    local v = sound and C.level(D.doc("svc.audio")) or (D.doc("svc.brightness").percent or 0) / 100
    local intent = sound and "audio.volume" or "brightness.set"
    return {
        key(c.glance, c.label, false, at, c.press),
        K.slider(v, function(x) D.intent(intent, x) end, { w = 110, h = at.thick - 6, off = c.inert, label = tr("layout.module." .. id) }),
    }
end

local ACT = {}
function ACT.workspaces(at)
    local pills = S.pick(D.doc("svc.workspaces").outputs, at.output)
    if not pills then return {} end
    local marks = D.set("modules.workspaces.marks")
    local numbers = marks == "numbers" or marks ~= "dots" and L.token("chrome.groups") == true
    local shown, now = {}, nil
    for _, p in pills do
        if D.set("modules.workspaces.empty") ~= false or p.focused or p.occupied then
            shown[#shown + 1] = p
            if p.focused then now = #shown end
        end
    end
    local wheel_to = D.set("modules.workspaces.scroll") == true and now and function(by)
        local to = shown[math.clamp(now + (by < 0 and 1 or -1), 1, #shown)]
        if to ~= shown[now] then D.act("workspace.focus", { id = to.id }) end
    end or nil
    local cells = {}
    for _, p in shown do
        local long, thick = p.focused and (numbers and 34 or 24) or (numbers and 22 or 8), numbers and 20 or 8
        local ink = p.focused and L.accent or p.occupied and (numbers and L.high or L.fg) or L.mix(L.bar_bg, L.dim, 0.45)
        local c = {
            w = at.side and at.thick - 6 or long + 6, h = at.side and long + 6 or at.thick - 6, label = tostring(p.idx), on = p.focused,
            go = function() D.act("workspace.focus", { id = p.id }) end, wheel = wheel_to, pad = 0, rad = L.r_sm,
        }
        if at.side then
            -- (a track lies; in a column the pill is a ground of its own)
            c.t, c.al, c.ts, c.wt = numbers and tostring(p.idx) or "", 0.5, L.caption, L.bold
            c.w, c.h, c.rad, c.fill, c.fa = thick, long, thick / 2, ink, 1
            c.tink = p.focused and L.on_accent or p.occupied and L.fg or L.dim
            cells[#cells + 1] = K.cell(c)
        else
            c.t, c.al, c.ts, c.wt = numbers and tostring(p.idx) or "", 0.5, L.caption, L.bold
            c.tink = p.focused and L.on_accent or p.occupied and L.fg or L.dim
            c = K.cell(c)
            c.bx, c.bw, c.bh, c.bt, c.bf = 3, long, thick, ink, -1
            c.tx, c.tw = 0, c.w
            cells[#cells + 1] = c
        end
    end
    return cells
end
function ACT.windows(at)
    local tasks = S.pick(D.doc("svc.workspaces").tasks, at.output) or {}
    local cells = {}
    for i, t in tasks do
        if i > 8 then break end
        cells[i] = K.app(D, t.app_id or "", "", at.thick - 14, {
            w = at.thick - 6, h = at.thick - 6, fill = t.urgent and L.error or L.high, fa = t.urgent and 0.4 or t.focused and 0.8 or 0, label = t.app_id, tip = t.title or t.app_id, on = t.focused,
            go = function() D.act("window.focus", { id = t.id }) end, middle = function() D.act("window.close", { id = t.id }) end,
        })
    end
    return cells
end
function ACT.clock(at)
    local d = D.doc("svc.clock")
    local hh, mm = d.hh or "--", d.mm or "--"
    local label = tr("edge-modules.clock.a11y", { time = hh .. ":" .. mm, weekday = d.weekday or "", date = d.date or "" })
    local go = function() D.act("island.expand", { face = "clock" }) end
    if at.side then
        local o = function() return { ts = L.body, tink = L.bar_fg, w = at.thick - 6, h = 20, al = 0.5, go = go, label = label } end
        return { K.text(hh, o()), K.text(mm, o()) }
    end
    return { K.text(hh .. ":" .. mm, { ts = L.body, wt = L.bold, tink = L.bar_fg, h = at.thick - 6, pad = L.sm, go = go, label = label, tip = d.date }) }
end
function ACT.keyboard(at)
    local d = D.doc("svc.keyboard")
    -- One layout is nothing to switch.
    if #(d.layouts or {}) < 2 then return {} end
    local l = d.layouts[(d.current or 0) + 1] or {}
    return { K.text(K.cut((l.short or ""):upper(), at.side and 3 or 8), {
        ts = L.caption, wt = L.bold, tink = L.bar_fg, h = at.thick - 6, pad = at.side and 0 or L.sm, w = at.side and at.thick - 6 or nil, al = 0.5,
        go = function() D.act("keyboard.next") end, label = tr("power.bar.layout", { name = l.name or "" }), tip = l.name,
    }) }
end
-- Only there while the screen is recorded: what runs, and the press that stops it.
function ACT.recorder(at)
    local d = D.doc("svc.recorder")
    if not d.recording then return {} end
    D.tick(1000)
    local s = math.max(os.time() - (d.since_ms or os.time() * 1000) / 1000, 0)
    return { value_cell("fiber_manual_record", ("%d:%02d"):format(s // 60, s % 60), at, {
        iink = L.error, filled = true, fill = L.error, fa = 0.16, is = 12, go = function() D.act("recorder.stop") end, label = tr("power.bar.recording"),
    }) }
end
-- Quick settings behind one key: the network, the sound and the battery as they are.
function ACT.quick(at)
    local ui = D.doc("runtime.ui")
    local from_bar = D.set("sidebar.from_bar") == true
    local open = from_bar and ui.sidebar == "right" and ((ui.sidebar_output or "") == "" or ui.sidebar_output == at.output)
        or not from_bar and ui.panel == "quick" and H.of().by == ""
    local cells = {}
    local go = function()
        if from_bar then
            D.act("sidebar.toggle", { side = "right", output = at.output })
        else
            H.set({ page = "", by = "" })
            D.act("quick.toggle")
        end
    end
    local function glyph(name)
        cells[#cells + 1] = K.key(name, tr("frontend.quick.open"), go, {
            side = at.thick - 6, w = at.side and at.thick - 6 or L.icon + 8, on = open, fill = L.accent, tink = open and L.on_accent or L.bar_fg, filled = false,
        })
    end
    for _, id in { "wifi", "bluetooth", "volume", "power" } do
        local c = C.read(id)
        if not c.inert and not (id == "bluetooth" and not c.on) and not (id == "power" and not c.battery) then glyph(c.glance) end
    end
    if #cells == 0 then glyph("tune") end
    return cells
end
function ACT.tray(at)
    local d = D.doc("svc.tray")
    local cells = {}
    for _, i in d.available and d.items or {} do
        if i.status ~= "Passive" and #cells < 10 then
            local pixels = i.icon_pixmap and i.icon_pixmap.png_base64
            local name = (i.icon_theme_path or "") ~= "" and i.icon_theme_path .. "/" .. (i.icon_name or "") or ""
            if name == "" or D.icon(name) == "" then name = i.icon_name or "" end
            local own = D.icon(name)
            local menu = function() D.act("tray.menu.open", { id = i.id }) end
            local o = {
                w = at.thick - 6, h = at.thick - 6, label = i.title, tip = i.title, also = menu,
                go = i.item_is_menu and menu or function(p) D.act("tray.activate", { id = i.id, x = math.floor(p.x), y = math.floor(p.y) }) end,
                middle = function(p) D.act("tray.secondary", { id = i.id, x = math.floor(p.x), y = math.floor(p.y) }) end,
                wheel = function(by) D.act("tray.scroll", { id = i.id, delta = by > 0 and 120 or -120, orientation = "vertical" }) end,
            }
            cells[#cells + 1] = own == "" and pixels and K.pic("data:image/png;base64," .. pixels, L.icon, o) or K.app(D, name, i.title or "", L.icon + (own == "" and 2 or 0), o)
        end
    end
    return cells
end
function ACT.session(at)
    local cells = {}
    if D.doc("svc.session").available then
        cells[1] = key("lock", tr("island.quick.session.lock"), false, at, function() D.act("session.lock") end)
        local armed = H.of().armed == "session.suspend"
        cells[2] = key("bedtime", tr(armed and "frontend.session.confirm.suspend" or "island.quick.session.suspend"), armed, at, function()
            if H.sure("session.suspend") then D.act("session.suspend", { confirm = true }) end
        end)
    end
    cells[#cells + 1] = key("power_settings_new", tr("island.quick.session.power_menu"), false, at, function() D.act("session.menu") end)
    return cells
end
function ACT.launcher(at) return { key("apps", tr("layout.module.launcher"), false, at, function() D.act("launcher.toggle") end) } end
function ACT.volume_level(at) return level("volume_level", at) end
function ACT.brightness_level(at) return level("brightness_level", at) end
ACT.island = I.cells
for side, icon in { left = "left_panel_open", right = "right_panel_open", top = "top_panel_open", bottom = "bottom_panel_open" } do
    ACT["sidebar_" .. side] = function(at)
        local ui = D.doc("runtime.ui")
        local open = ui.sidebar == side and ((ui.sidebar_output or "") == "" or ui.sidebar_output == at.output)
        return { key(icon, tr("layout.module.sidebar_" .. side), open, at, function() D.act("sidebar.toggle", { side = side, output = at.output }) end) }
    end
end

function M.cells(id, at)
    local cells
    if id:sub(1, 4) == "mod:" then cells = M.mods and M.mods(id:sub(5), at) or {}
    else cells = (ACT[id] or function(a) return switch(id, a) end)(at) end
    for _, c in cells do
        c.module = id
        c.hear = true
        -- (what has no menu of its own opens the module's)
        c.also = c.also or function() D.act("tray.menu.open", { id = "module:" .. id }) end
    end
    return cells
end

return M
