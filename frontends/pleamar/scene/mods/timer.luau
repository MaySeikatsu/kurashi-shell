local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local G = require("ui/mods")
local tr = D.tr

-- "mm:ss", or "h:mm" from an hour up; rounded up, so it reads 00:00 only once the time is up.
local function clock(ms)
    local s = math.max(math.ceil((ms or 0) / 1000), 0)
    return s >= 3600 and ("%d:%02d"):format(s // 3600, s % 3600 // 60) or ("%02d:%02d"):format(s // 60, s % 60)
end
local function left(t) return t.state == "running" and math.max(t.ends_at_ms - D.now(), 0) or t.state == "paused" and t.remaining_ms or 0 end
local function share(t) return (t.duration_ms or 0) > 0 and math.clamp(left(t) / t.duration_ms, 0, 1) or 0 end
local function focus(t) return t.kind == "focus" or t.kind == "pomodoro" and t.phase == "focus" end
local function ink(t) return t.state == "paused" and L.dim or focus(t) and L.accent or t.kind == "pomodoro" and L.tertiary or L.secondary end
local function name(t)
    local own = (t.label or ""):match("^%s*(.-)%s*$")
    return own ~= "" and own or tr("mod-timer.name." .. (t.kind == "pomodoro" and "pomodoro" or t.kind == "focus" and "focus" or "timer"))
end
local function phase(t) return tr("mod-timer.phase.name." .. (t.phase == "short_break" and "short" or t.phase == "long_break" and "long" or "focus")) end
-- The document; drawn again each second while one of them runs.
local function doc()
    local d = G.own("timer")
    for _, t in d.timers or {} do if t.state == "running" then G.tick() break end end
    return d, d.timers or {}
end
local function session(list)
    for _, t in list do if t.kind == "pomodoro" or t.kind == "focus" then return t end end
    return nil
end
local function go(action, args) return G.go("timer", action, args) end

local C = { width = 400 }
function C.glance(at)
    local _, list = doc()
    local t = list[1]
    if not t then return { icon = "timer", label = tr("mod-timer.widget.a11y.idle"), press = go("timer.start", {}) } end
    local function wheel(up) G.ask("timer", "timer.add", { id = t.id, minutes = up and 1 or -1 }) end
    if t.state == "ended" then return { icon = "alarm", ink = L.accent, filled = true, label = tr("mod-timer.face.ended"), press = G.open("timer"), wheel = wheel } end
    local time = clock(left(t))
    return { lead = K.ring(share(t), L.icon + 4, { thick = 2.5, ink = ink(t), h = at.thick - 6 }), text = time, label = tr("mod-timer.widget.a11y.running", { label = name(t), time = time }), press = G.open("timer"), wheel = wheel }
end
function C.face(f)
    local _, list = doc()
    f.lit = true
    -- (an end speaks for twelve seconds, as long as the daemon keeps the face up for it)
    for _, t in list do
        if t.state == "ended" and D.now() - (t.ended_at_ms or 0) <= 12000 then
            f.icon, f.text = "alarm", tr("mod-timer.face.ended")
            return
        end
    end
    for _, t in list do
        if t.state == "running" then
            f.icon, f.text, f.ring, f.ink = "timer", clock(left(t)), share(t), ink(t)
            return
        end
    end
end
function C.tile()
    local _, list = doc()
    local t = list[1]
    local line, action, args = tr("mod-timer.tile.idle"), "timer.start", {}
    if t then
        args = { id = t.id }
        local time = { time = clock(left(t)) }
        if t.state == "running" then line, action = tr("mod-timer.tile.running", time), "timer.pause"
        elseif t.state == "paused" then line, action = tr("mod-timer.tile.paused", time), "timer.resume"
        else line, action = tr("mod-timer.tile.ended"), "timer.stop" end
    end
    return { icon = "timer", label = tr("mod-timer.tile.label"), line = line, on = t ~= nil and t.state == "running", press = go(action, args), page = G.open("timer") }
end
local function today(d)
    local n, goal = d.stats.today.sessions, math.max(d.stats.goal or 1, 1)
    return tr(n >= goal and "mod-timer.stats.goal_met" or "mod-timer.stats.today", { n = n, goal = goal, time = G.length(d.stats.today.focus_ms / 60000, "mod-timer.unit.h", "mod-timer.unit.min") })
end
function C.peek()
    local d, list = doc()
    local out = {}
    for i, t in list do
        if i > 4 then break end
        out[i] = tr("mod-timer.peek.line" .. (t.state == "running" and "" or t.state == "paused" and ".paused" or ".ended"), { label = name(t), time = clock(left(t)), ends = G.hhmm(t.ends_at_ms or 0) })
    end
    if d.stats and (d.stats.total or 0) > 0 then out[#out + 1] = today(d) end
    if d.quiet then out[#out + 1] = tr("mod-timer.panel.quiet") end
    return out
end

-- The cycle in its parts, filled up to where the session is.
local function cycle(s, d, t)
    local p = d.pomodoro
    if not p then return end
    local rounds = math.clamp(p.rounds or 4, 1, 12)
    local at = t and t.kind == "pomodoro" and (math.max(t.round or 1, 1) - 1) * 2 + (t.phase ~= "focus" and 1 or 0) or -1
    local done = t and (t.state == "ended" and 1 or 1 - share(t)) or 0
    local all = rounds * p.focus_ms + (rounds - 1) * p.short_ms + p.long_ms
    local parts = {}
    for i = 0, rounds * 2 - 1 do
        local rest = i % 2 == 1
        local n = (not rest and p.focus_ms or i == rounds * 2 - 1 and p.long_ms or p.short_ms) / all
        local fill = i < at and 1 or i == at and done or 0
        local c = rest and L.tertiary or L.accent
        if fill > 0 then parts[#parts + 1] = { share = n * fill, ink = c } end
        if fill < 1 then parts[#parts + 1] = { share = n * (1 - fill), ink = c, dim = true } end
    end
    G.parts(s, parts, 8)
end
local function stats(s, d, full)
    local st = d.stats
    if not st or (st.total or 0) == 0 then return G.note(s, tr("mod-timer.stats.empty")) end
    local n, goal = st.today.sessions, math.clamp(st.goal or 1, 1, 24)
    local dots = {}
    for i = 1, goal do dots[i] = K.cell({ w = 12, h = 12, rad = 6, fill = i <= n and L.accent or L.track, fa = 1 }) end
    s:flow(dots)
    s:line({ K.text(today(d), { ts = L.label, h = 20 }) })
    if (st.streak or 0) > 0 then s:line({ K.icon("local_fire_department", { filled = true, iink = L.warning, h = 20 }), K.text(tr(st.streak == 1 and "mod-timer.stats.streak_one" or "mod-timer.stats.streak", { n = st.streak }), { ts = L.label, tink = L.dim, h = 20 }) }, { gap = 6 }) end
    local values, names = {}, {}
    for i, w in st.week or {} do values[i], names[i] = w.focus_ms, G.weekday(w.date) end
    G.bars(s, values, names, 44, L.accent, #values)
    if full and #(st.intents or {}) > 0 then
        s:head(tr("mod-timer.stats.intents"))
        for _, it in st.intents do s:line({ K.text(it.label .. " · " .. G.length(it.focus_ms / 60000, "mod-timer.unit.h", "mod-timer.unit.min"), { ts = L.label, h = 20 }) }) end
    end
end
-- The next event a focus could run up to: a quarter of an hour to four hours away.
local function next_event()
    if not G.enabled("calendar") then return nil end
    local best
    for _, list in G.own("calendar").days or {} do
        for _, e in list do
            local away = (e.start - os.time()) / 60
            if not e.all_day and away >= 15 and away <= 240 and (not best or e.start < best.start) then best = e end
        end
    end
    return best
end
local function hold(t)
    local paused = t.state == "paused"
    return paused and "play_arrow" or "pause", paused and "mod-timer.panel.resume" or "mod-timer.panel.pause", go(paused and "timer.resume" or "timer.pause", { id = t.id }), paused
end
local function big(s, d, t, side)
    local ended, paused = t.state == "ended", t.state == "paused"
    local round = t.kind == "pomodoro" and tr("mod-timer.panel.round", { n = t.round, rounds = t.rounds }) or nil
    local ends = ended and tr("mod-timer.panel.ended") or not paused and tr("mod-timer.panel.ends", { time = G.hhmm(t.ends_at_ms) }) or tr("mod-timer.panel.paused")
    s:line({
        K.ring(ended and 0 or share(t), side, { ink = ink(t), thick = 6, t = clock(left(t)), ts = side > 100 and L.display or L.title }),
        K.cell({ t = t.kind == "countdown" and name(t) or (t.label or "") ~= "" and t.label or phase(t), ts = L.title, wt = L.medium, sub = (round and round .. " · " or "") .. ends, h = side, grow = true, pad = 4 }),
    }, { gap = L.lg })
    if t.kind == "pomodoro" then cycle(s, d, t) end
end
local function row(s, t)
    local ended = t.state == "ended"
    local line = ended and tr("mod-timer.panel.ended_at", { time = G.hhmm(t.ended_at_ms) }) or t.state == "paused" and clock(left(t)) .. " · " .. tr("mod-timer.panel.paused")
        or tr("mod-timer.panel.left", { time = clock(left(t)) }) .. " · " .. tr("mod-timer.panel.ends", { time = G.hhmm(t.ends_at_ms) })
    local cells = { K.ring(share(t), 30, { thick = 3, ink = ink(t) }), K.cell({ t = name(t), sub = line, sink = ended and L.accent or L.dim, h = 44, grow = true, pad = 0 }) }
    if not ended then
        local icon, label, on = hold(t)
        cells[#cells + 1] = G.key(icon, label, on)
    end
    cells[#cells + 1] = G.button("", "mod-timer.panel.add", go("timer.add", { id = t.id, minutes = 1 }))
    cells[#cells + 1] = G.key("stop", "mod-timer.panel.stop", go("timer.stop", { id = t.id }))
    s:line(cells, { gap = 6 })
end
-- "25" or "2:30" as the arguments of `timer.start`.
local function length_of(t)
    local min, sec = t:match("^(%d+):(%d%d?)$")
    min = tonumber(min or t:match("^(%d+)$"))
    sec = tonumber(sec)
    if not min or sec and sec > 59 then return nil end
    local total = min * 60 + (sec or 0)
    if total < 1 or total > 86400 then return nil end
    return sec and { seconds = total } or { minutes = min }
end
function C.panel(s)
    local d, list = doc()
    s:title(tr("mod-timer.panel.title"), nil, d.quiet and K.text(tr("mod-timer.panel.quiet"), { ts = L.caption, tink = L.accent }) or nil)
    local t = session(list)
    if t then
        big(s, d, t, 112)
        local cells = {}
        if t.state ~= "ended" then
            local icon, label, on, paused = hold(t)
            cells[1] = G.button(icon, label, on, paused)
            if focus(t) then cells[2] = G.button("", "mod-timer.panel.add5", go("timer.add", { id = t.id, minutes = 5 })) end
        end
        if t.kind == "pomodoro" then
            local resting = t.phase ~= "focus" and t.state ~= "ended"
            cells[#cells + 1] = G.button("skip_next", resting and "mod-timer.panel.skip_break" or "mod-timer.panel.skip", go("timer.skip", { id = t.id }), t.state == "ended")
        end
        cells[#cells + 1] = G.button("stop", "mod-timer.panel.stop", go("timer.stop", { id = t.id }))
        s:flow(cells, { gap = L.sm })
    else
        local p = d.pomodoro or {}
        s:head(tr("mod-timer.panel.pomodoro"))
        -- What is written is the name of whichever focus is started.
        local function with(action, args) return function()
            local label = (G.state("timer").intent or ""):match("^%s*(.-)%s*$")
            if label ~= "" then args.label = label end
            G.state("timer").intent = nil
            G.ask("timer", action, args)
        end end
        s:line({ G.field("timer", "intent", "mod-timer.panel.intent", function(words) G.ask("timer", "timer.pomodoro.start", { label = words }) end) })
        cycle(s, d, nil)
        G.note(s, tr("mod-timer.panel.pomodoro.idle", { focus = G.num((p.focus_ms or 0) / 60000), rounds = p.rounds or 0 }))
        local cells = {
            G.button("self_improvement", "mod-timer.panel.pomodoro.start", with("timer.pomodoro.start", {}), true),
            G.button("target", tr("mod-timer.panel.focus_for", { min = 50 }), with("timer.focus", { minutes = 50 })),
        }
        local ev = next_event()
        if ev then cells[3] = G.button("event", tr("mod-timer.panel.focus_until", { title = ev.title, time = G.hhmm(ev.start * 1000) }), with("timer.focus", { until_ms = ev.start * 1000, label = tr("mod-timer.panel.focus_until.label", { title = ev.title }) })) end
        s:flow(cells, { gap = L.sm })
    end
    s:head(tr("mod-timer.panel.running"))
    local any = false
    for _, x in list do
        if x.kind == "countdown" then
            any = true
            row(s, x)
        end
    end
    if not any then G.note(s, tr("mod-timer.panel.empty")) end
    local starts = {}
    for i, min in d.presets or {} do starts[i] = G.button("", tr("mod-timer.panel.preset", { min = min }), go("timer.start", { minutes = min })) end
    s:flow(starts, { gap = L.sm })
    s:line({ G.field("timer", "custom", "mod-timer.panel.custom.placeholder", function(words)
        local args = length_of(words)
        if args then G.ask("timer", "timer.start", args) else
            H.of().requests["mod:timer"] = tr("mod-timer.panel.custom.invalid")
            H.set({})
        end
    end, { w = 160 }) })
    s:head(tr("mod-timer.stats.title"))
    stats(s, d, true)
end
function C.desk() return function(s)
    local d, list = doc()
    s:head(tr("mod-timer.desk.title"))
    local t = session(list) or list[1]
    if t then big(s, d, t, 92) else
        local cells = { G.button("self_improvement", "mod-timer.desk.focus", go("timer.pomodoro.start", {}), true) }
        for _, min in d.presets or {} do cells[#cells + 1] = G.button("", tr("mod-timer.panel.preset", { min = min }), go("timer.start", { minutes = min })) end
        s:flow(cells, { gap = L.sm })
    end
    stats(s, d, false)
end end
return C
