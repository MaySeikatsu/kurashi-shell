-- Quick settings: the tiles, the page behind each, and the rows other cards take from them.
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local C = require("ui/controls")
local tr = D.tr
local Q = { mod_tiles = nil }   -- mod_tiles(): what the mods bring (ui/mods.luau)

local TILE = {}
for _, id in C.TILES do TILE[id] = true end
local function known(id) return TILE[id] or C.WIDE[id] end

local function saved(all)
    local out, seen = {}, {}
    local function add(id)
        if id == "audio" then id = "volume" end
        if known(id) and not seen[id] then
            seen[id] = true
            out[#out + 1] = id
        end
    end
    local set = D.set("quick.tiles")
    if set then
        for _, id in set do add(id) end
    else
        for _, id in C.TILES do if all or id ~= "mic" and id ~= "airplane" then add(id) end end
        for _, id in { "session", "volume_level", "brightness_level" } do add(id) end
    end
    return out
end

-- ── rows other cards use too ────────────────────────────────────────────

function Q.error(s, key)
    local why = H.failed(key)
    if why then s:para(why, { tink = L.error, ts = L.label, lines = 3 }) end
end
-- A control as one line with a switch.
function Q.switch(s, c)
    s:line({
        K.cell({ t = c.label, sub = c.line, sink = c.failed and L.error or L.dim, grow = true, h = 42, pad = 0 }),
        K.switch(c.on, c.press, { off = not c.able, label = c.label }),
    })
end
function Q.choice(s, title, sub, on, go)
    s:add(K.item({ icon = on and "radio_button_checked" or "radio_button_unchecked", iink = on and L.accent or L.dim, t = title, sub = sub, lit = on, go = go, on = on }))
end
-- A glyph that mutes, a slider and the number.
function Q.level(s, which, extra)
    local sound = which == "volume_level"
    local c = C.read(sound and "volume" or "brightness")
    local v = sound and C.level(D.doc("svc.audio")) or (D.doc("svc.brightness").percent or 0) / 100
    local intent = sound and "audio.volume" or "brightness.set"
    local cells = {
        K.key(c.glance, c.label, c.able and c.press or nil, { side = 32 }),
        K.slider(v, function(x) D.intent(intent, x) end, { off = c.inert, label = tr(sound and "island.quick.level.volume" or "island.brightness.heading"), wheel = not c.inert and function(by)
            D.intent(intent, math.clamp(v + (by > 0 and 0.05 or -0.05), 0, 1))
        end or nil }),
        K.text(c.inert and c.reason or C.percent(v), { ts = L.label, tink = L.dim, w = c.inert and 150 or 44, al = 1 }),
    }
    if extra then cells[#cells + 1] = extra end
    s:line(cells)
end
function Q.transport(d, side)
    local can = d.can or {}
    local keys = {
        { "media.prev", "skip_previous", "island.media.prev", can.prev },
        { "media.play_pause", d.playing and "pause" or "play_arrow", d.playing and "island.media.pause" or "island.media.play", can.play or can.pause },
        { "media.next", "skip_next", "island.media.next", can.next },
    }
    local cells = {}
    for i, k in keys do
        local big = i == 2
        cells[i] = K.key(k[2], tr(k[3]), k[4] and function() H.request("media", k[1], {}, "island.media.failed") end or nil, {
            side = big and side + 6 or side, on = big and k[4], fill = big and L.accent or nil, tink = big and k[4] and L.on_accent or L.fg, off = not k[4], rad = (side + 6) / 2, filled = true,
        })
    end
    return cells
end

-- ── the tiles ───────────────────────────────────────────────────────────

-- One switch: the glyph turns it, the words open its page.
local function tile(t, w)
    local lit = t.on
    local ink = lit and L.tile_on_fg or L.fg
    local ground = lit and L.tile_on or L.tile_bg
    local r = L.num("quick.tile.radius", L.r_md)
    return {
        K.key(t.icon, t.label, t.press, { side = 40, w = 44, h = 52, fill = ground, on = lit, filled = lit, tink = ink, rad = r, fa = 1 }),
        K.cell({
            t = t.label, sub = t.line, ts = L.label, wt = L.bold, tink = ink, sink = t.failed and L.error or lit and ink or L.dim, w = w - 44, h = 52,
            fill = ground, fa = 1, rad = r, trail = t.page and "chevron_right" or nil, vink = lit and ink or L.dim, go = t.page or t.press, on = lit, pad = 6,
            label = t.label .. ": " .. t.line,
        }),
    }
end
-- Two to a row. The two halves of a tile touch: they are one ground.
local function pairs_of(s, tiles)
    local w = (s.w - L.sm) / 2
    for i = 1, #tiles, 2 do
        local cells = tile(tiles[i], w)
        cells[1].t, cells[2].t = "", cells[2].t
        if tiles[i + 1] then
            cells[3] = K.space(L.sm)
            for _, c in tile(tiles[i + 1], w) do cells[#cells + 1] = c end
        end
        s:line(cells, { gap = 0, top = 2 })
    end
end
local function open(page) return function() H.set({ page = page }) end end

local function core_tiles(list)
    local out = {}
    for _, id in list do
        if TILE[id] then
            local c = C.read(id)
            out[#out + 1] = {
                icon = c.icon, label = c.label, line = c.line, on = c.on and not c.inert and c.toggles, failed = c.failed ~= nil,
                press = c.able and c.press or open(c.page), page = open(c.page),
            }
        end
    end
    return out
end

local function session(s)
    local ok = D.doc("svc.session").available == true
    local armed = H.of().armed == "session.suspend"
    local cells = {}
    for i, k in {
        { "session.lock", "island.quick.session.lock" },
        { "session.suspend", armed and "frontend.session.confirm.suspend" or "island.quick.session.suspend" },
        { "session.menu", "island.quick.session.power_menu" },
    } do
        local action = k[1]
        cells[i] = K.button(tr(k[2]), function()
            if action ~= "session.suspend" or H.sure(action) then
                H.request("session", action, action == "session.suspend" and { confirm = true } or {}, "island.quick.session.failed")
            end
        end, { grow = true, off = not ok and action ~= "session.menu", fill = action == "session.suspend" and armed and L.error or nil, pad = L.xs })
    end
    s:line(cells)
    if not ok then s:para(tr("frontend.session.unavailable"), { ts = L.caption, tink = L.dim, lines = 3 }) end
end

local function editing(s, list)
    local function change(f)
        local new = table.clone(list)
        f(new)
        H.set({ edit = new })
    end
    s:line({
        K.text(tr("quick.edit.open"), { ts = L.title, wt = L.bold, grow = true }),
        K.button(tr("quick.edit.cancel"), function() H.clear("edit") end),
        K.button(tr("quick.edit.done"), function()
            local all = table.clone(list)
            -- Ids this frontend does not know stay in the list: another one may draw them.
            for _, id in D.peek("config").values and (D.peek("config").values["quick.tiles"] or {}).value or {} do
                if not known(id) and id ~= "audio" then all[#all + 1] = id end
            end
            H.write("quick.tiles", all, "quick.tiles", "quick.edit.refused")
            H.clear("edit")
        end, { primary = true }),
    })
    s:para(tr("quick.edit.tile_hint"), { ts = L.caption, tink = L.dim, lines = 2 })
    local have = {}
    for i, id in list do
        have[id] = true
        local c = TILE[id] and C.read(id)
        local name = c and c.label or tr("layout.module." .. id)
        local function step(by)
            return function()
                change(function(l)
                    if l[i + by] then l[i], l[i + by] = l[i + by], l[i] end
                end)
            end
        end
        s:line({
            K.cell({ icon = c and c.icon or "drag_handle", t = name, grow = true, fill = L.tile_bg, fa = 1, rad = L.r_md }),
            K.key("keyboard_arrow_up", name, step(-1), { off = i == 1 }),
            K.key("keyboard_arrow_down", name, step(1), { off = i == #list }),
            K.key("close", tr("quick.edit.remove", { name = name }), function() change(function(l) table.remove(l, i) end) end),
        })
    end
    local chips = {}
    for _, group in { C.TILES, { "session", "volume_level", "brightness_level" } } do
        for _, id in group do
            if not have[id] then
                local c = TILE[id] and C.read(id)
                chips[#chips + 1] = K.chip("+ " .. (c and c.label or tr("layout.module." .. id)), false, function() change(function(l) l[#l + 1] = id end) end)
            end
        end
    end
    s:flow(chips)
end

function Q.tiles(s)
    local edit = H.of().edit
    if edit then return editing(s, edit) end
    local words = {}
    for _, id in { "wifi", "volume", "power", "focus" } do
        local c = C.read(id)
        if c.status ~= "" then
            words[#words + 1] = K.text(c.status, { ts = L.label, tink = L.dim, pad = 6, h = 26, most = 150, go = open(c.page) })
        end
    end
    words[#words + 1] = K.space()
    words[#words + 1] = K.key("edit", tr("quick.edit.open"), function() H.set({ edit = saved(true) }) end, { side = 28 })
    s:line(words, { gap = 2 })
    local list = saved(false)
    pairs_of(s, core_tiles(list))
    if Q.mod_tiles then pairs_of(s, Q.mod_tiles()) end
    for _, id in list do
        if id == "session" then session(s) elseif C.WIDE[id] then Q.level(s, id) end
    end
    Q.error(s, "volume")
    Q.error(s, "session")
    local m = D.doc("svc.media")
    if m.available and (m.title or "") ~= "" then
        local art = K.file(m.art_url)
        local cells = Q.transport(m, 30)
        table.insert(cells, 1, K.cell({
            pic = art ~= "" and art or nil, icon = art == "" and "music_note" or nil, ps = 38, h = 48, t = m.title, wt = L.medium, sub = m.artist, grow = true, pad = 4,
            go = function() D.act("island.expand", { face = "media" }) end, label = tr("island.quick.media.open"),
        }))
        s:line(cells, { gap = 2 })
        Q.error(s, "media")
    end
end

-- The tiles alone, as a sidebar shows them; a tile's page takes their place.
function Q.toggles(s)
    if H.of().page ~= "" then return Q.page(s, H.of().page) end
    pairs_of(s, core_tiles(saved(false)))
    if Q.mod_tiles then pairs_of(s, Q.mod_tiles()) end
end
function Q.panel(s)
    local page = H.of().page
    if page ~= "" then Q.page(s, page) else Q.tiles(s) end
end

-- ── the pages ───────────────────────────────────────────────────────────

local PAGE = {}
function PAGE.wifi(s)
    local scan = D.doc("svc.network.scan")
    s:head(tr("island.quick.wifi.networks"))
    Q.error(s, "join")
    if scan.available == false then return s:para(tr(scan.reason), { tink = L.dim }) end
    local list = scan.networks or {}
    if #list == 0 then
        s:para(tr(scan.available ~= nil and "island.quick.wifi.none" or "island.quick.wifi.scanning"), { tink = L.dim })
    end
    for i, n in list do
        if i > 8 then break end
        local kind = tr(n.secure and "island.quick.wifi.secured" or "island.quick.wifi.open")
        local p = n.strength or 0
        s:add(K.item({
            icon = p > 75 and "signal_wifi_4_bar" or p > 50 and "network_wifi_3_bar" or p > 25 and "network_wifi_2_bar" or "network_wifi_1_bar",
            t = n.ssid, lit = n.active, on = n.active,
            sub = tr(n.active and "island.quick.wifi.line_active" or n.known and "island.quick.wifi.line_saved" or "island.quick.wifi.line_new", { s = kind }),
            go = function()
                if n.active then H.request("join", "network.disconnect", {}, "island.quick.wifi.disconnect_failed")
                else H.request("join", "network.connect", { ssid = n.ssid }, "island.quick.wifi.connect_failed") end
            end,
        }))
    end
    if H.pending("join") then s:para(tr("island.quick.connecting"), { ts = L.caption, tink = L.dim }) end
    local air = C.read("airplane")
    if not air.inert then Q.switch(s, air) end
end
local BT = { ["input-keyboard"] = "keyboard", ["input-mouse"] = "mouse", ["input-gaming"] = "sports_esports", phone = "smartphone", computer = "computer" }
function PAGE.bluetooth(s)
    local d = D.doc("svc.bluetooth")
    Q.error(s, "bt")
    if not d.powered then return s:para(tr("frontend.bt.off_hint"), { tink = L.dim, lines = 2 }) end
    for _, paired in { true, false } do
        local list = {}
        for _, dev in d.devices or {} do if (dev.paired == true) == paired then list[#list + 1] = dev end end
        if #list > 0 or paired then s:head(tr(paired and "frontend.bt.devices" or "frontend.bt.nearby")) end
        if #list == 0 and paired then s:para(tr("frontend.bt.none"), { tink = L.dim }) end
        for _, dev in list do
            local line = tr(dev.connected and "frontend.bt.connected" or paired and "frontend.bt.paired" or "frontend.bt.new")
            if dev.battery then line ..= (" · %d %%"):format(dev.battery) end
            local kind = dev.icon or ""
            s:add(K.item({
                icon = BT[kind] or kind:sub(1, 5) == "audio" and "headphones" or "bluetooth", t = dev.name, sub = line, lit = dev.connected, on = dev.connected,
                go = function() H.request("bt", dev.connected and "bluetooth.disconnect" or "bluetooth.connect", { address = dev.address }, "frontend.bt.failed") end,
            }))
        end
    end
    local on = d.discovering == true
    s:line({ K.button(tr(on and "frontend.bt.scan_stop" or "frontend.bt.scan"), function() H.request("bt", "bluetooth.scan", { on = not on }, "frontend.bt.failed") end, { primary = on }) }, { top = 4 })
end
-- Outputs, the microphone and its inputs, and each application's own level.
function Q.sound(s)
    local d = D.doc("svc.audio")
    if not d.available then return s:para(tr("island.quick.audio.unavailable"), { tink = L.dim }) end
    for _, part in {
        { "sinks", "island.quick.audio.output", "island.quick.audio.none", "audio.sink.default", "island.quick.audio.failed" },
        { "sources", "island.quick.audio.input", "island.quick.audio.no_input", "audio.source.default", "island.quick.audio.source_failed" },
    } do
        s:head(tr(part[2]))
        local items = d[part[1]] or {}
        if #items == 0 then s:para(tr(part[3]), { tink = L.dim }) end
        for _, item in items do
            Q.choice(s, (item.description or "") ~= "" and item.description or item.name, nil, item.default == true, function()
                if not item.default then H.request("sound", part[4], { id = item.id }, part[5]) end
            end)
        end
    end
    local mic = C.read("mic")
    if not mic.inert then Q.switch(s, mic) end
    Q.error(s, "mic")
    Q.error(s, "sound")
    s:head(tr("island.quick.audio.apps"))
    if #(d.streams or {}) == 0 then s:para(tr("island.quick.audio.no_apps"), { tink = L.dim }) end
    for _, st in d.streams or {} do
        s:line({
            K.app(D, st.icon or st.app, st.app or "", 22),
            K.text(st.app or "", { ts = L.label, w = 92, tink = st.muted and L.dim or L.fg }),
            K.slider(st.volume, function(v) D.act("audio.stream.volume", { id = st.id, value = v }) end, { label = st.app }),
            K.key(st.muted and "volume_off" or "volume_up", tr(st.muted and "island.volume.app.unmute" or "island.volume.app.mute", { app = st.app }), function()
                H.request("sound", "audio.stream.mute", { id = st.id }, "island.quick.audio.stream_failed")
            end, { side = 28, on = st.muted }),
        })
    end
end
function PAGE.audio(s)
    Q.level(s, "volume_level")
    Q.sound(s)
end
function PAGE.power(s)
    local d = D.doc("svc.power")
    Q.error(s, "power")
    if not d.available then return end
    if d.present and d.percent then
        local v = d.percent / 100
        local state = tr("island.quick.power." .. ((d.state or "") ~= "" and d.state or "discharging"))
        local left = C.time_left(d)
        s:line({
            K.ring(v, 52, { ink = v <= 0.1 and L.error or L.accent }),
            K.cell({ t = C.percent(v), ts = L.title, wt = L.bold, sub = left == "" and state or state .. " · " .. left, h = 52, grow = true }),
        })
    else
        s:para(tr("island.quick.power.ac"), { tink = L.dim })
    end
    if #(d.profiles or {}) > 0 then s:head(tr("island.quick.power.profile")) end
    for _, name in d.profiles or {} do
        Q.choice(s, C.profile_name(name), nil, d.profile == name, function() H.request("power", "power.profile", { name = name }, "island.quick.power.failed") end)
    end
end
function PAGE.display(s)
    Q.level(s, "brightness_level")
    Q.switch(s, C.read("nightlight"))
end
function PAGE.focus(s)
    local d = D.doc("svc.notifications")
    if #(d.held_by or {}) > 0 then s:head(tr("island.quick.focus.held")) end
    for _, h in d.held_by or {} do
        local by = (h.by or ""):match("^[^:]*")
        local line = h["until"] and tr("island.quick.focus.held_until", { label = h.label, by = by, t = C.hhmm(h["until"]) })
            or tr("island.quick.focus.held_one", { label = h.label, by = by })
        s:para(h.waived and ("%s (%s)"):format(line, tr("island.quick.focus.waived")) or line, { lines = 2 })
    end
    s:head(tr("island.quick.focus.choose"))
    local function quiet(till) return function() H.request("focus", "notify.dnd", { on = true, ["until"] = till and till() or nil }, "island.quick.focus.failed") end end
    s:add(K.item({ icon = "schedule", t = tr("island.quick.focus.hour"), go = quiet(function() return (os.time() + 3600) * 1000 end) }))
    s:add(K.item({ icon = "wb_twilight", t = tr("island.quick.focus.tomorrow"), go = quiet(function()
        local t = os.date("*t")
        return os.time({ year = t.year, month = t.month, day = t.day + (t.hour >= 7 and 1 or 0), hour = 7 }) * 1000
    end) }))
    local on = d.dnd == true and d.dnd_until == nil
    s:add(K.item({ icon = "all_inclusive", t = tr("island.quick.focus.indefinite"), lit = on, on = on, go = quiet() }))
end
function PAGE.night(s)
    local d = D.doc("svc.nightlight")
    s:head(tr("power.night.schedule"))
    Q.error(s, "night")
    for _, k in { { "manual", "power.night.schedule.manual_sub" }, { "sun", "power.night.schedule.sun_sub" }, { "always" } } do
        Q.choice(s, tr("power.night.schedule." .. k[1]), k[2] and tr(k[2]), d.schedule == k[1], function() H.write("night_light.schedule", k[1], "night", "quick.options.refused") end)
    end
    s:line({ K.text(tr("power.night.warmth"), { grow = true }), K.text(("%d K"):format(d.temperature or 0), { ts = L.label, tink = L.dim }) })
end
function PAGE.caffeine(s)
    local list = D.doc("svc.idle").inhibitors or {}
    if #list == 0 then return end
    s:head(tr("quick.caffeine.others"))
    for _, i in list do s:add(K.cell({ t = i.who, sub = i.why, grow = true, h = 42, pad = 0 })) end
end
function PAGE.dark(s)
    Q.error(s, "darkmode")
    for _, id in { "auto", "wallpaper" } do
        Q.choice(s, tr("island.quick.tile.dark." .. id), nil, L.appearance.scheme == id, function() H.write("theme.colors.scheme", id, "darkmode", "power.quick.failed") end)
    end
end
function PAGE.recorder(s)
    local d = D.doc("svc.recorder")
    local on = d.recording == true
    if on then D.tick(1000) end
    local n = on and math.max(os.time() - (d.since_ms or os.time() * 1000) // 1000, 0) or 0
    s:para(tr(on and "quick.recorder.recording_hint" or "quick.recorder.idle_hint"), { ts = L.label, tink = L.dim })
    local dir = D.set("recorder.directory")
    s:para(tr("quick.recorder.folder", { dir = (dir or "") ~= "" and dir or tr("quick.recorder.videos") }), { ts = L.label, tink = L.dim, lines = 1 })
    if d.last then s:para(tr("quick.recorder.last", { file = d.last }), { ts = L.label, tink = L.dim, lines = 1 }) end
    s:line({ K.button(on and tr("quick.recorder.stop", { t = ("%d:%02d"):format(n // 60, n % 60) }) or tr("quick.recorder.start"), function()
        H.request("recorder", on and "recorder.stop" or "recorder.start", on and {} or { output = Q.output }, "power.quick.record.failed")
    end, { primary = true, off = not (d.available or on) }) })
end

local OF = { wifi = "wifi", bluetooth = "bluetooth", audio = "volume", power = "power", display = "brightness", focus = "focus", night = "nightlight", caffeine = "caffeine", dark = "darkmode", recorder = "recorder" }
function Q.page(s, name)
    if not OF[name] then return Q.tiles(s) end
    local c = C.read(OF[name])
    -- Opened from its own module in the bar there is no page before it.
    local ui = D.doc("runtime.ui")
    local inside = (ui.panel == "quick" and H.of().by == "") or ui.sidebar ~= nil and ui.sidebar ~= "" and ui.panel ~= "quick" and ui.panel ~= "island"
    local head = { K.text(c.label, { ts = L.title, wt = L.bold, grow = true }) }
    if inside then table.insert(head, 1, K.key("arrow_back", tr("island.quick.back"), function() H.set({ page = "" }) end)) end
    s:line(head)
    if name ~= "display" and name ~= "power" then
        Q.switch(s, c)
        Q.error(s, c.id)
    end
    if c.inert then s:para(c.reason, { tink = L.dim, lines = 3 }) else PAGE[name](s) end
    if c.settings then
        s:line({ K.button(tr("quick.page.settings"), function() D.then_open({ page = c.settings }) end) }, { top = 4 })
    end
end

return Q
