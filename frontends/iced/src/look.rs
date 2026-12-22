//! The theme's tokens as `el`'s values. Nothing here, and nothing that reads it, knows a look's name (rule 4).

use std::{cell::RefCell, sync::Arc};

use el::{App, BoxShadow, Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, Hsla, SharedString, point, px};
use kurashi_client::{Curves, Rgba, Tokens, Value};

pub fn hsla(c: Rgba) -> Hsla {
    el::Rgba { r: c.r, g: c.g, b: c.b, a: c.a }.into()
}

pub struct Look {
    pub doc: Arc<Value>,
    pub t: Tokens,
    pub curves: Curves,
    pub fg: Hsla,
    pub dim: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub surface: Hsla,
    pub low: Hsla,
    pub container: Hsla,
    pub high: Hsla,
    pub highest: Hsla,
    pub selected: Hsla,
    pub outline: Hsla,
    pub line: Hsla,
    pub error: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub secondary: Hsla,
    pub tertiary: Hsla,
    pub ring: Hsla,
    /// What a surface lets through (`color.surface_alpha`; 1 without blur under it).
    pub alpha: f32,
    pub blur: bool,
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub xl: f32,
    pub r_sm: f32,
    pub r_md: f32,
    pub r_lg: f32,
    pub r_full: f32,
    pub caption: f32,
    pub label: f32,
    pub body: f32,
    pub title: f32,
    pub display: f32,
    pub icon: f32,
    pub font: Font,
}

impl Look {
    pub fn new(doc: Arc<Value>) -> Self {
        let t = Tokens::new((!doc.is_null()).then(|| doc.clone()));
        let c = |token: &str, fallback: u32| {
            hsla(t.color(
                token,
                Rgba::new(
                    (fallback >> 16 & 255) as f32 / 255.0,
                    (fallback >> 8 & 255) as f32 / 255.0,
                    (fallback & 255) as f32 / 255.0,
                    1.0,
                ),
            ))
        };
        let families: Vec<String> = [t.text("font.family_jp", "Noto Sans CJK JP"), "Noto Sans", "Noto Color Emoji"]
            .into_iter()
            .filter(|f| !f.is_empty())
            .map(str::to_owned)
            .collect();
        let font = Font {
            family: t.text("font.family", "Inter").to_owned().into(),
            features: FontFeatures::default(),
            fallbacks: Some(FontFallbacks::from_fonts(families)),
            weight: FontWeight(t.num("font.weight.regular", 400.0)),
            style: FontStyle::Normal,
        };
        Look {
            curves: t.curves(),
            fg: c("color.on_surface", 0xe9e4d8),
            dim: c("color.on_surface_variant", 0xb9b2a6),
            accent: c("color.accent", 0xc9404b),
            on_accent: c("color.on_accent", 0xfff6f1),
            surface: c("color.surface", 0x1b1a1e),
            low: c("color.surface_container_low", 0x212024),
            container: c("color.surface_container", 0x252329),
            high: c("color.surface_container_high", 0x2f2c33),
            highest: c("color.surface_container_highest", 0x383638),
            selected: c("color.selected", 0x4e3038),
            outline: c("color.outline", 0x5a5560),
            line: c("color.outline_variant", 0x444243),
            error: c("color.error", 0xe46962),
            success: c("color.success", 0x7fb069),
            warning: c("color.warning", 0xe0a33b),
            secondary: c("color.secondary", 0x5b7fa6),
            tertiary: c("color.tertiary", 0x8fa868),
            ring: c("focus.ring", 0xc9404b),
            alpha: t.num("color.surface_alpha", 1.0).clamp(0.0, 1.0),
            blur: t.on("blur"),
            xs: t.num("space.xs", 4.0),
            sm: t.num("space.sm", 8.0),
            md: t.num("space.md", 12.0),
            lg: t.num("space.lg", 16.0),
            xl: t.num("space.xl", 24.0),
            r_sm: t.num("radius.sm", 6.0),
            r_md: t.num("radius.md", 12.0),
            r_lg: t.num("radius.lg", 18.0),
            r_full: t.num("radius.full", 999.0),
            caption: t.num("font.size.caption", 11.0),
            label: t.num("font.size.label", 12.0),
            body: t.num("font.size.body", 13.0),
            title: t.num("font.size.title", 16.0),
            display: t.num("font.size.display", 24.0),
            icon: t.num("icon.size", 17.0),
            font,
            t,
            doc,
        }
    }

    pub fn c(&self, token: &str, fallback: Hsla) -> Hsla {
        self.t.maybe_color(token).map_or(fallback, hsla)
    }

    pub fn weight(&self, name: &str, fallback: f32) -> FontWeight {
        FontWeight(self.t.num(&format!("font.weight.{name}"), fallback))
    }

    pub fn medium(&self) -> FontWeight {
        self.weight("medium", 500.0)
    }

    /// Whether the motion profile lets `surface` only fade, without a move.
    pub fn fades(&self, surface: &str, opening: bool) -> bool {
        matches!(self.t.form(surface, opening), "none" | "fade")
    }

    pub fn bold(&self) -> FontWeight {
        self.weight("bold", 700.0)
    }

    /// The first of the look's fixed-width fonts that is there; fontconfig answers for "monospace". Without fontconfig a font
    /// has only its own name, so the ones people have are tried.
    pub fn mono(&self, cx: &App) -> SharedString {
        thread_local!(static FOUND: RefCell<Option<(String, SharedString)>> = const { RefCell::new(None) });
        const COMMON: [&str; 8] = [
            "JetBrains Mono",
            "Adwaita Mono",
            "Noto Sans Mono",
            "DejaVu Sans Mono",
            "Liberation Mono",
            "Fira Code",
            "Hack",
            "JetBrainsMono Nerd Font",
        ];
        let asked = self.t.text("font.family_mono", "monospace");
        if let Some((_, found)) = FOUND.with_borrow(|f| f.clone().filter(|f| f.0 == asked)) {
            return found;
        }
        let there = cx.text_system().all_font_names();
        let list = asked.split(',').map(str::trim).chain(COMMON);
        let found = list
            .into_iter()
            .find(|name| there.iter().any(|t| t == name))
            .or_else(|| there.iter().map(String::as_str).find(|t| t.contains(" Mono")))
            .unwrap_or(asked)
            .to_owned();
        let found = SharedString::from(found);
        FOUND.set(Some((asked.to_owned(), found.clone())));
        found
    }

    /// The nested corner: what fits inside a corner of `outer` with `gap` between them.
    pub fn inner(&self, outer: f32, gap: f32) -> f32 {
        (outer - gap).max(self.r_sm.min(outer))
    }

    /// A floating surface's shadow: the look's hard one, or its soft one, or a quiet default under a card.
    pub fn shadow(&self) -> Vec<BoxShadow> {
        // (one vector for both: the user's strength and direction of light)
        let (hard, soft) = (self.t.num("chrome.shadow", 0.0), self.t.num("chrome.soft", 0.0));
        let (dx, dy) =
            (self.t.num("shadow.dx", 0.0), self.t.num("shadow.dy", hard + self.t.num("chrome.soft_dy", 0.0)));
        let mut out = Vec::new();
        if hard > 0.0 && (dx != 0.0 || dy != 0.0) {
            out.push(shadow(dx.round(), dy.round(), 0.0, 0.0, self.c("popup.shadow", el::black())));
        }
        if soft > 0.0 {
            let ink = self.c("chrome.soft_color", el::black());
            let alpha = self.t.num("chrome.soft_alpha", 0.0) * self.t.num("shadow.alpha_scale", 1.0);
            out.push(shadow(dx, dy, soft, 0.0, ink.opacity(alpha.min(1.0))));
        }
        out
    }
}

pub fn shadow(dx: f32, dy: f32, blur: f32, spread: f32, color: Hsla) -> BoxShadow {
    BoxShadow { color, offset: point(px(dx), px(dy)), blur_radius: px(blur), spread_radius: px(spread) }
}
