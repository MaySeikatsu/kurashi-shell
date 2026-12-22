-- The launcher: what is typed goes to the daemon, its answer is the list. Which modes there are, the daemon says.
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local S = require("ui/screens")
local P = require("ui/apps")
local tr = D.tr
local W = {}

local WIDTH, EMOJI, MOST = 640, 11, 60
local V = { items = {}, of = nil, asked = 0, at = 1, error = nil, clearing = false, given = nil, peek = nil, output = "" }
local OWN = { calc = "calculate", web = "travel_explore", clip = "content_paste", clipclear = "delete_sweep", fill = "keyboard_return", cmd = "terminal", note = "info" }
local GO = { app = "launcher.open", cmd = "launcher.open", web = "launcher.open", calc = "launcher.copy", emoji = "launcher.copy", clip = "launcher.copy", fill = "launcher.continue" }

local function redraw() D.touch("launcher") end
local function chosen(i) return i and i.kind ~= "note" and i.kind ~= "keygroup" end
local function emoji()
    for _, i in V.items do if i.kind ~= "emoji" then return false end end
    return #V.items > 0
end
local function refusal(err, fallback)
    local msg = err and err.msg or ""
    if msg ~= "" and D.has_word(msg) then return tr(msg) end
    return tr(fallback)
end

-- Asks for the whole of the clipboard entry that is chosen.
local function look()
    local i = V.items[V.at]
    if not i or i.kind ~= "clip" then
        V.peek = nil
        return
    end
    if V.peek and V.peek.id == i.id then return end
    V.peek = { id = i.id }
    local id = i.id
    D.act(i.image and "launcher.clip.thumb" or "launcher.clip.text", { id = id }, function(ok, got)
        if V.peek and V.peek.id == id then
            V.peek = { id = id, got = ok and got or nil, why = not ok and refusal(got, "launcher.clip.no_preview") or nil }
            redraw()
        end
    end)
end
local function ask(words)
    V.asked += 1
    V.error, V.clearing, V.words = nil, false, words
    local turn = V.asked
    D.query("launcher", words, function(ok, got)
        if V.asked ~= turn then return end
        if ok then
            local again = V.of == words
            got = got or {}
            P.learn(got)
            V.items, V.came = got, os.clock()
            if not again then
                V.at = 1
                for i, x in got do if chosen(x) then V.at = i break end end
            else V.at = math.clamp(V.at, 1, math.max(#got, 1)) end
            V.of = words
        else V.error, V.of = refusal(got, "launcher.empty"), words end
        look()
        redraw()
    end)
end
local function fill(words)
    text.ask_finder = words
    ask(words)
end
local function history(action, args)
    D.act(action, args, function(ok, got)
        ask(V.words or "")
        V.error = not ok and refusal(got, "launcher.clip.error.gone") or nil
    end)
end

local function run(n)
    local i = V.items[n]
    if not i or i.kind == "note" or i.kind == "key" or i.kind == "keygroup" then return end
    if i.kind == "fill" then return fill(i.fill or "") end
    if i.kind == "clipclear" then
        if not V.clearing then
            V.clearing = true
            return redraw()
        end
        return history("launcher.clip.clear", {})
    end
    local pane = (i.id or ""):match("^appearance:(.*)$")
    if pane then return D.act("appearance.open", { pane = pane, output = V.output }) end
    if i.fill then return fill(i.fill) end
    -- (what these open would be closed with the launcher)
    if i.id:sub(1, 4) == "cmd:" or i.id:sub(1, 9) == "settings:" then return D.after_close(function() D.act("launcher.launch", { id = i.id }) end) end
    D.act("launcher.launch", { id = i.id }, function(ok, got)
        if ok then return D.act("ui.close") end
        V.error = refusal(got, "dock.error.launch")
        redraw()
    end)
end
local function go(by)
    local n = #V.items
    if n == 0 then return end
    local to = V.at
    -- Headings and hints are not chosen.
    for _ = 1, n do
        if math.abs(by) == 1 then to = (to - 1 + by) % n + 1 else to = math.clamp(to + by, 1, n) end
        if chosen(V.items[to]) or math.abs(by) > 1 then break end
    end
    V.at, V.clearing, V.came = to, false, os.clock()
    look()
    redraw()
end

function W.up() return D.peek("runtime.ui").launcher == true end
function W.key(name)
    local clip = V.items[V.at]
    clip = clip and clip.kind == "clip" and { id = clip.id } or nil
    local ctrl, shift = held("Control_L") or held("Control_R"), held("Shift_L") or held("Shift_R")
    local key = name:match("[^+]+$") or name
    local grid = emoji()
    if key == "Delete" and shift and clip then history("launcher.clip.delete", clip)
    elseif key == "p" and ctrl and clip then history("launcher.clip.pin", clip)
    elseif key == "Down" then go(grid and EMOJI or 1)
    elseif key == "Up" then go(grid and -EMOJI or -1)
    elseif ctrl and (key == "n" or key == "j") then go(1)
    elseif ctrl and key == "k" then go(-1)
    elseif key == "Right" and grid then go(1)
    elseif key == "Left" and grid then go(-1)
    elseif key == "Tab" then go(shift and -1 or 1)
    elseif key == "ISO_Left_Tab" then go(-1)
    elseif key == "Next" or key == "Page_Down" then go(8)
    elseif key == "Prior" or key == "Page_Up" then go(-8)
    elseif key == "Escape" then
        if V.clearing then
            V.clearing = false
            redraw()
        else D.act("ui.close") end
    end
end

local function named(i)
    local arg = i.arg
    if D.has_word(i.name or "") then
        if type(arg) == "number" then arg = ("%d"):format(arg) end
        return tr(i.name, { n = arg or "", path = arg or "", name = arg or "", q = arg or "" })
    end
    return i.name or ""
end
local function row(n, i)
    local kind, on = i.kind, n == V.at and chosen(i)
    local name = named(i)
    if kind == "keygroup" then return { K.text(name, { ts = L.label, wt = L.bold, tink = L.accent, h = 30, grow = true, pad = 8 }) } end
    if kind == "key" then
        local cells = { K.text(name, { h = 38, grow = true, pad = 8 }) }
        for _, k in i.keys or {} do cells[#cells + 1] = K.text(tr(k), { ts = L.label, h = 26, pad = 8, fill = L.high, fa = 1 }) end
        return cells
    end
    local sub = kind == "clip" and i.pinned and tr("launcher.clip.pinned") or tr((i.generic or "") ~= "" and i.generic or i.group or "")
    local tall = kind == "clip" and 46 or 52
    local c
    local o = {
        t = name, wt = L.medium, sub = sub, h = tall, grow = true, tink = on and L.color("list.selected.fg", L.fg) or L.fg, fill = L.selected, fa = on and 1 or 0, on = on, near = 14, pad = 12,
        value = on and tr(GO[kind] or "launcher.run") or nil, go = function() run(n) end, label = name,
        hover = function(over)
            -- (a row that came under a pointer that rests was not pointed at)
            if over and V.at ~= n and chosen(i) and os.clock() - (V.came or 0) > 0.5 then
                V.at = n
                look()
                redraw()
            end
        end,
    }
    if kind == "clipclear" and V.clearing then
        o.t, o.tink = tr("launcher.clip.clear_confirm", { n = type(i.arg) == "number" and ("%d"):format(i.arg) or i.arg or "" }), L.error
    end
    local icon = i.icon or ""
    if (i.image or "") ~= "" then o.pic, o.ps = K.file(i.image), 40
    elseif (i.glyph or "") ~= "" then
        return { K.text(i.glyph, { ts = 22, w = 36, h = tall, al = 0.5 }), K.cell(o) }
    elseif kind == "app" or kind == "action" or icon:find("/", 1, true) then
        local path = (i.icon_path or "") ~= "" and i.icon_path or icon
        path = path:sub(1, 1) == "/" and path or D.icon(path)
        if path ~= "" then o.pic, o.ps = path, 32
        elseif kind == "app" then
            o.icon, o.letter, o.is, o.iink, o.near = K.cut(name, 1):upper(), true, 26, L.fg, 20
        else o.icon, o.is, o.iink = icon ~= "" and not icon:find("/", 1, true) and icon or OWN[kind] or "chevron_right", L.icon + 5, L.dim end
    else o.icon, o.is, o.iink = icon ~= "" and icon or OWN[kind] or "chevron_right", L.icon + 5, L.dim end
    return { K.cell(o) }
end

D.view("launcher", function()
    local ui = D.doc("runtime.ui")
    if not ui.launcher then
        if V.open then
            V.open, V.of, V.items, V.given, V.peek = false, nil, {}, nil, nil
            K.fold(5)
        end
        return
    end
    if not V.open or (ui.launcher_query or "") ~= V.given then
        if not V.open then V.output = S.focused() end
        V.open, V.given = true, ui.launcher_query or ""
        fill(V.given)
    end
    -- It comes up with its first answer, not empty before it.
    if not V.of then return end
    local k = S.index(V.output)
    local w, h = S.size(k)
    local gap = D.doc("runtime.layout").gap or 8
    local wide = math.min(WIDTH, w - 2 * gap)
    local s = K.sheet(5, wide - 24, { gap = 2 })
    local grid = emoji()
    local to = 0
    if V.error then s:para(V.error, { tink = L.error, lines = 3 }) end
    if grid then
        for n = 1, math.min(#V.items, 60 * EMOJI), EMOJI do
            local cells = {}
            for i = n, math.min(n + EMOJI - 1, #V.items) do
                if i == V.at then to = s.h end
                cells[#cells + 1] = K.text(V.items[i].glyph or "", { ts = 26, w = 50, h = 50, al = 0.5, fill = L.selected, fa = i == V.at and 1 or 0, go = function() run(i) end, label = V.items[i].name })
            end
            s:line(cells, { gap = 4 })
        end
    else
        for n, i in V.items do
            if n > MOST then break end
            if n == V.at then to = s.h end
            s:line(row(n, i), { gap = 6, id = n })
        end
        if #V.items == 0 and not V.error then s:empty("search_off", tr("launcher.empty")) end
        local p = V.peek
        if p then
            s:head(tr("launcher.clip.preview"))
            if p.why then s:para(p.why, { ts = L.label, tink = L.dim })
            elseif not p.got then s:para(tr("launcher.clip.loading"), { ts = L.label, tink = L.dim })
            elseif (p.got.path or "") ~= "" then s:line({ K.pic(p.got.path, 220) })
            else
                local words = p.got.text or ""
                local _, breaks = words:gsub("\n", "")
                local n = utf8.len(words) or #words
                s:para(breaks > 0 and tr("launcher.clip.chars", { n = n, l = breaks + 1 }) or tr("launcher.clip.chars_line", { n = n }), { ts = L.caption, tink = L.dim })
                s:para(K.cut(words, 1600), { ts = L.label, lines = 18, family = L.mono })
            end
        end
    end
    local first = (V.words or ""):sub(1, 1)
    local hint = tr(first == ":" and "launcher.hint.emoji" or first == ";" and "launcher.hint.clip" or first == "?" and "launcher.hint.keys" or "launcher.modes")
    if grid and V.items[V.at] then hint = V.items[V.at].name .. "  ·  " .. hint end
    text.finder_foot = hint
    s.ask = { o = { key = "launcher", always = true, value = V.given, hint = tr("launcher.placeholder"), typed = function(t) if t ~= V.words then ask(t) end end, done = function() run(V.at) end }, x = 42, y = 22, w = wide - 70 }
    local x1, y1, x2, y2 = S.free(S.layout(V.output), k)
    local tall = math.min(h * 0.56, 620)
    local place, x, y = D.set("launcher.place"), (w - wide) / 2, y1 + (y2 - y1) * 0.16
    if place == "centre" then y = (h - tall) / 2
    elseif place == "fixed" then x, y = (w - wide) * (D.set("launcher.place_x") or 50) / 100, (h - tall) * (D.set("launcher.place_y") or 50) / 100
    else
        local press = H.recent()
        if press and press.output == V.output and (press.edge == "top" or press.edge == "bottom") then x, y = math.clamp(press.x - wide / 2, gap, w - wide - gap), y1 + gap end
    end
    text.finder_on = V.output
    local grow = L.grows("launcher") and 0.03 or 0
    local rec = {
        there = true, up = true, fade = true, w = wide, x = x, y = y, ox = x + wide * grow, oy = y, ow = wide * (1 - 2 * grow), oh = tall * 0.9, edge = 0, pad = 12, head = 68, most = tall,
        radius = L.num("popup.radius", L.r_lg), tone = L.popup_bg, alpha = L.alpha, glass = L.glass, to = math.max(to - tall / 2 + 80, 0),
    }
    K.put(5, s:show(rec))
end)

return W
