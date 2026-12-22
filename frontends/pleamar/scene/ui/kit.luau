-- Cells and sheets: what every view is made of. A cell is a table with the fields of parts/kit.plm's Cell, and what to do
-- when it is pressed (`go`), dragged (`slide`) or turned (`wheel`); a sheet is rows of them, one under another.
local L = require("ui/look")
local K = { sheets = {} }

local ICONS, FILLED = "Kurashi Icons", "Kurashi Icons Filled"

-- ── how long words are ──────────────────────────────────────────────────
-- Only for what must be known before it is drawn (where a line of chips breaks): the renderer measures the rest.

local NARROW, WIDE = {}, {}
for c in ("iIjl.,:;'|!()[]ftr "):gmatch(".") do NARROW[c] = true end
for c in ("mwMW@%"):gmatch(".") do WIDE[c] = true end
function K.wide(s, size, weight)
    local w = 0
    for _, cp in utf8.codes(s) do
        if cp > 0x2e7f then w += 1
        elseif cp > 127 then w += 0.6
        else
            local c = string.char(cp)
            w += NARROW[c] and 0.33 or WIDE[c] and 0.88 or (c:match("%u") and 0.68) or 0.57
        end
    end
    return w * (size or L.body) * ((weight or 400) > 500 and 1.06 or 1)
end
function K.lines(s, size, w)
    local n = 0
    for line in (s .. "\n"):gmatch("(.-)\n") do n += math.max(1, math.ceil(K.wide(line, size) / math.max(w, 1))) end
    return n
end
-- The first n letters of it.
function K.cut(s, n)
    local len = utf8.len(s) or #s
    if len <= n then return s end
    return s:sub(1, (utf8.offset(s, n + 1) or n + 1) - 1)
end

-- ── cells ───────────────────────────────────────────────────────────────

local function base(c)
    c.h = c.h or L.control
    c.rad = c.rad or L.r_sm
    c.t = c.t or ""
    c.tap = c.go ~= nil and not c.off
    c.hear = c.wheel ~= nil or c.hover ~= nil or c.also ~= nil or c.middle ~= nil or c.tip ~= nil or c.module ~= nil
    c.drag = c.slide ~= nil and not c.off
    c.label = c.label or c.t
    return c
end

-- The general one: an icon or a picture, a title over a line, a word at the end.
--   icon, filled, is, iink · pic · t, ts, wt, tink · sub · value, vink · trail (an icon at the end) · w | grow | hug
function K.cell(o)
    local c = o
    local pad = o.pad or L.sm
    c.pad = pad
    c.h = o.h or L.control
    local lead = o.icon and o.icon ~= "" and o.icon or nil
    local name = lead
    c.icon = name ~= nil
    c.ic = name or ""
    c.is = o.is or L.icon
    c.iink = o.iink or o.tink or L.fg
    c.fam = o.filled and FILLED or ICONS
    c.picture = o.pic ~= nil and o.pic ~= ""
    c.pic = c.picture and o.pic or nil
    if c.picture then c.icon, c.is = false, o.ps or o.is or 20 end
    c.ts = o.ts or L.body
    c.wt = o.wt or L.regular
    c.t = o.t or ""
    local has = c.icon or c.picture
    if o.below then
        -- (the words under the icon, in the middle: a tile of the power menu)
        c.iy, c.al = c.h * 0.4, 0.5
        c.tx, c.ty, c.tw = 4, c.h * 0.76, (c.w or 60) - 8
        c.ix = ((c.w or 60) - c.is) / 2
    else
        c.ix = c.t == "" and o.sub == nil and not o.hug and ((c.w or c.h) - c.is) / 2 or pad
        c.iy = c.h / 2
        c.tx = has and c.ix + c.is + (o.near or L.sm) or pad
        if c.t == "" then c.tx = has and c.ix + c.is or pad end
    end
    c.al = c.al or o.al or 0
    c.end_room = 0
    if o.value and o.value ~= "" then
        c.v, c.tail, c.vs, c.vink, c.vfam = o.value, true, o.vs or L.label, o.vink or L.dim, L.family
        c.end_room = K.wide(c.v, c.vs) + L.sm
    elseif o.trail and o.trail ~= "" then
        c.v, c.tail, c.vs, c.vink, c.vfam = o.trail, true, o.vs or L.icon, o.vink or L.dim, o.trail_on and FILLED or ICONS
        c.end_room = c.vs + L.xs
    end
    c.tink = o.tink or L.fg
    if o.sub and o.sub ~= "" then
        c.s, c.ss, c.sink = o.sub, o.ss or L.caption, o.sink or L.dim
        c.sy = c.h / 2 + c.ts * 0.62
        c.ty = c.h / 2 - c.ss * 0.62
    else
        c.s, c.sub = nil, nil
        c.ty = c.ty or c.h / 2
    end
    c.sub = c.s ~= nil
    return base(c)
end

-- A picture's place: a file, or one that is in the text itself; a page's address is none.
function K.file(url)
    if type(url) ~= "string" or url == "" then return "" end
    if url:sub(1, 7) == "file://" then
        return (url:sub(8):gsub("%%(%x%x)", function(h) return string.char(tonumber(h, 16)) end))
    end
    return (url:sub(1, 1) == "/" or url:sub(1, 5) == "data:") and url or ""
end
function K.svg(body, w, h)
    local s = ('<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="%d" viewBox="0 0 %d %d">%s</svg>'):format(w, h, w, h, body)
    return "data:image/svg+xml," .. s:gsub("[%%#<>\"{}|\\^`]", function(c) return ("%%%02X"):format(c:byte()) end)
end

-- What its width leaves for the words, once that is known.
local function fit(c)
    if c.hug or c.below or c.bw or c.rr then
        if c.hug then
            c.tw = c.most or 9999
            c.w = c.w or 0
        end
        return
    end
    if c.tx then c.tw = math.max(c.w - c.tx - (c.pad or 0) - (c.end_room or 0), 1) end
end

local function guess(c)
    if c.w and not c.hug then return c.w end
    return math.max((c.tx or 0) + math.min(K.wide(c.t or "", c.ts, c.wt), c.most or 9999) + (c.pad or 0) + (c.end_room or 0), c.w or 0)
end

function K.text(t, o)
    o = o or {}
    o.t, o.pad = t, o.pad or 0
    if not o.w and not o.grow then o.hug = true end
    return K.cell(o)
end
function K.icon(name, o)
    o = o or {}
    o.icon, o.w, o.pad = name, o.w or (o.is or L.icon) + 2, 0
    return K.cell(o)
end
function K.space(w) return base({ w = w or 0, h = 1, grow = w == nil }) end

function K.button(t, go, o)
    o = o or {}
    o.t, o.go = t, go
    o.fill = o.primary and L.accent or o.fill or L.high
    o.fa = o.fa or 1
    o.tink = o.primary and L.on_accent or o.tink or L.fg
    o.wt = o.wt or L.medium
    o.pad = o.pad or L.md
    o.al = 0.5
    o.rad = o.rad or L.num("button.radius", L.r_sm)
    if not o.w and not o.grow then o.hug = true end
    return K.cell(o)
end
-- An icon that is pressed.
function K.key(name, label, go, o)
    o = o or {}
    local side = o.side or 30
    o.icon, o.label, o.go, o.w, o.h = name, label, go, o.w or side, o.h or side
    o.is = o.is or math.min(L.icon + 1, side * 0.62)
    o.fill = o.on and (o.fill or L.selected) or o.fill or L.high
    o.fa = o.on and 1 or o.fa or 0
    o.filled = o.on or o.filled
    o.rad = o.rad or math.min(L.r_sm, side / 2)
    o.pad = 0
    return K.cell(o)
end
function K.chip(t, on, go, o)
    o = o or {}
    o.t, o.go, o.on = t, go, on
    o.fill, o.fa = on and L.accent or L.high, 1
    o.tink = on and L.on_accent or L.fg
    o.ts, o.h, o.pad = o.ts or L.label, o.h or 28, o.pad or L.md
    o.rad = math.min(L.r_full, (o.h or 28) / 2)
    o.hug = true
    return K.cell(o)
end
-- A line of a list.
function K.item(o)
    o.h = o.h or (o.sub and o.sub ~= "" and 46 or 38)
    o.grow = o.w == nil
    o.fill, o.fa = o.fill or L.selected, o.lit and 1 or o.fa or 0
    o.rad = o.rad or L.r_sm
    return K.cell(o)
end
function K.slider(v, slide, o)
    o = o or {}
    local thick = o.thick or L.slider
    o.val, o.slide, o.h = math.clamp(v or 0, 0, 1), slide, o.h or L.control
    o.grow = o.w == nil
    o.track, o.thumb = thick, math.max(thick, 7)
    o.bh, o.bt, o.bf, o.bk, o.br = thick, L.track, L.fill, L.thumb, o.thumb
    return base(o)
end
function K.switch(on, go, o)
    o = o or {}
    o.w, o.h, o.val, o.on, o.go, o.sw = 40, o.h or 24, on and 1 or 0, on, go, true
    o.bx, o.bw, o.bh, o.br = 0, 40, 22, 11
    o.bt = on and L.accent or L.highest
    o.bf, o.bk = -1, on and L.on_accent or L.dim
    o.rad = 12
    return base(o)
end
function K.meter(v, o)
    o = o or {}
    o.val, o.h = math.clamp(v or 0, 0, 1), o.h or 8
    o.grow = o.w == nil
    o.bh, o.bt, o.bf = o.thick or 6, L.track, o.ink or L.accent
    o.bx, o.track = 0, o.bh
    return base(o)
end
function K.ring(v, side, o)
    o = o or {}
    o.w, o.h, o.val = side, side, math.clamp(v or 0, 0, 1)
    o.rw = o.thick or 5
    o.rr = side / 2 - o.rw / 2 - 1
    o.bf = o.ink or L.accent
    o.t, o.ts, o.wt = o.t or "", o.ts or L.label, L.bold
    o.tink = o.tink or L.fg
    o.tx, o.ty, o.tw, o.al = 0, side / 2, side, 0.5
    o.rad = side / 2
    return base(o)
end
function K.pic(path, side, o)
    o = o or {}
    o.pic, o.w, o.h, o.is, o.ps, o.pad = path, o.w or side, o.h or side, side, side, 0
    return K.cell(o)
end

-- An app's icon, or its first letter on a tile where the themes have none.
function K.app(D, name, label, side, o)
    o = o or {}
    local path = D.icon(name)
    if path ~= "" and path then return K.pic(path, side, o) end
    local letter = K.cut(label ~= "" and label or name or "", 1):upper()
    o.t, o.ts, o.w, o.h, o.al, o.pad = letter, side * 0.5, o.w or side, o.h or side, 0.5, 0
    o.fill, o.fa, o.rad = L.highest, 1, side / 4
    return K.cell(o)
end

-- Takes what a press does out of the cells: the scene gets what is drawn, `tap` finds the rest.
local WORDS = { "go", "slide", "wheel", "hover", "also", "middle", "tip", "module" }
local function hands_of(cells)
    local hands = {}
    for i, c in cells do
        local h = {}
        for _, w in WORDS do h[w], c[w] = c[w], nil end
        hands[i - 1] = h
    end
    return hands
end
K.guess = guess

-- Cells that stand on no sheet: a bar's zone on one screen.
function K.strip(sheet, id, cells)
    for _, c in cells do fit(c) end
    K.hands[sheet] = K.hands[sheet] or {}
    K.hands[sheet][id] = hands_of(cells)
    return cells
end

-- ── sheets ──────────────────────────────────────────────────────────────

local Sheet = {}
Sheet.__index = Sheet

-- `n`: its place in `model.sheets`, from 0. `w`: the width of a row.
K.hands = {}
function K.sheet(n, w, o)
    o = o or {}
    return setmetatable({ n = n, w = w, gap = o.gap or L.xs, rows = {}, hands = {}, grounds = {}, h = 0, next = 0 }, Sheet)
end

local function put(s, row)
    s.next += 1
    row.id = row.id or s.next
    s.rows[#s.rows + 1] = row
    s.h += (row.h or 0) + (row.top or 0) + s.gap
    return row
end

-- Cells beside each other; those that `grow` share what is left.
function Sheet:line(cells, o)
    o = o or {}
    local gap, x = o.gap or L.sm, o.x or 0
    local left, growing, h = self.w - x - gap * math.max(#cells - 1, 0) - (o.right or 0), 0, o.h or 0
    for _, c in cells do
        if c.grow then growing += type(c.grow) == "number" and c.grow or 1 else left -= guess(c) end
        h = math.max(h, c.h)
    end
    local row = put(self, { id = o.id, h = h, x = x, gap = gap, top = o.top, cells = cells })
    for _, c in cells do
        if c.grow then c.w = math.max(left, 0) * (type(c.grow) == "number" and c.grow or 1) / growing end
        if c.track and not c.bw then c.bw = c.w end
        fit(c)
    end
    self.hands[row.id] = hands_of(cells)
    return self
end
-- One cell over the whole row.
function Sheet:add(c, o)
    if not c.w and not c.hug then c.grow = true end
    return self:line({ c }, o)
end
-- Cells that go on in the next line where the row is full.
function Sheet:flow(cells, o)
    o = o or {}
    local gap = o.gap or L.xs
    local line, room = {}, self.w - (o.x or 0)
    for _, c in cells do
        local w = guess(c)
        if #line > 0 and (w > room or #line >= 12) then
            self:line(line, { gap = gap, x = o.x })
            line, room = {}, self.w - (o.x or 0)
        end
        line[#line + 1] = c
        room -= w + gap
    end
    if #line > 0 then self:line(line, { gap = gap, x = o.x }) end
    return self
end
-- Words that wrap. `lines`: at most; `h`: for a sheet that has to know its own height.
function Sheet:para(t, o)
    o = o or {}
    if not t or t == "" then return self end
    local size = o.ts or L.body
    local row = put(self, {
        para = true, p = t, ps = size, pl = o.lines or 4, pink = o.tink or L.fg, fam = o.family or L.family, x = o.x or 0, top = o.top or 0, cells = {},
    })
    -- (its real height is the renderer's to say; on a ground, whose height is said here, the row keeps to this one)
    local tall = math.min(K.lines(t, size, self.w - (o.x or 0)), o.lines or 4) * size * 1.35 + (o.top or 0)
    row.h, row.tall = nil, (o.fixed or self.fixed) and tall or nil
    self.h += tall
    return self
end
function Sheet:title(t, icon, ...)
    local cells = {}
    if icon then cells[1] = K.icon(icon, { iink = L.accent, filled = true, is = L.icon + 3 }) end
    cells[#cells + 1] = K.text(t, { ts = L.title, wt = L.bold, grow = true })
    for _, c in { ... } do cells[#cells + 1] = c end
    return self:line(cells)
end
function Sheet:head(t, o)
    o = o or {}
    return self:line({ K.text(t, { ts = L.label, wt = L.medium, tink = o.ink or L.dim, h = 20, grow = true }) }, { top = o.top or 4 })
end
function Sheet:rule() return self:line({ base({ w = self.w, h = 1, fill = L.line, fa = 1, rad = 0 }) }, { top = 3 }) end
function Sheet:gapped(h) put(self, { h = h, cells = {} }) return self end
-- What `fn` adds stands on a ground of its own.
function Sheet:ground(fn, tone, pad)
    pad = pad or 12
    local was = self.fixed
    self.fixed = true
    self:gapped(#self.grounds > 0 and pad * 2 + L.sm - self.gap * 2 or 0)
    local from = self.h
    fn()
    self.fixed = was
    self.grounds[#self.grounds + 1] = { y = from, h = self.h - from - self.gap, tone = tone or L.note_bg }
    return self
end
function Sheet:empty(icon, t)
    self:gapped(L.sm)
    self:line({ K.space(), K.icon(icon, { is = 32, iink = L.dim, h = 40 }), K.space() })
    if t and t ~= "" then
        if K.wide(t, L.body) < self.w then
            self:line({ K.text(t, { tink = L.dim, w = self.w, al = 0.5 }) })
        else
            self:para(t, { tink = L.dim })
        end
    end
    return self
end

-- Writes it out: `o` is what the surface around it needs (parts/state.plm's sheets).
function Sheet:show(o)
    K.hands[self.n] = self.hands
    o = o or {}
    o.rows, o.grounds, o.gap = self.rows, self.grounds, self.gap
    return o
end

local function hand(p)
    local s = K.hands[p.sheet]
    local r = s and s[p.id]
    return r and r[p.cell]
end
on("tap", function(p)
    local h = hand(p)
    if K.heard then K.heard(p, h) end
    if not h then return end
    local f = p.button == 0 and h.go or p.button == 1 and h.also or p.button == 2 and h.middle
    if f then f(p) end
end)
on("slide", function(p)
    local h = hand(p)
    if h and h.slide then h.slide(p.v, p.done == 1 or p.done == true) end
end)
on("turn", function(p)
    local h = hand(p)
    if h and h.wheel and p.by ~= 0 then h.wheel(p.by) end
end)
on("over", function(p)
    local h = hand(p)
    if K.over then K.over(p, h) end
    if h and h.hover then h.hover(p.on == 1 or p.on == true) end
end)

return K
