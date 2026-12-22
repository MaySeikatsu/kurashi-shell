local D = require("ui/daemon")
local L = require("ui/look")
local K = require("ui/kit")
local G = require("ui/mods")
local tr = D.tr

-- Where the song and its words are: the phase, the lines, the one that is sung.
local function now()
    local doc, media = G.own("lyrics"), D.doc("svc.media")
    local n = { doc = doc, media = media, lines = {}, offset = D.set("mods.lyrics.offset_ms") or 0 }
    local title = (media.title or ""):match("^%s*(.-)%s*$")
    local track = doc.track or {}
    if title == "" or media.available == false then n.phase = "hidden"
    elseif track.title ~= title or track.artist ~= (media.artist or ""):match("^%s*(.-)%s*$") or doc.state == "searching" then n.phase = "searching"
    elseif doc.state == "ready" then n.phase = doc.synced and "synced" or doc.instrumental and "instrumental" or "plain"
    else n.phase = (doc.state == "offline" or doc.state == "error") and doc.state or "none" end
    if n.phase ~= "synced" then return n end
    n.lines = doc.lines or {}
    if not media.position_us or not media.position_at_ms then return n end
    local rate = (media.rate or 0) > 0 and media.rate or 1
    local ms = media.position_us / 1000
    if media.playing then ms += math.max(D.clock() - media.position_at_ms, 0) * rate end
    if (media.length_us or 0) > 0 then ms = math.min(ms, media.length_us / 1000) end
    ms += n.offset
    for i, l in n.lines do
        if l.t_ms > ms then
            -- (nothing wakes between two lines: the next one's time is known)
            if media.playing then D.tick(math.clamp((l.t_ms - ms) / rate + 15, 40, 30000)) end
            break
        end
        n.at = i
    end
    return n
end
local function words(n, i)
    local l = i and n.lines[i]
    return l and l.text ~= "" and l.text or "♪"
end

local C = {}
function C.glance(at)
    local n = now()
    if n.phase ~= "synced" then return nil end
    local line = words(n, n.at)
    return {
        icon = "lyrics", text = D.set("mods.lyrics.bar_line", at.output) ~= false and line or "", press = G.go("lyrics", "island.expand"),
        label = tr("mod-lyrics.a11y.widget", { line = line == "♪" and tr("mod-lyrics.a11y.pause") or line }),
    }
end
-- The lines around the sung one; a press goes there in the song.
local function roll(s, n, rows, centred)
    local at = n.at or 0
    local big, small = centred and L.title + 1 or L.body + 3, centred and L.body or L.body - 1
    local seek = (n.media.can or {}).seek
    for i = at - rows // 2, at + rows // 2 do
        local l = n.lines[i]
        local sung = i == at
        local us = l and math.max((l.t_ms - n.offset) * 1000, 0)
        s:line({ K.cell({
            t = l and words(n, i) or "", ts = sung and big or small, wt = sung and L.bold or L.regular, tink = sung and L.fg or L.dim, h = math.round(big * 1.9), grow = true, al = centred and 0.5 or 0, pad = 4,
            go = l and seek and function() D.act("media.set_position", { us = math.round(us) }) end or nil,
        }) })
    end
end
function C.slot()
    if now().phase == "hidden" then return nil end
    return function(s)
        local n = now()
        if n.phase == "synced" then return roll(s, n, 3, true) end
        if n.phase == "plain" then return s:para(n.doc.plain, { lines = 12 }) end
        local said = n.phase == "searching" and tr("mod-lyrics.searching") or n.phase == "instrumental" and tr("mod-lyrics.instrumental") or (n.doc.reason or "") ~= "" and tr(n.doc.reason) or tr("mod-lyrics.none")
        local cells = { K.cell({ icon = n.phase == "offline" and "cloud_off" or n.phase == "error" and "error" or "lyrics", iink = L.dim, t = said, ts = L.label, tink = L.dim, grow = true, pad = 0 }) }
        if n.phase == "offline" or n.phase == "error" then cells[2] = G.button("refresh", "mod-lyrics.retry", G.go("lyrics", "lyrics.retry")) end
        s:line(cells)
    end
end
function C.desk()
    local phase = now().phase
    if phase ~= "synced" and phase ~= "plain" then return nil end
    return function(s)
        local n = now()
        local artist = n.media.artist or ""
        s:line({ K.text(tr("mod-lyrics.title"), { ts = L.label, wt = L.bold, h = 20 }), K.text(n.media.title .. (artist ~= "" and " — " .. artist or ""), { ts = L.caption, tink = L.dim, h = 20, grow = true }) })
        if phase == "synced" then roll(s, n, 5, false) else s:para(n.doc.plain, { lines = 6 }) end
    end
end
return C
