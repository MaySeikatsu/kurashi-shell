-- What polkit asks, in the middle of the screen (docs/ux/polkit.md of the main shell). The bridge holds the agent; the daemon
-- learns only that a dialog is up, so the island and the cards keep out of its way.
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local S = require("ui/screens")
local A = require("ui/cards")
local tr = D.tr

local PANEL = "ask:@polkit"
local now = nil   -- { request, output, prompt, echo, busy, wrong, failed, info }

D.told.polkit = function(m)
    if m.polkit == "asked" then
        now = { request = m, output = S.focused(), prompt = "", busy = true, wrong = 0 }
        D.act("ui.polkit", { active = true })
    elseif not now then return
    elseif m.polkit == "prompt" then now.prompt, now.echo, now.busy = m.text or "", m.echo == true, false
    elseif m.polkit == "info" then now.info = m
    elseif m.polkit == "failed" then
        now.failed = true
        now.wrong += 1
    else
        now = nil
        text.ask_secret = ""
        D.act("ui.polkit", { active = false })
    end
    H.set({})
end

local function answer(words)
    if not now or now.busy or words == "" then return end
    now.busy, now.failed, now.info = true, false, nil
    D.polkit("answer", { secret = words })
    text.ask_secret, text.ask_card = "", ""
    H.set({})
end

local function card(s)
    local r = now.request
    s:gapped(L.xs)
    s:line({ K.space(), K.cell({ icon = "lock", filled = true, is = 26, iink = L.accent, w = 48, h = 48, fill = L.high, fa = 1, rad = math.min(24, L.r_full) }), K.space() })
    s:line({ K.text(tr("polkit.title"), { ts = L.title + 2, wt = L.bold, w = s.w, al = 0.5 }) })
    local message = (r.message or ""):gsub("%s+$", ""):gsub("%.$", "")
    if K.wide(message, L.body) < s.w then s:line({ K.text(message, { w = s.w, al = 0.5, h = 24 }) }) else s:para(message, { lines = 6 }) end
    local users = r.users or {}
    if #users < 2 then s:line({ K.text(tr("polkit.as", { user = users[1] or "" }), { ts = L.label, tink = L.dim, w = s.w, al = 0.5, h = 20 }) })
    else
        s:line({ K.text(tr("polkit.identity"), { ts = L.caption, tink = L.dim, w = s.w, al = 0.5, h = 18 }) })
        local chips = { K.space() }
        for i, user in users do
            if i <= 9 then chips[#chips + 1] = K.chip(user, i == (r.chosen or 0) + 1, function()
                r.chosen = i - 1
                D.polkit("choose", { user = i - 1 })
                H.set({})
            end) end
        end
        chips[#chips + 1] = K.space()
        s:line(chips)
    end
    s:gapped(L.xs)
    local prompt = now.prompt:gsub("[%s:]+$", "")
    prompt = prompt == "" and now.echo and tr("polkit.response") or (prompt == "" or prompt == "Password") and tr("polkit.password") or prompt
    if now.busy then s:line({ K.cell({ icon = "key", iink = L.dim, t = "", fill = L.field_bg, fa = 1, h = 44, grow = true, off = true, label = prompt }) })
    else
        -- (another try is another field: empty, and written in at once)
        s:line({ K.field({ key = "polkit" .. now.wrong, hint = prompt, icon = "key", secret = not now.echo, always = true, h = 44, done = answer }) })
    end
    local says, bad = "", false
    if now.failed then says, bad = tr("polkit.failed"), true
    elseif now.busy then says = tr("polkit.checking")
    elseif now.info then says, bad = now.info.text or "", now.info.error == true end
    s:para(says ~= "" and says or " ", { ts = L.label, tink = bad and L.error or L.dim, lines = 3 })
    s:line({ K.space(), K.button(tr("polkit.cancel"), function() D.polkit("cancel") end), K.button(tr("polkit.authenticate"), function() K.submit(0) end, { primary = true, off = now.busy }) })
    s:line({ K.text(r.action or "", { ts = L.caption, tink = L.mix(L.popup_bg, L.dim, 0.8), h = 18, w = s.w, al = 0 }) })
end

-- It stands before every other question, and a press beside it is no answer.
local modal, ask, dismiss, first = A.modal, A.menus.ask, A.dismiss, K.first_key
A.modal = function()
    H.of()
    if now then return { panel = PANEL, face = "", tray = "", output = now.output, firm = true } end
    return modal()
end
A.menus.ask = function(open)
    if open.panel == PANEL then return 420, card end
    return ask(open)
end
A.dismiss = function(panel)
    if panel == PANEL then D.polkit("cancel") else dismiss(panel) end
end
K.first_key = function(name)
    if now then return false end
    return first(name)
end
