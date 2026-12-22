-- A font of one's own hand: each letter is drawn in a box, and the daemon makes the font of them.
local G = require("ui/mods")
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local tr = D.tr
local C = { width = 940 }

local BOX = 430
local function k(part, values) return tr("mod-handwriting." .. part, values) end
function C.glance() return { icon = "draw", press = G.open("handwriting"), label = G.name("handwriting") } end

local function letters(d)
    local out = {}
    for _, cp in utf8.codes(d.charset or "") do out[#out + 1] = utf8.char(cp) end
    return out
end
local function slot(version, c) return version .. ":" .. c end
local function to(st, chars, i)
    st.index = i
    st.strokes = table.clone(st.glyphs[slot(st.version, chars[i] or "")] or {})
end
-- The next letter that is not drawn yet, else the one after this.
local function onward(st, chars, from)
    local n = math.max(#chars, 1)
    for j = 0, n - 1 do
        local i = (from - 1 + j) % n + 1
        if not st.glyphs[slot(st.version, chars[i] or "")] then return to(st, chars, i) end
    end
    to(st, chars, (from - 1) % n + 1)
end
-- An action whose answer changes the desk.
local function told(action, args, on)
    return function()
        D.act(action, args, function(ok, got)
            local st = G.state("handwriting")
            st.said = not ok and H.refusal(got, "handwriting.error.no_font") or nil
            if ok then on(st, got and (got.data or got) or {}) end
            H.set({})
        end)
    end
end
local function enter(id, chars)
    return told("handwriting.font.get", { id = id }, function(st, v)
        st.glyphs, st.font, st.version, st.made = {}, id, 1, nil
        for key, strokes in v.glyphs or {} do if type(strokes) == "table" and #strokes > 0 then st.glyphs[key] = strokes end end
        onward(st, chars, 1)
    end)
end

-- Strokes with a round pen. `unit`: pixels to a font unit; `shift`: where the box begins.
local function ink(strokes, pen, unit, ascent, color, shift)
    local out = {}
    local function at(p) return ("%.1f %.1f"):format(shift + p[1] * unit, (ascent - p[2]) * unit) end
    local wide = math.max(pen * unit, 1)
    for _, s in strokes do
        if #s > 0 then
            local d = "M" .. at(s[1])
            for i = 2, #s - 1 do d ..= "Q" .. at(s[i]) .. " " .. at({ (s[i][1] + s[i + 1][1]) / 2, (s[i][2] + s[i + 1][2]) / 2 }) end
            d ..= "L" .. at(#s > 1 and s[#s] or { s[1][1] + 0.1, s[1][2] })
            out[#out + 1] = ('<path d="%s" fill="none" stroke="%s" stroke-width="%.1f" stroke-linecap="round" stroke-linejoin="round"/>'):format(d, L.hex(color), wide)
        end
    end
    return table.concat(out)
end
local function middle(strokes, unit, wide)
    local low, high = math.huge, -math.huge
    for _, s in strokes do for _, p in s do low, high = math.min(low, p[1]), math.max(high, p[1]) end end
    return low > high and 0 or wide / 2 - (low + high) / 2 * unit
end

local function fonts(s, d, chars)
    G.note(s, k("intro"), { lines = 6 })
    s:line({
        G.field("handwriting", "name", "mod-handwriting.name_hint", function(words) told("handwriting.font.create", { name = words }, function(_, v) enter(v.id, chars)() end)() end, { w = 320 }),
        G.button("add", "mod-handwriting.create", function() K.submit(s.n) end, true),
    })
    for _, f in d.fonts or {} do
        local done = 0
        for _, n in f.done or {} do if type(n) == "number" then done = math.max(done, n) end end
        s:line({
            K.cell({ t = f.name, wt = L.medium, sub = k("progress", { done = done, all = #chars, versions = f.versions or 1 }), h = 50, grow = true, fill = L.low, fa = 1, rad = L.r_md }),
            G.button("", "mod-handwriting.open", enter(f.id, chars)), G.button("", "mod-handwriting.delete", G.go("handwriting", "handwriting.font.delete", { id = f.id })),
        })
    end
end
-- Keeps what is drawn and brings the next letter up.
local function save(d, chars)
    local st = G.state("handwriting")
    local c, index, version, strokes = chars[st.index], st.index, st.version, st.strokes
    if not c then return end
    if #strokes == 0 then
        onward(st, chars, index + 1)
        return H.set({})
    end
    told("handwriting.glyph.save", { id = st.font, version = version, char = c, strokes = strokes }, function(now)
        now.glyphs[slot(version, c)] = strokes
        if (d.options or {}).next_letter ~= false then onward(now, chars, index + 1) end
    end)()
end
local function draw(s, d, font, st, chars)
    local lines, options = d.lines or {}, d.options or {}
    local ascent, descent = lines.ascent or 1000, lines.descent or -300
    local unit, pen = BOX / (ascent - descent), font.pen or 56
    local letter = chars[st.index] or " "
    local top = { K.text(font.name, { ts = L.title, wt = L.bold }), K.space(L.md), K.text(k("version"), { ts = L.label, tink = L.dim }) }
    local versions = font.versions or 1
    for v = 1, versions do
        top[#top + 1] = K.chip(tostring(v), v == st.version, function()
            st.version = v
            onward(st, chars, 1)
            H.set({})
        end)
    end
    if versions < 8 then
        top[#top + 1] = K.chip("+", false, told("handwriting.font.versions", { id = font.id, count = versions + 1 }, function(now)
            now.version = versions + 1
            onward(now, chars, 1)
        end))
    end
    s:flow(top, { gap = L.sm })
    local pens = { K.text(k("pen"), { ts = L.label, tink = L.dim }) }
    for i, size in { 32, 56, 84 } do pens[i + 1] = K.chip(k("pen." .. size), math.round(pen) == size, G.go("handwriting", "handwriting.font.pen", { id = font.id, pen = size })) end
    s:line(pens)
    s:line({ K.text(k("letter_due", { letter = letter }), { ts = L.label, tink = L.dim, h = 20 }) })
    -- The box the letter is drawn in, with the letter's own shadow and the lines it stands on.
    local out = { ('<rect x="0.5" y="0.5" width="%d" height="%d" rx="10" fill="%s" stroke="%s"/>'):format(BOX - 1, BOX - 1, L.hex(L.low), L.hex(L.line)) }
    if options.guides ~= false then
        for _, g in { { lines.cap or 720 }, { lines.x or 480 }, { 0, true }, { descent + 60 } } do
            local y = (ascent - g[1]) * unit
            out[#out + 1] = ('<path d="M10 %.1fH%d" stroke="%s" stroke-opacity="%s" stroke-width="1"%s/>'):format(y, BOX - 10, L.hex(L.accent), g[2] and "0.8" or "0.35", g[2] and "" or ' stroke-dasharray="5 5"')
        end
    end
    local cells = {}
    if options.shadow ~= false then
        -- (most faces reach about 0.72 of their size with a capital)
        local size = (lines.cap or 720) * unit / 0.72
        cells[1] = K.text(letter, { ts = size, tink = L.mix(L.low, L.fg, 0.12), w = BOX, h = 0, al = 0.5 })
        cells[1].ty = ascent * unit - size * 0.39
    end
    s:picture(K.svg(table.concat(out), BOX, BOX), BOX, BOX, { flat = true, cells = cells })
    -- The ink is a picture of its own over the shadow, and all that is made anew while one draws.
    s:picture(K.svg(ink(st.strokes, pen, unit, ascent, L.fg, 0), BOX, BOX), BOX, BOX, { flat = true, pen = function(x, y, phase)
        local p = { math.round(x / unit), math.round(ascent - y / unit) }
        if phase == 0 then
            st.strokes[#st.strokes + 1] = { p }
            st.drawing = true
        elseif phase == 1 and st.drawing then
            local now = st.strokes[#st.strokes]
            local last = now[#now]
            -- (under a few font units is under a pixel)
            if math.abs(last[1] - p[1]) + math.abs(last[2] - p[2]) < 6 then return end
            now[#now + 1] = p
        else st.drawing = nil end
        -- (drawn again thirty times a second at most: each time the picture is made anew)
        if not st.late then
            st.late = after(33, function()
                st.late = nil
                H.set({})
            end)
        end
    end })
    -- Every letter of the set, small, beside it.
    local from, x, side, per = s.h, BOX + L.lg, 38, 11
    local done = 0
    for _, c in chars do if st.glyphs[slot(st.version, c)] then done += 1 end end
    G.note(s, k("overview", { done = done, all = #chars }), { x = x, lines = 2, fixed = true })
    for i = 1, #chars, per do
        local row = {}
        for j = i, math.min(i + per - 1, #chars) do
            local c = chars[j]
            local have = st.glyphs[slot(st.version, c)]
            local function go()
                to(st, chars, j)
                H.set({})
            end
            local lit = j == st.index
            local u = side / (ascent - descent)
            row[#row + 1] = have and K.pic(K.svg(ink(have, pen, u, ascent, L.fg, middle(have, u, side)), side, side, true), side, { fill = lit and L.selected or L.low, fa = 1, go = go, label = c, line = lit and L.accent or 0 })
                or K.cell({ t = c, tink = L.mix(L.low, L.fg, 0.4), w = side, h = side, pad = 0, al = 0.5, fill = lit and L.selected or L.low, fa = 1, line = lit and L.accent or 0, go = go })
        end
        s:line(row, { x = x, gap = 3 })
    end
    local used = s.h - from
    if used < BOX then s:gapped(BOX - used) end
    s:gapped(4)
    local foot = {
        G.button("", "mod-handwriting.cancel", G.putting("handwriting", { font = G.none })), G.button("", "mod-handwriting.retry", G.putting("handwriting", { strokes = {} })), G.button("", "mod-handwriting.save_next", function() save(d, chars) end, true), K.space(),
    }
    if done > 0 then
        foot[#foot + 1] = G.button("", "mod-handwriting.make", told("handwriting.font.make", { id = font.id }, function(now, v)
            now.made = v.families or {}
            now.said = k("made", { names = table.concat(now.made, ", ") })
        end), done == #chars)
    end
    if st.made and #st.made > 0 then
        -- One face is the font; more of them are a mix that varies the letters.
        local ops = #st.made > 1 and { { set = "theme.typography.mix.preset", value = "custom" }, { set = "theme.typography.mix.count", value = math.min(#st.made, 8) }, { set = "theme.typography.mix.fonts", value = st.made } }
            or { { set = "theme.typography.family", value = { st.made[1], "sans-serif" } } }
        foot[#foot + 1] = G.button("check", "mod-handwriting.use", function() H.apply(ops, "mod:handwriting", "mod-handwriting.use_refused") end, true)
    end
    s:line(foot)
end
function C.panel(s)
    local d, st = G.own("handwriting"), G.state("handwriting")
    local chars, font = letters(d), nil
    for _, f in d.fonts or {} do if f.id == st.font then font = f end end
    if font then draw(s, d, font, st, chars) else
        s:title(G.name("handwriting"))
        fonts(s, d, chars)
    end
    if st.said then s:para(st.said, { ts = L.label, lines = 3 }) end
end
function C.back()
    local st = G.state("handwriting")
    if not st.font then return false end
    G.put("handwriting", { font = G.none })
    return true
end
function C.key(name)
    local st = G.state("handwriting")
    if not st.font then return false end
    if name == "Return" or name == "KP_Enter" then
        local d = D.peek("mod.handwriting")
        save(d, letters(d))
    elseif (name == "z" or name == "Z") and (held("Control_L") or held("Control_R")) then
        st.strokes[#st.strokes] = nil
        H.set({})
    elseif name == "r" then G.put("handwriting", { strokes = {} })
    else return false end
    return true
end
return C
