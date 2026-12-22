-- The terminal's sessions and projects, and "Open in…": where a project goes.
local G = require("ui/mods")
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local tr = D.tr
local C = { width = 460, ask_width = 420 }

local function missing(d) return (d.noren or {}).state == "missing" end
local function go(action, args) return G.go("sessions", action, args) end
function C.glance()
    local d = G.own("sessions")
    local name = (d.current or {}).name or ""
    local gone = missing(d)
    return { icon = "work", text = gone and "" or name, dim = gone, press = G.open("sessions"), label = gone and tr("sessions.widget.missing") or name == "" and tr("sessions.widget.none") or tr("sessions.widget", { name = name }) }
end

local function line_of(d, desk, current, saved)
    local notice = d.notice or {}
    if missing(d) then return tr(d.noren.reason or "sessions.state.missing") end
    if d.restoring then return tr("sessions.panel.restoring") end
    if notice.key then return tr(notice.key, { detail = notice.detail or "" }) end
    if not desk and (d.desk or {}).reason then return tr(d.desk.reason) end
    if current == "" then return tr("sessions.panel.no_current") end
    local line = tr("sessions.panel.current", { name = current })
    return saved and line .. " · " .. tr("sessions.panel.desk", { n = saved.windows or 0 }) or line
end
local STATE = { attached = "terminal", running = "play_arrow", exited = "history" }
local function entry(s, e, desk)
    local session, state = e.kind == "session", e.state or "idle"
    local word = e.missing and tr("sessions.launcher.missing_dir") or state == "idle" and tr(e.kind == "config" and "sessions.state.config" or "sessions.state.folder") or tr("sessions.state." .. state)
    local id = { key = e.key }
    local project = { project = (e.path or "") ~= "" and e.path or "session:" .. (e.name or "") }
    local cells = { K.item({
        icon = e.pinned and "push_pin" or STATE[state] or e.kind == "config" and "settings" or "folder", t = e.name or "", sub = (e.dir or "") ~= "" and word .. " · " .. e.dir or word, grow = true, h = 44,
        off = e.missing == true, go = go("sessions.open", { key = e.key, output = require("ui/quick").output }),
    }) }
    local function key(icon, label, on, o) cells[#cells + 1] = G.key(icon, label, on, o) end
    if e.desk and desk then key("restore", "sessions.panel.restore", go("sessions.desk.restore", project)) end
    key(e.pinned and "keep_off" or "push_pin", e.pinned and "sessions.panel.unpin" or "sessions.panel.pin", go("sessions.pin", id))
    if session and state ~= "idle" then key("backup", "sessions.panel.snapshot", go("sessions.snapshot", id)) end
    if session and (state == "attached" or state == "running") then
        local arm = "sessions-kill " .. e.key
        local armed = H.of().armed == arm
        key("stop_circle", armed and "sessions.panel.kill.confirm" or "sessions.panel.kill", function()
            if H.sure(arm) then G.ask("sessions", "sessions.kill", id) end
        end, { side = 28, tink = armed and L.error or nil, on = armed })
    end
    if (e.open_in or "") ~= "" then key("history", "sessions.panel.ask_again", go("sessions.forget", project)) end
    s:line(cells, { gap = 2 })
end
function C.panel(s)
    local d, st = G.own("sessions"), G.state("sessions")
    if d.noren and not missing(d) and not st.read then
        st.read = true
        after(1, go("sessions.refresh"))
    end
    local desk = (d.desk or {}).available == true
    local current = d.current or {}
    local project, name = current.project or "", current.name or ""
    local saved = project ~= "" and (d.desks or {})[project] or nil
    local top = {}
    if not missing(d) then
        if desk and project ~= "" then
            top[1] = G.key("save", tr("sessions.panel.save.a11y", { name = name }), go("sessions.desk.save", { project = project }))
            if saved and not d.restoring then top[2] = G.key("restore", "sessions.panel.restore", go("sessions.desk.restore", { project = project })) end
        end
        top[#top + 1] = G.key("refresh", "sessions.panel.refresh", go("sessions.refresh"))
    end
    s:title(tr("sessions.panel.title"), nil, table.unpack(top))
    G.note(s, line_of(d, desk, name, saved))
    if missing(d) then return end
    local list = d.entries or {}
    if #list == 0 then
        if (d.noren or {}).state == "loading" then return G.note(s, tr("sessions.state.loading")) end
        s:empty("work", tr("sessions.panel.empty"))
        return G.note(s, tr("sessions.panel.empty.sub"))
    end
    for _, e in list do entry(s, e, desk) end
end

-- ── "Open in…" ──────────────────────────────────────────────────────────

local pick = {}
function C.asking() return G.own("sessions").choosing end
function C.dismiss() G.ask("sessions", "sessions.cancel") end
local function choose(c, via)
    local args = { via = via, remember = pick.remember == true }
    if c.desk then args.desk = pick.desk == true end
    G.ask("sessions", "sessions.choose", args)
end
local function open_to(t) return t.id == "kurashi" and G.enabled("terminal") or t.id ~= "kurashi" and (t.reason or "") == "" end
function C.ask_card(s)
    local d = G.own("sessions")
    local c = d.choosing or {}
    if pick.of ~= c.key then pick = { of = c.key, remember = false, desk = c.restore == true } end
    s:title(tr("sessions.step.title", { name = c.name or "" }))
    if c.state == "attached" then G.note(s, tr("sessions.step.shared")) end
    for i, t in d.targets or {} do
        local on = open_to(t)
        local icon, sub = "desktop_windows", tr("sessions.target.other.sub", { program = t.id })
        if t.id == "kurashi" then icon, sub = "terminal", tr(on and "sessions.target.kurashi.sub" or "sessions.target.kurashi.off")
        elseif t.id == "window" then icon, sub = "open_in_new", on and tr("sessions.target.window.sub", { program = t.program or "" }) or tr(t.reason) end
        s:add(K.item({ icon = icon, t = tr(t.label), sub = sub, value = tostring(i), h = 46, off = not on, go = function() choose(c, t.id) end }))
    end
    s:rule()
    local ticks = { { "remember", "sessions.step.remember" } }
    if c.desk then ticks[2] = { "desk", "sessions.step.desk" } end
    for _, t in ticks do
        s:add(K.item({ icon = pick[t[1]] and "check_box" or "check_box_outline_blank", filled = pick[t[1]], t = tr(t[2]), go = function()
            pick[t[1]] = not pick[t[1]]
            H.set({})
        end }))
    end
    s:line({ K.text(tr("sessions.step.keys"), { ts = L.caption, tink = L.dim, grow = true }), G.key("close", "sessions.step.cancel", C.dismiss) })
end
function C.ask_key(name)
    local n = tonumber(name)
    local d = D.peek("mod.sessions")
    local t = n and (d.targets or {})[n]
    if t and open_to(t) then
        choose(d.choosing or {}, t.id)
        return true
    end
    return false
end
return C
