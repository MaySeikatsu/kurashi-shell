-- Rules: when this, do that. The daemon reads and runs them; here they are read as sentences and written in its words.
local G = require("ui/mods")
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local tr = D.tr
local C = { width = 640 }

local function t(part, values) return tr("mod-automations-ui." .. part, values) end
local function go(action, args) return G.go("automations", action, args) end

local function status(d)
    if d.paused then return t("head.paused") end
    local c = d.counts or {}
    return t("head.counts", { rules = c.rules or 0, on = c.on or 0, today = c.today or 0 })
end
function C.glance()
    local d = G.own("automations")
    local asking, on = #(d.asking or {}), (d.counts or {}).on or 0
    return {
        icon = asking > 0 and "help" or d.paused and "pause_circle" or "bolt", text = asking > 0 and tostring(asking) or not d.paused and on > 0 and tostring(on) or "", ink = asking > 0 and L.warning or nil, dim = asking == 0 and (d.paused == true or on == 0),
        press = G.open("automations"), label = t("glance.name") .. ", " .. status(d) .. (asking > 0 and ", " .. t("glance.asking", { n = asking }) or ""),
    }
end
local function since(ms)
    if (ms or 0) <= 0 then return "" end
    local m = math.round(math.max(D.now() - ms, 0) / 60000)
    if m == 0 then return t("ago.now") end
    if m < 60 then return t("ago.min", { n = m }) end
    if m < 1440 then return t("ago.h", { n = math.round(m / 60) }) end
    return t("ago.d", { n = math.round(m / 1440) })
end

-- ── a rule as a sentence ────────────────────────────────────────────────

local DAYS = { "mon", "tue", "wed", "thu", "fri", "sat", "sun" }
local MONTHS = { "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec" }
local function plain(v) return v == nil and "" or type(v) == "number" and v == math.floor(v) and ("%d"):format(v) or tostring(v) end
local function fact_of(f)
    local kind, value = f.kind or "", plain(f.value)
    if kind == "time" then value = f.to and plain(f["from"]) .. "–" .. plain(f.to) or plain(f["from"])
    elseif kind == "weekday" or kind == "month" then
        local names = {}
        for _, n in f.days or {} do names[#names + 1] = t("short." .. ((kind == "month" and MONTHS or DAYS)[n] or "mon")) end
        value = table.concat(names, ", ")
    elseif kind == "pomodoro" then value = t("phase." .. value)
    elseif kind == "doc" then value = plain(f.doc) .. " " .. plain(f.path) .. (f.op and " " .. f.op .. " " .. value or "")
    elseif value == "" then value = t("sentence.nothing") end
    local values = { value = value, op = f.op or "", n = plain(f.n) }
    local no = "mod-automations-ui.fact." .. kind .. ".not_words"
    if f["not"] and D.has_word(no) then return tr(no, values) end
    local s = t("fact." .. kind .. ".words", values)
    return f["not"] and t("fact.not", { fact = s }) or s
end
local function facts(part, words)
    if not part or part.editable == false then return words or "" end
    local out = {}
    for i, f in part.facts or {} do out[i] = fact_of(f) end
    return table.concat(out, t(part.join == "or" and "join.or_words" or "join.and_words"))
end
local function steps(list, labels)
    local out = {}
    for i, s in list or {} do
        if s.kind == "wait" then out[i] = t("step.wait.words", { n = s.secs or 0 })
        elseif s.kind == "launch" then out[i] = t("step.launch.words", { app = ((s.app or ""):gsub("%.desktop$", "")) }) .. ((s.on or "") ~= "" and t("step.launch.on", { output = s.on }) or "")
        else
            local args = {}
            for _, v in s.args or {} do args[#args + 1] = type(v) == "boolean" and t(v and "on" or "off") or plain(v) end
            local words = labels[s.action or ""] and tr(labels[s.action]) or s.action or ""
            out[i] = #args > 0 and words .. " (" .. table.concat(args, ", ") .. ")" or words
        end
    end
    return table.concat(out, t("sentence.then_join"))
end
local function sentence(r, labels)
    local parts, words = r.parts or {}, r.text or {}
    local function some(s) return s == "" and t("sentence.nothing") or s end
    local only, last = facts(parts.only_if, words.only_if), steps(parts["else"], labels)
    return t("sentence.when", { facts = some(facts(parts.when, words.when)) }) .. (only ~= "" and t("sentence.only_if", { facts = only }) or "")
        .. t("sentence.then", { steps = some(steps(parts["then"], labels)) }) .. (last ~= "" and t("sentence.else", { steps = last }) or "")
end

-- ── the editor ──────────────────────────────────────────────────────────

local function draft(r)
    if not r then return { id = "", name = "", enabled = true, ask = false, when = "", only_if = "", ["then"] = "", ["else"] = "" } end
    local x = r.text or {}
    return { id = r.id, name = r.name, enabled = r.enabled, ask = r.ask == true, ask_forced = r.ask_forced == true, when = x.when or "", only_if = x.only_if or "", ["then"] = x["then"] or "", ["else"] = x["else"] or "" }
end
local late
local function look_over()
    if late then cancel(late) end
    late = after(250, function()
        late = nil
        local st = G.state("automations")
        if not st.draft then return end
        D.act("automations.preview", { rule = st.draft }, function(ok, got) if ok then G.put("automations", { seen = got.data or got }) end end)
    end)
end
local function edit(r)
    return function()
        G.put("automations", { draft = draft(r), seen = G.none, dropping = G.none, said = G.none })
        look_over()
    end
end
function C.back()
    if not G.state("automations").draft then return false end
    G.put("automations", { draft = G.none })
    return true
end
local HINT = { when = "app steam and not app discord", only_if = "time 22:00-07:00", ["then"] = "launch discord.desktop; wait 5; wallpaper.next", ["else"] = 'notify.dnd {"on":false}' }
local function editor(s, d, st)
    local seen = st.seen or {}
    local bad = seen.ok == false
    s:title(d.id == "" and t("rules.new") or t("rules.edit", { name = d.name or "" }))
    for _, part in { "name", "when", "only_if", "then", "else" } do
        s:line({ K.text(t("editor." .. part), { ts = L.label, wt = L.medium, h = 20 }) })
        s:line({ K.field({
            key = "automations." .. part, hint = HINT[part] or t("editor.name_hint"), value = d[part] or "", done = function() H.set({}) end,
            typed = function(words)
                d[part] = words
                look_over()
            end,
        }) })
        if part ~= "name" then
            local p = seen.problem or {}
            if bad and p.field == part then s:para(tr(p.key, { at = p.at or "" }), { ts = L.caption, tink = L.error })
            else G.note(s, t("editor." .. part .. "_help"), { ts = L.caption, lines = 3 }) end
        end
    end
    local kinds = {}
    for _, f in G.own("automations.editor").facts or {} do if (f.kind or "") ~= "" then kinds[#kinds + 1] = f.kind end end
    if #kinds > 0 then G.note(s, t("editor.fact_kind") .. ": " .. table.concat(kinds, ", "), { ts = L.caption }) end
    local forced = d.ask_forced == true
    local ask = d.ask or forced
    s:line({ G.check(ask, t("editor.ask"), function()
        d.ask = not ask
        H.set({})
    end, forced), K.cell({ t = t("editor.ask"), ts = L.label, sub = t(forced and "editor.ask_forced" or "editor.ask_help"), h = 40, grow = true }) })
    local back = G.putting("automations", { draft = G.none })
    local function told(action, args, on)
        return function()
            D.act(action, args, function(ok, got)
                if ok then on() else G.put("automations", { said = H.refusal(got, "mod-automations.error.write") }) end
            end)
        end
    end
    local save = G.button("save", "mod-automations-ui.editor.save", told("automations.save", { rule = d }, back), true)
    save.off = bad
    local keys = { save }
    if d.id ~= "" then
        keys[2] = G.button("play_arrow", "mod-automations-ui.editor.test", told("automations.run", { rule = d.id }, G.putting("automations", { said = t("editor.tested") })))
        keys[3] = G.button("delete", st.dropping and "mod-automations-ui.editor.delete_sure" or "mod-automations-ui.editor.delete", st.dropping and told("automations.delete", { rule = d.id }, back) or G.putting("automations", { dropping = true }))
    end
    keys[#keys + 1] = G.button("", "mod-automations-ui.editor.cancel", back)
    s:flow(keys, { gap = L.sm })
    G.note(s, st.said or "")
end

-- ── the rules, and what they did ────────────────────────────────────────

local TROUBLE = { inert = true, held = true, waiting = true }
local function rules(s, d)
    local labels, list = d.labels or {}, d.rules or {}
    s:line({ G.button("add", "mod-automations-ui.rules.new", edit(nil)) })
    s:gapped(6)
    for _, r in list do
        local on, trouble = r.enabled == true, TROUBLE[r.state or ""]
        local words = t("state." .. r.state)
        if trouble and r.reason then words ..= " — " .. tr(r.reason, { what = r.detail or "" }) end
        if r.ask or r.ask_forced then words ..= " · " .. t("rules.asks") end
        if (r.last or {}).outcome then words ..= " · " .. t("rules.last", { outcome = t("outcome." .. r.last.outcome), ago = since(r.last.at_ms) }) end
        if (r.today or 0) > 0 then words ..= " · " .. t("rules.today", { n = r.today }) end
        s:ground(function()
            local cells = { G.check(on, t(on and "rules.switch_off" or "rules.switch_on", { name = r.name }), go("automations.toggle", { rule = r.id, on = not on })), K.text(r.name, { wt = L.medium, tink = on and L.fg or L.dim, h = 28, grow = true }) }
            if r.state == "held" then cells[3] = G.key("resume", "mod-automations-ui.rules.resume", go("automations.resume", { rule = r.id })) end
            cells[#cells + 1] = G.key("play_arrow", t("rules.test", { name = r.name }), go("automations.run", { rule = r.id }))
            cells[#cells + 1] = G.key("edit", t("rules.edit", { name = r.name }), edit(r))
            s:line(cells)
            s:para(sentence(r, labels), { ts = L.label, tink = on and L.fg or L.dim })
            s:para(words, { ts = L.caption, tink = trouble and L.warning or L.dim, lines = 3 })
        end, L.low)
        s:gapped(12)
    end
    if #list == 0 then
        G.note(s, t("rules.empty"))
        for _, p in d.presets or {} do
            local name = tr(p.name)
            s:line({
                K.cell({ icon = p.icon or "bolt", iink = L.accent, t = name, wt = L.medium, sub = tr(p.name .. ".help"), h = 48, grow = true, fill = L.low, fa = 1 }),
                K.button(t("rules.add_preset"), go("automations.preset", { preset = p.id }), { icon = "add", h = 32, ts = L.label, label = t("rules.add_preset_a11y", { name = name }) }),
            })
        end
    end
    -- What the shell's own settings do by themselves, written the same way.
    local first = true
    local function say(w) return w and w.key and tr(w.key, w.args) or "" end
    for _, r in D.doc("runtime.automatic").rules or {} do
        if r.on then
            if first then s:head(tr("automatic.title")) end
            first = false
            local then_ = say(r["then"])
            if not r["then"] then
                local out = {}
                for i, x in r.steps or {} do out[i] = say(x) end
                then_ = table.concat(out, ", ")
            end
            local til, unless = say(r["until"]), say(r.unless)
            s:para(say(r.when) .. ", " .. then_ .. (til ~= "" and " " .. til or "") .. (unless ~= "" and " (" .. unless .. ")" or ""), { ts = L.label })
            s:line({
                K.cell({ icon = r.icon or "settings", iink = L.dim, t = tr("automatic.made_by", { setting = tr("automatic.rule." .. r.id) .. " › " .. tr("config." .. (r.setting or "") .. ".label") }), ts = L.caption, tink = L.dim, h = 24, pad = 0, grow = true }),
                G.key("settings", "automatic.edit", G.settings(r.setting), { side = 24 }),
            })
        end
    end
end
local BAD = { failed = true, loop = true, held = true, inert = true }
local function log_of(s, d)
    local following, list = d.following or {}, d.log or {}
    local top = { K.text(#following > 0 and t("log.following", { docs = table.concat(following, ", ") }) or t("log.following_none"), { ts = L.caption, tink = L.dim, h = 32, grow = true }) }
    if #list > 0 then top[2] = G.button("delete_sweep", "mod-automations-ui.log.clear", go("automations.clear_log")) end
    s:line(top)
    if #list == 0 then return G.note(s, t("log.empty")) end
    for i, e in list do
        if i > 24 then break end
        s:para(t("log.line", { name = e.name or e.rule, outcome = t("outcome." .. e.outcome), kind = t("kind." .. e.kind), ago = since(e.at_ms) }), { ts = L.label, tink = BAD[e.outcome] and L.error or L.fg, lines = 2 })
        local c = e.cause or {}
        local why = (c.kind or "") == "" and "" or c.kind == "change" and (#(c.by or {}) > 0 and t("cause.by", { rules = table.concat(c.by, " → ") }) or t("cause.change", { doc = c.doc or "" })) or t("cause." .. c.kind)
        if (e.detail or "") ~= "" then
            local key, what = e.detail:match("^([^:]*):?(.*)$")
            why ..= " · " .. tr(key, { what = what })
        end
        G.note(s, why, { ts = L.caption })
        for _, x in e.steps or {} do s:para((x.ok and "✓ " or "✗ ") .. (x.text or "") .. (x.error and " — " .. tr(x.error) or ""), { ts = L.caption, tink = x.ok and L.dim or L.error, x = 12, lines = 2 }) end
        s:gapped(4)
    end
end

function C.panel(s)
    local d, st = G.own("automations"), G.state("automations")
    if not d.available then return G.note(s, t("loading")) end
    local ask = d.editor_ask or {}
    if st.asked ~= (ask.n or 0) then
        st.asked = ask.n or 0
        if st.asked > 0 and D.now() - (ask.at_ms or 0) < 8000 then
            local found
            for _, r in d.rules or {} do if r.id == ask.rule then found = r end end
            st.draft = draft(found)
            look_over()
        end
    end
    if st.draft then return editor(s, st.draft, st) end
    local paused = d.paused == true
    s:title(tr("mod-automations.name"), nil, G.button(paused and "play_arrow" or "pause", paused and "mod-automations-ui.head.resume_all" or "mod-automations-ui.head.pause_all", go("automations.pause", { on = not paused })))
    s:para(status(d), { ts = L.label, tink = paused and L.warning or L.dim })
    for _, a in d.asking or {} do
        G.sure(s, t("ask.line", { name = a.name or a.rule }), tr("mod-automations.ask.run"), tr("mod-automations.ask.skip"), go("automations.answer", { run = a.run, yes = true }), go("automations.answer", { run = a.run, yes = false }))
    end
    local tab = st.tab or "rules"
    s:line(G.tabs({ { "rules", "mod-automations-ui.tab.rules" }, { "log", "mod-automations-ui.tab.log" } }, tab, function(x) G.put("automations", { tab = x }) end))
    s:gapped(L.sm)
    if tab == "log" then log_of(s, d) else rules(s, d) end
end
return C
