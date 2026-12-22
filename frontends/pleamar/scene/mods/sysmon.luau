local D = require("ui/daemon")
local L = require("ui/look")
local K = require("ui/kit")
local G = require("ui/mods")
local tr = D.tr

local function pct(v) return ("%d%%"):format(math.round(v or 0)) end
local function bytes(v)
    local i, units = 1, { "B", "kB", "MB", "GB", "TB" }
    v = v or 0
    while v >= 1000 and i < 5 do v, i = v / 1024, i + 1 end
    return (v < 10 and i > 2 and "%.1f %s" or "%.0f %s"):format(v, units[i])
end
local function rate(v) return bytes(v) .. "/s" end
local function gpu(d)
    for _, g in d.gpus or {} do if g.primary then return g end end
    return (d.gpus or {})[1]
end
-- A stat as it is drawn: its share, its level and its figure.
local function stat(d, which)
    local s = d[which] or {}
    local v, most, form = s.pct, 100, pct
    if which == "temp" then v, form = s.c, function(x) return ("%d°"):format(math.round(x)) end
    elseif which == "load" then v, most, form = d.load1, math.max((d.cpu or {}).cores or 1, 1), function(x) return ("%.1f"):format(x) end
    elseif which == "gpu" then
        local g = gpu(d)
        v = g and g.state == "awake" and g.util or nil
    end
    return { share = v and v / most, level = s.level or "normal", text = v and form(v) or "—" }
end
local function ink(level) return level == "critical" and L.error or level == "activity" and L.warning or L.accent end
local GLYPH = { mem = "memory_alt", temp = "device_thermostat", load = "speed" }
local function trouble(d) return type(d.trouble) == "table" and d.trouble.kind and d.trouble or nil end
local function verdict(d)
    if d.available == nil or d.loading then return "loading" end
    if d.paused then return "paused" end
    if not d.available then return "none" end
    if trouble(d) then return "trouble" end
    for _, k in { "cpu", "mem", "temp" } do if (d[k] or {}).level == "activity" or (d[k] or {}).level == "critical" then return "busy" end end
    return "fine"
end
local function since(s)
    s = math.max(math.floor(s or 0), 0)
    if s < 60 then return tr("sysmon.time.s", { n = s }) end
    if s < 3600 then return tr("sysmon.time.m", { n = s // 60 }) end
    return tr("sysmon.time.hm", { h = s // 3600, m = s % 3600 // 60 })
end
local function culprit(t)
    local c = t.culprit
    if type(c) ~= "table" or not c.name then return nil end
    return ((c.app_name or "") == "" or c.app_name == c.name) and c.name or c.name .. " (" .. c.app_name .. ")"
end
local function trouble_line(t) return tr("sysmon.verdict.trouble_line", { kind = tr("sysmon.face.kind." .. t.kind), time = since(t.since) }) end
local function headline(d)
    local v = verdict(d)
    if v == "loading" then return tr("sysmon.panel.loading") end
    if v == "paused" then return tr(d.paused_by == "settings" and "sysmon.verdict.paused_settings" or "sysmon.verdict.paused") end
    if v == "trouble" then return trouble_line(d.trouble) end
    if v == "busy" then
        for _, level in { "critical", "activity" } do
            for _, k in { "cpu", "mem", "temp" } do
                if (d[k] or {}).level == level then return tr("sysmon.verdict.busy_line", { kind = tr("sysmon.face.kind." .. k), value = stat(d, k).text }) end
            end
        end
    end
    return tr("sysmon.verdict." .. v)
end
local function figure(t) return t.kind == "temp" and ("%d°"):format(math.round(t.value)) or pct(t.value) end

local C = { width = 460 }
function C.glance(at)
    local d = G.own("sysmon")
    if verdict(d) == "none" then return { icon = "monitoring", dim = true, label = tr("sysmon.panel.unavailable"), press = G.open("sysmon") } end
    local look = (d.glance or "") ~= "" and d.glance or "rings"
    local cells, words = {}, {}
    local h = at.thick - 6
    for _, which in (d.bar and #d.bar > 0) and d.bar or { "cpu", "mem" } do
        local s = stat(d, which)
        local c = ink(s.level)
        if look == "rings" then cells[#cells + 1] = K.ring(s.share or 0, L.icon + 4, { thick = 2.5, ink = c, h = h })
        elseif look == "sparks" and which ~= "load" then
            local all = (d[which] or {}).history or {}
            local last = {}
            for i = math.max(#all - 29, 1), #all do last[#last + 1] = all[i] end
            cells[#cells + 1] = K.pic(G.graph(nil, { { values = last, ink = c, n = 30 } }, L.icon + 2, 0, 100, { w = 30, bare = true }), 30, { w = 30, h = h })
        else cells[#cells + 1] = K.icon(GLYPH[which] or "memory", { iink = c, filled = true, h = h }) end
        -- (as wide as the widest figure, so the bar does not move with the load)
        if not at.side then cells[#cells + 1] = K.text(s.text, { ts = L.label, tink = L.bar_fg, h = h, w = math.ceil(K.wide("100%", L.label)) + 4 }) end
        words[#words + 1] = tr("sysmon.panel." .. which) .. " " .. s.text
    end
    return { leads = cells, text = "", label = table.concat(words, ", "), press = G.open("sysmon") }
end
function C.face(f)
    local t = trouble(G.own("sysmon.trouble"))
    if t then f.icon, f.text, f.lit = "error", tr("sysmon.face.kind." .. t.kind) .. " " .. figure(t) .. " · " .. (culprit(t) or tr("sysmon.face.no_culprit")), true end
end
function C.tile()
    local r = G.own("sysmon.trouble")
    local on = D.set("mods.sysmon.watch") == true
    local t = trouble(r)
    local line = t and tr("sysmon.tile.trouble", { kind = tr("sysmon.bar." .. t.kind), value = figure(t), name = (t.culprit or {}).name or "" })
        or not r.available and tr(on and "sysmon.tile.on" or "sysmon.tile.off")
        or tr("sysmon.bar.cpu") .. " " .. pct(r.cpu) .. " · " .. tr("sysmon.bar.mem") .. " " .. pct(r.mem)
    return { icon = "monitoring", label = tr("sysmon.tile.label"), line = line, on = on, press = G.go("sysmon", "sysmon.watch", { on = not on }), page = G.go("sysmon", "sysmon.show") }
end
function C.peek()
    local d = G.own("sysmon")
    local out = { headline(d) }
    local cores = (d.cpu or {}).per_core or {}
    if #cores > 0 then
        local most, sum = 0, 0
        for _, c in cores do most, sum = math.max(most, c), sum + c end
        out[2] = tr("sysmon.bar.peek.cores", { max = G.num(most), avg = G.num(sum / #cores) })
    end
    return out
end

-- An ask in the panel is about an app or one of its processes.
local function asked(s, a)
    local how = a.kill and "force" or "end"
    G.sure(s, tr("sysmon." .. (a.app and a.n > 1 and "apps" or "panel") .. ".confirm_" .. how, { name = a.name, n = a.n }), tr("sysmon.panel." .. how), tr("sysmon.panel.cancel"), function()
        if a.app then G.ask("sysmon", "sysmon.app.end", { app = a.id, signal = a.kill and "kill" or "term" })
        else G.ask("sysmon", a.kill and "sysmon.process.kill" or "sysmon.process.term", { pid = a.id, start = a.start }) end
        G.put("sysmon", { ask = G.none })
    end, G.putting("sysmon", { ask = G.none }))
end
local function asking(what) return G.putting("sysmon", { ask = what }) end
-- Who makes the trouble, with the way to end it.
local function who(s, t)
    local name = culprit(t)
    if not name then return end
    local c = t.culprit
    local n = math.max(c.n or 1, 1)
    s:ground(function()
        s:line({
            K.app(D, c.app_id, name, 32),
            K.cell({ t = name, wt = L.medium, sub = tr(n > 1 and "sysmon.hero.culprit_line" or "sysmon.hero.culprit_line_one", { app = (c.app_name or "") ~= "" and c.app_name or c.name, n = n, cpu = pct(c.cpu), mem = pct(c.mem) }), h = 40, grow = true, pad = 4 }),
        })
        if not c.can_end then return (c.end_reason or "") ~= "" and G.note(s, tr(c.end_reason)) end
        s:line({
            G.button("close", tr("sysmon.hero.end", { name = c.name }), asking({ app = true, id = c.app, name = name, n = n }), true),
            G.button("", "sysmon.panel.force", asking({ app = true, id = c.app, name = name, n = n, kill = true })),
        })
    end, L.low)
    s:gapped(8)
end
local function gauges(s, d, side, words)
    local which = { "cpu", "mem", "temp" }
    if gpu(d) then which[4] = "gpu" end
    local w = s.w / #which
    local rings, names, under = {}, {}, {}
    for i, k in which do
        local x = stat(d, k)
        rings[i] = K.ring(math.min(x.share or 0, 1), side, { ink = ink(x.level), thick = side > 60 and 6 or 5, t = x.text, ts = side > 60 and L.title or L.label, w = w })
        names[i] = K.text(tr("sysmon.panel." .. k), { ts = L.label, w = w, h = 18, al = 0.5 })
        local word = ""
        if k == "cpu" then word = tr("sysmon.panel.cores_n", { n = (d.cpu or {}).cores or 0 })
        elseif k == "mem" then word = bytes((d.mem or {}).used) .. " / " .. bytes((d.mem or {}).total)
        elseif k == "temp" then word = d.temp and (d.temp.source or "") or tr("sysmon.bar.no_sensor")
        else
            local g = gpu(d)
            word = g.state ~= "awake" and tr("sysmon.panel.gpu_asleep_short") or g.vram and bytes(g.vram.used) .. " / " .. bytes(g.vram.total) or g.vendor or g.id or ""
        end
        under[i] = K.text(word, { ts = L.caption, tink = L.dim, w = w, h = 16, al = 0.5 })
    end
    s:line(rings, { gap = 0 })
    s:line(names, { gap = 0 })
    if words then s:line(under, { gap = 0 }) end
end
local function apps(s)
    local d = G.own("sysmon.procs")
    local st = G.state("sysmon")
    local by_mem = d.sort == "mem"
    s:line({
        K.text(tr("sysmon.apps.title"), { ts = L.label, wt = L.medium, tink = L.dim }), K.text(tr("sysmon.apps.total", { n = d.total or 0 }), { ts = L.caption, tink = L.dim, grow = true }),
        table.unpack(G.tabs({ { "cpu", "sysmon.panel.sort_cpu" }, { "mem", "sysmon.panel.sort_mem" } }, by_mem and "mem" or "cpu", function(by) G.ask("sysmon", "sysmon.sort", { by = by }) end)),
    })
    local q = d.ask
    if type(q) == "table" and (q.query or q.id) then
        local close = G.go("sysmon", "sysmon.app.ask", { app = "" })
        if (q.id or "") == "" then
            s:para(tr("sysmon.apps.ask_none", { query = q.query or "" }), { ts = L.label })
            s:line({ G.button("", "sysmon.apps.ask_dismiss", close) })
        elseif q.can_end == false then
            s:para(q.name .. ": " .. tr((q.end_reason or "") ~= "" and q.end_reason or "sysmon.error.protected"), { ts = L.label })
            s:line({ G.button("", "sysmon.apps.ask_dismiss", close) })
        else
            local n = math.max(q.n or 1, 1)
            G.sure(s, tr(n > 1 and "sysmon.apps.confirm_end" or "sysmon.panel.confirm_end", { name = q.name, n = n }), tr("sysmon.panel.end"), tr("sysmon.panel.cancel"), G.go("sysmon", "sysmon.app.end", { app = q.id, signal = "term", program = (q.program or "") ~= "" and q.program or nil }), close)
        end
    end
    local list = d.apps or {}
    if #list == 0 and not d.loading then G.note(s, tr("sysmon.panel.no_procs")) end
    for i, a in list do
        if i > 8 then break end
        local n = math.max(a.n or 1, 1)
        local open = st.open == a.id
        s:line({
            K.app(D, a.icon, a.name, 24, { h = 32 }),
            K.cell({ t = a.name, ts = L.label, value = n > 1 and tr("sysmon.apps.n", { n = n }) or nil, vs = L.caption, h = 32, w = 170, pad = 4, fill = L.high, fa = open and 1 or 0, go = G.putting("sysmon", { open = open and G.none or a.id, ask = G.none }) }),
            K.meter((by_mem and a.mem or a.cpu or 0) / 100, { h = 32, thick = 4 }),
            K.text(pct(a.cpu), { ts = L.label, tink = by_mem and L.dim or L.fg, w = 42, h = 32, al = 1 }),
            K.text(bytes(a.mem_bytes), { ts = L.label, tink = by_mem and L.fg or L.dim, w = 60, h = 32, al = 1 }),
        })
        if open then
            for k, m in a.members or {} do
                if k > 8 then break end
                local cells = { K.cell({ t = m.name .. " · " .. m.pid, ts = L.label, sub = m.cmd, value = pct(m.cpu), h = 34, grow = true, pad = 0 }) }
                if m.can_end then cells[2] = G.key("close", "sysmon.panel.end", asking({ id = m.pid, start = m.start, name = m.name, n = 1 }), { side = 24 }) end
                s:line(cells, { x = 32 })
            end
            if a.can_end then
                s:line({ G.button("close", tr("sysmon.apps.end", { name = a.name }), asking({ app = true, id = a.id, name = a.name, n = n })), G.button("", "sysmon.panel.force", asking({ app = true, id = a.id, name = a.name, n = n, kill = true })) }, { x = 32 })
            elseif (a.end_reason or "") ~= "" then G.note(s, tr(a.end_reason), { x = 32 }) end
        end
    end
end
local function history(s, d, which, tall)
    local x = d[which] or {}
    local lines = { { values = x.history or {}, ink = ink(stat(d, which).level), fill = true } }
    for _, k in { { "activity", L.warning }, { "critical", L.error } } do
        local v = (x.levels or {})[k[1]]
        if v then lines[#lines + 1] = { values = { v, v }, ink = L.mix(L.low, k[2], 0.5) } end
    end
    G.graph(s, lines, tall, 0, 100)
end
local DETAIL = { trouble = { "error", "error" }, busy = { "warning", "warning" }, paused = { "pause_circle", "dim" }, fine = { "check_circle", "tertiary" } }
function C.panel(s)
    local d = G.own("sysmon")
    local st = G.state("sysmon")
    local v = verdict(d)
    local detail = ""
    if v == "fine" then detail = tr("sysmon.verdict.fine_detail")
    elseif v == "busy" then
        local a = (G.own("sysmon.procs").apps or {})[1]
        if a then detail = tr("sysmon.verdict.busy_detail", { name = a.name, pct = pct(a.cpu) }) end
    elseif v == "trouble" and not culprit(d.trouble) then detail = tr("sysmon.verdict.trouble_none")
    elseif v == "paused" then detail = tr(d.paused_by == "settings" and "sysmon.panel.paused_settings" or "sysmon.panel.stale")
    elseif v == "none" then detail = tr("sysmon.panel.unavailable") end
    local g = DETAIL[v] or { "help", "dim" }
    local top = { K.cell({ icon = g[1], is = 28, iink = L[g[2]], filled = true, t = headline(d), ts = L.title, wt = L.bold, sub = detail, ss = L.label, h = 44, grow = true, pad = 0 }) }
    if d.paused_by ~= "settings" then top[2] = G.key(d.paused and "play_arrow" or "pause", d.paused and "sysmon.panel.resume" or "sysmon.panel.pause", G.go("sysmon", "sysmon.pause", { paused = not d.paused })) end
    top[#top + 1] = G.key("tune", "sysmon.panel.menu.settings", G.settings("mods.sysmon.interval"))
    s:line(top, { gap = 4 })
    if trouble(d) then who(s, d.trouble) end
    if st.ask then asked(s, st.ask) end
    if not d.available or d.loading then return end
    if (d.host or "") ~= "" then G.note(s, tr("sysmon.panel.host." .. d.host)) end
    gauges(s, d, 72, true)
    if d.temp_search and not d.temp then
        local found = table.concat(d.temp_search.found or {}, ", ")
        G.note(s, tr("sysmon.panel.no_sensor") .. " " .. tr(found == "" and "sysmon.panel.searched.none" or "sysmon.panel.searched", { wanted = table.concat(d.temp_search.wanted or {}, ", "), found = found }))
    end
    apps(s)
    -- One history at a time, on the scale it is judged by.
    local charts = { { "cpu", "sysmon.panel.cpu" }, { "mem", "sysmon.panel.mem" } }
    if d.temp then charts[3] = { "temp", "sysmon.panel.temp" } end
    local which = st.chart or "cpu"
    local values, most = (d[which] or {}).history or {}, 0
    for _, x in values do most = math.max(most, x) end
    local names = G.tabs(charts, which, function(k) G.put("sysmon", { chart = k }) end)
    names[#names + 1] = K.text(tr("sysmon.panel.history_caption", { time = since(#values * math.max(d.interval_s or 1, 1)), max = which == "temp" and ("%d°"):format(most) or pct(most) }), { ts = L.caption, tink = L.dim, grow = true, al = 1 })
    s:line(names, { top = 4 })
    history(s, d, which, 64)
    local cores = (d.cpu or {}).per_core or {}
    if which == "cpu" and #cores >= 2 and #cores <= 64 then G.bars(s, cores, nil, 28, L.accent, nil, 100) end
    local f = {}
    if d.load1 then f[1] = { value = ("%.1f"):format(d.load1), label = tr("sysmon.panel.load"), word = tr("sysmon.panel.load_of", { n = (d.cpu or {}).cores or 0 }) } end
    local p = d.pressure
    if p and p.memory then f[#f + 1] = { value = pct(p.memory.some), label = tr("sysmon.panel.pressure_mem"), word = tr("sysmon.bar.cpu") .. " " .. pct((p.cpu or {}).some) .. " · IO " .. pct((p.io or {}).some), ink = (p.memory.some or 0) >= 10 and L.warning or nil } end
    local swap = (d.mem or {}).swap or {}
    if (swap.total or 0) > 0 then f[#f + 1] = { value = bytes(swap.used), label = tr("sysmon.panel.swap"), word = tr("sysmon.panel.of", { total = bytes(swap.total) }) } end
    if d.disk then f[#f + 1] = { value = rate(d.disk.read_bps), label = tr("sysmon.panel.disk"), word = tr("sysmon.panel.write", { r = rate(d.disk.write_bps) }) } end
    if d.net then f[#f + 1] = { value = "↓ " .. rate(d.net.rx_bps), label = tr("sysmon.panel.net"), word = "↑ " .. rate(d.net.tx_bps) } end
    local b = d.battery
    if b then
        local word = tr("sysmon.battery.state." .. ((b.state or "") ~= "" and b.state or "unknown"))
        if b.minutes_left then word ..= " · " .. (b.minutes_left < 60 and tr("sysmon.battery.left.m", { m = math.floor(b.minutes_left) }) or tr("sysmon.battery.left.hm", { h = b.minutes_left // 60, m = math.floor(b.minutes_left % 60) })) end
        f[#f + 1] = { value = b.watts and ("%.1f W"):format(b.watts) or pct(b.percent), label = tr("sysmon.panel.battery"), word = word }
    end
    G.facts(s, f, 2)
    local main = gpu(d)
    for _, x in d.gpus or {} do
        if x ~= main then G.note(s, tr("sysmon.panel.gpu") .. " " .. (x.id or "") .. " · " .. (x.state ~= "awake" and tr("sysmon.panel.gpu_asleep") or x.util and pct(x.util) or tr("sysmon.panel.gpu_no_util")), { ts = L.caption }) end
    end
    if (d.temp or {}).kind == "control" then G.note(s, tr("sysmon.panel.temp.control"), { ts = L.caption }) end
    local foot = { tr(d.light and "sysmon.panel.footer_light" or "sysmon.panel.footer", { s = d.interval_s or 0 }) }
    local cost = (d.cost or {}).share
    if cost then foot[2] = tr("sysmon.panel.cost", { pct = cost < 0.1 and "<0.1" or ("%.1f"):format(cost) }) end
    foot[#foot + 1] = tr(d.watching and "sysmon.panel.watching" or "sysmon.panel.not_watching")
    G.note(s, table.concat(foot, " · "), { ts = L.caption })
end
function C.expanded(s)
    local d = G.own("sysmon")
    local t = trouble(G.own("sysmon.trouble"))
    if t then
        s:title(trouble_line(t))
        s:line({ K.text(tr("sysmon.face.reading", { value = figure(t) }), { ts = L.label, tink = L.dim }) })
        who(s, t)
        if G.state("sysmon").ask then asked(s, G.state("sysmon").ask) end
        history(s, d, t.kind, 56)
    else
        s:title(tr("sysmon.verdict.over"))
        G.note(s, tr("sysmon.verdict.over_detail"))
    end
    s:line({ G.button("monitoring", "sysmon.face.open", G.open("sysmon")) })
end
function C.desk()
    local d = G.own("sysmon")
    if not d.available or d.loading then return nil end
    return function(s)
        local v = verdict(d)
        gauges(s, d, 52, false)
        s:line({ K.cell({ t = headline(d), ts = L.label, tink = v == "trouble" and L.error or v == "busy" and L.warning or L.dim, h = 26, grow = true, al = 0.5, pad = 0, go = G.open("sysmon"), label = tr("sysmon.face.open") }) })
    end
end
return C
