-- The settings as the daemon's schema describes them: a row's control, what unfolds under it, where its value comes from and
-- why it cannot be changed. Menus and Settings are made of these; no setting is named here.
local D = require("ui/daemon")
local H = require("ui/here")
local L = require("ui/look")
local K = require("ui/kit")
local tr = D.tr
local X = {}

function X.rows(pick)
    local out = {}
    for _, page in D.doc("schema.settings").pages or {} do
        for _, section in page.sections or {} do
            for _, row in section.rows or {} do if pick(page, section, row) then out[#out + 1] = row end end
        end
    end
    return out
end
function X.find(key) return X.rows(function(_, _, r) return r.key == key end)[1] end

-- {value, source, forced_by?, reason?}; the chosen output's own where it has one.
function X.entry(key) return D.entry(key, H.of().scope ~= "" and H.of().scope or nil) or {} end

local function op(what, key)
    local scope = H.of().scope
    if scope ~= "" then
        local row
        for _, page in D.peek("schema.settings").pages or {} do
            for _, section in page.sections or {} do for _, r in section.rows or {} do if r.key == key then row = r end end end
        end
        if row and row.per_output then what.output = scope end
    end
    return what
end
function X.write(key, value) H.apply({ op({ set = key, value = value }, key) }, key, "quick.options.refused") end
function X.reset(key) H.apply({ op({ reset = key }, key) }, key, "quick.options.refused") end

-- A style or a look is taken on by its action, which says what else of it takes effect; anything else is a value.
local TAKE = { styles = "theme.style.apply", looks = "theme.look.apply" }
local function choose(from, key, value)
    if TAKE[from] and value ~= "none" then H.request(key, TAKE[from], { name = value }, "settings.appearance.refused")
    else X.write(key, value) end
end
local GALLERY = { styles = true, looks = true, palettes = true, ["motion.profiles"] = true }

local function same(a, b)
    if type(a) ~= type(b) then return false end
    if type(a) == "number" then return math.abs(a - b) < 1e-6 end
    return a == b
end
function X.shown(v)
    if v == nil then return "" end
    if type(v) == "number" then return v == math.floor(v) and ("%d"):format(v) or (("%.3f"):format(v):gsub("0+$", "")) end
    if type(v) == "table" then
        local out = {}
        for i, x in v do if type(i) == "number" then out[i] = X.shown(x) end end
        return table.concat(out, ", ")
    end
    return tostring(v)
end
local function label_of(c) return tr(c.label or X.shown(c.value)) end

local function choices(row)
    if row.control ~= "font" or row.choices then return row.choices or {} end
    local from = X.rows(function(_, _, r) return r.choices_from == "fonts.installed" end)[1]
    return from and from.choices or {}
end
X.choices = choices

-- ── what a row says of itself ───────────────────────────────────────────

function X.source(key, entry)
    local s = entry.source or {}
    local kind, name = s.kind or "default", s.name or ""
    if kind == "nix" or kind == "forced" and name == "nix" then return tr("settings.source.nix", { path = "programs.kurashi.settings." .. key }) end
    if kind == "default" or kind == "user" then return tr("settings.source." .. kind) end
    if kind == "profile" then return tr("settings.source.profile", { name = name }) end
    if kind == "theme" then
        if name == "" then return tr("settings.source.theme_plain") end
        local pack, of = name:match("^(%a+):(.+)$")
        if pack == "style" or pack == "look" then return tr("settings.source." .. pack, { name = tr("config.choice." .. pack .. "." .. of) }) end
        return tr("settings.source.theme", { name = name })
    end
    if kind == "forced" then
        if D.has_word("settings.source.by." .. name) then return tr("settings.source.by." .. name) end
        return tr("settings.source.forced", { name = name })
    end
    return kind
end
-- Why it cannot be changed here, or "": a layer above the user's, or another setting it needs.
function X.held(row, entry)
    if (entry.forced_by or "") ~= "" then return tr("settings.source.forced", { name = entry.forced_by }) end
    local reason = entry.reason or ""
    if reason == "" then return "" end
    if reason ~= "settings.inert.requires" then return tr(reason) end
    local other = X.find(entry.inert_by)
    if not other then return tr("frontend.module.held") end
    local words = tr(other.label)
    for _, c in row.couplings or {} do
        if c.key == entry.inert_by and c.kind == "requires" and c.op == "eq" then
            for _, o in other.choices or {} do if same(o.value, c.value) then words ..= ": " .. label_of(o) end end
        end
    end
    return tr("frontend.module.needs", { key = words })
end

-- ── controls ────────────────────────────────────────────────────────────

local function unfold(key) return function() H.set({ unfolded = H.of().unfolded == key and "" or key, find = "", writing = "" }) end end
local function opener(row, words, inert, o)
    local open = H.of().unfolded == row.key
    o = o or {}
    o.trail, o.label = open and "expand_less" or "expand_more", tr(row.label) .. ": " .. words
    o.off, o.ts, o.h, o.pad, o.wt = inert, L.label, 30, 10, L.regular
    -- (its word is cut, not the row's name)
    o.w, o.most, o.al = math.min(K.wide(words, L.label) + 46, 210), nil, 0
    return K.button(words, unfold(row.key), o)
end

local function number(row, value, inert, wide)
    local key, lo, hi = row.key, row.min, row.max
    local step = (row.step or 0) > 0 and row.step or 1
    local function send(v) X.write(key, row.type == "int" and math.round(v) or math.round(v * 1e4) / 1e4) end
    local unit = row.unit or ""
    local words = X.shown(value) .. (unit ~= "" and " " .. unit or "")
    if not (lo and hi) then
        return { K.field({ key = key, value = X.shown(value), off = inert, w = 110, h = 30, label = tr(row.label), done = function(t)
            local v = tonumber(t)
            if v then send(v) end
        end }) }
    end
    return {
        K.slider(hi > lo and ((value or lo) - lo) / (hi - lo) or 0, function(v) send(math.round(v * (hi - lo) / step) * step + lo) end, { off = inert, w = wide, label = tr(row.label) .. ": " .. words }),
        K.text(words, { ts = L.label, tink = L.dim, w = 56, al = 1 }),
    }
end

-- The key's name as the config writes it.
local KEY = {
    KP_Enter = "Return", space = "Space", Prior = "Page_Up", Next = "Page_Down", comma = "Comma", period = "Period", slash = "Slash", semicolon = "Semicolon",
    apostrophe = "Apostrophe", minus = "Minus", equal = "Equal", bracketleft = "BracketLeft", bracketright = "BracketRight", backslash = "Backslash", grave = "Grave",
}
local MOD = { Super_L = 1, Super_R = 1, Control_L = 1, Control_R = 1, Alt_L = 1, Alt_R = 1, Shift_L = 1, Shift_R = 1, Meta_L = 1, Meta_R = 1, ISO_Level3_Shift = 1, Caps_Lock = 1 }
-- A key pressed while a shortcut is recorded. False when none is.
function X.record(name)
    local key = H.of().recording
    if not key then return false end
    if MOD[name] then return true end
    name = name:match("[^+]+$") or name
    name = KEY[name] or #name == 1 and name:upper() or name
    local function down(k) return held(k .. "_L") or held(k .. "_R") end
    local mods = {}
    if down("Super") then mods[#mods + 1] = "Mod" end
    if down("Control") then mods[#mods + 1] = "Ctrl" end
    if down("Alt") then mods[#mods + 1] = "Alt" end
    local strong = #mods > 0
    if down("Shift") then mods[#mods + 1] = "Shift" end
    if #mods == 0 and name == "Escape" then H.clear("recording")
    elseif #mods == 0 and name == "BackSpace" then
        H.clear("recording")
        X.write(key, "")
    elseif not strong and #name == 1 then H.set({ notice = tr("keys.recorder.needs_modifier", { key = name }) })
    else
        mods[#mods + 1] = name
        local combo = table.concat(mods, "+")
        H.clear("recording")
        for _, b in D.peek("svc.keys").binds or {} do
            if b.canon == combo:lower() and b.key ~= key then
                H.set({ taken = { key = key, combo = combo, other = b.key } })
                return true
            end
        end
        X.write(key, combo)
    end
    return true
end

-- The control of a row, as cells for the end of its line.
function X.control(row, value, inert, wide)
    local control, key, label = row.control, row.key, tr(row.label)
    if control == "toggle" then
        return { K.switch(value == true, function() X.write(key, value ~= true) end, { off = inert, label = label }) }
    elseif control == "slider" or control == "number" then return number(row, value, inert, wide or 150)
    elseif (control == "select" or control == "action_binding" or control == "curve") and row.choices or control == "font" then
        local now = type(value) == "table" and value[1] or value
        local words = X.shown(now)
        for _, c in choices(row) do if same(c.value, now) then words = label_of(c) end end
        return { opener(row, words == "" and tr("settings.ui.not_set") or words, inert) }
    elseif control == "color" then
        return {
            K.key("", label, unfold(key), { side = 28, fill = L.rgb(X.shown(value)) or L.high, on = false, fa = 1, rad = 14, off = inert, line = L.rule }),
            K.field({ key = key, value = X.shown(value), hint = "#rrggbb", off = inert, w = 110, h = 30, label = label, done = function(t) if L.rgb(t) then X.write(key, t) end end }),
        }
    elseif control == "pick_list" or control == "list" or control == "records" then
        return { opener(row, tostring(type(value) == "table" and #value or 0), inert) }
    elseif control == "shortcut" then
        D.doc("svc.keys")
        local on = H.of().recording == key
        local combo = X.shown(value)
        local words = on and tr("keys.recorder.prompt") or combo == "" and tr("keys.recorder.none") or combo:gsub("%+", " + ")
        return { K.button(words, function()
            H.clear("taken", "notice")
            H.set({ recording = not on and key or nil })
            if on then H.clear("recording") end
        end, { icon = "keyboard", iink = on and L.accent or L.dim, line = on and L.accent or 0, off = inert, ts = L.label, h = 30, label = tr("keys.recorder.name", { label = label, combo = words }) }) }
    end
    local list = type(value) == "table"
    return { K.field({ key = key, value = X.shown(value), off = inert, w = wide and wide + 60 or 200, h = 30, label = label, done = function(t)
        if list then
            local out = {}
            for part in t:gmatch("[^,]+") do
                part = part:match("^%s*(.-)%s*$")
                if part ~= "" then out[#out + 1] = part end
            end
            X.write(key, out)
        else X.write(key, t) end
    end }) }
end

-- ── what unfolds ────────────────────────────────────────────────────────

local function hsl(n)
    local r, g, b = n // 65536 % 256 / 255, n // 256 % 256 / 255, n % 256 / 255
    local hi, lo = math.max(r, g, b), math.min(r, g, b)
    local l, d = (hi + lo) / 2, hi - lo
    if d == 0 then return 0, 0, l end
    local s = d / (1 - math.abs(2 * l - 1))
    local h = hi == r and (g - b) / d % 6 or hi == g and (b - r) / d + 2 or (r - g) / d + 4
    return h / 6, s, l
end
local function rgb(h, s, l)
    local c = (1 - math.abs(2 * l - 1)) * s
    local out = 0
    for i, shift in { 0, 4, 2 } do
        local k = (h * 6 + shift) % 6
        local v = l - c / 2 + c * math.clamp(math.abs(k - 3) - 1, 0, 1)
        out += math.floor(math.clamp(v, 0, 1) * 255 + 0.5) * ({ 65536, 256, 1 })[i]
    end
    return out
end

-- A colour's three sliders: hue, saturation, lightness.
local function mixer(s, key, value)
    local now = { hsl(L.rgb(X.shown(value)) or L.accent) }
    local square = tr("palettes.picker.square_value", { s = math.round(now[2] * 100), l = math.round(now[3] * 100) })
    for i, k in { { "palette", tr("palettes.picker.hue") }, { "water_drop", square }, { "light_mode", square } } do
        s:line({ K.icon(k[1], { iink = L.dim }), K.slider(now[i], function(v)
            local c = table.clone(now)
            c[i] = v
            X.write(key, L.hex(rgb(c[1], c[2], c[3])))
        end, { label = k[2], h = 26 }) })
    end
end

local MANY = 40
local function open_list(s, row, value, inert)
    local key, from, list = row.key, row.choices_from or "", choices(row)
    local many = row.control == "pick_list" or row.control == "list"
    local find = (H.of().find or ""):lower()
    local function part(c) return find == "" or label_of(c):lower():find(find, 1, true) ~= nil end
    if #list > MANY then
        s:line({ K.field({ key = "find:" .. key, value = H.of().find or "", hint = tr("settings.ui.search"), icon = "search", typed = function(t) H.set({ find = t }) end, always = true }) })
    end
    if not many then
        local whole = type(value) == "table"
        local now = whole and value[1] or value
        local n = 0
        for _, c in list do
            if part(c) then
                n += 1
                if n > MANY then break end
                local on = same(c.value, now)
                s:add(K.item({ icon = on and "check" or "chevron_right", iink = on and L.accent or L.mix(L.dim, L.popup_bg, 0.6), t = label_of(c), h = 32, on = on, lit = on, off = inert, go = function()
                    choose(from, key, whole and { c.value } or c.value)
                    H.set({ unfolded = "", find = "" })
                end }), { x = L.md })
            end
        end
        return
    end
    local names = {}
    for _, c in list do names[X.shown(c.value)] = label_of(c) end
    value = type(value) == "table" and value or {}
    local function edit(fn) return function()
        local new = table.clone(value)
        fn(new)
        X.write(key, new)
    end end
    local has = {}
    for i, v in value do
        local id = X.shown(v)
        local name = names[id] or id
        has[id] = true
        s:line({
            K.text(name, { grow = true, h = 30 }),
            K.key("arrow_upward", name, edit(function(l) l[i], l[i - 1] = l[i - 1], l[i] end), { side = 26, off = i == 1 or inert }),
            K.key("arrow_downward", name, edit(function(l) l[i], l[i + 1] = l[i + 1], l[i] end), { side = 26, off = i == #value or inert }),
            K.key("close", name, edit(function(l) table.remove(l, i) end), { side = 26, off = inert }),
        }, { x = L.md, gap = 2 })
    end
    local chips = {}
    for _, c in list do
        if not has[X.shown(c.value)] and part(c) and #chips < MANY then
            chips[#chips + 1] = K.chip("+ " .. label_of(c), false, not inert and edit(function(l) l[#l + 1] = c.value end) or nil, { off = inert })
        end
    end
    s:flow(chips, { x = L.md })
    if #list == 0 then
        s:line({ K.field({ key = key .. "+", hint = "+", off = inert, w = 260, h = 30, done = function(t)
            t = t:match("^%s*(.-)%s*$")
            if t ~= "" then edit(function(l) l[#l + 1] = t end)() end
        end }) }, { x = L.md })
    end
end

-- The records of a setting: a list, and the form of the one that is edited.
local function form(s, key, spec, list)
    local d = H.of().draft
    local new = d.at > #list
    s:head(tr(new and "settings.records.add_title" or "settings.records.edit_title"))
    local function put(name, v)
        local fields = table.clone(d.fields)
        fields[name] = v
        H.set({ draft = { key = key, at = d.at, fields = fields } })
    end
    local function done()
        local out = table.clone(list)
        out[d.at] = H.of().draft.fields
        H.clear("draft")
        X.write(key, out)
    end
    for _, f in spec.fields or {} do
        local label = tr((f.label or "") ~= "" and f.label or f.key)
        local v = d.fields[f.key]
        if f.type == "bool" then s:line({ K.text(label, { grow = true, ts = L.label, h = 30 }), K.switch(v == true, function() put(f.key, v ~= true) end, { label = label }) }, { x = L.md })
        elseif f.type == "enum" then
            s:line({ K.text(label, { ts = L.caption, tink = L.dim, h = 18 }) }, { x = L.md })
            local chips = {}
            for i, c in f.choices or {} do
                local value = type(c) == "table" and c.value or c
                chips[i] = K.chip(tr(type(c) == "table" and (c.label or "") ~= "" and c.label or X.shown(value)), same(v, value), function() put(f.key, value) end)
            end
            s:flow(chips, { x = L.md })
        else
            local function read(t)
                if t == "" then return nil end
                return f.type == "int" and tonumber(t) or t
            end
            s:line({
                K.text(label, { ts = L.label, tink = L.dim, w = 130, h = 32 }),
                K.field({ key = key .. "." .. f.key, value = X.shown(v), hint = label, h = 32, done = function(t)
                    put(f.key, read(t))
                    done()
                end, typed = function(t) d.fields[f.key] = read(t) end }),
            }, { x = L.md })
        end
    end
    s:line({ K.button(tr("settings.records.save"), done, { primary = true, h = 30 }), K.button(tr("settings.records.cancel"), function() H.clear("draft") end, { h = 30 }) }, { x = L.md })
end
local function records(s, row, value, inert)
    local key, spec = row.key, row.record or {}
    local list = type(value) == "table" and value or {}
    local named = (spec.item_label or "") ~= "" and spec.item_label or spec.fields and spec.fields[1] and spec.fields[1].key
    local draft = H.of().draft
    if draft and draft.key ~= key then draft = nil end
    -- (a mod may bring an editor of its own for its entries)
    local function open(at, entry) return function()
        if (spec.editor or "") ~= "" then return D.act(spec.editor, entry and { rule = entry[spec.unique or ""] } or { new = true }) end
        local fields = entry and table.clone(entry) or {}
        if not entry then for _, f in spec.fields or {} do fields[f.key] = f.default end end
        H.set({ draft = { key = key, at = at, fields = fields } })
    end end
    local function edit(fn) return function()
        local new = table.clone(list)
        fn(new)
        X.write(key, new)
    end end
    if #list == 0 and not draft then s:line({ K.text(tr("settings.records.empty"), { ts = L.label, tink = L.dim, h = 26 }) }, { x = L.md }) end
    for i, e in list do
        if draft and draft.at == i then form(s, key, spec, list)
        else
            local name = X.shown(e[named or ""])
            if name == "" then name = tr("settings.records.untitled") end
            s:line({
                K.text(("%d.  %s"):format(i, name), { grow = true, h = 30 }),
                K.key("arrow_upward", tr("settings.records.up", { item = name }), edit(function(l) l[i], l[i - 1] = l[i - 1], l[i] end), { side = 26, off = i == 1 or inert }),
                K.key("arrow_downward", tr("settings.records.down", { item = name }), edit(function(l) l[i], l[i + 1] = l[i + 1], l[i] end), { side = 26, off = i == #list or inert }),
                K.key("edit", tr("settings.records.edit_for", { item = name }), open(i, e), { side = 26, off = inert }),
                K.key("close", tr("settings.records.remove", { item = name }), edit(function(l) table.remove(l, i) end), { side = 26, off = inert }),
            }, { x = L.md, gap = 2 })
        end
    end
    if draft and draft.at > #list then form(s, key, spec, list)
    elseif not draft then s:line({ K.button(tr("settings.records.add"), open(#list + 1), { h = 30, off = inert }) }, { x = L.md }) end
end

-- The choices of a gallery, in their categories: what is in effect is lit.
local function gallery(s, row, value, inert)
    local groups, by = {}, {}
    for _, c in row.choices or {} do
        local g = c.group or ""
        if not by[g] then
            by[g] = {}
            groups[#groups + 1] = g
        end
        table.insert(by[g], c)
    end
    for _, g in groups do
        if D.has_word("appearance.category." .. g) then s:head(tr("appearance.category." .. g)) end
        local chips = {}
        for i, c in by[g] do
            chips[i] = K.chip(label_of(c), same(c.value, value), not inert and function() choose(row.choices_from, row.key, c.value) end or nil, { off = inert })
        end
        s:flow(chips)
    end
end

-- ── a row ───────────────────────────────────────────────────────────────

-- Its name, its control, and under it why it is held or what failed. `help`: with its description and where its value
-- comes from, and its gallery open: a page of Settings. `lit`: the one a
-- link led to.
function X.row(s, row, help, lit)
    local key = row.key
    local entry = X.entry(key)
    local value = entry.value
    if value == nil then value = row.default end
    local why = X.held(row, entry)
    local inert = why ~= ""
    local label = tr(row.label)
    local open = help and GALLERY[row.choices_from or ""]
    local kind = (entry.source or {}).kind
    local own = kind == "user" or kind == "gui"
    local cells = { K.text(label, { grow = true, h = 34, tink = lit and L.accent or inert and L.dim or L.fg, wt = lit and L.bold or nil }) }
    if not open then for _, c in X.control(row, value, inert, help and 220 or nil) do cells[#cells + 1] = c end end
    if help then
        cells[#cells + 1] = own and not inert and K.key("undo", tr("settings.reset"), function() X.reset(key) end, { side = 26 }) or K.space(26)
    end
    s:line(cells)
    if help then
        local words = X.source(key, entry)
        if row.restart then words ..= " · " .. tr("settings.ui.restart") end
        if row.per_output then words ..= " · " .. tr("settings.ui.per_output") end
        if (row.help or "") ~= "" then s:para(tr(row.help), { ts = L.label, tink = L.dim, lines = 4 }) end
        s:para(words, { ts = L.caption, tink = own and L.accent or L.dim, lines = 1 })
    end
    if inert then s:para(why, { ts = L.caption, tink = L.warning, lines = 2 }) end
    local failed = H.failed(key)
    if failed then s:para(failed, { ts = L.label, tink = L.error, lines = 3 }) end
    if open then return gallery(s, row, value, inert) end
    if row.control == "shortcut" then
        local taken = H.of().taken
        if taken and taken.key == key then
            local other = X.find(taken.other)
            s:para(tr("keys.recorder.taken", { combo = taken.combo, action = tr(other and other.label or taken.other) }), { ts = L.caption, lines = 3 })
            s:line({
                K.button(tr("keys.recorder.replace"), function()
                    H.apply({ { set = key, value = taken.combo }, { set = taken.other, value = "" } }, key, "quick.options.refused")
                    H.clear("taken")
                end, { primary = true, h = 30 }),
                K.button(tr("keys.recorder.cancel"), function() H.clear("taken") end, { h = 30 }),
            })
        elseif H.of().recording == key then s:para(H.of().notice or tr("keys.recorder.hint"), { ts = L.caption, tink = L.dim, lines = 2 }) end
        return
    end
    if H.of().unfolded ~= key then return end
    if row.control == "color" then mixer(s, key, value)
    elseif row.control == "records" then records(s, row, value, inert)
    else open_list(s, row, value, inert) end
end

return X
