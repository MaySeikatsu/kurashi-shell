-- Voice: dictation, commands, questions to the assistant, and recordings.
local G = require("ui/mods")
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local tr = D.tr
local C = { width = 560 }

local function go(action, args) return G.go("voice", action, args) end
local function clock(ms)
    local s = math.max((ms or 0) // 1000, 0)
    if s >= 3600 then return ("%d:%02d:%02d"):format(s // 3600, s // 60 % 60, s % 60) end
    return ("%d:%02d"):format(s // 60, s % 60)
end
local function recorded(rec) return (rec.before_ms or 0) + (rec.since_ms and math.max(D.now() - rec.since_ms, 0) or 0) end
local function played(p)
    local at = (p.offset_ms or 0) + (p.since_ms and math.max(D.now() - p.since_ms, 0) or 0)
    return p.duration_ms and math.min(p.duration_ms, at) or at
end
local function said(say)
    if not say or not say.key then return "" end
    return tr("mod-voice.did." .. say.key, say.fields)
end
local function docs()
    local d, r = G.own("voice"), G.own("voice.recordings")
    return d, r, d.mic or {}, d.phase or "idle"
end
local function word_of(d, phase) return phase == "listening" and tr("mod-voice.ui.phase.listening." .. (d.mode or "dictate")) or tr("mod-voice.ui.phase." .. phase) end
local BUSY = { transcribing = true, cleaning = true, thinking = true }
local function outcome(d, phase)
    if phase == "asking" then
        local line = said((d.asking or {}).say)
        return line ~= "" and line or tr("mod-voice.ui.ask.generic")
    elseif phase == "done" or phase == "failed" then
        local o = d.outcome or {}
        local line = said(o.say)
        return line == "" and o.reason and tr(o.reason) or line
    end
    return ""
end
local function speaks(d) return type(d.speaking) == "table" or d.speaking == true end
local function ink_of(d, mic, phase)
    if mic.live or phase == "failed" then return L.error end
    return phase == "asking" and L.warning or speaks(d) and L.secondary or L.accent
end
local GLYPH = { asking = "help", done = "check", failed = "error" }
local function glyph(mic, phase) return GLYPH[phase] or mic.live and "mic" or BUSY[phase] and "graphic_eq" or "mic" end
-- The disc that answers the voice: it swells with the level.
local function orb(d, side, on, label)
    local _, _, mic, phase = docs()
    local level = math.clamp(mic.live and mic.level or type(d.speaking) == "table" and d.speaking.level or 0, 0, 1)
    local ink = ink_of(d, mic, phase)
    return K.cell({ icon = glyph(mic, phase), filled = true, is = side * (0.3 + 0.14 * level), iink = ink, w = side, h = side, rad = side / 2, fill = ink, fa = 0.14 + 0.4 * level, go = on, label = label })
end

function C.glance()
    local d, r, mic, phase = docs()
    local memo, ready = mic.use == "record", d.ready ~= false
    local time = ""
    if memo then
        time = clock(recorded(r.recording or {}))
        if (r.recording or {}).since_ms then G.tick() end
    end
    return {
        icon = memo and "fiber_manual_record" or mic.live and "mic" or BUSY[phase] and "graphic_eq" or ready and "mic_none" or "mic_off", text = time, filled = mic.live or memo, ink = (mic.live or memo) and L.error or nil, dim = not ready,
        press = memo and go("voice.record.stop") or phase == "asking" and G.open("voice") or mic.live and go("voice.stop") or go("voice.listen", { mode = "dictate" }), middle = G.open("voice"),
        label = memo and tr("mod-voice.ui.glance.recording", { time = time }) or mic.live and tr("mod-voice.ui.mic.on") .. ", " .. word_of(d, phase) or tr(ready and "mod-voice.ui.glance.idle" or "mod-voice.ui.glance.setup"),
    }
end
function C.face(f)
    local d, r, mic, phase = docs()
    local rec = r.recording
    if phase ~= "asking" and (mic.use == "record" or phase == "idle" and rec) then
        rec = rec or {}
        f.icon, f.text = "fiber_manual_record", tr(rec.paused and "mod-voice.ui.rec.paused" or "mod-voice.ui.rec.on") .. "  " .. clock(recorded(rec))
        if rec.since_ms then G.tick() end
        return
    end
    local line = outcome(d, phase)
    f.icon = glyph(mic, phase)
    f.text = line ~= "" and line or BUSY[phase] and (d.heard or "") ~= "" and d.heard or speaks(d) and tr("mod-voice.ui.phase.speaking") or word_of(d, phase)
end
function C.tile()
    local d, _, mic, phase = docs()
    local memo = mic.use == "record"
    local line = memo and tr("mod-voice.ui.rec.on") or (mic.live or phase ~= "idle") and word_of(d, phase) or d.ready == false and d.reason and tr(d.reason) or tr("mod-voice.tile.idle")
    return {
        icon = "mic", label = tr("mod-voice.tile.label"), line = line, on = mic.live == true, page = G.open("voice"),
        press = memo and go("voice.record.stop") or mic.live and go("voice.stop") or function() D.after_close(go("voice.listen", { mode = "dictate" })) end,
    }
end
function C.peek()
    local d, _, mic, phase = docs()
    if not d.available then return {} end
    local out = { mic.live and tr("mod-voice.ui.mic.on") .. " · " .. word_of(d, phase) or word_of(d, phase) }
    local function add(t) if t and t ~= "" then out[#out + 1] = t end end
    add(d.reason and tr(d.reason))
    local last = (d.history or {})[1]
    if last then
        if (last.heard or "") ~= "" then add("“" .. K.cut(last.heard, 60) .. "”") end
        add(said(last.say))
    end
    local r = (d.setup or {}).recognizer or {}
    add(r.kind == "cloud" and tr("mod-voice.ui.peek.cloud", { host = r.host }) or tr("mod-voice.ui.peek.local", { model = r.model }))
    add(tr("mod-voice.ui.peek.how"))
    return out
end
-- The mark that stands on every screen while the microphone is on.
function C.always(on)
    local mic = on and G.own("voice").mic or {}
    local memo = mic.use == "record"
    fact.mic_live = mic.live and 1 or 0
    if mic.live then text.mic_glyph, text.mic_label = memo and "fiber_manual_record" or "mic", tr(memo and "mod-voice.ui.mic.recording" or "mod-voice.ui.mic.on") end
end

-- ── talking ─────────────────────────────────────────────────────────────

local MODES = { { "dictate", "mod-voice.ui.mode.dictate" }, { "command", "mod-voice.ui.mode.command" }, { "ask", "mod-voice.ui.mode.ask" } }
local function listen(mode) return go("voice.listen", { mode = mode, target = mode == "ask" and "ai" or "window" }) end
local function answer() return { K.space(), G.button("check", "mod-voice.ui.ask.yes", go("voice.confirm", { yes = true }), true), G.button("close", "mod-voice.ui.ask.no", go("voice.confirm", { yes = false })), K.space() } end
local function middle(cells)
    table.insert(cells, 1, K.space())
    cells[#cells + 1] = K.space()
    return cells
end
function C.expanded(s)
    local d, r, mic, phase = docs()
    local asking, rec = phase == "asking", r.recording
    local memo = rec and not asking
    local cells = { orb(d, 88) }
    if memo then
        if rec.since_ms then G.tick() end
        cells[2] = K.cell({ t = clock(recorded(rec)), ts = L.display, wt = L.bold, tink = L.error, sub = tr(rec.paused and "mod-voice.ui.rec.paused" or "mod-voice.ui.rec.on"), h = 88, grow = true })
        s:line(cells, { gap = L.lg })
    else
        local line = outcome(d, phase)
        cells[2] = K.text(asking and tr("mod-voice.ui.phase.asking") or word_of(d, phase), { ts = L.title, wt = L.bold, tink = phase == "failed" and L.error or L.fg, h = 88, grow = true })
        s:line(cells, { gap = L.lg })
        s:para(line, { tink = phase == "failed" and L.error or L.fg })
        if (d.heard or "") ~= "" then G.note(s, "“" .. d.heard .. "”", { lines = 3 }) end
        local host = (d.setup or {}).recognizer or {}
        if mic.live and host["local"] == false then s:para(tr("mod-voice.ui.cloud.sent", { host = host.host or "" }), { ts = L.caption, tink = L.warning }) end
        if not asking then
            s:line(G.tabs(MODES, d.mode or "dictate", function(mode)
                if mic.live then G.ask("voice", "voice.cancel", {}, listen(mode)) else listen(mode)() end
            end))
        end
    end
    if asking then return s:line(answer()) end
    local keys = {}
    if memo then
        keys[1] = G.button("stop_circle", "mod-voice.ui.rec.stop", go("voice.record.stop"), true)
        keys[2] = G.button("pause", rec.paused and "mod-voice.ui.rec.resume" or "mod-voice.ui.rec.pause", go("voice.record.pause"))
    else
        if mic.live then keys[1] = G.button("stop_circle", "mod-voice.ui.stop", go("voice.stop"), true) end
        keys[#keys + 1] = G.button("close", "mod-voice.ui.cancel", go("voice.cancel"))
    end
    keys[#keys + 1] = G.button("", "mod-voice.ui.open", G.open("voice"))
    s:flow(keys, { gap = L.sm })
end

local function talk(s, d, st)
    local _, _, mic, phase = docs()
    local live = mic.live and mic.use ~= "record"
    local mode = st.mode or d.mode or "dictate"
    s:line(middle({ orb(d, 112, live and go("voice.stop") or listen(mode), tr(live and "mod-voice.ui.talk.stop" or "mod-voice.ui.talk.start")) }))
    local line = outcome(d, phase)
    local word = phase == "asking" and line or phase == "idle" and not speaks(d) and tr("mod-voice.ui.talk.hint") or word_of(d, phase)
    s:line({ K.text(word, { w = s.w, al = 0.5 }) })
    if line ~= "" and phase ~= "asking" then s:para(line, { tink = phase == "failed" and L.error or L.fg }) end
    if (d.heard or "") ~= "" then G.note(s, "“" .. d.heard .. "”", { lines = 3 }) end
    if phase == "asking" then s:line(answer()) end
    s:line(middle(G.tabs(MODES, mode, function(m) G.put("voice", { mode = m }) end)))
    s:line({ K.text(tr("mod-voice.ui.mode." .. mode .. ".hint"), { ts = L.caption, tink = L.dim, w = s.w, al = 0.5 }) })
    if mode == "command" then
        local tries = {}
        for i, name in { "timer", "dnd", "open", "task", "search", "lock" } do tries[i] = K.cell({ t = "“" .. tr("mod-voice.ui.try." .. name) .. "”", ts = L.caption, tink = L.dim, fill = L.high, fa = 1, h = 24, hug = true }) end
        s:flow(tries, { gap = L.xs })
    end
    local turns = d.history or {}
    if #turns == 0 then return end
    s:head(tr("mod-voice.ui.history"))
    for i, t in turns do
        if i > 3 then break end
        local cells = {
            K.cell({ icon = t.mode == "command" and "record_voice_over" or t.mode == "ask" and "voice_chat" or "keyboard_voice", iink = L.dim, t = t.text or t.heard or "", ts = L.label, sub = said(t.say), h = 44, grow = true, fill = L.low, fa = 1 }),
            G.key("content_copy", "mod-voice.action.copy", go("voice.copy", { turn = t.id })),
        }
        if t.mode == "dictate" and (t.text or "") ~= "" then cells[3] = G.key("replay", "mod-voice.action.repeat", function() D.after_close(go("voice.repeat", { turn = t.id })) end) end
        s:line(cells)
    end
end

-- ── recordings ──────────────────────────────────────────────────────────

local function size(bytes)
    if bytes >= 1048576 then return ("%.1f %s"):format(bytes / 1048576, tr("mod-voice.ui.unit.mb")) end
    return ("%d %s"):format(math.max(math.round(bytes / 1024), 1), tr("mod-voice.ui.unit.kb"))
end
local function wave(s, peaks, done)
    local n, tall = #peaks, 30
    local step, out = s.w / n, {}
    for i, p in peaks do
        local h = math.max(p * tall, 2)
        out[i] = ('<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" rx="1" fill="%s"/>'):format((i - 1) * step, (tall - h) / 2, math.max(step - 1.5, 1), h, L.hex((i - 1) / n < done and L.accent or L.highest))
    end
    s:picture(K.svg(table.concat(out), math.ceil(s.w), tall), s.w, tall)
end
local function recording(s, doc, r, st)
    local playing = doc.playing and doc.playing.id == r.id and doc.playing or nil
    local runs = playing and playing.since_ms ~= nil
    if runs then D.tick(250) end
    local long = math.max(r.duration_ms or 0, 1)
    local when = G.short_day(G.day_of((r.created_ms or 0) / 1000)) .. ", " .. G.hhmm(r.created_ms or 0)
    local named = (r.title or "") ~= ""
    local meta = tr("mod-voice.ui.rec.meta", { when = named and when or "", length = playing and clock(played(playing)) .. " / " .. clock(long) or clock(long), size = size(r.bytes or 0) }):gsub("^ · ", "")
    local id = { id = r.id }
    s:ground(function()
        local cells = { G.key(runs and "pause" or "play_arrow", runs and "mod-voice.action.pause" or "mod-voice.action.play", runs and go("voice.pause") or go("voice.play", id), { side = 34 }) }
        if st.naming == r.id then
            cells[2] = G.field("voice", "title", "mod-voice.action.rename", function(words)
                G.ask("voice", "voice.rename", { id = r.id, title = words })
                G.put("voice", { naming = G.none })
            end)
        else cells[2] = K.cell({ t = named and r.title or when, wt = L.medium, sub = meta, h = 42, grow = true, pad = 0 }) end
        if (r.transcript or "") ~= "" then
            cells[#cells + 1] = G.key("content_copy", "mod-voice.action.copy_text", go("voice.copy_text", id))
            cells[#cells + 1] = G.key("smart_toy", "mod-voice.action.share", go("voice.share", id))
        elseif not r.transcribing then cells[#cells + 1] = G.key("subtitles", "mod-voice.action.transcribe", go("voice.transcribe", id)) end
        cells[#cells + 1] = G.key("edit", "mod-voice.action.rename", function()
            G.state("voice").title = named and r.title or nil
            G.put("voice", { naming = r.id })
            H.set({ writing = "voice.title" })
        end)
        cells[#cells + 1] = G.key("delete", "mod-voice.action.delete", G.putting("voice", { dropping = r.id }))
        s:line(cells, { gap = 4 })
        if #(r.peaks or {}) > 0 then
            wave(s, r.peaks, playing and played(playing) / long or -1)
            s:line({ K.slider(playing and played(playing) / long or 0, function(v, done) if done then G.ask("voice", "voice.play", { id = r.id, from_ms = math.round(v * long) }) end end, { h = 18, thick = 3, label = tr("mod-voice.action.play") }) })
        end
        if r.transcribing then G.note(s, tr("mod-voice.ui.rec.transcribing")) elseif (r.transcript or "") ~= "" then G.note(s, r.transcript, { lines = 6 }) end
        if st.dropping == r.id then
            G.sure(s, tr("mod-voice.ui.rec.delete_ask"), tr("mod-voice.action.delete"), tr("mod-voice.ui.cancel"), go("voice.delete", id), G.putting("voice", { dropping = G.none }))
        end
    end, L.low)
    s:gapped(10)
end
local function recordings(s, d, st)
    local doc = G.own("voice.recordings")
    local rec = doc.recording
    if rec and rec.since_ms then G.tick() end
    local name = tr(rec and "mod-voice.ui.rec.stop" or "mod-voice.ui.rec.start")
    local cells = {
        K.cell({ icon = rec and "stop" or "fiber_manual_record", filled = true, iink = L.error, is = 28, w = 56, h = 56, rad = 28, fill = L.error, fa = 0.16, go = go("voice.record"), label = name }),
        K.cell({ t = rec and clock(recorded(rec)) or name, ts = L.title, wt = L.medium, sub = not rec and tr("mod-voice.ui.rec.hint") or nil, h = 56, grow = true }),
    }
    if rec then cells[3] = G.button(rec.paused and "fiber_manual_record" or "pause", rec.paused and "mod-voice.ui.rec.resume" or "mod-voice.ui.rec.pause", go("voice.record.pause")) end
    s:line(cells)
    if rec then s:line({ K.meter((d.mic or {}).level or 0, { ink = L.error }) }) end
    s:gapped(6)
    local list = doc.list or {}
    if #list == 0 and not rec then return s:empty("graphic_eq", tr("mod-voice.ui.rec.empty")) end
    for _, r in list do recording(s, doc, r, st) end
    if #list > 0 then
        local n, days = doc.count or #list, doc.keep_days or 0
        G.note(s, tr("mod-voice.ui.rec.footer" .. (n == 1 and ".one" or "") .. (days > 0 and ".keep" or ""), { n = n, size = size(doc.total_bytes or 0), days = days }), { ts = L.caption })
    end
end

-- ── what it needs ───────────────────────────────────────────────────────

local function status(s, name, ok, line)
    s:line({ K.icon(ok and "check_circle" or "error", { filled = true, iink = ok and L.success or L.warning, h = 22 }), K.text(tr(name), { wt = L.medium, h = 22, grow = true }) })
    s:para(line, { ts = L.caption, tink = L.dim, x = L.icon + L.sm })
end
local function setup(s, d, st)
    local set = d.setup or {}
    local r, models = set.recognizer or {}, d.models or {}
    local LINE = {
        no_program = function() return tr("mod-voice.error.no_whisper") end, failed = function() return tr(r.reason or "mod-voice.error.fetch") end,
        fetching = function() return tr("mod-voice.ui.setup.fetching", { model = r.model, pct = r.progress or 0 }) end, no_model = function() return tr("mod-voice.ui.setup.no_model", { model = r.model, mb = r.mb or 0 }) end,
    }
    local line = r.kind == "cloud" and tr("mod-voice.ui.setup.cloud", { host = r.host }) or (LINE[r.state] or function() return tr("mod-voice.ui.setup.local", { model = r.model or "" }) end)()
    status(s, "mod-voice.ui.setup.recognizer", r.state == "ready", line)
    local want = st.want
    if want then
        local mb = 0
        for _, m in models do if m.id == want.name then mb = m.mb end end
        local question = want.kind == "voice" and tr("mod-voice.ui.setup.consent_voice", { voice = want.name }) or tr("mod-voice.ui.setup.consent", { model = want.name, mb = mb })
        G.sure(s, question, tr("mod-voice.ui.setup.download"), tr("mod-voice.ui.setup.not_now"), function()
            G.ask("voice", "voice.fetch", want)
            G.put("voice", { want = G.none })
        end, G.putting("voice", { want = G.none }))
    end
    if r.kind ~= "cloud" then
        for _, m in models do
            local words = ("%s  ·  %d %s"):format(m.id, m.mb or 0, tr("mod-voice.ui.unit.mb"))
            if m.english then words ..= "  ·  " .. tr("mod-voice.ui.setup.english") end
            if m.progress then words ..= ("  ·  %d %%"):format(m.progress) end
            local of = { kind = "model", name = m.id }
            local cells = { K.text(words, { ts = L.label, tink = m.active and L.fg or L.dim, h = 34, grow = true }) }
            if m.progress then cells[2] = G.button("close", "mod-voice.ui.cancel", go("voice.fetch.cancel", of))
            elseif m.active and m.have then cells[2] = K.cell({ icon = "check", iink = L.accent, t = tr("mod-voice.ui.setup.in_use"), ts = L.label, hug = true, h = 34 })
            elseif m.have then
                cells[2] = G.button("", "mod-voice.ui.setup.use", go("voice.model", { name = m.id }))
                cells[3] = G.key("delete", "mod-voice.ui.setup.remove", go("voice.forget", of))
            else cells[2] = G.button("download", "mod-voice.ui.setup.get", G.putting("voice", { want = of })) end
            s:line(cells)
        end
    end
    local sp = set.speech or {}
    local lacks = sp.state == "no_voice" or sp.state == "failed"
    status(s, "mod-voice.ui.setup.speech", sp.state == "ready", sp.state == "no_program" and tr("mod-voice.error.no_piper") or sp.state == "fetching" and tr("mod-voice.ui.setup.fetching", { model = sp.voice, pct = sp.progress or 0 })
        or tr(lacks and "mod-voice.ui.setup.no_voice" or "mod-voice.ui.setup.voice", { voice = sp.voice or "" }))
    if lacks then s:line({ G.button("download", "mod-voice.ui.setup.get_voice", G.putting("voice", { want = { kind = "voice", name = sp.voice } })) }) end
    local typing = (set.typing or {}).state or "ready"
    status(s, "mod-voice.ui.setup.typing", typing == "ready", tr("mod-voice.ui.setup.typing." .. typing))
    local m = set.microphone or {}
    local name, state = m.name or "", m.state or "unknown"
    if name == "" then state = state == "ready" and "unknown" or state == "muted" and "none" or state end
    status(s, "mod-voice.ui.setup.microphone", state == "ready" or state == "unknown", tr("mod-voice.ui.setup.mic." .. state, { name = name }))
    G.note(s, tr("mod-voice.ui.setup.privacy"), { ts = L.caption, lines = 6 })
    s:line({ G.button("settings", "mod-voice.ui.setup.settings", G.settings("mods.voice.language")) })
end

local TABS = { { "talk", "mod-voice.ui.tab.talk" }, { "recordings", "mod-voice.ui.tab.recordings" }, { "setup", "mod-voice.ui.tab.setup" } }
function C.panel(s)
    local d, st = G.own("voice"), G.state("voice")
    if not d.available then return G.note(s, tr("mod-voice.ui.loading")) end
    -- (an action that names a tab opens it there; the first look at a voice that is not set up is its setup)
    local asked = (d.tab or {}).n or 0
    if st.asked ~= asked then
        local named = false
        for _, t in TABS do if t[1] == (d.tab or {}).name then st.tab, named = t[1], true end end
        if not named and st.asked == nil and d.ready == false and not (d.mic or {}).live then st.tab = "setup" end
        st.asked = asked
    end
    local tab = st.tab or "talk"
    s:line(G.tabs(TABS, tab, function(t) G.put("voice", { tab = t }) end))
    s:gapped(L.sm)
    if tab == "recordings" then recordings(s, d, st) elseif tab == "setup" then setup(s, d, st) else talk(s, d, st) end
end
return C
