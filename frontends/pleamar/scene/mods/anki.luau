-- Anki: the cards that are due, reviewed here; its decks, a search and new notes.
local G = require("ui/mods")
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local tr = D.tr
local Day = G.Day
local C = { width = 600 }

local function t(part, values) return tr("mod-anki.ui." .. part, values) end
local function go(action, args) return G.go("anki", action, args) end
local function ago(ms)
    if (ms or 0) <= 0 then return t("never") end
    local m = math.round(math.max(D.now() - ms, 0) / 60000)
    local h = math.round(m / 60)
    if m == 0 then return t("ago.now") end
    if m < 60 then return t("ago.min", { n = m }) end
    if h < 36 then return t("ago.h", { n = h }) end
    return t("ago.d", { n = math.round(h / 24) })
end
local function till(ms)
    local m = math.max(math.round((ms - D.now()) / 60000), 1)
    return m < 60 and t("in.min", { n = m }) or t("in.h", { n = math.round(m / 60) })
end
local function due(n) return n > 0 and t("due", { n = n }) or t("nothing_due") end
local function place(d)
    local a = d.anki or {}
    if a.state ~= "ready" then return tr("mod-anki.state." .. (a.state or "closed")) end
    return t("where." .. (a.by or "user") .. ((a.by == "shell") and "." .. (a.window or "hidden") or ""))
end
local function streak(d)
    local s = d.streak or {}
    local n = s.days or 0
    return (n == 0 and t("streak.none") or t(s.today and "streak.on" or "streak.keep", { n = n })) .. " · " .. t("streak.best", { n = s.best or 0 }) .. " · " .. t("streak.year", { n = s.learned or 0 })
end
-- New, learning and to review, each in its colour; the kind of the card under review stands on a ground.
local function counts(c, now)
    local out = {}
    for i, k in { { "new", 1 }, { "learn", 4 }, { "review", 2 } } do
        out[i] = K.cell({ t = tostring(c[k[1]] or 0), ts = L.label, wt = L.bold, tink = G.data(k[2]), hug = true, pad = 5, h = 24, fill = L.high, fa = now == k[1] and 1 or 0 })
    end
    return out
end
local function add(cells, more)
    for _, c in more do cells[#cells + 1] = c end
    return cells
end
local function session(r) return r.state == "question" or r.state == "answer" or r.state == "loading" end

function C.glance()
    local d = G.own("anki")
    local dues, s = d.due or {}, d.streak or {}
    local known, n = (dues.at_ms or 0) > 0, dues.total or 0
    local ink = n > 0 and L.accent or nil
    local dim = (d.anki or {}).state ~= "ready"
    local g = { icon = "style", text = known and tostring(n) or "", ink = ink, dim = dim, press = go("anki.review"), label = known and t("name") .. ", " .. due(n) or t("name") }
    if (d.glance or {}).streak and (s.days or 0) > 0 then
        g.leads = {
            K.cell({ icon = "local_fire_department", filled = true, iink = s.today and L.warning or L.dim, is = L.icon - 2, t = tostring(s.days), ts = L.label, tink = L.bar_fg, hug = true, h = 26, pad = 2, near = 2 }),
            K.icon("style", { iink = ink or L.bar_fg, h = 26, w = L.icon }),
        }
    end
    return g
end
function C.face(f)
    local r = G.own("anki.review")
    f.icon = "style"
    if session(r) then
        local left, done = (r.left or {}).total or 0, r.done or 0
        f.text = t("left", { n = left })
        if done + left > 0 then f.ring, f.ink = done / (done + left), L.accent end
    else f.text = due((G.own("anki").due or {}).total or 0) end
end
function C.peek()
    local d = G.own("anki")
    return { due((d.due or {}).total or 0), t("today", { n = (d.today or {}).reviewed or 0 }), streak(d), place(d) }
end
function C.days()
    if D.set("mods.anki.daymarks") ~= true then return {} end
    local out = {}
    for iso, n in G.own("anki").days or {} do if n > 0 then out[iso] = { n = 1, ink = L.mix(L.popup_bg, G.data(2), 0.3 + 0.7 * math.min(n / 100, 1)) } end end
    return out
end
function C.desk() return function(s)
    local d = G.own("anki")
    local n = (d.due or {}).total or 0
    s:line({ K.cell({ t = t("name"), ts = L.title, wt = L.bold, h = 28, grow = true, pad = 0, go = go("anki.review"), value = (d.anki or {}).state == "ready" and t("today", { n = (d.today or {}).reviewed or 0 }) or place(d), vs = L.caption }) })
    s:line(add({ K.text(tostring(n), { ts = L.display, wt = L.bold, tink = n > 0 and L.fg or L.dim, h = 40 }) }, counts(d.due or {})))
    G.note(s, streak(d), { ts = L.caption, lines = 2 })
end end

-- ── a card's face ───────────────────────────────────────────────────────

local STEP = { [-1] = 0.8, [1] = 1.25, [2] = 1.6, [3] = 2.1 }
local function is_wide(cp) return cp >= 0x2e80 and cp <= 0x9fff or cp >= 0xac00 and cp <= 0xd7af or cp >= 0xf900 and cp <= 0xfaff or cp >= 0xff00 and cp <= 0xffef end
-- A run broken where a line may break: after a space, and between wide letters.
local function pieces(runs)
    local out = {}
    for _, run in runs or {} do
        if (run.r or "") ~= "" then out[#out + 1] = { t = run.t or "", r = run.r, run = run } continue end
        local word = ""
        local function flush() if word ~= "" then out[#out + 1] = { t = word, run = run } word = "" end end
        for _, cp in utf8.codes(run.t or "") do
            if is_wide(cp) then flush() end
            word ..= utf8.char(cp)
            if is_wide(cp) or cp == 32 then flush() end
        end
        flush()
    end
    return out
end
local function paragraph(s, b, base)
    local size = function(run) return base * (STEP[run.s or 0] or 1) * (run.sm and 0.72 or 1) end
    local line, wide = {}, 0
    local function flush()
        if #line == 0 then return end
        local cells, tall, last = {}, 0, nil
        for _, p in line do
            local px = size(p.run)
            local h = px * 1.4 + (b.ruby and base * 0.75 or 0)
            tall = math.max(tall, h)
            if last and not p.r and last.run == p.run and not last.r then last.t ..= p.t
            else
                last = { t = p.t, r = p.r, run = p.run, px = px, h = h }
                cells[#cells + 1] = last
            end
        end
        for i, p in cells do
            local c = K.cell({ t = p.t, ts = p.px, wt = (p.run.b or p.run.cz) and L.bold or L.regular, tink = p.run.cz and L.accent or L.fg, sub = p.r, ss = base * 0.5, h = tall, pad = 0, hug = true })
            if b.ruby then c.ty, c.sy = tall - p.px * 0.7, base * 0.4 end
            cells[i] = c
        end
        s:line(cells, { gap = 0, x = b.a == "l" and 0 or b.a == "r" and math.max(s.w - wide, 0) or math.max((s.w - wide) / 2, 0) })
        line, wide = {}, 0
    end
    for _, p in pieces(b.runs) do
        local w = math.max(K.wide(p.t, size(p.run), p.run.cz and 700 or 400), p.r and K.wide(p.r, base * 0.5) or 0)
        if wide + w > s.w and #line > 0 then flush() end
        line[#line + 1] = p
        wide += w
    end
    flush()
end
local function blocks(s, list, typed, answer, base)
    for _, b in list or {} do
        if b.k == "p" then paragraph(s, b, base)
        elseif b.k == "img" then
            local path = K.file(b.src)
            if path == "" then path = b.src or "" end
            if path ~= "" then s:picture(path, s.w, base * 9) else G.note(s, tr("mod-anki.card.missing_image")) end
        elseif b.k == "hr" then s:rule()
        elseif b.k == "sound" then s:line({ K.space(), G.key("volume_up", t("play", { n = (b.n or 0) + 1 }), go("anki.replay", { n = b.n or 0 }), { side = 32 }), K.space() })
        elseif b.k == "type" then
            if answer and typed then
                local k = (typed.typed or "") == "" and "type.answer" or typed.ok and "type.right" or "type.wrong"
                s:line({ K.text(t(k, { typed = typed.typed or "", answer = typed.expected or "" }), { tink = typed.ok and L.success or L.fg, w = s.w, al = 0.5 }) })
            end
        elseif b.key then G.note(s, tr(b.key)) end
    end
end

-- ── reviewing ───────────────────────────────────────────────────────────

-- Why there is nothing to review, and what helps.
local function stands(s, d, r)
    local a = d.anki or {}
    local st = a.state or "closed"
    local why = r.state == "error" and r.reason or a.reason or "mod-anki.state." .. st
    local how = st == "missing" and tr("mod-anki.state.missing.how") or why == "mod-anki.error.no_answer" and tr("mod-anki.state.no_connect.how") or why == "mod-anki.error.hidden_wait" and tr("mod-anki.error.hidden_wait.how") or a.detail or ""
    s:para(tr(why))
    G.note(s, how, { lines = 6 })
    if st == "closed" or st == "error" then
        s:line({ G.button("play_arrow", "mod-anki.ui.start_anki", go("anki.start"), true), G.button("", "mod-anki.ui.show_anki", go("anki.start", { window = "shown" })) })
    elseif st == "key" then s:line({ G.field("anki", "key", "mod-anki.ui.key.placeholder", function(words) G.ask("anki", "anki.key", { key = words }) end, { secret = true }) }) end
end
local function wants(r) return r.state == "question" and (r.card or {}).typein ~= nil end
local function reveal(r)
    local st = G.state("anki")
    local typed = wants(r) and (st.typed or "") or nil
    st.typed = nil
    G.ask("anki", "anki.reveal", typed and { typed = typed } or {})
end
local function review(s)
    local d, r, st = G.own("anki"), G.own("anki.review"), G.state("anki")
    local base = L.body + ((d.view or {}).large and 14 or 8)
    if r.state == "loading" then return G.note(s, (d.anki or {}).state == "starting" and tr("mod-anki.state.starting") or t("loading")) end
    if r.state == "question" or r.state == "answer" then
        local answer, card = r.state == "answer", r.card or {}
        local top = add({ K.text((card.deck or ""):match("[^:]*$"), { ts = L.label, tink = L.dim, h = 26 }) }, counts(r.left or {}, card.kind))
        top[#top + 1] = K.text(t("done_n", { n = r.done or 0 }), { ts = L.caption, tink = L.dim, h = 26, grow = true })
        if r.undo then top[#top + 1] = G.key("undo", "mod-anki.action.undo", go("anki.undo")) end
        s:line(top)
        s:gapped(4)
        s:ground(function()
            s:gapped(18)
            blocks(s, answer and card.a or card.q, card.typein, answer, base)
            s:gapped(18)
        end, L.low)
        s:gapped(12)
        if wants(r) then s:line({ G.field("anki", "typed", "mod-anki.ui.type.field", function(words) G.ask("anki", "anki.reveal", { typed = words }) end) }) end
        if answer then
            local keys = {}
            for i, k in { "again", "hard", "good", "easy" } do
                keys[i] = K.cell({
                    t = tr("mod-anki.grade." .. k), ts = L.label, wt = L.medium, sub = (card.intervals or {})[i] or "", h = 44, grow = true, fill = i == 3 and L.accent or L.high, fa = 1, tink = i == 3 and L.on_accent or L.fg,
                    sink = i == 3 and L.on_accent or L.dim, go = go("anki.answer", { ease = i }),
                })
            end
            s:line(keys)
        else s:line({ K.space(), G.button("", "mod-anki.ui.show_answer", function() reveal(r) end, true), K.space() }) end
        s:para(t(st.armed and "suspend.again" or answer and "key.answer" or "key.question"), { ts = L.caption, tink = st.armed and L.warning or L.dim })
        if (r.reason or "") ~= "" then s:para(tr(r.reason), { ts = L.label, tink = L.error }) end
        return
    end
    if r.state == "done" then
        s:title(t("all_done"))
        s:para(t("session", { n = r.done or 0, again = r.again or 0 }) .. (r.next_learn_ms and " · " .. t("next_learn", { when = till(r.next_learn_ms) }) or ""), { tink = L.dim })
        G.note(s, streak(d))
        local keys = { G.button("", "mod-anki.ui.finish", go("anki.end"), true) }
        if r.undo then keys[2] = G.button("undo", "mod-anki.action.undo", go("anki.undo")) end
        return s:line(keys)
    end
    if (d.anki or {}).state ~= "ready" or r.state == "error" then return stands(s, d, r) end
    local n = (d.due or {}).total or 0
    s:line(add({ K.text(due(n), { ts = L.title, wt = L.medium }) }, n > 0 and counts(d.due) or {}))
    local chips = { K.chip(tr("mod-anki.deck.all"), (d.deck or "") == "", go("anki.deck", { deck = "" })) }
    for _, x in d.decks or {} do
        local all = (x.new or 0) + (x.learn or 0) + (x.review or 0)
        if #chips < 9 and ((x.depth or 0) == 0 or all > 0) then chips[#chips + 1] = K.chip(((x.depth or 0) > 0 and "› " .. x.short or x.name) .. " · " .. all, d.deck == x.name, go("anki.deck", { deck = x.name })) end
    end
    s:flow(chips)
    if n > 0 then s:line({ G.button("play_arrow", "mod-anki.ui.start", go("anki.review", { open = false }), true), K.text(t("key.start"), { ts = L.caption, tink = L.dim, h = 32 }) }) end
    G.note(s, streak(d), { lines = 2 })
end
C.expanded = review
function C.back()
    local r = D.peek("mod.anki.review")
    if r.state ~= "question" and r.state ~= "answer" then return false end
    G.ask("anki", "anki.end")
    return true
end
function C.key(name)
    local st = G.state("anki")
    if (st.tab or "review") ~= "review" then return false end
    local r = D.peek("mod.anki.review")
    local on = r.state == "question" or r.state == "answer"
    local enter = name == "space" or name == "Return" or name == "KP_Enter"
    if (name == "at" or name == "@") and on then
        if st.armed then G.ask("anki", "anki.suspend") end
        G.put("anki", { armed = not st.armed or G.none })
    elseif r.state == "question" and enter then reveal(r)
    elseif r.state == "answer" and enter then G.ask("anki", "anki.answer", { ease = 3 })
    elseif r.state == "answer" and name:match("^[1-4]$") then G.ask("anki", "anki.answer", { ease = tonumber(name) })
    elseif not on and r.state ~= "loading" and enter and (D.peek("mod.anki").anki or {}).state == "ready" then G.ask("anki", "anki.review", { open = false })
    elseif name == "u" and r.undo then G.ask("anki", "anki.undo")
    elseif name == "r" and on then G.ask("anki", "anki.replay")
    else return false end
    return true
end

-- ── decks, notes, a new one ─────────────────────────────────────────────

-- The last weeks, a column each, darker where more was reviewed.
local function heat(s, d, weeks)
    local now = Day.parse((d.today or {}).date or "") or G.today()
    local days, most = d.days or {}, 1
    for _, n in days do most = math.max(most, n) end
    local start = now - (weeks - 1) * 7 - Day.weekday(now)
    local step, out = 13, {}
    for w = 0, weeks - 1 do
        for i = 0, 6 do
            local on = start + w * 7 + i
            if on > now then break end
            local level = math.min(math.ceil(4 * (days[Day.iso(on)] or 0) / most), 4)
            out[#out + 1] = ('<rect x="%d" y="%d" width="10" height="10" rx="2" fill="%s" fill-opacity="%.2f"/>'):format(w * step, i * step, L.hex(level > 0 and G.data(2) or L.track), level > 0 and 0.25 + 0.1875 * level or 0.7)
        end
    end
    s:picture(K.svg(table.concat(out), weeks * step, 7 * step), weeks * step, 7 * step)
end
local function shown_decks(d)
    local out = {}
    for _, x in d.decks or {} do if x.name ~= "Default" or (x.cards or 0) > 0 then out[#out + 1] = x end end
    return out
end
local function decks(s, d)
    local list = shown_decks(d)
    if #list == 0 then G.note(s, t("no_decks")) end
    for _, x in list do
        s:line(add({ K.item({ t = x.short or x.name, grow = true, h = 34, go = go("anki.review", { deck = x.name }) }) }, counts(x)), { x = (x.depth or 0) * 16 })
    end
    s:gapped(6)
    G.note(s, streak(d), { lines = 2 })
    heat(s, d, 40)
end
local function browse(s, d, st)
    local b = d.browse or {}
    s:line({ K.field({ key = "anki.search", icon = "search", hint = t("search"), value = st.query or b.query or "", typed = function(words) st.query = words end, done = function(words) G.ask("anki", "anki.search", { query = words }) end }) })
    local notes, total = b.notes or {}, b.total or 0
    local line = b.state == "loading" and t("loading") or b.state == "error" and tr(b.reason or "mod-anki.error.anki") or b.state == "ok" and (total == 0 and t("found.none") or t(total > #notes and "found.some" or "found", { n = total, shown = #notes })) or ""
    G.note(s, line, { ts = L.caption })
    for i, n in notes do
        if i > 40 then break end
        local open, rest = st.open == n.id, {}
        for j, f in n.fields or {} do if j > 1 then rest[#rest + 1] = f.text end end
        s:add(K.item({ t = ((n.fields or {})[1] or {}).text or "", sub = table.concat(rest, " · "), on = open, h = 42, go = G.putting("anki", { open = open and G.none or n.id }) }))
        if open then
            for _, f in n.fields or {} do
                s:line({ K.text(f.name, { ts = L.caption, tink = L.dim, w = 90 }), K.field({
                    -- (a field is saved at Enter, with the others as they are)
                    key = "anki.note." .. n.id .. "." .. f.name, hint = f.name, value = f.value or "", done = function(words) G.ask("anki", "anki.note.save", { id = n.id, fields = { [f.name] = words } }) end,
                }) }, { x = 12 })
            end
        end
    end
end
local function compose(s, d, st)
    local models = d.models or {}
    if #models == 0 then return G.note(s, t("add.no_types")) end
    local a = d.add or {}
    local deck, model = st.deck or a.deck or "", st.model or a.model or ""
    G.note(s, t("add.deck"), { ts = L.caption })
    local row = {}
    for i, x in shown_decks(d) do row[i] = K.chip(x.name, x.name == deck, G.putting("anki", { deck = x.name })) end
    s:flow(row)
    G.note(s, t("add.type"), { ts = L.caption })
    row = {}
    local names = {}
    for i, x in models do
        row[i] = K.chip(x.name, x.name == model, G.putting("anki", { model = x.name }))
        if x.name == model then names = x.fields or {} end
    end
    s:flow(row)
    st.new = st.new or {}
    for i, name in names do
        if i == 1 and st.new[name] == nil then st.new[name] = (d.view or {}).text or "" end
        G.note(s, name, { ts = L.caption })
        s:line({ K.field({ key = "anki.new." .. name, hint = name, value = st.new[name] or "", typed = function(words) st.new[name] = words end, done = function() H.set({}) end }) })
    end
    local check = a.check or {}
    if check.ok == false then s:para(tr(check.reason or "mod-anki.add.refused"), { ts = L.label, tink = L.warning }) end
    s:line({ K.field({ key = "anki.tags", hint = t("add.tags"), value = st.tags or "", typed = function(words) st.tags = words end, done = function() H.set({}) end }) })
    s:line({
        G.button("add_card", "mod-anki.ui.add.button", function()
            local word = (st.new[names[1] or ""] or ""):match("^%s*(.-)%s*$")
            if word == "" then return end
            local fields = {}
            for _, name in names do fields[name] = st.new[name] or "" end
            G.ask("anki", "anki.add", { deck = deck, model = model, tags = st.tags or "", fields = fields }, function(ok)
                if not ok then return end
                local empty = {}
                for _, name in names do empty[name] = "" end
                G.put("anki", { new = empty, done = t("add.done", { word = word }) })
            end)
        end, true),
        G.button("content_paste", "mod-anki.ui.add.paste", go("anki.compose", { clipboard = true })), K.text(st.done or "", { ts = L.label, tink = L.dim, grow = true, h = 32 }),
    })
end

local TABS = { { "review", "mod-anki.ui.tab.review" }, { "decks", "mod-anki.ui.tab.decks" }, { "browse", "mod-anki.ui.tab.browse" }, { "add", "mod-anki.ui.tab.add" } }
function C.panel(s)
    local d, st = G.own("anki"), G.state("anki")
    local a, sync, view = d.anki or {}, d.sync or {}, d.view or {}
    if st.seq ~= (view.seq or 0) then
        st.seq, st.tab = view.seq or 0, view.tab or "review"
        if (view.text or "") ~= "" then st.new = nil end
    end
    s:title(t("name"), nil, G.key("sync", "mod-anki.action.sync", go("anki.sync")), G.key("open_in_new", "mod-anki.menu.show_anki", go("anki.start", { window = "shown" })))
    local line = { place(d) }
    if sync.state == "syncing" then line[2] = t("syncing") elseif sync.state == "failed" then line[2] = tr(sync.reason or "mod-anki.sync.failed") elseif (sync.at_ms or 0) > 0 then line[2] = t("synced", { age = ago(sync.at_ms) }) end
    if a.closes_ms then line[#line + 1] = t("closes", { when = till(a.closes_ms) }) end
    if a.state ~= "ready" and ((d.due or {}).at_ms or 0) > 0 then line[#line + 1] = t("counts_from", { age = ago(d.due.at_ms) }) end
    G.note(s, table.concat(line, " · "), { ts = L.caption, lines = 2 })
    if not d.available then return G.note(s, t("off")) end
    local tab = st.tab or "review"
    s:line(G.tabs(TABS, tab, function(x) G.put("anki", { tab = x }) end))
    s:gapped(L.sm)
    if tab == "decks" then decks(s, d) elseif tab == "browse" then browse(s, d, st) elseif tab == "add" then compose(s, d, st) else review(s) end
end
return C
