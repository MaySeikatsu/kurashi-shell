//! The theme's tokens as the views use them. Nothing here, and nothing that reads it, knows a look's name (rule 4).

use std::{cell::RefCell, sync::Arc};

use slint::SharedString;

use kurashi_client::{Curves, Rgba, Tokens, Value};

use crate::{
    el::Shadow,
    units::{Ink, black, point, px},
};

thread_local!(static JAPANESE: RefCell<SharedString> = RefCell::default());

/// The look's family for Japanese, for a text that is mostly that: Slint takes one family for a text, and the system's
/// fallback for the signs it lacks knows nothing of the look (a serif would get a gothic beside it).
pub fn family_for(text: &str) -> Option<SharedString> {
    let (mut japanese, mut latin) = (0, 0);
    for c in text.chars() {
        match c {
            '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' => japanese += 1,
            c if c.is_ascii_alphabetic() => latin += 1,
            _ => {}
        }
    }
    (japanese > 0 && japanese >= latin).then(|| JAPANESE.with_borrow(Clone::clone)).filter(|f| !f.is_empty())
}

pub fn ink(c: Rgba) -> Ink {
    c.into()
}

pub struct Look {
    pub doc: Arc<Value>,
    pub t: Tokens,
    pub curves: Curves,
    /// Reduced motion while the showcase is on: nothing there may move or turn over.
    pub still: bool,
    pub fg: Ink,
    pub dim: Ink,
    pub accent: Ink,
    pub on_accent: Ink,
    pub surface: Ink,
    pub low: Ink,
    pub container: Ink,
    pub high: Ink,
    pub highest: Ink,
    pub selected: Ink,
    pub outline: Ink,
    pub line: Ink,
    pub error: Ink,
    pub success: Ink,
    pub warning: Ink,
    pub secondary: Ink,
    pub tertiary: Ink,
    pub ring: Ink,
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
    pub family: SharedString,
}

impl Look {
    pub fn new(doc: Arc<Value>) -> Self {
        let t = Tokens::new((!doc.is_null()).then(|| doc.clone()));
        let c = |token: &str, fallback: u32| {
            ink(t.color(
                token,
                Rgba::new(
                    (fallback >> 16 & 255) as f32 / 255.0,
                    (fallback >> 8 & 255) as f32 / 255.0,
                    (fallback & 255) as f32 / 255.0,
                    1.0,
                ),
            ))
        };
        // (Slint takes one family; the system's fallbacks bring the scripts and signs it lacks)
        let family =
            t.text("font.family", "Inter").split(',').next().unwrap_or("Inter").trim().trim_matches('"').into();
        Look {
            curves: t.curves(),
            still: false,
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
            family,
            t,
            doc,
        }
    }

    /// Makes this look's families the ones texts are drawn in.
    pub fn speak(&self) {
        let of = self.t.text("font.family_jp", "").split(',').next().unwrap_or("").trim().trim_matches('"').into();
        JAPANESE.set(of);
    }

    pub fn c(&self, token: &str, fallback: Ink) -> Ink {
        self.t.maybe_color(token).map_or(fallback, ink)
    }

    pub fn weight(&self, name: &str, fallback: f32) -> i32 {
        self.t.num(&format!("font.weight.{name}"), fallback) as i32
    }

    pub fn medium(&self) -> i32 {
        self.weight("medium", 500.0)
    }

    pub fn bold(&self) -> i32 {
        self.weight("bold", 700.0)
    }

    /// The first of the look's fixed-width fonts that is there, else one of those people have.
    pub fn mono(&self) -> SharedString {
        thread_local!(static FOUND: RefCell<Option<(String, SharedString)>> = const { RefCell::new(None) });
        const COMMON: [&str; 7] = [
            "JetBrains Mono",
            "Adwaita Mono",
            "Noto Sans Mono",
            "DejaVu Sans Mono",
            "Liberation Mono",
            "Fira Code",
            "Hack",
        ];
        let asked = self.t.text("font.family_mono", "monospace");
        if let Some((_, found)) = FOUND.with_borrow(|f| f.clone().filter(|f| f.0 == asked)) {
            return found;
        }
        let found = asked.split(',').map(str::trim).chain(COMMON).find(|name| crate::icons::there(name));
        let found = SharedString::from(found.unwrap_or(asked));
        FOUND.set(Some((asked.to_owned(), found.clone())));
        found
    }

    /// How long a small change of colour takes, in ms.
    pub fn quick(&self) -> f64 {
        self.curves.fast.ms().max(0.0)
    }

    /// The nested corner: what fits inside a corner of `outer` with `gap` between them.
    pub fn inner(&self, outer: f32, gap: f32) -> f32 {
        (outer - gap).max(self.r_sm.min(outer))
    }

    /// A floating surface's shadow: the look's hard one, or its soft one, or a quiet default under a card.
    pub fn shadow(&self) -> Vec<Shadow> {
        // (one vector for both: the user's strength and direction of light)
        let (hard, soft) = (self.t.num("chrome.shadow", 0.0), self.t.num("chrome.soft", 0.0));
        let (dx, dy) =
            (self.t.num("shadow.dx", 0.0), self.t.num("shadow.dy", hard + self.t.num("chrome.soft_dy", 0.0)));
        let mut out = Vec::new();
        if hard > 0.0 && (dx != 0.0 || dy != 0.0) {
            out.push(shadow(dx.round(), dy.round(), 0.0, 0.0, self.c("popup.shadow", black())));
        }
        if soft > 0.0 {
            let ink = self.c("chrome.soft_color", black());
            let alpha = self.t.num("chrome.soft_alpha", 0.0) * self.t.num("shadow.alpha_scale", 1.0);
            out.push(shadow(dx, dy, soft, 0.0, ink.opacity(alpha.min(1.0))));
        }
        out
    }
}

pub fn shadow(dx: f32, dy: f32, blur: f32, spread: f32, color: Ink) -> Shadow {
    Shadow { color, offset: point(px(dx), px(dy)), blur, spread }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn japanese_gets_its_own_family() {
        JAPANESE.set("Mincho".into());
        assert_eq!(family_for("暮らし新聞").as_deref(), Some("Mincho"));
        assert_eq!(family_for("Item 0 · 夜"), None);
        assert_eq!(family_for("16:10"), None);
        JAPANESE.set(SharedString::default());
        assert_eq!(family_for("暮らし"), None);
    }
}
