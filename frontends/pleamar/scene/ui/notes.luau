-- Notifications: one of them as rows, the centre, and the toasts.
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local C = require("ui/controls")
local Q = require("ui/quick")
local S = require("ui/screens")
local tr = D.tr
local N = {}

-- The markup a notification may carry, taken out.
function N.plain(s)
    s = (s or ""):gsub("<br%s*/?>", "\n"):gsub("</?[%a][^>]*>", "")
    for k, v in { ["&lt;"] = "<", ["&gt;"] = ">", ["&quot;"] = '"', ["&apos;"] = "'", ["&#39;"] = "'", ["&amp;"] = "&" } do s = s:gsub(k, v) end
    return s
end

-- One notification's rows. `solid`: on a ground of its own, whose height must be known.
function N.note(s, i, solid)
    local critical = i.urgency == "critical"
    local app = (i.app_name or "") ~= "" and i.app_name or tr("island.notifications.app.unknown")
    local default
    for _, a in i.actions or {} do if a.key == "default" then default = function() D.act("notify.invoke", { id = i.id, key = "default" }) end end end
    local from, top = #s.rows, s.h
    local picture = K.file(i.image)
    s:line({
        picture ~= "" and K.pic(picture, 20) or K.app(D, i.app_icon, app, 18),
        K.text(app, { ts = L.caption, tink = critical and L.error or L.dim, grow = true, h = 22 }),
        K.text(i.time and C.hhmm(i.time) or "", { ts = L.caption, tink = L.dim, h = 22 }),
        K.key("close", tr("frontend.notification.dismiss"), function() D.act("notify.dismiss", { id = i.id }) end, { side = 22 }),
    }, { gap = 6 })
    s:add(K.cell({ t = i.summary or "", wt = L.bold, h = 24, grow = true, pad = 0, go = default }))
    local body = N.plain(i.body)
    if body ~= "" then s:para(body, { ts = L.label, tink = L.dim, lines = solid and 3 or 5, fixed = solid }) end
    local keys = {}
    for _, a in i.actions or {} do
        if a.key ~= "default" and #keys < 4 then keys[#keys + 1] = K.button(a.label, function() D.act("notify.invoke", { id = i.id, key = a.key }) end, { h = 30, ts = L.label }) end
    end
    if #keys > 0 then s:flow(keys) end
    return from, top
end

function N.center(s)
    local d = D.doc("svc.notifications")
    local items = table.clone(d.items or {})
    local clear = #items > 0 and K.button(tr("notifications.center.clear_all"), function() H.request("notes", "notify.dismiss", {}, "island.notifications.failed") end, { h = 30, ts = L.label }) or nil
    s:title(tr("notifications.center.title"), "notifications", clear)
    Q.switch(s, C.read("focus"))
    Q.error(s, "notes")
    if #items == 0 then return s:empty("notifications", tr("notifications.center.empty")) end
    -- Grouped by the application, in the order of each one's newest.
    table.sort(items, function(a, b) return (a.time or 0) > (b.time or 0) end)
    local groups, by = {}, {}
    for _, i in items do
        local app = i.app_name or ""
        if not by[app] then
            by[app] = { app = app }
            groups[#groups + 1] = by[app]
        end
        table.insert(by[app], i)
    end
    for _, g in groups do
        if #g > 1 then s:head(("%s · %d"):format(g.app, #g)) else s:rule() end
        for n, i in ipairs(g) do
            if n > 1 then s:rule() end
            N.note(s, i, false)
        end
    end
end

-- ── the toasts ──────────────────────────────────────────────────────────

local MOST, WIDTH = 3, 380
function N.put(rec) model.notes = { rec } end
D.view("toasts", function()
    local ui, d = D.doc("runtime.ui"), D.doc("svc.notifications")
    local list = {}
    -- None while a surface that lists them, or another card, is open.
    if not (ui.launcher or ui.popup or (ui.panel or "") ~= "" or ui.sidebar == "right") then
        local up = {}
        for _, id in d.toasts or {} do up[id] = true end
        for _, i in d.items or {} do if up[i.id] then list[#list + 1] = i end end
        table.sort(list, function(a, b) return (a.time or 0) > (b.time or 0) end)
    end
    local output = S.focused()
    if #list == 0 then
        N.up = false
        N.put({ there = N.output ~= nil, up = false, bare = true, w = WIDTH, ox = N.x, x = N.x, oy = N.oy, y = N.y, ow = WIDTH, oh = 200, edge = N.edge, fade = true, rows = N.rows, grounds = N.grounds, pad = 12, gap = L.xs })
        return
    end
    local s = K.sheet(4, WIDTH - 24)
    s.y, N.ids = 0, {}
    for n, i in list do
        if n > MOST then break end
        N.ids[n] = i.id
        s:ground(function() N.note(s, i, true) end, i.urgency == "critical" and L.mix(L.note_bg, L.error, 0.25) or L.note_bg)
    end
    if #list > MOST then
        s:line({ K.space(), K.chip(tr("island.overflow", { n = #list - MOST }), false, function() D.act("notifications.center") end), K.space() })
    end
    local k = S.index(output)
    local w, h = S.size(k)
    local x1, y1, x2, y2 = S.free(S.layout(output), k)
    local place = L.text("decor.toast.place", "island")
    N.output, N.rows, N.grounds, N.up = output, s.rows, s.grounds, true
    N.x = place == "corner" and x2 - WIDTH - L.sm or (w - WIDTH) / 2
    N.edge = place == "bottom" and 1 or 0
    N.y = place == "bottom" and y2 or y1
    N.oy = place == "bottom" and y2 - s.h + 24 or y1 - 24
    text.toasts_on = output
    N.put(s:show({ there = true, up = true, bare = true, w = WIDTH, x = N.x, y = N.y, ox = N.x, oy = N.oy, ow = WIDTH, oh = s.h, edge = N.edge, fade = true, most = h, pad = 12, radius = L.r_md, alpha = L.alpha, glass = L.glass }))
end)

return N
