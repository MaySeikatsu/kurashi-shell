-- The lock screen's words. The daemon holds the state and asks PAM; only its `locked: false` ends the lock, so a daemon that
-- is lost, or a document that is not there, leaves it as it is.
local D = require("ui/daemon")
local L = require("ui/look")
local tr = D.tr
local U = {}

local held, over, of = false, 0, 0
local function answer(words)
    text.ask_lock, text.ask_echo = "", ""
    if held and words ~= "" then D.intent("lock.submit", words) end
end
local function write() focus(fact["lock.echo"] == 1 and "ask_echo" or "ask_lock") end

local function long_day(clock)
    local y, m, d = (clock.date or ""):match("^(%d+)-(%d+)-(%d+)$")
    local weekday = clock.weekday or ""
    if not y then return weekday end
    local day
    if D.locale():sub(1, 2) == "ja" then day = ("%d月%d日"):format(tonumber(m), tonumber(d))
    else day = os.date("!%d %B", os.time({ year = tonumber(y), month = tonumber(m), day = tonumber(d), hour = 12 })):gsub("^0", "") end
    return weekday ~= "" and weekday .. ", " .. day or day
end

D.view("lock", function()
    local d = D.doc("runtime.lock")
    if d.locked == nil and not held then return end
    if d.locked == false then
        if held then
            held = false
            text.ask_lock, text.ask_echo = "", ""
            fact.locked = 0
            focus()
        end
        return
    end
    local new = not held
    held = true
    local clock = D.doc("svc.clock")
    text.lock_hh, text.lock_mm, text.lock_date = clock.hh or "--", clock.mm or "--", long_day(clock)
    fact["lock.face"] = d.face == "big-clock" and 1 or 0
    -- The wait after wrong answers counts down here; the daemon says it once.
    local ms = d.retry_in_ms or 0
    if ms <= 0 then over, of = 0, 0 elseif ms ~= of then over, of = os.clock() + ms / 1000, ms end
    local left = over - os.clock()
    local wait = left > 0 and math.ceil(left) or nil
    if wait then D.tick(1000) end
    local busy, pam = d.busy == true, d.pam_message or {}
    local key = d.message_key or ""
    text.lock_says = busy and tr("lockui.checking") or wait and tr("lockui.retry_in", { s = wait }) or key ~= "" and tr(key) or pam.text or ""
    fact["lock.bad"] = not busy and (wait ~= nil or key ~= "" or pam.kind == "error") and 1 or 0
    local caps = d.caps_lock == true
    local hints = {}
    if caps then hints[1] = tr("lockui.caps_lock") end
    local finger = d.fingerprint or {}
    if finger.available then hints[#hints + 1] = tr(finger.state == "scanning" and "lockui.fingerprint.scanning" or "lockui.fingerprint.idle") end
    text.lock_hint = table.concat(hints, " · ")
    fact["lock.caps"] = caps and 1 or 0
    text.lock_prompt = (d.prompt_key or "") ~= "" and tr(d.prompt_key) or (d.prompt or "") ~= "" and d.prompt or tr("lockui.prompt.password")
    local m = D.doc("svc.media")
    local song = {}
    for _, w in { m.title or "", m.artist or "" } do if w ~= "" then song[#song + 1] = w end end
    text.lock_media = table.concat(song, " — ")
    text.lock_gone = D.up and "" or tr("lockui.disconnected")
    fact["lock.echo"] = d.prompt_echo and 1 or 0
    fact["lock.wrong"] = d.failures or 0
    local shut = busy or wait ~= nil or not D.up
    local opened = fact["lock.shut"] == 1 and not shut
    fact["lock.shut"] = shut and 1 or 0
    fact.locked = 1
    if new or opened then after(60, write) end
end)

on("submit:ask_lock", answer)
on("submit:ask_echo", answer)
on("lock_felt", write)

-- The keys while it is locked; false where it is not.
function U.key(name)
    if not held then return false end
    if name == "Escape" then
        text.ask_lock, text.ask_echo = "", ""
        D.intent("lock.cancel")
    elseif name == "Caps_Lock" then D.intent("lock.caps") end
    return true
end
return U
