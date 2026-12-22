-- Settings' pages: the schema's (rule 3), and beside them what was changed, the profiles and the mods.
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local X = require("ui/schema")
local tr = D.tr
local P = {}

local CHANGED, PROFILES, MODS = "@changed", "@profiles", "@mods"
-- A search shows the best of its hits: a short word matches hundreds.
local HITS = 30
local HEAD, NAV = 96, 220

-- `at`: the page. `lit`: the row a link leads to, `bring` until it was brought into view. `opened`: the sections whose
-- advanced rows were asked for. `profiles`, `review`: what the daemon answered.
local st = { at = "appearance", query = "", advanced = false, opened = {}, edge = "top", lit = "", note = "", name = "", file = "", asking = "" }
local size = { 980, 720 }
local readers = {}
local function read()
    D.reading(readers)
    return st
end
local function set(what)
    for k, v in what do st[k] = v end
    for view in readers do D.touch(view) end
end
function P.sized(w, h)
    if w > 0 and h > 0 and (size[1] ~= w or size[2] ~= h) then
        size = { w, h }
        set({})
    end
end

function P.go(page)
    H.clear("taken", "draft", "recording")
    H.set({ unfolded = "", writing = "", find = "" })
    st.review = nil
    set({ at = page, lit = "", query = "", asking = "", note = "" })
    K.roll(21, 0)
end
-- A page as a link names it.
local function page_of(link)
    local mod = link:match("^mod:(.+)$")
    if mod then return "mods." .. mod end
    return link:sub(1, 4) == "mods" and (link:sub(1, 5) ~= "mods." or link == "mods.new") and MODS or link
end
-- Opens the page of a setting and lights its row.
local function jump(key)
    for _, page in D.peek("schema.settings").pages or {} do
        for _, section in page.sections or {} do
            for _, row in section.rows or {} do
                if row.key == key then
                    P.go(page.id)
                    if row.advanced then st.opened[page.id .. "." .. section.id] = true end
                    set({ edge = (section.id or ""):match("^(%a+)_edge$") or st.edge, lit = key, bring = true })
                    return true
                end
            end
        end
    end
    return false
end
D.told.open = function(m)
    if (m.page or "") ~= "" then set({ at = page_of(m.page) }) end
    st.wanted = (m.key or "") ~= "" and m.key or nil
    set({})
end

local function undo(back)
    (back and D.undo or D.redo)(function(ok, err) set({ note = ok and "" or H.refusal(err, back and "settings.err.undo" or "settings.err.redo") }) end)
end
-- An action whose answer belongs to the page.
local function ask(action, args, failed, on)
    D.act(action, args, function(ok, got)
        st.note = not ok and H.refusal(got, failed) or ""
        if ok and on then on(got and (got.data or got) or {}) end
        set({})
    end)
end

-- ── pieces ──────────────────────────────────────────────────────────────

local function label_of(page)
    local label = tr(page.label)
    return page.mod and tr("settings.ui.mod_page", { name = label }) or label
end
local function heading(s, t, ...)
    local cells = { K.text(t, { ts = L.display, wt = L.bold, grow = true, h = 40 }) }
    for _, c in { ... } do cells[#cells + 1] = c end
    s:line(cells)
    s:line({ K.text("", { h = 8 }) })
end
local function button(label, go, primary, off) return K.button(label, go, { h = 32, ts = L.label, primary = primary, off = off }) end
local function row(s, r, crumb)
    if crumb then s:line({ K.text(crumb, { ts = L.caption, tink = L.dim, h = 18 }) }) end
    if r.key == st.lit then s.marks = s.h end
    X.row(s, r, true, r.key == st.lit)
end

local function changed()
    local values, out = D.doc("config").values or {}, {}
    for _, page in D.doc("schema.settings").pages or {} do
        for _, section in page.sections or {} do
            for _, r in section.rows or {} do
                local source = (values[r.key] or {}).source or {}
                local kind = source.kind
                if kind == "user" or kind == "gui" or kind == "profile" or kind == "nix" or kind == "forced" and source.name == "nix" then out[#out + 1] = { page, r, kind } end
            end
        end
    end
    return out
end

-- ── mods ────────────────────────────────────────────────────────────────

-- The programs a mod starts as the user.
local function programs(m)
    local out = {}
    for _, h in m.hosts or {} do if (h.exec or "") ~= "" then out[#out + 1] = h.exec end end
    return table.concat(out, ", ")
end
local function switch(m, on, sure)
    if on and not sure and (programs(m) ~= "" or table.find(m.capabilities or {}, "automate")) then return set({ asking = m.id }) end
    set({ asking = "" })
    H.request("mod:" .. m.id, on and "mod.enable" or "mod.disable", { id = m.id }, "settings.ui.mods_failed")
end
local function words(list, head)
    local out = {}
    for _, w in list or {} do out[#out + 1] = D.has_word(head .. w) and tr(head .. w) or w end
    return table.concat(out, ", ")
end
-- The switch of a mod with what it is and what it reaches; asked first where it runs a program of its own.
local function mod_card(s, m, full)
    local on, state, name = m.state == "enabled", m.state or "available", tr(m.name)
    local held = X.entry("mods.enabled")
    local inert = state == "invalid" or held.forced_by ~= nil or (held.source or {}).kind == "forced"
    local has_page = false
    for _, p in D.doc("schema.settings").pages or {} do if p.mod == m.id then has_page = true end end
    s:ground(function()
        local cells = {
            K.icon((m.icon or "") ~= "" and m.icon or "extension", { is = 22, iink = on and L.accent or L.dim, filled = on, h = 32 }), K.text(name, { wt = L.bold, h = 32 }),
            K.text(tr("settings.ui.mod_state." .. state), { ts = L.caption, tink = on and L.accent or L.dim, h = 32 }),
        }
        if m.preview then cells[#cells + 1] = K.text(tr("settings.ui.mod_preview"), { ts = L.caption, tink = L.warning, h = 32 }) end
        cells[#cells + 1] = K.space()
        if has_page and not full then cells[#cells + 1] = button(tr("settings.ui.mod_open"), function() P.go("mods." .. m.id) end) end
        -- (its page here, apart from whether it runs; a mod that is on has it anyway)
        if not on and state ~= "invalid" then
            local there = has_page or full
            cells[#cells + 1] = button(tr(there and "settings.mods.unload" or "settings.mods.load"), function() H.request("mod:" .. m.id, there and "mod.unload" or "mod.load", { id = m.id }, "settings.ui.mods_failed") end)
        end
        cells[#cells + 1] = K.switch(on, function() switch(m, not on) end, { off = inert, label = name })
        s:line(cells)
        if (m.description or "") ~= "" then s:para(tr(m.description), { ts = L.label, tink = L.dim, lines = 12 }) end
        local facts = { "v" .. (m.version or "") }
        if m.tier then facts[#facts + 1] = tr("settings.ui.tier." .. m.tier) end
        if m.cost then facts[#facts + 1] = tr("settings.ui.cost." .. m.cost) end
        s:para(table.concat(facts, " · "), { ts = L.caption, tink = L.dim, lines = 1 })
        local adds, seen = {}, {}
        for _, p in m.provides or {} do
            local kind, of = p:match("^([^:]+):(.*)$")
            local key = "settings.adds." .. (kind or p)
            local t = D.has_word(key) and tr(key, { id = of or "" }) or p
            if not seen[t] then
                seen[t] = true
                adds[#adds + 1] = t
            end
        end
        local none = tr("settings.ui.mod_none")
        local caps = words(m.capabilities, "settings.ui.cap.")
        s:para(("%s: %s   %s: %s"):format(tr("settings.ui.mod_caps"), caps ~= "" and caps or none, tr("settings.ui.mod_adds"), #adds > 0 and table.concat(adds, ", ") or none), { ts = L.caption, tink = L.dim, lines = 6 })
        local why = words(m.running_reasons, "")
        s:para(why ~= "" and tr("settings.mods.running_now", { reasons = why }) or tr(on and "settings.mods.idle" or "settings.mods.not_running"), { ts = L.caption, tink = m.running and L.fg or L.dim, lines = 2 })
        for _, e in m.errors or {} do s:para(tr("mods.error." .. (type(e) == "table" and (e.code or "") or e)), { ts = L.caption, tink = L.error, lines = 2 }) end
        local failed = H.failed("mod:" .. m.id)
        if failed then s:para(failed, { ts = L.caption, tink = L.error, lines = 3 }) end
        if read().asking == m.id then
            local program = programs(m)
            s:para(program == "" and tr("settings.mods.automate_ask", { name = name }) or tr("settings.mods.program_ask", { name = name, program = program }), { ts = L.label, lines = 6 })
            s:line({ button(tr("settings.mods.program_yes"), function() switch(m, true, true) end, true), button(tr("settings.mods.program_no"), function() set({ asking = "" }) end) })
        end
    end)
end

-- ── the schema's pages ──────────────────────────────────────────────────

local function section(s, page, sec)
    local id = page.id .. "." .. sec.id
    local rows, more = sec.rows or {}, 0
    for _, r in rows do if r.advanced then more += 1 end end
    local open = st.advanced or st.opened[id] == true
    s:ground(function()
        s:title(tr(sec.label), (sec.icon or "") ~= "" and sec.icon or nil)
        for _, r in rows do if open or not r.advanced then row(s, r) end end
        if more > 0 and not st.advanced then
            s:line({ button(open and tr("settings.ui.adv_fewer") or tr("settings.ui.adv_more", { n = more }), function()
                st.opened[id] = not open or nil
                set({})
            end) })
        end
    end)
end
local function edge_of(sec) return (sec.id or ""):match("^(%a+)_edge$") end
local function plain(s)
    local schema = D.doc("schema.settings")
    local page
    for _, p in schema.pages or {} do if p.id == st.at then page = p end end
    -- (a mod that was removed, or no daemon yet)
    if not page then return s:empty("link_off", tr(schema.pages and "settings.ui.mod_gone" or "settings.ui.disconnected")) end
    local open = page.open
    local known = "settings.page_open." .. page.id
    heading(s, label_of(page), open and button(tr(D.has_word(known) and known or "settings.ui.mod_open"), function() ask(open.action, open.args, "settings.ui.open_failed") end) or nil)
    if page.mod then
        for _, m in D.doc("mods").mods or {} do if m.id == page.mod then mod_card(s, m, true) end end
        s:gapped(14)
    end
    local edges = 0
    for _, sec in page.sections or {} do if edge_of(sec) then edges += 1 end end
    if edges > 1 then
        -- One edge at a time (K71): the four are the same rows.
        local chips = {}
        for i, e in { "top", "bottom", "left", "right" } do chips[i] = K.chip(tr("settings.section." .. e .. "_edge"), e == st.edge, function() set({ edge = e }) end) end
        s:flow(chips)
        s:gapped(12)
    end
    for _, sec in page.sections or {} do if edges > 1 and edge_of(sec) == st.edge then section(s, page, sec) end end
    for _, sec in page.sections or {} do if edges < 2 or not edge_of(sec) then section(s, page, sec) end end
    if #(page.sections or {}) == 0 then s:para(tr("settings.mods.no_settings"), { tink = L.dim }) end
    if #(page.related or {}) > 0 then
        s:gapped(14)
        local chips = { K.text(tr("settings.ui.related"), { ts = L.label, tink = L.dim, h = 28 }) }
        for _, id in page.related do
            for _, p in schema.pages do if p.id == id then chips[#chips + 1] = K.chip(label_of(p), false, function() P.go(id) end) end end
        end
        s:flow(chips)
    end
end

local function hits(s, query)
    query = query:lower()
    local named, told, all = {}, {}, 0
    for _, page in D.doc("schema.settings").pages or {} do
        for _, sec in page.sections or {} do
            for _, r in sec.rows or {} do
                all += 1
                if (tr(r.label) .. " " .. r.key):lower():find(query, 1, true) then named[#named + 1] = { page, sec, r }
                elseif (r.help or "") ~= "" and tr(r.help):lower():find(query, 1, true) then told[#told + 1] = { page, sec, r } end
            end
        end
    end
    local count = #named + #told
    if count == 0 then return s:empty("search_off", tr("settings.ui.no_match_scope", { query = query, count = all })) end
    s:ground(function()
        for i, h in table.move(told, 1, #told, #named + 1, named) do
            if i <= HITS then row(s, h[3], label_of(h[1]) .. " › " .. tr(h[2].label)) end
        end
    end)
    if count > HITS then s:para(tr("settings.ui.search_more", { shown = HITS, count = count }), { ts = L.label, tink = L.dim }) end
end

local function diffs(s)
    heading(s, tr("settings.ui.changed"))
    s:para(tr("settings.ui.changed_help"), { tink = L.dim })
    local list = changed()
    if #list == 0 then return s:empty("check_circle", tr("settings.ui.changed_empty")) end
    local user = {}
    for _, c in list do if c[3] == "user" then user[#user + 1] = { reset = c[2].key } end end
    if #user > 0 then
        -- What it does is on this page; the second press is it, and undo takes it back.
        local armed = H.of().armed == "reset-all"
        s:line({ button(armed and tr("settings.ui.reset_confirm") .. "?" or tr("settings.ui.reset_all", { n = #user }), function() if H.sure("reset-all") then H.apply(user, "reset-all", "settings.ui.reset_failed") end end, armed) })
        local why = H.failed("reset-all")
        if why then s:para(why, { ts = L.label, tink = L.error }) end
    end
    s:gapped(12)
    local i = 1
    while i <= #list do
        local page = list[i][1]
        s:ground(function()
            s:title(label_of(page))
            while list[i] and list[i][1] == page do
                row(s, list[i][2])
                i += 1
            end
        end)
    end
end

-- ── profiles ────────────────────────────────────────────────────────────

local function said(side)
    local v = side and side.value
    if v == nil or v == "" or type(v) == "table" and #v == 0 then return "—" end
    return X.shown(v)
end
-- What a profile would change, and the button that loads it.
local function review(s, name, r, hint)
    local file = name:match("^file:(.+)$")
    local title, list = file and (r.name or "") or name, {}
    for _, d in r.diff or {} do if not d.same_value then list[#list + 1] = d end end
    local head = #list == 0 and "settings.ui.profile_none_differ" or file and "settings.ui.import_title" or "settings.ui.profile_differ"
    s:para(tr(head, { name = title, n = #list }), { ts = L.label })
    for _, d in list do
        local label = d.key
        for _, page in D.doc("schema.settings").pages or {} do
            for _, sec in page.sections or {} do for _, w in sec.rows or {} do if w.key == d.key then label = tr(sec.label) .. " › " .. tr(w.label) end end end
        end
        s:para(tr("settings.ui.reset_line", { name = label, before = said(d.before), after = said(d.after) }), { ts = L.caption, tink = L.dim, lines = 2, x = L.md })
    end
    if #(r.not_applied or {}) > 0 then
        s:para(tr("settings.ui.not_applied_head"), { ts = L.label, tink = L.warning })
        for _, d in r.not_applied do s:para(type(d) == "table" and d.key or d, { ts = L.caption, tink = L.dim, x = L.md, lines = 1 }) end
    end
    if hint then s:para(tr(hint), { ts = L.caption, tink = L.dim, lines = 6 }) end
    s:line({ button(tr(file and "settings.ui.import_apply" or "settings.ui.profile_revert"), function()
        local function done()
            st.review, st.profiles = nil, nil
            set({ note = tr("settings.ui.profile_loaded") })
        end
        if file then ask("profile.import", { path = file, apply = true }, "settings.err.profile_import", done) else ask("profile.load", { name = name }, "settings.err.profile_load", done) end
    end, true) })
end
local function trim(t) return t:match("^%s*(.-)%s*$") end
local function save()
    local name = trim(st.name)
    if name == "" then return end
    local taken = false
    for _, p in (st.profiles or {}).profiles or {} do if p.name == name and not p.bundled then taken = true end end
    if taken and not H.sure("profile-save") then return set({ note = tr("settings.ui.profile_replace_ask", { name = name }) }) end
    ask("profile.save", { name = name }, "settings.err.profile_save", function()
        st.name, st.profiles = "", nil
        set({ note = tr("settings.ui.profile_saved") })
    end)
end
local function import()
    local path = trim(st.file)
    if path ~= "" then ask("profile.import", { path = path }, "settings.err.profile_import", function(data) st.review = { "file:" .. path, data } end) end
end
local function profiles(s)
    heading(s, tr("settings.ui.profiles"))
    s:para(tr("settings.ui.profiles_help"), { tink = L.dim, lines = 6 })
    s:gapped(12)
    s:ground(function()
        s:title(tr("settings.ui.save_current"))
        s:line({
            K.field({ key = "profile.name", value = st.name, hint = tr("settings.ui.save_name"), w = 280, h = 32, typed = function(t) st.name = t end, done = save }),
            button(tr(H.of().armed == "profile-save" and "settings.ui.profile_replace" or "settings.ui.save"), save, true),
        })
    end)
    if not st.profiles then
        st.profiles = {}
        ask("profile.list", {}, "settings.err.profile_list", function(data) st.profiles = data end)
    end
    if #(st.profiles.profiles or {}) > 0 then
        s:ground(function()
            for _, p in st.profiles.profiles do
                local shown = st.review and st.review[1] == p.name
                s:line({
                    K.text(p.name, { h = 34 }), K.text(tr(p.bundled and "settings.ui.origin_bundled" or "settings.ui.origin_yours"), { ts = L.caption, tink = L.dim, grow = true, h = 34 }),
                    button(tr(shown and "settings.ui.profile_hide" or "settings.ui.profile_show"), function()
                        if shown then
                            st.review = nil
                            return set({})
                        end
                        ask("profile.preview", { name = p.name }, "settings.err.profile_preview", function(data) st.review = { p.name, data } end)
                    end),
                })
                if shown then review(s, p.name, st.review[2], p.bundled and "settings.ui.profile_keep_hint" or "settings.ui.profile_snapshot_hint") end
            end
        end)
    end
    s:ground(function()
        s:title(tr("settings.ui.import_head"))
        s:para(tr("settings.ui.import_help"), { ts = L.label, tink = L.dim })
        s:line({
            K.field({ key = "profile.file", value = st.file, hint = tr("settings.ui.import_placeholder"), w = 380, h = 32, typed = function(t) st.file = t end, done = import }),
            button(tr("settings.ui.import_review"), import),
        })
        if st.review and st.review[1]:sub(1, 5) == "file:" then review(s, st.review[1], st.review[2]) end
    end)
end
local function mods(s)
    heading(s, tr("settings.ui.mods"))
    s:para(tr("settings.ui.mods_help"), { tink = L.dim })
    s:gapped(12)
    local list = D.doc("mods").mods or {}
    if #list == 0 then return s:empty("extension", tr("settings.ui.mods_empty")) end
    for _, m in list do mod_card(s, m, false) end
end

-- ── the three panes ─────────────────────────────────────────────────────

local function pane(n, x, y, w, h, pad)
    local s = K.sheet(n, w - 2 * pad)
    s.fixed = true
    return s, { x = x, y = y, w = w, tall = h, pad = pad, radius = L.r_md, tone = 0, alpha = 0 }
end
local function done(s, rec)
    rec.full = math.max(s.h - s.gap, 0)
    K.put(s.n, s:show(rec))
end

D.view("pages", function()
    read()
    local schema = D.doc("schema.settings")
    local s, rec = pane(20, 0, HEAD, NAV, size[2] - HEAD, 8)
    s.gap = 2
    local function entry(id, icon, label)
        local on = st.query == "" and st.at == id
        s:add(K.item({ icon = icon ~= "" and icon or "extension", iink = on and L.accent or L.dim, t = label, h = 32, on = on, lit = on, go = function() P.go(id) end }))
    end
    for _, g in schema.groups or {} do
        s:head(tr(g.label), { top = 8 })
        for _, p in schema.pages or {} do if p.group == g.id then entry(p.id, p.icon or "", tr(p.label)) end end
    end
    s:head(tr("settings.group.mods"), { top = 8 })
    local icons = {}
    for _, m in D.doc("mods").mods or {} do icons[m.id] = m.icon end
    for _, p in schema.pages or {} do if p.mod then entry(p.id, icons[p.mod] or "", tr(p.label)) end end
    entry(MODS, "extension", tr("settings.ui.mods_manage"))
    s:rule()
    entry(CHANGED, "edit_note", tr("settings.ui.changed_count", { n = #changed() }))
    entry(PROFILES, "folder_special", tr("settings.ui.profiles"))
    done(s, rec)
end)

D.view("page", function()
    read()
    H.of()
    if st.wanted and D.doc("schema.settings").pages then
        local key = st.wanted
        st.wanted = nil
        jump(key)
    end
    local room = size[1] - NAV
    local w = math.min(room, 900)
    local s, rec = pane(21, NAV + (room - w) / 2, HEAD, w, size[2] - HEAD, 28)
    if st.query ~= "" then hits(s, st.query)
    elseif st.at == CHANGED then diffs(s)
    elseif st.at == PROFILES then profiles(s)
    elseif st.at == MODS then mods(s)
    else plain(s) end
    s:gapped(8)
    done(s, rec)
    fact.stale = D.up and 0 or 1
    if st.bring and s.marks then
        st.bring = nil
        K.roll(21, s.marks - 80)
    end
end)

D.view("head", function()
    read()
    local s, rec = pane(22, 0, 0, size[1], HEAD, 12)
    s.gap = 14
    local history = D.doc("config").history or {}
    local cells = {}
    if size[1] > 720 then cells[1] = K.text(tr("settings.ui.title"), { ts = L.title, wt = L.bold, h = 32, w = NAV - 12 }) end
    local writing = H.of().writing == "search"
    cells[#cells + 1] = K.field({ key = "search", value = st.query, hint = tr("settings.ui.search"), icon = "search", w = 260, h = 32, typed = function(t)
        if t ~= st.query then
            K.rolled[21] = 0
            set({ query = t })
        end
    end })
    cells[#cells + 1] = K.key("undo", tr("settings.ui.undo"), function() undo(true) end, { side = 32, off = not (D.up and history.can_undo) })
    cells[#cells + 1] = K.key("redo", tr("settings.ui.redo"), function() undo(false) end, { side = 32, off = not (D.up and history.can_redo) })
    cells[#cells + 1] = K.text(D.up and st.note or tr("settings.ui.disconnected"), { ts = L.label, tink = D.up and L.dim or L.error, grow = true, h = 32 })
    cells[#cells + 1] = K.text(tr("settings.ui.advanced"), { ts = L.label, tink = L.dim, h = 32 })
    cells[#cells + 1] = K.switch(st.advanced, function() set({ advanced = not st.advanced }) end, { label = tr("settings.ui.advanced") })
    s:line(cells)
    local outputs = {}
    for name in D.doc("svc.workspaces").outputs or {} do if name ~= "*" then outputs[#outputs + 1] = name end end
    table.sort(outputs)
    if #outputs > 0 then
        local scope = H.of().scope
        local chips = { K.text(tr("settings.ui.output"), { ts = L.label, tink = L.dim, h = 26 }), K.chip(tr("settings.ui.all_outputs"), scope == "", function() H.set({ scope = "" }) end, { h = 26 }) }
        for _, name in outputs do if #chips < 11 then chips[#chips + 1] = K.chip(name, scope == name, function() H.set({ scope = name }) end, { h = 26 }) end end
        s:line(chips)
    end
    done(s, rec)
end)

-- ── the keyboard ────────────────────────────────────────────────────────

-- From the head over the list of pages into the page.
K.chain[21] = { 22, 20, 21 }
local LETTER = { space = " ", minus = "-", period = ".", comma = "," }
function P.key(name)
    if X.record(name) then return end
    local here = H.of()
    local ctrl = held("Control_L") or held("Control_R")
    name = name:match("[^+]+$") or name
    if name == "Escape" then
        if here.draft then H.clear("draft")
        elseif here.writing ~= "" and here.writing ~= "search" then H.set({ writing = "" })
        elseif here.unfolded ~= "" then H.set({ unfolded = "" })
        elseif st.query ~= "" or here.writing == "search" then
            H.set({ writing = "" })
            set({ query = "" })
        end
    elseif ctrl and name:lower() == "f" then H.set({ writing = "search" })
    elseif ctrl and name:lower() == "z" then undo(not (held("Shift_L") or held("Shift_R")))
    elseif name == "Next" or name == "Page_Down" then K.roll(21, math.min((K.rolled[21] or 0) + size[2] * 0.7, math.max(K.last[21].full - K.last[21].tall + 56, 0)))
    elseif name == "Prior" or name == "Page_Up" then K.roll(21, (K.rolled[21] or 0) - size[2] * 0.7)
    elseif here.writing ~= "" then return
    elseif K.key_down(21, name) then return
    elseif not ctrl and (#name == 1 and name:match("%w") or LETTER[name]) then
        -- Written while nothing takes it, text is a search.
        st.query = LETTER[name] or name
        H.set({ writing = "search" })
        set({})
    end
end
-- A press on nothing: what was written stays, the field is left.
function P.left() if H.of().writing ~= "" then H.set({ writing = "" }) end end

return P
