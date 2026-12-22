local D = require("ui/daemon")
local L = require("ui/look")
local K = require("ui/kit")
local G = require("ui/mods")
local tr = D.tr

local function why(d) return tr((d.reason or "") ~= "" and d.reason or "mod-tasks.error.read") end
local function fixed(d) return d.reason == "mod-tasks.read_only" end
-- The due day in words, and its ink.
local function due(t)
    local on = G.Day.parse(t.due or "")
    if not on then return nil end
    local away = on - G.today()
    local words = away == 0 and tr("mod-tasks.due.today") or away == 1 and tr("mod-tasks.due.tomorrow") or away == -1 and tr("mod-tasks.due.yesterday") or G.short_day(on)
    return K.text(words, { ts = L.caption, tink = t.done and L.dim or away < 0 and L.error or away == 0 and L.accent or L.dim })
end
local function mark(t)
    local m = not t.done and ({ { "!!!", L.error }, { "!!", L.warning }, { "!", L.dim } })[t.priority or 0]
    return m and K.text(m[1], { ts = L.label, wt = L.bold, tink = m[2] }) or nil
end
local function tick(t, still)
    return G.check(t.done, tr(t.done and "mod-tasks.a11y.undone" or "mod-tasks.a11y.done", { text = t.text }), G.go("tasks", "tasks.toggle", { id = t.id }), still)
end
-- A long path with its middle left out.
local function short(path)
    path = (path or ""):gsub("^/home/[^/]+", "~")
    if (utf8.len(path) or 0) <= 44 then return path end
    return K.cut(path, 18) .. "…" .. path:sub(-24)
end
-- The note's first lines, without Markdown's marks.
local function lines(words, most)
    local out = {}
    for line in ((words or "") .. "\n"):gmatch("(.-)\n") do
        line = line:gsub("^%s*#*%s*", ""):gsub("^[-*+>]+%s+", ""):gsub("^%[[ xX]%]%s+", ""):match("^%s*(.-)%s*$")
        if line ~= "" and #out < most then out[#out + 1] = line end
    end
    return out
end

local C = {}
function C.glance(at)
    local d = G.own("tasks")
    local failed = d.state == "error"
    local count = (D.entry("mods.tasks.bar_count", at.output) or {}).value == true and d.state ~= nil
    return {
        icon = "checklist", text = failed and "!" or count and (d.open or 0) > 0 and tostring(d.open) or "", press = G.open("tasks"),
        label = failed and why(d) or tr("mod-tasks.a11y.widget", { n = d.open or 0 }), ink = failed and L.error or nil,
    }
end
local function notes(s, d)
    local n = d.notes or {}
    if n.state == "error" then return s:para(why(n), { ts = L.label, tink = L.error }) end
    s:line({ G.field("tasks", "note", "mod-tasks.notes.hint", function(words) G.ask("tasks", "tasks.notes.add", { text = words }) end) })
    local any = false
    s:ground(function()
        for line in ((n.text or "") .. "\n"):gmatch("(.-)\n") do
            if line:match("%S") then
                any = true
                s:para(line, { lines = 6 })
            end
        end
        if not any then G.note(s, tr("mod-tasks.notes.missing")) end
    end, L.low)
    s:gapped(8)
    s:line({ K.text(tr("mod-tasks.file", { path = short(n.file) }), { ts = L.caption, tink = L.dim, h = 16, grow = true }) })
end
function C.panel(s)
    local d = G.own("tasks")
    local st = G.state("tasks")
    local tab = st.tab or "tasks"
    s:title(tr("mod-tasks.panel.title"), nil, table.unpack(G.tabs({ { "tasks", "mod-tasks.tab.tasks" }, { "notes", "mod-tasks.tab.notes" } }, tab, function(t) G.put("tasks", { tab = t }) end)))
    if d.state == nil then return G.note(s, tr("mod-tasks.loading")) end
    if tab == "notes" then return notes(s, d) end
    local failed, still = d.state == "error", fixed(d)
    if failed or still then s:para(why(d), { ts = L.label, tink = failed and L.error or L.dim }) end
    if failed then return end
    if not still then s:line({ G.field("tasks", "add", "mod-tasks.add.hint", function(words) G.ask("tasks", "tasks.add", { text = words }) end, { icon = "add" }) }) end
    local list = d.tasks or {}
    if #list == 0 then
        s:empty("task_alt", tr("mod-tasks.empty"))
        if d.state == "missing" then G.note(s, tr("mod-tasks.missing.hint")) end
    end
    local section = ""
    for _, t in list do
        if (t.section or "") ~= "" and t.section ~= section then
            section = t.section
            s:head(section)
        end
        if st.editing == t.id and not still then
            s:line({ tick(t, still), G.field("tasks", "edit", "mod-tasks.edit.hint", function(words)
                if words ~= t.text then G.ask("tasks", "tasks.edit", { id = t.id, text = words }) end
                G.put("tasks", { editing = G.none })
            end, { h = 32 }) })
        else
            local cells = { tick(t, still), K.cell({ t = t.text, tink = t.done and L.dim or L.fg, h = 30, grow = true, pad = 0, go = not still and function()
                G.state("tasks").edit = t.text
                G.put("tasks", { editing = t.id })
                require("ui/here").set({ writing = "tasks.edit" })
            end or nil }) }
            cells[#cells + 1] = mark(t)
            cells[#cells + 1] = due(t)
            if not still then cells[#cells + 1] = G.key("close", tr("mod-tasks.a11y.remove", { text = t.text }), G.go("tasks", "tasks.remove", { id = t.id }), { side = 24 }) end
            s:line(cells)
        end
    end
    s:rule()
    local foot = { K.text(tr("mod-tasks.counts", { open = d.open or 0, done = d.done or 0 }), { ts = L.label, tink = L.dim, grow = true }) }
    if not still and (d.done or 0) > 0 then foot[2] = G.button("", "mod-tasks.clear_done", G.go("tasks", "tasks.clear_done")) end
    s:line(foot)
    s:line({ K.text(tr("mod-tasks.file", { path = short(d.file) }), { ts = L.caption, tink = L.dim, h = 16, grow = true }) })
end
function C.desk(card)
    local d = G.own("tasks")
    if card == "notes" then
        local n = d.notes or {}
        local list = lines(n.text, 6)
        if #list == 0 and n.state ~= "error" then return nil end
        return function(s)
            s:line({ K.cell({ t = tr("mod-tasks.notes.title"), ts = L.label, wt = L.medium, tink = L.dim, h = 22, grow = true, pad = 0, go = G.open("tasks"), label = tr("mod-tasks.notes.open") }) })
            if n.state == "error" then s:para(why(n), { ts = L.label, tink = L.error }) end
            for _, line in list do s:para(line, { lines = 2 }) end
        end
    end
    if d.state == nil then return nil end
    return function(s)
        s:line({ K.cell({ t = tr("mod-tasks.panel.title"), ts = L.title, wt = L.bold, h = 28, grow = true, pad = 0, value = tostring(d.open or 0) }), G.key("add", "mod-tasks.add.hint", G.open("tasks"), { side = 26 }) })
        if d.state == "error" then return s:para(why(d), { ts = L.label, tink = L.error }) end
        local list = {}
        for _, done in { false, true } do for _, t in d.tasks or {} do if (t.done == true) == done then list[#list + 1] = t end end end
        if #list == 0 then s:line({ K.icon("task_alt", { is = 24, iink = L.accent, h = 30 }), K.text(tr("mod-tasks.empty"), { h = 30 }) }) end
        for i, t in list do
            if i > 7 then break end
            local cells = { tick(t, fixed(d)), K.text(t.text, { tink = t.done and L.dim or L.fg, grow = true, h = 28 }) }
            cells[#cells + 1] = mark(t)
            cells[#cells + 1] = due(t)
            s:line(cells)
        end
        if #list > 7 then G.note(s, tr("mod-tasks.more", { n = #list - 7 })) end
    end
end
return C
