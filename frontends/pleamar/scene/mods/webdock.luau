-- The web dock's pins, in a card of the bar or a sidebar: sites in the daemon's own browser window, and other mods' views.
local G = require("ui/mods")
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local S = require("ui/screens")
local A = require("ui/cards")
local Q = require("ui/quick")
local tr = D.tr
local C = {}
-- (the page's viewport and the card's padding)
function C.width()
    local d = G.own("webdock")
    return 32 + (({ phone = 412, tablet = 800, wide = 1160 })[d.card_size or "dock"] or ((d.sizes or {})[Q.output] or {}).width or 428)
end

local function go(action, args) return G.go("webdock", action, args) end
local function pin(d, id)
    for _, p in d.pins or {} do if p.id == id and id ~= "" then return p end end
    return nil
end
local function title(p) return (p.title or "") ~= "" and p.title or p.id end
local function face(p, side, o)
    local path = K.file(p.icon)
    if path ~= "" then return K.pic(path, side, o) end
    return K.app(D, "", title(p), side, o)
end

function C.glance(at)
    local d = G.own("webdock")
    local here, out = d.available ~= false, (d.mode or "hidden") ~= "hidden"
    local shown, playing = pin(d, d.shown or ""), nil
    if d.bar_playing then
        local function plays(p) return p and p.audible and (p.page_title or "") ~= "" end
        if plays(shown) then playing = shown else for _, p in d.pins or {} do if not playing and plays(p) then playing = p end end end
    end
    local site = playing or d.bar_site and shown or nil
    local said = { tr("webdock.dock.widget"), tr(out and "webdock.dock.widget.open" or "webdock.dock.widget.closed") }
    if d.pinned then said[#said + 1] = tr("webdock.dock.widget.pinned") end
    if playing then said[#said + 1] = tr("webdock.dock.widget.playing", { site = title(playing), title = playing.page_title }) elseif site then said[#said + 1] = tr("webdock.dock.widget.site", { site = title(site) }) end
    return {
        icon = "web_asset", text = playing and playing.page_title or "", filled = out, ink = out and L.accent or nil, dim = not here, lead = site and face(site, L.icon, { h = at.thick - 6, w = L.icon }) or nil, press = G.open("webdock"),
        middle = go("webdock.toggle", { output = at.output }), label = here and table.concat(said, ", ") or tr("webdock.dock.unavailable"),
    }
end

local function in_card(what, spot, fresh)
    if what == "rests" then D.act("webdock.card", { on = true, output = spot.output, width = spot.width, height = spot.height, x = spot.x, y = spot.y, fresh = fresh or nil })
    else D.act("webdock.card", { on = false, closed = what == "closed" or nil }) end
end
local function in_sidebar(what, spot, fresh)
    if what ~= "rests" then return D.act("webdock.sidebar", { on = false }) end
    local right = spot.side == "right"
    D.act("webdock.sidebar", { on = true, output = spot.output, width = spot.width, height = spot.height, side = spot.side, inset = right and spot.screen - spot.x - spot.width or spot.x, top = spot.y, fresh = fresh or nil })
end

-- What can be done with a pin.
local function options(s, p, i, count)
    local free, site, loaded = not p.forced_by, p.kind == "web", p.loaded == true
    local close = G.putting("webdock", { menu = G.none })
    s:line({ K.text(title(p), { ts = L.title, wt = L.bold, grow = true }) })
    local line = {}
    if p.background and site then line[1] = tr("webdock.pin.background") end
    if not free then line[#line + 1] = tr("webdock.dock.forced") .. " " .. p.forced_by end
    if site and not loaded then line[#line + 1] = tr("webdock.menu.not_loaded") end
    G.note(s, table.concat(line, " · "), { ts = L.caption })
    local id = { pin = p.id }
    local keys = {}
    for _, w in {
        { "webdock.dock.move_up", "webdock.move", { pin = p.id, to = math.max(i - 2, 0) }, free and i > 1, true }, { "webdock.dock.move_down", "webdock.move", { pin = p.id, to = i }, free and i < count, true },
        { "webdock.dock.remove", "webdock.remove", id, free, true }, { "webdock.menu.reload", "webdock.reload", id, loaded, site }, { "webdock.menu.unload", "webdock.unload", id, loaded, site },
        { "webdock.menu.retarget", "webdock.retarget", id, free and loaded and p.at ~= nil, site }, { "webdock.menu.unpin", "webdock.unpin", id, free, site },
        { p.bar and "webdock.menu.bar_off" or "webdock.menu.bar_on", "webdock.bar", { pin = p.id, on = not p.bar }, free, site }, { "webdock.open_browser", "webdock.open_external", { url = p.target }, true, site },
    } do
        if w[5] then
            keys[#keys + 1] = K.button(tr(w[1]), function()
                G.ask("webdock", w[2], w[3])
                close()
            end, { h = 32, ts = L.label, off = not w[4] })
        end
    end
    s:flow(keys)
    s:line({ G.button("", "webdock.dock.close", close, true) })
end

function C.panel(s)
    s.fixed = true
    local d, st = G.own("webdock"), G.state("webdock")
    local card, side = s.n == 0, s.n == 1 or s.n == 2
    local of = d[card and "card" or "sidebar"] or {}
    if card and d.pins then
        local closes = of.close or 0
        if st.closes and closes > st.closes then after(1, function() D.act("ui.close") end) end
        st.closes = closes
    end
    local listed = {}
    for _, p in d.pins or {} do if not p.temporary then listed[#listed + 1] = p end end
    local chosen = (of.pin or "") ~= "" and of.pin or listed[1] and listed[1].id or ""
    local cp = pin(d, chosen)
    local function choose(id) return go(side and "webdock.sidebar_select" or card and "webdock.card_select" or "webdock.open", { pin = id }) end
    local keys = {}
    for i, p in listed do
        if #keys < 8 then
            local c = face(p, 20, { w = 30, h = 30 })
            c.ix = 5
            c.fill, c.fa, c.rad, c.go, c.line = p.id == chosen and L.selected or L.low, 1, L.r_sm, choose(p.id), p.error and L.error or p.loaded and L.accent or 0
            c.also = G.putting("webdock", { menu = p.id })
            c.label = title(p) .. (p.error and ", " .. tr("webdock.dock.state.error") or p.loaded and ", " .. tr("webdock.dock.state.loaded") or "")
            keys[#keys + 1] = c
        end
    end
    keys[#keys + 1] = K.space()
    keys[#keys + 1] = G.key("add", "webdock.browse", go("webdock.browse", { place = card and "card" or side and "sidebar" or "edge", output = Q.output }), { side = 26 })
    if card then
        local ui = D.doc("runtime.ui")
        local kept = ui.kept ~= nil and ui.kept == ui.panel
        keys[#keys + 1] = G.key("push_pin", kept and "webdock.keep.card_off" or "webdock.keep.card", go("ui.keep", { on = not kept }), { side = 26, on = kept })
        local size = tr("mods.webdock.card_size." .. (d.card_size or "dock"))
        keys[#keys + 1] = G.key("resize", tr("webdock.card_size.key", { size = size }), go("webdock.card_size"), { side = 26, off = (d.forced or {}).card_size ~= nil })
    end
    keys[#keys + 1] = G.key("settings", "webdock.dock.settings", G.settings("mods.webdock.pins"), { side = 26 })
    s:line(keys, { gap = 4 })
    s:gapped(2)
    for i, p in listed do if p.id == st.menu then return options(s, p, i, #listed) end end
    -- What the well holds: another mod's view, a word, or nothing under the page itself.
    local part = cp and cp.kind == "view" and (cp.target or ""):match("^mod:(.+)")
    if part and part:sub(1, 8) ~= "webdock:" then
        s.fixed = nil
        local _, write = A.mod_panel(part)
        return write(s)
    end
    local _, h = S.size(S.index(Q.output))
    local TALL = { phone = 724, tablet = 864, wide = 684 }
    local tall = not card and 520 or TALL[d.card_size or "dock"] or ((d.sizes or {})[Q.output] or {}).height and d.sizes[Q.output].height - 36 or 788
    tall = math.min(tall, h - 260)
    local else_, web, host = of.elsewhere or "", cp ~= nil and cp.kind == "web", (d.host or {}).state or "off"
    local word = not d.pins and "webdock.dock.unavailable" or not cp and "webdock.empty" or not web and "webdock.view.gone" or host == "missing" and "webdock.host.missing" or host == "failed" and ((d.host or {}).reason or "webdock.dock.host.failed")
        or else_ == "edge" and "webdock.edge.elsewhere" or else_ == "card" and "webdock.card.elsewhere" or else_ ~= "" and "webdock.side.elsewhere" or not card and not side and "webdock.side.unplaced" or host ~= "ready" and "webdock.host.starting"
        or not cp.loaded and "webdock.loading" or ""
    local bad = host == "missing" or host == "failed"
    local label, press
    if d.pins and not cp then label, press = "webdock.dock.empty.add", G.settings("mods.webdock.pins")
    elseif web and not bad and else_ ~= "" then label, press = "webdock.elsewhere.here", choose(chosen)
    elseif web and not card and not side then label, press = "webdock.side.at_edge", go("webdock.open", { pin = chosen }) end
    if press then tall = 160 end
    -- (what the page will cover is said in its place)
    local soon = word == "webdock.loading" or word == "webdock.host.starting"
    if word ~= "" and not soon then
        s:line({ K.space(), K.icon("web_asset", { is = 28, iink = bad and L.error or L.dim, h = 36 }), K.space() })
        s:para(tr(word), { tink = bad and L.error or L.dim })
        tall -= 90
    end
    if press then return s:line({ K.space(), G.button("", label, press, true), K.space() }) end
    s:well(tall, web and (card and in_card or side and in_sidebar) or nil, nil, nil, soon and tr(word) or nil)
end
return C
