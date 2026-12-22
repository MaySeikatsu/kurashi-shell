-- The theme's tokens: a colour is one number (0xRRGGBB), a size a number. No name of a look is asked.
local D = require("ui/daemon")
local L = {}

-- The name here, the token, and the colour (or the name of the one above) where a look does not say it.
local COLORS = {
    { "fg", "color.on_surface", "#e9e4d8" },
    { "dim", "color.on_surface_variant", "#b9b2a6" },
    { "accent", "color.accent", "#c9404b" },
    { "on_accent", "color.on_accent", "#fff6f1" },
    { "surface", "color.surface", "#1b1a1e" },
    { "low", "color.surface_container_low", "#212024" },
    { "container", "color.surface_container", "#252329" },
    { "high", "color.surface_container_high", "#2f2c33" },
    { "highest", "color.surface_container_highest", "#383638" },
    { "selected", "color.selected", "#4e3038" },
    { "line", "color.outline_variant", "#444243" },
    { "error", "color.error", "#e46962" },
    { "success", "color.success", "#7fb069" },
    { "warning", "color.warning", "#e0a33b" },
    { "secondary", "color.secondary", "#5b7fa6" },
    { "tertiary", "color.tertiary", "#8fa868" },
    { "d1", "color.data.1", "accent" },
    { "d2", "color.data.2", "secondary" },
    { "d3", "color.data.3", "tertiary" },
    { "d4", "color.data.4", "warning" },
    { "bar_bg", "bar.bg", "surface" },
    { "bar_fg", "bar.fg", "fg" },
    { "island_bg", "island.bg", "high" },
    { "island_fg", "island.fg", "fg" },
    { "shadow", "chrome.soft_color", "#000000" },
    { "ring", "focus.ring", "accent" },
    { "track", "slider.track", "highest" },
    { "fill", "slider.fill", "accent" },
    { "thumb", "slider.thumb", "fg" },
    { "popup_bg", "popup.bg", "surface" },
    { "note_bg", "notification.bg", "low" },
    { "osd_bg", "osd.bg", "surface" },
    { "dock_bg", "dock.bg", "surface" },
    { "card_bg", "card.bg", "container" },
    { "tile_bg", "quick.tile.bg", "high" },
    { "tile_on", "quick.tile.on.bg", "accent" },
    { "tile_on_fg", "quick.tile.on.fg", "on_accent" },
    { "field_bg", "field.bg", "high" },
    { "rule", "chrome.outline_color", "line" },
}

-- "#rrggbb" as a number; the alpha Qt writes in front, apart.
function L.rgb(text)
    if type(text) ~= "string" then return nil end
    local hex = text:match("^#(%x+)$")
    if not hex then return nil end
    if #hex == 3 then hex = hex:gsub("%x", "%0%0") end
    local alpha = 1
    if #hex == 8 then alpha, hex = tonumber(hex:sub(1, 2), 16) / 255, hex:sub(3) end
    if #hex ~= 6 then return nil end
    return tonumber(hex, 16), alpha
end
function L.hex(n) return ("#%06x"):format(n) end
function L.mix(a, b, t)
    local out = 0
    for _, unit in { 65536, 256, 1 } do
        local x, y = a // unit % 256, b // unit % 256
        out += math.floor(x + (y - x) * t + 0.5) * unit
    end
    return out
end

-- How well one colour is read on another (WCAG).
local function light(n)
    local out = 0
    for unit, part in { [65536] = 0.2126, [256] = 0.7152, [1] = 0.0722 } do
        local v = n // unit % 256 / 255
        out += part * (v <= 0.04045 and v / 12.92 or ((v + 0.055) / 1.055) ^ 2.4)
    end
    return out
end
function L.contrast(a, b)
    local x, y = light(a), light(b)
    return (math.max(x, y) + 0.05) / (math.min(x, y) + 0.05)
end

local NUMBERS = {
    xs = { "space.xs", 4 }, sm = { "space.sm", 8 }, md = { "space.md", 12 }, lg = { "space.lg", 16 }, xl = { "space.xl", 24 },
    r_sm = { "radius.sm", 6 }, r_md = { "radius.md", 12 }, r_lg = { "radius.lg", 18 }, r_full = { "radius.full", 999 },
    caption = { "font.size.caption", 11 }, label = { "font.size.label", 12 }, body = { "font.size.body", 13 },
    title = { "font.size.title", 16 }, display = { "font.size.display", 24 }, icon = { "icon.size", 17 },
    regular = { "font.weight.regular", 400 }, medium = { "font.weight.medium", 500 }, bold = { "font.weight.bold", 700 },
    control = { "control.height", 36 }, slider = { "slider.height", 6 },
}

local tokens = {}
function L.token(name) return tokens[name] end
function L.num(name, fallback)
    local v = tokens[name]
    return type(v) == "number" and v or fallback
end
function L.text(name, fallback)
    local v = tokens[name]
    return type(v) == "string" and v ~= "" and v or fallback
end
function L.color(name, fallback) return (L.rgb(tokens[name])) or fallback end
-- Which way a surface comes and goes: "none" and "fade" do not grow.
function L.grows(surface)
    local form = L.text("motion.form." .. surface .. ".open", "grow")
    return form ~= "none" and form ~= "fade"
end

local function read()
    local theme = D.doc("theme")
    tokens = theme.tokens or {}
    L.appearance = theme.appearance or {}
    for _, c in COLORS do L[c[1]] = L.rgb(tokens[c[2]]) or L[c[3]] or L.rgb(c[3]) end
    for name, n in NUMBERS do L[name] = L.num(n[1], n[2]) end
    -- (a list of families: pleamar takes one, and falls back by itself)
    local family = L.text("font.family", "Inter")
    if D.locale():sub(1, 2) == "ja" then family = L.text("font.family_jp", family) end
    L.family = (family:match("^%s*([^,]+)") or family):gsub("[\"']", "")
    L.mono = (L.text("font.family_mono", "monospace"):match("^%s*([^,]+)") or "monospace"):gsub("[\"']", "")
    text.face = L.family
    L.alpha = math.clamp(L.num("color.surface_alpha", 1), 0, 1)
    L.blur = tokens.blur == true and L.alpha < 1
    if not L.blur then L.alpha = 1 end
    L.glass = L.blur and 1 or 0
    fact["hue.fg"], fact["hue.line"], fact["hue.ring"], fact["hue.track"], fact["hue.shadow"], fact["hue.mic"] = L.fg, L.rule, L.ring, L.track, L.shadow, L.error
    fact["hue.dim"], fact["hue.surface"], fact["hue.high"], fact["hue.error"], fact["hue.warning"] = L.dim, L.surface, L.high, L.error, L.warning
    fact["hue.low"] = L.low
    fact["hue.glow"] = L.mix(L.surface, L.accent, 0.14)
    fact["look.edge"] = L.num("chrome.outline", 1) > 0 and 1 or 0
    fact["look.soft"] = L.num("chrome.soft", 0)
    fact["look.soft_dy"] = L.num("chrome.soft_dy", 0)
    fact["look.soft_a"] = L.num("chrome.soft", 0) > 0 and L.num("chrome.soft_alpha", 0.45) or 0
    fact["look.bevel"] = L.num("bevel.width", 0)
    fact["look.inner"] = L.text("decor.border.line", "") ~= "" and L.num("decor.border.line_width", 0) or 0
    fact["hue.light"], fact["hue.light2"] = L.color("bevel.light", 0xffffff), L.color("bevel.light2", 0xdfdfdf)
    fact["hue.dark"], fact["hue.dark2"] = L.color("bevel.dark", 0), L.color("bevel.dark2", 0x808080)
    fact["hue.inner"] = L.color("decor.border.color", L.line)
    L.raised = L.num("bevel.width", 0) > 0
    -- The bar's own ground, where the look has one, and an ink that is read on it.
    local fills = tokens["decor.bar.fill"]
    local first, last = L.rgb(type(fills) == "table" and fills[1] or nil), L.rgb(type(fills) == "table" and fills[#fills] or nil)
    L.bar_bg, L.bar_last = first or L.bar_bg, last or first or L.bar_bg
    L.bar_gloss = L.num("decor.bar.gloss", 0)
    if first and L.contrast(L.bar_fg, first) < 4.5 then L.bar_fg = L.contrast(0xffffff, first) > L.contrast(0, first) and 0xffffff or 0 end
    fact["look.dx"] = L.num("shadow.dx", 0)
    fact["look.dy"] = L.num("shadow.dy", 0)
end

for _, c in COLORS do L[c[1]] = L[c[3]] or L.rgb(c[3]) end
for name, n in NUMBERS do L[name] = n[2] end
L.family, L.mono, L.alpha, L.glass, L.blur, L.appearance = "Inter", "monospace", 1, 0, false, {}
L.bar_last, L.bar_gloss, L.raised = L.bar_bg, 0, false
-- (the first view there is: what is drawn after it in the same round has the new theme already)
D.view("look", read)

return L
