-- The menus: of a module, the desk, a bar, a tray item, a dock tile, the modules a bar had no room for, and the look's card.
-- Their rows are the schema's; which belong to what, the schema says too.
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local I = require("ui/island")
local X = require("ui/schema")
local A = require("ui/cards")
local Q = require("ui/quick")
local M = require("ui/modules")
local S = require("ui/screens")
local P = require("ui/apps")
local tr = D.tr
local Y = {}

local SHORT = { toggle = true, slider = true, select = true, pick_list = true }
local function rows(s, pick)
    local list = X.rows(function(page, _, r) return not r.advanced and SHORT[r.control] ~= nil and pick(page, r) end)
    for _, r in list do X.row(s, r) end
    return #list
end
local function settings(s, page, key)
    s:rule()
    s:add(K.item({ icon = "settings", t = tr("frontend.module.settings"), go = function() D.then_open(key and { key = key } or page and { page = page } or {}) end }))
end
-- What running mods put in a menu.
local function mod_rows(s, at, id)
    local n = 0
    for _, m in D.doc("mods").mods or {} do
        if m.state == "enabled" then
            for _, r in m.menus or {} do
                if r.at == at and (at ~= "module" or id == nil or id == "mod:" .. m.id or id:sub(1, #m.id + 5) == "mod:" .. m.id .. ":") then
                    n += 1
                    s:add(K.item({ icon = r.icon or m.icon, t = tr(r.label), go = function()
                        local args = table.clone(r.args or {})
                        if r.output then args.output = Q.output end
                        D.after_close(function() D.act(r.action, args) end)
                    end }))
                end
            end
        end
    end
    return n
end

local function module(s, id)
    local name = A.mod_name and id:match("^mod:([^:]+)") and A.mod_name(id:match("^mod:([^:]+)")) or tr("layout.module." .. id)
    s:title(name)
    local n = 0
    if id == "island" then
        local main = (D.doc("runtime.island").main or {})
        s:head(tr("frontend.module.pin_face"))
        local chips = {}
        for i, f in main.faces or {} do
            local face = type(f) == "table" and f.id or f
            local on = main.pinned == face
            chips[i] = K.chip(I.name(face), on, function() H.request("pin", "island.pin", { face = on and "" or face }) end)
        end
        s:flow(chips)
        Q.error(s, "pin")
        n += #chips
    end
    n += mod_rows(s, "module", id)
    local mod = id:match("^mod:([^:]+)")
    local first
    n += rows(s, function(page, r)
        local mine = mod ~= nil and page.mod == mod
        for _, m in r.modules or {} do if m == id then mine = true end end
        if mine then first = first or r.key end
        return mine
    end)
    if n == 0 then s:para(tr("frontend.module.none"), { ts = L.label, tink = L.dim }) end
    settings(s, "layout", first)
end

local function desktop(s)
    s:title(tr("menus.desktop"))
    mod_rows(s, "desktop")
    Q.switch(s, require("ui/controls").read("darkmode"))
    rows(s, function(page, r) return page.id == "desktop" and r.control ~= "pick_list" end)
    s:rule()
    s:add(K.item({ icon = "palette", t = tr("menus.desktop.appearance"), go = function() D.then_open({ page = "appearance" }) end }))
    s:add(K.item({ icon = "settings", t = tr("menus.desktop.settings"), go = function() D.then_open({ page = "desktop" }) end }))
end

local function bar(s, edge)
    s:title(tr("menus.bar." .. edge))
    local own = "edges." .. edge .. "."
    rows(s, function(_, r) return r.key:sub(1, #own) == own or r.key:sub(1, 4) == "bar." end)
    s:rule()
    s:add(K.item({ icon = "dashboard_customize", t = tr("menus.bar.edit_layout"), go = function() D.then_open({ page = "layout" }) end }))
end

local function tray(s, id)
    local here = H.of()
    if not here.menu or here.menu.id ~= id then
        H.set({ menu = { id = id } })
        D.act("tray.menu", { id = id }, function(ok, got)
            if H.of().menu and H.of().menu.id == id then H.set({ menu = { id = id, tree = ok and got or nil, why = not ok and tr("frontend.tray.failed") or nil } }) end
        end)
    end
    local m = H.of().menu
    if m.why then return s:para(m.why, { tink = L.error }) end
    if not m.tree then return s:para(tr("frontend.tray.loading"), { tink = L.dim }) end
    local n = 0
    local function level(list, depth)
        for _, i in list do
            if i.separator then s:rule()
            elseif (i.label or "") ~= "" then
                n += 1
                local kids = i.children and #i.children > 0
                local off = i.enabled == false
                s:add(K.item({
                    t = (i.label:gsub("_", "", 1)), h = 34, off = off, icon = (i.toggle or "") ~= "" and (i.checked and "check" or "check_box_outline_blank") or nil,
                    go = not kids and not off and function()
                        D.act("tray.menu_event", { id = id, item = i.id })
                        D.act("ui.close")
                    end or nil,
                }), { x = depth * 14 })
                if kids then level(i.children, depth + 1) end
            end
        end
    end
    level(m.tree.children or m.tree, 0)
    if n == 0 then s:para(tr("frontend.tray.empty"), { tink = L.dim }) end
end

local function appearance(s, pane)
    s:title(tr("menus.desktop.appearance"), "palette")
    local n = 0
    for _, r in X.rows(function(_, _, r)
        for _, p in r.appearance or {} do if pane == "" or p == pane then return true end end
        return false
    end) do
        n += 1
        X.row(s, r, true)
    end
    if n == 0 then s:para(tr("frontend.module.none"), { tink = L.dim }) end
    settings(s, "appearance")
end

local function dock(s, key)
    local t
    for _, x in P.tiles(Q.output) do if x.key == key then t = x end end
    if not t then return s:para(tr("dock.error.no_entry"), { tink = L.dim }) end
    s:title(t.name)
    local e = D.entry("dock.pinned", Q.output) or {}
    local by = e.forced_by or ""
    if t.id == "" then s:para(tr("dock.error.no_entry"), { ts = L.label, tink = L.dim, lines = 2 })
    else
        s:add(K.item({ icon = "add", t = tr("dock.menu.new_window"), go = function()
            P.launch(t.id)
            Y.close()
        end }))
        s:add(K.item({ icon = "push_pin", t = tr(t.pinned and "dock.menu.unpin" or "dock.menu.pin"), off = by ~= "", go = function()
            local list = {}
            for _, p in e.value or {} do if P.norm(p) ~= key then list[#list + 1] = p end end
            if not t.pinned then list[#list + 1] = t.id end
            H.write("dock.pinned", list, "dock-menu", "dock.error.write")
            Y.close()
        end }))
        if by ~= "" then s:para(tr("dock.menu.forced", { by = by }), { ts = L.caption, tink = L.dim, lines = 2 }) end
    end
    if #t.windows > 0 then
        s:add(K.item({ icon = "close", t = #t.windows == 1 and tr("dock.menu.close") or tr("dock.menu.close_all", { n = #t.windows }), go = function()
            for _, w in t.windows do D.act("window.close", { id = w.id }) end
            Y.close()
        end }))
    end
    Q.error(s, "dock-menu")
end

local function crowd(s)
    local c = H.of().crowd
    s:head(tr("frontend.bar.overflow.card"))
    if not c then return end
    local at = { edge = "top", side = false, thick = 36, k = S.index(c.output), output = c.output }
    for _, id in require("ui/bars").gone[c.output .. c.edge][c.zone] do
        local cells = M.cells(id, at)
        for _, x in cells do if x.tink == L.bar_fg then x.tink = L.fg end end
        s:flow(cells)
    end
end

A.menus = {
    tray = function(open)
        local id = open.tray
        local kind, rest = id:match("^(%a+):?(.*)$")
        local wide = id:find(":", 1, true) and 380 or 300
        if kind == "module" and rest ~= "" then return wide, function(s) module(s, rest) end end
        if kind == "desktop" and (rest == "" or not rest:find("^%.")) then return 380, desktop end
        if kind == "bar" then return wide, function(s) bar(s, rest:match("/(%a+)$") or "top") end end
        if kind == "appearance" then return 400, function(s) appearance(s, rest) end end
        return 300, function(s) tray(s, id) end
    end,
    appearance = function(open) return 400, function(s) appearance(s, open.face or "") end end,
    dock = function(open) return 260, function(s) dock(s, open.tray) end end,
    crowd = function() return 300, crowd end,
}

return Y
