//! The theme's tokens by type (rule 4: a renderer asks for a token by its name and knows no look's name).

use std::sync::Arc;

use serde_json::Value;

use crate::motion::Curves;
use crate::value::Look;

/// A colour, 0..1 per channel, not premultiplied, sRGB.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Rgba { r, g, b, a }
    }

    pub const CLEAR: Rgba = Rgba::new(0.0, 0.0, 0.0, 0.0);

    /// `0xrrggbb`, opaque.
    pub const fn hex(v: u32) -> Self {
        Rgba::new(
            ((v >> 16) & 0xff) as f32 / 255.0,
            ((v >> 8) & 0xff) as f32 / 255.0,
            (v & 0xff) as f32 / 255.0,
            1.0,
        )
    }

    /// `#rgb`, `#rrggbb`, or `#aarrggbb` as Qt writes an alpha.
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#')?;
        let v = u32::from_str_radix(digits, 16).ok()?;
        match digits.len() {
            3 => {
                let (r, g, b) = ((v >> 8) & 0xf, (v >> 4) & 0xf, v & 0xf);
                Some(Rgba::hex(((r << 16) | (g << 8) | b) * 0x11))
            }
            6 => Some(Rgba::hex(v)),
            8 => Some(Rgba::hex(v & 0xff_ffff).alpha((v >> 24) as f32 / 255.0)),
            _ => None,
        }
    }

    /// The same colour at this opacity.
    pub fn alpha(self, a: f32) -> Self {
        Rgba {
            a: a.clamp(0.0, 1.0),
            ..self
        }
    }

    /// The same colour, `f` times as opaque.
    pub fn fade(self, f: f32) -> Self {
        self.alpha(self.a * f)
    }

    /// From this colour towards `to`.
    pub fn mix(self, to: Rgba, t: f32) -> Self {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Rgba::new(
            l(self.r, to.r),
            l(self.g, to.g),
            l(self.b, to.b),
            l(self.a, to.a),
        )
    }

    /// `over` laid on this one (Qt.tint).
    pub fn tint(self, over: Rgba) -> Self {
        let l = |a: f32, b: f32| b * over.a + a * (1.0 - over.a);
        Rgba::new(
            l(self.r, over.r),
            l(self.g, over.g),
            l(self.b, over.b),
            over.a + self.a * (1.0 - over.a),
        )
    }

    /// WCAG's relative luminance.
    pub fn luminance(self) -> f32 {
        let lin = |c: f32| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(self.r) + 0.7152 * lin(self.g) + 0.0722 * lin(self.b)
    }
}

/// The `theme` document's tokens. The fallbacks a caller gives stand only until the daemon has sent the theme.
#[derive(Debug, Clone, Default)]
pub struct Tokens {
    doc: Option<Arc<Value>>,
}

impl Tokens {
    pub fn new(doc: Option<Arc<Value>>) -> Self {
        Tokens { doc }
    }

    pub fn is_empty(&self) -> bool {
        self.doc.is_none()
    }

    /// The document's part outside the tokens (`appearance`: the names in effect, for a chooser and for tests).
    pub fn appearance(&self) -> &Value {
        self.doc
            .as_deref()
            .and_then(|d| d.get("appearance"))
            .unwrap_or(&Value::Null)
    }

    pub fn get(&self, token: &str) -> Option<&Value> {
        self.doc.as_deref()?.get("tokens")?.get(token)
    }

    /// A colour; `fallback` too where the token is `""` (a decor role left to the part).
    pub fn color(&self, token: &str, fallback: Rgba) -> Rgba {
        self.maybe_color(token).unwrap_or(fallback)
    }

    pub fn maybe_color(&self, token: &str) -> Option<Rgba> {
        self.get(token)
            .and_then(Value::as_str)
            .and_then(Rgba::parse)
    }

    pub fn num(&self, token: &str, fallback: f32) -> f32 {
        self.get(token)
            .and_then(Value::as_f64)
            .map_or(fallback, |v| v as f32)
    }

    pub fn on(&self, token: &str) -> bool {
        self.get(token).and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn text<'a>(&'a self, token: &str, fallback: &'a str) -> &'a str {
        self.get(token).and_then(Value::as_str).unwrap_or(fallback)
    }

    /// A list of colours (`decor.bar.fill`, a title bar's gradient).
    pub fn colors(&self, token: &str) -> Vec<Rgba> {
        self.get(token)
            .and_then(Value::as_array)
            .map(|l| l.iter().filter_map(|c| Rgba::parse(c.as_str()?)).collect())
            .unwrap_or_default()
    }

    pub fn curves(&self) -> Curves {
        let curve = |role: &str| self.get(&format!("motion.curve.{role}")).into();
        Curves {
            open: curve("open"),
            close: curve("close"),
            fast: curve("fast"),
            effects: curve("effects"),
        }
    }

    /// The form a surface class moves with (`motion.form.<surface>.<open|close>`).
    pub fn form(&self, surface: &str, opening: bool) -> &str {
        let way = if opening { "open" } else { "close" };
        self.text(&format!("motion.form.{surface}.{way}"), "grow")
    }
}

/// A config key's value and where it comes from, from the `config` document (rule 2: a control shows both).
pub struct Setting<'a>(pub &'a Value);

impl<'a> Setting<'a> {
    /// `output`'s own value where the key is per output and that output has one.
    pub fn of(config: &'a Value, key: &str, output: Option<&str>) -> Option<Self> {
        output
            .and_then(|o| config.get("outputs")?.get(o)?.get(key))
            .or_else(|| config.get("values")?.get(key))
            .map(Setting)
    }

    pub fn value(&self) -> &'a Value {
        self.0.get("value").unwrap_or(&Value::Null)
    }

    /// `default`, `theme`, `profile`, `nix`, `user` or `forced`, and the name it goes by.
    pub fn source(&self) -> (&'a str, &'a str) {
        (self.0.text("source.kind"), self.0.text("source.name"))
    }

    pub fn is_forced(&self) -> bool {
        self.0.has("forced_by") || matches!(self.source().0, "forced" | "nix")
    }

    /// Why the value is not in effect or cannot be set (an i18n key).
    pub fn reason(&self) -> &'a str {
        self.0.text("reason")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tokens_by_type() {
        let t = Tokens::new(Some(Arc::new(json!({"tokens": {
            "color.accent": "#c9404b", "decor.menu.fill": "", "space.md": 12, "blur": true,
            "decor.title.fill": ["#000000", "#ffffff"],
            "motion.curve.open": {"kind": "linear", "ms": 100},
        }}))));
        assert_eq!(t.color("color.accent", Rgba::CLEAR), Rgba::hex(0xc9404b));
        assert_eq!(t.color("decor.menu.fill", Rgba::hex(1)), Rgba::hex(1));
        assert_eq!(t.num("space.md", 0.0), 12.0);
        assert!(t.on("blur"));
        assert_eq!(t.colors("decor.title.fill").len(), 2);
        assert_eq!(t.curves().open.ms(), 100.0);
        assert_eq!(t.form("panel", true), "grow");
    }

    #[test]
    fn colours_parse_as_qt_writes_them() {
        assert_eq!(
            Rgba::parse("#80ff0000").map(|c| (c.r, c.a > 0.5)),
            Some((1.0, true))
        );
        assert_eq!(Rgba::parse("#fff"), Some(Rgba::hex(0xffffff)));
        assert_eq!(Rgba::parse("red"), None);
    }

    #[test]
    fn a_setting_says_its_source() {
        let c = json!({"values": {"a": {"value": 1, "source": {"kind": "default"}}},
            "outputs": {"X": {"a": {"value": 2, "source": {"kind": "forced", "name": "a11y"}, "reason": "r"}}}});
        let s = Setting::of(&c, "a", Some("X")).unwrap();
        assert_eq!(
            (s.value().as_i64(), s.is_forced(), s.reason()),
            (Some(2), true, "r")
        );
        assert_eq!(Setting::of(&c, "a", Some("Y")).unwrap().value(), 1);
        assert!(Setting::of(&c, "b", None).is_none());
    }
}
