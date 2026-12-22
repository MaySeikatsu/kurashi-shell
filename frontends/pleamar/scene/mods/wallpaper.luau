-- The picture behind everything: the library, what it would make of the theme, and Wallhaven.
local G = require("ui/mods")
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local Q = require("ui/quick")
local tr = D.tr
local C = { width = 760, large = true }

local PAGE = 40
local function k(part, values) return tr("mod-wallpaper." .. part, values) end
local function go(action, args) return G.go("wallpaper", action, args) end
local function setting(key) return D.set(key, Q.output) end
local function base(path) return (path:gsub("/+$", ""):match("[^/]*$")) end
local function state()
    local st = G.state("wallpaper")
    if not st.ask then
        st.ask = { query = "", sort = "name", seed = 1, looks = false, folder = "" }
        st.rows, st.total, st.children, st.turn, st.target = {}, 0, {}, 0, ""
        st.web = { query = "", sort = "toplist", off = {}, page = 1, last = 1, rows = {} }
    end
    return st
end

function C.tile()
    local d = G.own("wallpaper")
    local back = d.backend or {}
    local name
    for _, o in d.outputs or {} do if (o.path or "") ~= "" then name = base(o.path):gsub("%.[^.]*$", "") break end end
    local down = d.available ~= nil and not (d.available and back.available)
    return { icon = "wallpaper", label = k("tile.title"), line = down and tr(back.reason or "mod-wallpaper.backend.down") or name or k("tile.next"), on = false, press = go("wallpaper.next"), page = G.open("wallpaper") }
end

-- ── the library ─────────────────────────────────────────────────────────

local function load(more)
    local st = state()
    local ask = st.ask
    st.turn += 1
    local turn, offset = st.turn, more and #st.rows or 0
    st.out = true
    D.act("wallpaper.thumbs", { offset = offset, limit = PAGE, query = ask.query, sort = ask.sort, seed = ask.seed, favourites = ask.looks, folder = ask.folder }, function(ok, got)
        if st.turn ~= turn then return end
        st.out = nil
        st.said = not ok and H.refusal(got, "mod-wallpaper.error.folder_unknown") or nil
        if ok then
            local data = got.data or got
            if not more then st.rows, st.children = {}, data.children or {} end
            for _, r in data.rows or {} do st.rows[#st.rows + 1] = r end
            st.total = data.total or 0
        end
        H.set({})
    end)
end
local function asking(what)
    return function()
        local st = state()
        for key, v in what do st.ask[key] = v end
        load()
        H.set({})
    end
end
local function dark(st)
    if st.light ~= nil then return not st.light end
    local mode = setting("theme.colors.scheme")
    if mode == "light" or mode == "dark" then return mode == "dark" end
    return (D.doc("theme").appearance or {}).scheme_effective ~= "light"
end
-- Sets a picture, and has the theme follow it.
local function set(path, theme, scheme, palette)
    return function()
        local st = state()
        local ops = {}
        if theme then
            local mode = setting("theme.colors.scheme")
            if (mode == "dark" or mode == "light") and mode ~= scheme then ops[1] = { set = "theme.colors.scheme", value = scheme } end
            if setting("theme.colors.palette") ~= palette then ops[#ops + 1] = { set = "theme.colors.palette", value = palette } end
        end
        D.act("wallpaper.set", { path = path, theme = theme, output = st.target ~= "" and st.target or nil }, function(ok, got)
            if ok and #ops > 0 then H.apply(ops, "mod:wallpaper", "quick.options.refused") end
            G.put("wallpaper", { said = ok and G.none or H.refusal(got, "mod-wallpaper.error.apply") })
        end)
    end
end
local function look_of(d, path)
    for _, f in d.favourites or {} do if f.image == path then return f end end
    return nil
end
-- The chosen picture: what it would make of the theme, and the keys that set it.
local function preview(s, d, st, r)
    local scheme, path = dark(st) and "dark" or "light", r.path
    local look = look_of(d, path)
    local usable = (d.backend or {}).available and not r.error
    local want = scheme .. " " .. path
    if not st.plain and usable and st.want ~= want then
        st.want, st.seen = want, nil
        D.act("wallpaper.preview", { path = path, scheme = scheme, extraction = setting("theme.colors.extraction") }, function(ok, got)
            if st.want ~= want then return end
            st.seen = ok and (got.data or got) or { error = H.refusal(got, "mod-wallpaper.image.unreadable") }
            H.set({})
        end)
    end
    s:ground(function()
        s:line({ K.text(r.name or "", { wt = L.medium, grow = true, h = 24 }) })
        local words = r.mono and { k("mono.warning") } or {}
        if not st.plain then
            local seen, cells = st.seen or {}, {}
            for _, role in { { "accent", "role.accent", L.accent }, { "surface", "role.surface", L.surface }, { "on_surface", "role.text", L.fg }, { "secondary", "role.secondary", L.secondary } } do
                local next_one = (seen.roles or {})[role[1]]
                for _, c in {
                    K.cell({ w = 16, h = 16, rad = 4, fill = role[3] or L.low, fa = 1, line = L.line }), K.cell({ w = 16, h = 16, rad = 4, fill = next_one and (L.rgb(next_one) or L.high) or L.high, fa = 1, line = L.line }),
                    K.text(k(role[2]), { ts = L.caption, tink = L.dim, h = 20 }),
                } do cells[#cells + 1] = c end
            end
            s:line(cells, { gap = 6 })
            words[#words + 1] = seen.error or st.seen and k("theme.axes") or k("theme.previewing")
        end
        G.note(s, table.concat(words, " "), { ts = L.caption, lines = 3 })
        local chips = { K.chip(k(st.plain and "theme.off" or "theme.on"), not st.plain, G.putting("wallpaper", { plain = not st.plain or G.none })) }
        if not st.plain then
            chips[2] = K.chip(k("scheme.dark"), scheme == "dark", G.putting("wallpaper", { light = false }))
            chips[3] = K.chip(k("scheme.light"), scheme == "light", G.putting("wallpaper", { light = true }))
        end
        s:line(chips)
        local keys = {}
        if usable then
            keys[1] = G.button("check", st.target == "" and "mod-wallpaper.apply.all" or "mod-wallpaper.apply", set(path, not st.plain, scheme, "wallpaper"), true)
            if not st.plain then keys[2] = G.button("", "mod-wallpaper.apply.wallpaper_only", set(path, false, scheme, "wallpaper")) end
        end
        keys[#keys + 1] = G.button("", look and "mod-wallpaper.favourite.remove" or "mod-wallpaper.favourite.add", go("wallpaper.favourite", { image = path, scheme = scheme, variant = "wallpaper" }))
        if usable and look then keys[#keys + 1] = G.button("", "mod-wallpaper.look.apply", set(path, true, look.scheme == "light" and "light" or "dark", look.variant or "wallpaper")) end
        s:flow(keys, { gap = L.sm })
    end, L.low)
    s:gapped(10)
end
local function library(s, d, st)
    local ask, lib = st.ask, d.library or {}
    local folders, count = lib.folders or {}, lib.count or 0
    if d.loaded and d.available and st.count ~= count then
        st.count = count
        after(1, load)
    end
    s:line({ K.field({ key = "wallpaper.search", icon = "search", hint = k("search"), value = ask.query, typed = function(words)
        words = words:match("^%s*(.-)%s*$")
        if words ~= ask.query then asking({ query = words })() end
    end, done = function() end }) })
    local chips = {}
    for i, x in { { "name", "sort.name" }, { "newest", "sort.newest" }, { "random", "random" } } do
        chips[i] = K.chip(k(x[2]), ask.sort == x[1], asking({ sort = x[1], seed = x[1] == "random" and D.now() % 1000000 + 1 or ask.seed }))
    end
    chips[4] = K.chip(k("favourites"), ask.looks, asking({ looks = not ask.looks }))
    s:flow(chips)
    -- The way down to the folder that is shown, and the ones inside it.
    local ways, on = {}, ask.folder == ""
    if #folders > 1 or ask.folder ~= "" then
        ways[1] = K.chip(k("folder.all"), ask.folder == "", asking({ folder = "" }))
        for _, f in folders do
            if f.available then
                on = on or f.path == ask.folder
                ways[#ways + 1] = K.chip(base(f.path), f.path == ask.folder, asking({ folder = f.path }))
            end
        end
        if not on then ways[#ways + 1] = K.chip(base(ask.folder), true, asking({})) end
    end
    for _, c in st.children do if #ways < 24 then ways[#ways + 1] = K.chip("▸ " .. c.name .. "  " .. (c.count or 0), false, asking({ folder = c.path })) end end
    s:flow(ways)
    if #st.rows == 0 then
        local gone = #folders > 0
        for _, f in folders do if f.available then gone = false end end
        local title, hint
        if not d.loaded then title, hint = k("loading"), ""
        elseif not d.available then title, hint = k("empty.backend.title"), k("empty.backend.hint")
        elseif #folders == 0 then title, hint = tr("appearance-menu.wallpaper.none"), tr("appearance-menu.wallpaper.none.hint")
        elseif gone then title, hint = k("empty.folder.missing.title"), k("empty.folder.missing.hint", { path = folders[1].path })
        elseif count == 0 then title, hint = k("empty.library.title"), k("empty.library.hint")
        elseif st.out then title, hint = k("thumbs.loading"), k("thumbs.loading.hint")
        elseif ask.looks and #(d.favourites or {}) == 0 then title, hint = k("empty.looks.title"), k("empty.looks.hint")
        else title, hint = k("empty.filter.title"), k("empty.filter.hint") end
        s:empty("wallpaper", title)
        return G.note(s, hint)
    end
    local chosen = st.rows[1]
    for _, r in st.rows do if r.path == st.at then chosen = r end end
    preview(s, d, st, chosen)
    local shots = {}
    for i, r in st.rows do
        local look, marks = look_of(d, r.path), ""
        if (r.pair or {}).role then marks ..= k("pair." .. r.pair.role) .. " · " end
        if look then marks ..= "★ " end
        if #(r.on or {}) > 0 then marks ..= "● " .. table.concat(r.on, " ") .. " " end
        local name = r.error and tr(r.error) or r.name
        shots[i] = {
            path = r.thumb, name = marks .. name, ink = r.error and L.error, lit = r == chosen, colors = r.palette, go = G.putting("wallpaper", { at = r.path }),
            label = name .. (look and ", " .. k("favourite.mark") or "") .. (#(r.on or {}) > 0 and ", " .. k("on") .. " " .. table.concat(r.on, ", ") or ""),
        }
    end
    G.shots(s, shots, 4, 100)
    if #st.rows < st.total and not st.out then s:line({ K.space(), G.button("expand_more", "mod-wallpaper.more", function() load(true) end), K.space() }) end
end

-- ── Wallhaven ───────────────────────────────────────────────────────────

local KINDS = { "general", "anime", "people" }
local function fetch(page)
    local st = state()
    local w = st.web
    st.turn += 1
    local turn = st.turn
    w.out, w.asked, w.page, w.error = true, true, page, nil
    -- (the site's own way to say which kinds: one digit each)
    local kinds = ""
    for i = 1, 3 do kinds ..= w.off[i] and "0" or "1" end
    D.act("wallpaper.wallhaven.search", {
        query = w.query, sorting = w.sort, page = page, categories = kinds, purity = w.sketchy and "110" or "100", seed = w.sort == "random" and page > 1 and (w.seed or "") ~= "" and w.seed or nil,
    }, function(ok, got)
        if st.turn ~= turn then return end
        w.out = nil
        if ok then
            local data = got.data or got
            w.rows, w.last, w.seed = data.rows or {}, math.max(data.last_page or 1, 1), data.seed
        else w.rows, w.error = {}, (got or {}).msg or "mod-wallpaper.wallhaven.error.failed" end
        H.set({})
    end)
    H.set({})
end
local function again(change)
    return function()
        change(state().web)
        fetch(1)
    end
end
local function wallhaven(s, st)
    local w = st.web
    if not w.asked then after(1, function() fetch(1) end) end
    s:line({ K.field({ key = "wallpaper.haven", icon = "search", hint = k("wallhaven.search"), value = w.query, typed = function(words) w.query = words:match("^%s*(.-)%s*$") end, done = function() fetch(1) end }) })
    local chips = {}
    for i, x in { "toplist", "date_added", "random" } do chips[i] = K.chip(k("wallhaven.sort." .. x), w.sort == x, again(function(web) web.sort = x end)) end
    for i, x in KINDS do
        chips[#chips + 1] = K.chip(k("wallhaven.category." .. x), not w.off[i], again(function(web)
            web.off[i] = not web.off[i]
            -- (one kind at least stays on)
            if web.off[1] and web.off[2] and web.off[3] then web.off[i] = false end
        end))
    end
    chips[#chips + 1] = K.chip(k("wallhaven.purity.sketchy"), w.sketchy == true, again(function(web) web.sketchy = not web.sketchy end))
    s:flow(chips)
    if #w.rows == 0 then
        if w.out or not w.asked then return s:empty("travel_explore", k("wallhaven.searching")) end
        if not w.error then
            s:empty("travel_explore", k("wallhaven.empty.title"))
            return G.note(s, k("wallhaven.empty.hint"))
        end
        s:empty("travel_explore", tr(w.error))
        if D.has_word(w.error .. ".hint") then G.note(s, tr(w.error .. ".hint")) end
        return s:line({ K.space(), G.button("refresh", "mod-wallpaper.wallhaven.retry", function() fetch(w.page) end), K.space() })
    end
    local chosen
    for _, r in w.rows do if r.id == w.at then chosen = r end end
    local foot = {}
    if w.page > 1 then foot[1] = G.key("chevron_left", "mod-wallpaper.wallhaven.page.prev", function() fetch(w.page - 1) end) end
    foot[#foot + 1] = K.text(w.page .. " / " .. w.last, { ts = L.label, tink = L.dim, h = 32 })
    if w.page < w.last then foot[#foot + 1] = G.key("chevron_right", "mod-wallpaper.wallhaven.page.next", function() fetch(w.page + 1) end) end
    foot[#foot + 1] = K.space()
    if chosen then
        foot[#foot + 1] = G.button("download", w.getting and "mod-wallpaper.wallhaven.downloading" or st.plain and "mod-wallpaper.wallhaven.set" or "mod-wallpaper.wallhaven.set.theme", function()
            if w.getting then return end
            w.getting = chosen.id
            H.set({})
            D.act("wallpaper.wallhaven.download", { id = chosen.id }, function(ok, got)
                w.getting = nil
                if ok then set((got.data or got).path, not st.plain, dark(st) and "dark" or "light", "wallpaper")()
                else st.said = H.refusal(got, "mod-wallpaper.wallhaven.error.failed") end
                H.set({})
            end)
        end, true)
    end
    s:line(foot)
    local shots = {}
    for i, r in w.rows do
        shots[i] = {
            path = r.thumb, lit = r.id == w.at, go = function()
                w.at = r.id
                H.set({})
            end, name = (r["local"] and "✓ " or "") .. (r.purity == "sketchy" and k("wallhaven.purity.sketchy") .. " · " or "") .. (w.getting == r.id and k("wallhaven.downloading") or r.resolution or ""),
            label = (r.resolution or "") .. (r["local"] and ", " .. k("wallhaven.saved") or ""),
        }
    end
    G.shots(s, shots, 4, 112)
end

function C.panel(s)
    local d, st = G.own("wallpaper"), state()
    local web_on = setting("mods.wallpaper.wallhaven") ~= false
    local rot, back = d.rotation or {}, d.backend or {}
    local top = {
        G.key("skip_previous", "action.wallpaper.prev", go("wallpaper.prev")), G.key("shuffle", "action.wallpaper.random", go("wallpaper.random")), G.key("skip_next", "action.wallpaper.next", go("wallpaper.next")),
    }
    if rot.on or rot.paused then top[4] = G.key(rot.on and "pause" or "play_arrow", "action.wallpaper.rotation.pause", go("wallpaper.rotation.pause", { on = rot.on == true })) end
    top[#top + 1] = G.key("settings", "mod-wallpaper.settings", G.settings("mods.wallpaper.folders"))
    s:title(k("title"), nil, table.unpack(top))
    local status
    if not d.loaded then status = k("loading") elseif not d.available then status = tr(back.reason or "mod-wallpaper.backend.missing") else
        status = (back.available and (back.id or "") .. " " .. (back.version or "") or tr(back.reason or "mod-wallpaper.backend.down")) .. " · " .. (rot.on and k("rotating", { min = rot.interval_min or 0 }) or k(rot.paused and "rotation.paused" or "rotation.off"))
            .. " · " .. tr("appearance-menu.wallpaper.count", { n = (d.library or {}).count or 0 })
    end
    G.note(s, status, { ts = L.caption, lines = 2 })
    if d.available and not back.available then s:line({ G.button("", "mod-wallpaper.backend.restart", go("wallpaper.backend.restart")) }) end
    local web = web_on and st.tab == "wallhaven"
    if web_on then s:line(G.tabs({ { "library", "mod-wallpaper.tab.library" }, { "wallhaven", "mod-wallpaper.tab.wallhaven" } }, web and "wallhaven" or "library", function(t) G.put("wallpaper", { tab = t }) end)) end
    local outs = {}
    for name in d.outputs or {} do outs[#outs + 1] = name end
    if #outs > 1 then
        table.sort(outs)
        local chips = { K.chip(k("target.all"), st.target == "", G.putting("wallpaper", { target = "" })) }
        for i, name in outs do chips[i + 1] = K.chip(name, st.target == name, G.putting("wallpaper", { target = name })) end
        s:flow(chips)
    end
    local problem = st.said or (d.error or {}).key and tr(d.error.key)
    if problem then s:para(problem, { ts = L.label, tink = L.error }) end
    if web then wallhaven(s, st) else library(s, d, st) end
end
return C
