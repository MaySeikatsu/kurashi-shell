-- Talk with a model: the conversation, the ones kept, and which model answers.
local G = require("ui/mods")
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local tr = D.tr
local C = { width = 560 }

local function provider(id) return tr("mods.ai.provider." .. ((id or "") == "" and "ollama" or id)) end
local function why(key, detail, p)
    detail = detail or ""
    local words = tr(key, { url = p.url or "", provider = provider(p.id), key = detail ~= "" and detail or p.key or "" })
    if detail == "" or key == "mod-ai.error.no_key" then return words end
    return words .. "\n" .. detail
end

local function blocks(s, list, message)
    local st = G.state("ai")
    for i, b in list or {} do
        if b.kind == "code" then
            s:ground(function()
                local top = { K.text((b.lang or "") ~= "" and b.lang or tr("mod-ai.code"), { ts = L.caption, tink = L.dim, h = 22, grow = true }) }
                if message >= 0 then top[2] = G.key("content_copy", "mod-ai.a11y.copy_code", G.go("ai", "ai.copy", { message = message, block = i - 1 }), { side = 24 }) end
                s:line(top)
                s:para(b.text, { ts = L.label, family = L.mono, lines = 200 })
            end, L.low)
        elseif b.kind == "think" then
            local id = message .. "/" .. i
            local open = (st.open or {})[id]
            s:line({ K.cell({ t = (open and "▾ " or "▸ ") .. tr(b.open and "mod-ai.thinking" or "mod-ai.thought"), ts = L.label, tink = L.dim, h = 24, pad = 0, grow = true, go = function()
                st.open = st.open or {}
                st.open[id] = not open or nil
                H.set({})
            end }) })
            s:para(b.text, { ts = L.label, tink = L.dim, x = 12, lines = open and 400 or 2 })
        else s:para(b.text, { md = true, lines = 400 }) end
    end
end

local function models(s, d)
    local p = d.provider
    local ollama = p.id == "ollama"
    local m = d.models or {}
    local list = m.list or {}
    if m.state == "error" then return s:para(why(m.reason or "mod-ai.error.provider", m.detail, p), { ts = L.label, tink = L.dim, lines = 6 }) end
    if m.state ~= "ready" then return G.note(s, tr("mod-ai.models.loading")) end
    if #list == 0 then return G.note(s, tr(ollama and "mod-ai.error.no_models" or "mod-ai.models.empty")) end
    local function line(id, name, detail, lit)
        s:add(K.item({ t = name, value = detail, on = lit, go = function()
            G.ask("ai", "ai.model", { model = id })
            G.put("ai", { picking = G.none })
        end }))
    end
    if ollama then line("", tr("mod-ai.models.auto"), "", p.auto == true) end
    for _, one in list do line(one.id, one.id, one.detail or "", not p.auto and p.model == one.id) end
end

local function conversations(s, d)
    local list = d.conversations or {}
    if #list == 0 then return s:empty("history", tr(d.saving == false and "mod-ai.history.off" or "mod-ai.history.empty")) end
    for _, c in list do
        local at = c.updated or 0
        local day = G.day_of(at)
        s:line({
            K.item({ t = c.title or "", value = day == G.today() and G.hhmm(at * 1000) or G.short_day(day), on = (d.current or {}).id == c.id, grow = true, go = function()
                G.ask("ai", "ai.open", { id = c.id })
                G.put("ai", { history = G.none })
            end }),
            G.key("delete", tr("mod-ai.a11y.delete", { title = c.title or "" }), G.go("ai", "ai.delete", { id = c.id })),
        })
    end
end

local function conversation(s, d)
    local p, list, reply = d.provider, (d.current or {}).messages or {}, d.reply
    if #list == 0 and not reply then
        s:empty("auto_awesome", tr("mod-ai.empty.title"))
        G.note(s, tr(p["local"] == false and "mod-ai.empty.cloud" or "mod-ai.empty.local", { provider = provider(p.id) }), { lines = 3 })
        if p.state == "error" then
            s:para(why(p.reason or "mod-ai.error.provider", p.detail, p), { ts = L.label, tink = L.error })
            s:line({ G.button("", "mod-ai.check", G.go("ai", "ai.models")) })
        end
        if d.saving == false then G.note(s, tr("mod-ai.history.off"), { ts = L.caption }) end
        return
    end
    -- The latest stand; the ones before them come with a press: a long talk does not fit in one card's rows.
    local st = G.state("ai")
    local first = st.all and 1 or math.max(#list - 5, 1)
    if first > 1 then s:line({ K.space(), G.key("expand_less", "mod-ai.history", G.putting("ai", { all = true })), K.space() }) end
    for i = first, #list do
        local m = list[i]
        if m.role == "user" then
            s:ground(function() s:para(m.text, { lines = 100 }) end, L.selected)
        else
            blocks(s, m.blocks, i - 1)
            if m.error then s:para(why(m.error, m.detail, p), { ts = L.label, tink = L.error, lines = 6 }) end
            local foot = {}
            if m.stopped then foot[1] = K.text(tr("mod-ai.stopped"), { ts = L.caption, tink = L.dim }) end
            foot[#foot + 1] = K.text(m.model or "", { ts = L.caption, tink = L.dim, grow = true })
            if #(m.blocks or {}) > 0 then foot[#foot + 1] = G.key("content_copy", "mod-ai.copy", G.go("ai", "ai.copy", { message = i - 1 }), { side = 26 }) end
            if i == #list and not d.busy then foot[#foot + 1] = G.key("refresh", m.error and "mod-ai.retry" or "mod-ai.regenerate", G.go("ai", "ai.regenerate"), { side = 26 }) end
            s:line(foot)
        end
    end
    if reply then
        if reply.waiting then G.note(s, tr("mod-ai.thinking")) end
        blocks(s, reply.blocks, -1)
    end
end

function C.panel(s)
    local d, st = G.own("ai"), G.state("ai")
    local p = d.provider
    if not p then return G.note(s, tr("mod-ai.loading")) end
    local messages = (d.current or {}).messages or {}
    local title = st.history and tr("mod-ai.history") or (d.current or {}).title or tr("mod-ai.new_chat")
    local top = { G.key("history", "mod-ai.a11y.history", function() G.put("ai", { history = not st.history or G.none, picking = G.none }) end) }
    if not d.busy and (#messages > 0 or st.history) then
        top[2] = G.key("edit_square", "mod-ai.a11y.new", function()
            G.ask("ai", "ai.new")
            G.put("ai", { history = G.none, all = G.none })
        end)
    end
    s:title(title, nil, table.unpack(top))
    local model = (p.model or "") ~= "" and p.model or tr(p.id == "ollama" and "mod-ai.model.auto" or "mod-ai.model.none")
    s:line({ K.button(provider(p.id) .. " · " .. model, function()
        if not st.picking then G.ask("ai", "ai.models") end
        G.put("ai", { picking = not st.picking or G.none })
    end, { icon = p["local"] == false and "cloud" or "computer", ts = L.label, h = 30, label = tr("mod-ai.a11y.model", { model = model }) }) })
    if (p.key or "") ~= "" then G.note(s, tr("mod-ai.key_from", { key = p.key }), { ts = L.caption }) end
    if st.picking then models(s, d) end
    s:gapped(L.sm)
    if st.history then return conversations(s, d) end
    conversation(s, d)
    s:gapped(L.sm)
    s:line({
        G.field("ai", "input", "mod-ai.input.hint", function(words)
            if d.busy then return end
            G.ask("ai", "ai.ask", { text = words })
        end, { hint_of = { provider = provider(p.id) }, always = true }),
        d.busy and G.key("stop_circle", "mod-ai.stop", G.go("ai", "ai.stop"), { side = 36 }) or G.key("arrow_upward", "mod-ai.send", function() K.submit(s.n) end, { side = 36 }),
    })
end
return C
