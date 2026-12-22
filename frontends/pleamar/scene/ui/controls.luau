-- The switches of quick settings and of the bar, each read from its service's document. One reading for the tile, the
-- bar's glyph and the status line, so they cannot disagree.
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local tr = D.tr
local C = {}

C.TILES = { "wifi", "bluetooth", "focus", "volume", "mic", "power", "brightness", "caffeine", "nightlight", "recorder", "darkmode", "airplane" }
C.WIDE = { session = true, volume_level = true, brightness_level = true }

function C.percent(v) return ("%d %%"):format(math.round((v or 0) * 100)) end
function C.hhmm(ms) return os.date("%H:%M", math.floor(ms / 1000)) end
function C.minutes(s)
    local m = math.max(math.round(s / 60), 1)
    if m >= 60 then return tr("island.quick.power.hm", { h = m // 60, m = m % 60 }) end
    return tr("island.quick.power.m", { m = m })
end
-- The level the slider shows; the document may say more than 1 (amplified).
function C.level(d) return d.available and math.clamp(d.volume or 0, 0, 1) or 0 end
function C.time_left(d)
    if d.time_to_empty_s then return tr("island.quick.power.to_empty", { t = C.minutes(d.time_to_empty_s) }) end
    if d.time_to_full_s then return tr("island.quick.power.to_full", { t = C.minutes(d.time_to_full_s) }) end
    return ""
end
function C.battery_icon(d)
    if d.state == "charging" then return "battery_charging_full" end
    local p = d.percent or 0
    return p >= 95 and "battery_full" or ("battery_%d_bar"):format(math.clamp(math.floor(p / 100 * 7), 0, 6))
end
function C.profile_name(name)
    local key = "island.quick.power.profile." .. (name or "")
    return D.has_word(key) and tr(key) or name or ""
end
local function on_off(on) return tr(on and "island.quick.on" or "island.quick.off") end
local function gone(d) return next(d) == nil end

local READ = {}
function READ.wifi(c)
    local d = D.doc("svc.network")
    local ok = d.state ~= nil and d.state ~= "" and d.state ~= "unavailable"
    local primary = d.primary or {}
    local kind = primary.kind or ""
    c.label, c.page, c.on = tr("island.quick.tile.wifi"), "wifi", d.wifi_enabled == true
    c.icon = c.on and "wifi" or "wifi_off"
    c.glance = kind == "" and (c.on and "signal_wifi_0_bar" or "wifi_off") or kind == "ethernet" and "lan" or kind == "vpn" and "vpn_key" or "wifi"
    if not c.on then c.value = tr("island.quick.off")
    elseif kind == "" then c.value = tr("island.quick.status.not_connected")
    elseif kind == "wifi" then c.value = (primary.name or "") ~= "" and primary.name or c.label
    else c.value = tr("island.quick.network.kind." .. ((kind == "ethernet" or kind == "vpn" or kind == "bluetooth") and kind or "other")) end
    c.status = not ok and tr("island.quick.status.network_unavailable") or c.on and c.value or tr("island.quick.status.wifi_off")
    if not ok then c.reason = tr("island.quick.tile.no_network") end
    c.forced = d.forced_by
    c.action, c.args, c.fallback = "network.wifi", { on = not c.on }, "island.quick.network.failed"
end
function READ.airplane(c)
    local d = D.doc("svc.network")
    c.label, c.icon, c.page, c.on = tr("island.quick.wifi.airplane"), "flight", "wifi", d.airplane == true
    c.value = on_off(c.on)
    if d.airplane == nil then c.reason = tr("quick.airplane.none") end
    c.forced = d.forced_by
    c.action, c.args, c.fallback = "network.airplane", { on = not c.on }, "island.quick.wifi.airplane_failed"
end
function READ.bluetooth(c)
    local d = D.doc("svc.bluetooth")
    local n = 0
    for _, dev in d.devices or {} do if dev.connected then n += 1 end end
    c.label, c.page, c.on = tr("island.quick.tile.bluetooth"), "bluetooth", d.powered == true
    c.icon = c.on and "bluetooth" or "bluetooth_disabled"
    c.glance = c.on and n > 0 and "bluetooth_connected" or c.icon
    c.value = c.on and n > 0 and tr("island.quick.tile.connected_n", { n = n }) or on_off(c.on)
    if not d.available then c.reason = tr("island.quick.tile.no_bluetooth") end
    c.forced = d.forced_by
    c.action, c.args, c.fallback = "bluetooth.power", { on = not c.on }, "island.quick.bluetooth.failed"
end
function READ.focus(c)
    local d = D.doc("svc.notifications")
    c.label, c.icon, c.glance, c.page, c.on = tr("island.quick.tile.focus"), "bedtime", "do_not_disturb_on", "focus", d.dnd == true
    local hold
    if c.on and not d.dnd_own then
        for _, h in d.held_by or {} do if not h.waived then hold = h break end end
    end
    if not c.on then c.value, c.status = tr("island.quick.off"), ""
    elseif hold then c.value, c.status = hold.label, hold.label
    elseif d.dnd_until then
        local t = { t = C.hhmm(d.dnd_until) }
        c.value, c.status = tr("island.quick.tile.until", t), tr("island.quick.status.dnd_until", t)
    else c.value, c.status = tr("island.quick.on"), tr("island.quick.status.dnd_on") end
    if gone(d) then c.reason = tr("island.quick.tile.no_notify") end
    c.forced = d.forced_by
    c.action, c.args, c.fallback = "notify.dnd", { on = not c.on }, "island.quick.focus.failed"
end
function READ.volume(c)
    local d = D.doc("svc.audio")
    local v = d.volume or 0
    c.label, c.icon, c.page, c.on = tr("island.quick.tile.audio"), d.muted and "volume_off" or "volume_up", "audio", not d.muted
    c.glance = d.muted and "volume_off" or v <= 0 and "volume_mute" or v < 0.5 and "volume_down" or "volume_up"
    c.value = d.muted and tr("island.quick.status.muted") or C.percent(v)
    local sink = ""
    for _, s in d.sinks or {} do if s.default then sink = s.description or "" end end
    c.status = (d.muted or sink == "") and c.value or sink .. " " .. c.value
    if not d.available then
        c.reason, c.status = tr("island.quick.tile.no_audio"), tr("island.quick.status.audio_unavailable")
    end
    c.forced = d.forced_by
    c.action, c.args, c.fallback = "audio.mute.toggle", {}, "island.quick.audio.failed"
end
function READ.mic(c)
    local d = D.doc("svc.audio")
    local s = d.source or {}
    c.label, c.icon, c.page, c.on = tr("island.quick.audio.microphone"), s.muted and "mic_off" or "mic", "audio", not s.muted
    c.value = s.muted and tr("island.quick.status.muted") or C.percent(s.volume)
    if not d.available then c.reason = tr("island.quick.tile.no_audio") elseif not d.source then c.reason = tr("quick.mic.none") end
    c.forced = d.forced_by
    c.action, c.args, c.fallback = "audio.mic.mute.toggle", {}, "island.quick.audio.mic_failed"
end
function READ.power(c)
    local d = D.doc("svc.power")
    local saver = d.profile == "power-saver"
    local battery = d.present and d.percent ~= nil
    c.label, c.icon, c.page, c.on = tr("island.quick.tile.power"), saver and "energy_savings_leaf" or "bolt", "power", saver
    c.battery = battery
    if battery then c.glance = C.battery_icon(d) end
    c.toggles = table.find(d.profiles or {}, "power-saver") ~= nil
    c.value = battery and ("%d %%"):format(math.round(d.percent)) or (d.profile or "") == "" and tr("island.quick.power.ac") or C.profile_name(d.profile)
    local left = battery and C.time_left(d) or ""
    c.status = left == "" and c.value or c.value .. " · " .. left
    if not d.available then
        c.reason, c.status = tr("island.quick.tile.no_power"), tr("island.quick.status.power_unavailable")
    end
    c.forced = d.forced_by
    c.action, c.args, c.fallback = "power.profile", { name = saver and "balanced" or "power-saver" }, "island.quick.power.failed"
end
function READ.brightness(c)
    local d = D.doc("svc.brightness")
    local v = d.percent or 0
    c.label, c.icon, c.page, c.on, c.toggles = tr("island.quick.tile.display"), "light_mode", "display", false, false
    c.glance = v < 34 and "brightness_5" or v < 67 and "brightness_6" or "brightness_7"
    if d.present then c.value = ("%d %%"):format(math.round(v)) else c.reason = tr("island.quick.tile.no_backlight") end
end
function READ.caffeine(c)
    local d = D.doc("svc.idle")
    c.label, c.icon, c.page, c.on, c.settings = tr("power.quick.caffeine"), "coffee", "caffeine", d.caffeine == true, "power"
    local who = d.inhibited and d.inhibitors and d.inhibitors[1]
    c.value = c.on and tr("power.quick.caffeine.on") or d.enabled == false and tr("power.quick.caffeine.idle_off")
        or who and tr("power.quick.caffeine.kept_by", { who = who.who }) or tr("island.quick.off")
    if gone(d) then c.reason = tr("power.quick.caffeine.no_idle") elseif d.reason then c.reason = tr(d.reason) end
    c.forced = d.forced_by
    c.action, c.args = "idle.caffeine", { on = not c.on }
end
function READ.nightlight(c)
    local d = D.doc("svc.nightlight")
    local change = d.next_change or ""
    c.label, c.icon, c.page, c.on, c.settings = tr("power.night.title"), "nightlight", "night", d.enabled == true, "power"
    c.value = not c.on and tr("island.quick.off") or (d.schedule == "always" or change == "") and tr("island.quick.on")
        or d.active and tr("island.quick.tile.until", { t = change }) or tr("power.quick.night.from", { t = change })
    if gone(d) then c.reason = tr("power.quick.night.none") elseif not d.available and d.reason then c.reason = tr(d.reason) end
    c.forced = d.forced_by
    c.action, c.args = "nightlight.toggle", { on = not c.on }
end
function READ.darkmode(c)
    local a = D.doc("theme").appearance or {}
    local dark = (a.scheme_effective or a.scheme) == "dark"
    c.label, c.icon, c.glance, c.page, c.on, c.settings = tr("island.quick.tile.dark"), "dark_mode", dark and "dark_mode" or "light_mode", "dark", dark, "appearance"
    c.value = (a.scheme == "auto" or a.scheme == "wallpaper") and tr("island.quick.tile.dark." .. a.scheme) or on_off(dark)
    local e = D.entry("theme.colors.scheme")
    c.forced = e and e.forced_by
    c.write, c.args = "theme.colors.scheme", dark and "light" or "dark"
end
function READ.recorder(c)
    local d = D.doc("svc.recorder")
    local on = d.recording == true
    c.label, c.icon, c.page, c.on, c.settings = tr("power.quick.record"), on and "stop_circle" or "screen_record", "recorder", on, "quick"
    c.value = on and tr("power.quick.record.since", { t = C.hhmm(d.since_ms or os.time() * 1000) })
        or d.reason == "power.recorder.reason.failed" and tr(d.reason) or tr("power.quick.record.screen")
    if gone(d) then c.reason = tr("power.quick.record.none")
    elseif not on and d.reason == "power.recorder.reason.missing" then c.reason = tr(d.reason) end
    c.forced = d.forced_by
    c.action, c.args, c.fallback = on and "recorder.stop" or "recorder.start", {}, "power.quick.record.failed"
end
READ.audio = READ.volume

-- What a control is now: label, icon, glance (its glyph in the bar), on, value, status, reason (why it is inert), page,
-- line (under its name: what waits, what failed, why it is off limits, or what is), able, press.
function C.read(id)
    local read = READ[id]
    if not read then return nil end
    local c = { id = id == "audio" and "volume" or id, toggles = true, value = "", status = "", fallback = "power.quick.failed" }
    read(c)
    c.glance = c.glance or c.icon
    c.inert = c.reason ~= nil
    if c.forced and not c.inert then c.value = tr("island.quick.forced", { by = c.forced }) end
    c.able = c.toggles and not c.inert and not c.forced
    c.busy, c.failed = H.pending(c.id), H.failed(c.id)
    c.line = c.busy and tr("island.quick.changing") or c.failed or c.reason or c.value
    function c.press()
        if not c.able then return end
        if c.write then H.write(c.write, c.args, c.id, c.fallback) else H.request(c.id, c.action, c.args, c.fallback) end
    end
    return c
end

return C
