//! The system's fonts, asked of fontconfig when they are needed. fontdb reads every font file there is at start
//! (seconds with thousands of fonts), and cosmic-text opens every face of another weight for each new kind of text. Here
//! the database holds the families that were asked for and those a missing glyph brought in, from fontconfig's cache.

use std::{
    ffi::{CStr, CString},
    path::PathBuf,
    ptr::null_mut,
};

use fontconfig::{
    Fc, FcCharSet, FcMatchPattern, FcObjectSet, FcPattern, FcResultMatch, constants as fc, statics::LIB_RESULT,
};
use iced_graphics::text::cosmic_text::{
    Stretch, Style, Weight,
    fontdb::{FaceInfo, ID, Language, Source},
};

const GENERIC: [&str; 6] = ["monospace", "sans-serif", "serif", "cursive", "fantasy", "system-ui"];

/// Weights as fontconfig counts them, and as fonts do.
const WEIGHTS: [(f64, f64); 12] = [
    (0., 100.),
    (40., 200.),
    (50., 300.),
    (55., 350.),
    (75., 380.),
    (80., 400.),
    (100., 500.),
    (180., 600.),
    (200., 700.),
    (205., 800.),
    (210., 900.),
    (215., 950.),
];

pub struct SystemFonts(&'static Fc);

struct Pattern(&'static Fc, *mut FcPattern);

impl Drop for Pattern {
    fn drop(&mut self) {
        // SAFETY: made by fontconfig and owned here.
        unsafe { (self.0.FcPatternDestroy)(self.1) };
    }
}

impl Pattern {
    fn text(&self, key: &CStr, n: i32) -> Option<String> {
        let mut out = null_mut();
        // SAFETY: the string belongs to the pattern and is copied before the pattern goes.
        unsafe {
            ((self.0.FcPatternGetString)(self.1, key.as_ptr(), n, &mut out) == FcResultMatch && !out.is_null())
                .then(|| CStr::from_ptr(out.cast()).to_string_lossy().into_owned())
        }
    }

    fn number(&self, key: &CStr) -> Option<f64> {
        let mut out = 0.;
        // SAFETY: a plain number is written to a local. A range (a variable font's weight) is no match.
        unsafe { (self.0.FcPatternGetDouble)(self.1, key.as_ptr(), 0, &mut out) == FcResultMatch }.then_some(out)
    }

    fn index(&self) -> i32 {
        let mut out = 0;
        // SAFETY: as above.
        unsafe { (self.0.FcPatternGetInteger)(self.1, fc::FC_INDEX.as_ptr(), 0, &mut out) };
        out
    }

    fn variable(&self) -> bool {
        let mut out = 0;
        // SAFETY: as above.
        unsafe {
            (self.0.FcPatternGetBool)(self.1, fc::FC_VARIABLE.as_ptr(), 0, &mut out) == FcResultMatch && out == 1
        }
    }

    fn face(&self) -> Option<FaceInfo> {
        let variable = self.variable();
        let index = self.index();
        // A variable file's named instances are the same face; what is drawn is set by the weight asked for.
        if index > 0xffff {
            return None;
        }
        let mut families: Vec<(String, Language)> = Vec::new();
        while let Some(name) = self.text(fc::FC_FAMILY, families.len() as i32) {
            families.push((name, Language::English_UnitedStates));
        }
        Some(FaceInfo {
            id: ID::dummy(),
            source: Source::File(PathBuf::from(self.text(fc::FC_FILE, 0)?)),
            index: index as u32,
            families,
            post_script_name: self.text(fc::FC_POSTSCRIPT_NAME, 0).unwrap_or_default(),
            style: match self.number(fc::FC_SLANT).unwrap_or(0.) as i32 {
                100 => Style::Italic,
                1.. => Style::Oblique,
                _ => Style::Normal,
            },
            weight: if variable {
                Weight::NORMAL
            } else {
                self.number(fc::FC_WEIGHT).map_or(Weight::NORMAL, weight)
            },
            stretch: stretch(self.number(fc::FC_WIDTH).unwrap_or(100.)),
            monospaced: self.number(fc::FC_SPACING).is_some_and(|s| s >= 90.),
        })
    }
}

fn weight(of: f64) -> Weight {
    let after = WEIGHTS.iter().position(|w| w.0 >= of).unwrap_or(WEIGHTS.len() - 1);
    let (a, b) = (WEIGHTS[after.saturating_sub(1)], WEIGHTS[after]);
    let part = if b.0 > a.0 { ((of - a.0) / (b.0 - a.0)).clamp(0., 1.) } else { 1. };
    Weight((a.1 + (b.1 - a.1) * part).round() as u16)
}

fn stretch(width: f64) -> Stretch {
    match width as i32 {
        ..57 => Stretch::UltraCondensed,
        57..69 => Stretch::ExtraCondensed,
        69..81 => Stretch::Condensed,
        81..94 => Stretch::SemiCondensed,
        94..107 => Stretch::Normal,
        107..119 => Stretch::SemiExpanded,
        119..138 => Stretch::Expanded,
        138..175 => Stretch::ExtraExpanded,
        _ => Stretch::UltraExpanded,
    }
}

/// Whether a character is a picture when nothing says otherwise (Unicode's Emoji_Presentation).
pub fn emoji(ch: char) -> bool {
    matches!(ch, '\u{1f000}'..='\u{1faff}' | '\u{231a}'..='\u{231b}' | '\u{23e9}'..='\u{23ec}' | '\u{23f0}' | '\u{23f3}'
        | '\u{25fd}'..='\u{25fe}' | '\u{2614}'..='\u{2615}' | '\u{2648}'..='\u{2653}' | '\u{267f}' | '\u{2693}'
        | '\u{26a1}' | '\u{26aa}'..='\u{26ab}' | '\u{26bd}'..='\u{26be}' | '\u{26c4}'..='\u{26c5}' | '\u{26ce}'
        | '\u{26d4}' | '\u{26ea}' | '\u{26f2}'..='\u{26f3}' | '\u{26f5}' | '\u{26fa}' | '\u{26fd}' | '\u{2705}'
        | '\u{270a}'..='\u{270b}' | '\u{2728}' | '\u{274c}' | '\u{274e}' | '\u{2753}'..='\u{2755}' | '\u{2757}'
        | '\u{2795}'..='\u{2797}' | '\u{27b0}' | '\u{27bf}' | '\u{2b1b}'..='\u{2b1c}' | '\u{2b50}' | '\u{2b55}')
}

impl SystemFonts {
    /// None without the library: the caller reads the font folders itself then.
    pub fn open() -> Option<Self> {
        let lib = LIB_RESULT.as_ref().ok()?;
        // SAFETY: loads the default configuration once; safe to call again.
        (unsafe { (lib.FcInit)() } != 0).then_some(Self(lib))
    }

    fn pattern(&self, family: Option<&str>) -> Option<Pattern> {
        // SAFETY: a new pattern; the string is copied into it.
        unsafe {
            let pattern = Pattern(self.0, (self.0.FcPatternCreate)());
            if pattern.1.is_null() {
                return None;
            }
            if let Some(family) = family {
                let family = CString::new(family).ok()?;
                (self.0.FcPatternAddString)(pattern.1, fc::FC_FAMILY.as_ptr(), family.as_ptr().cast());
            }
            Some(pattern)
        }
    }

    fn list<T>(&self, pattern: &Pattern, keys: &[&CStr], mut each: impl FnMut(&Pattern) -> Option<T>) -> Vec<T> {
        // SAFETY: the set and its patterns are freed once each; a pattern borrowed from the set is not dropped here.
        unsafe {
            let objects: *mut FcObjectSet = (self.0.FcObjectSetCreate)();
            for key in keys {
                (self.0.FcObjectSetAdd)(objects, key.as_ptr());
            }
            let set = (self.0.FcFontList)(null_mut(), pattern.1, objects);
            (self.0.FcObjectSetDestroy)(objects);
            if set.is_null() {
                return Vec::new();
            }
            let fonts = if (*set).nfont > 0 {
                std::slice::from_raw_parts((*set).fonts, (*set).nfont as usize)
            } else {
                &[]
            };
            let found = fonts
                .iter()
                .filter_map(|font| each(&std::mem::ManuallyDrop::new(Pattern(self.0, *font))))
                .collect();
            (self.0.FcFontSetDestroy)(set);
            found
        }
    }

    pub fn families(&self) -> Vec<String> {
        let Some(all) = self.pattern(None) else {
            return Vec::new();
        };
        let mut names = self.list(&all, &[fc::FC_FAMILY], |font| font.text(fc::FC_FAMILY, 0));
        names.extend(GENERIC.map(str::to_owned));
        names
    }

    /// What fontconfig takes for a family that is a kind ("monospace"); any other name as it is.
    pub fn named(&self, family: &str) -> String {
        GENERIC
            .contains(&family)
            .then(|| self.best(family, None)?.text(fc::FC_FAMILY, 0))
            .flatten()
            .unwrap_or_else(|| family.to_owned())
    }

    /// The faces of a family; none when it is not installed.
    pub fn faces(&self, family: &str) -> Vec<FaceInfo> {
        const KEYS: [&CStr; 9] = [
            fc::FC_FAMILY,
            fc::FC_FILE,
            fc::FC_INDEX,
            fc::FC_POSTSCRIPT_NAME,
            fc::FC_SLANT,
            fc::FC_WEIGHT,
            fc::FC_WIDTH,
            fc::FC_SPACING,
            fc::FC_VARIABLE,
        ];
        let Some(asked) = self.pattern(Some(family)) else {
            return Vec::new();
        };
        let mut faces = self.list(&asked, &KEYS, Pattern::face);
        for face in &mut faces {
            if !face.families.iter().any(|(name, _)| name == family) {
                face.families.push((family.to_owned(), Language::English_UnitedStates));
            }
        }
        // The same font in two folders (a profile's, the system's) is one.
        let mut seen = std::collections::HashSet::new();
        faces.retain(|f| {
            let style = f.style as u8;
            f.post_script_name.is_empty() || seen.insert((f.post_script_name.clone(), f.index, f.weight.0, style))
        });
        faces
    }

    /// The family fontconfig would draw a character with.
    pub fn family_for(&self, ch: char) -> Option<String> {
        self.best(if emoji(ch) { "emoji" } else { "sans-serif" }, Some(ch))?.text(fc::FC_FAMILY, 0)
    }

    fn best(&self, family: &str, ch: Option<char>) -> Option<Pattern> {
        let asked = self.pattern(Some(family))?;
        // SAFETY: the character set is copied into the pattern (a reference is kept) and let go here; the match is owned.
        unsafe {
            if let Some(ch) = ch {
                let set: *mut FcCharSet = (self.0.FcCharSetCreate)();
                (self.0.FcCharSetAddChar)(set, ch as u32);
                (self.0.FcPatternAddCharSet)(asked.1, fc::FC_CHARSET.as_ptr(), set);
                (self.0.FcCharSetDestroy)(set);
            }
            (self.0.FcConfigSubstitute)(null_mut(), asked.1, FcMatchPattern);
            (self.0.FcDefaultSubstitute)(asked.1);
            let mut result = FcResultMatch;
            let found = (self.0.FcFontMatch)(null_mut(), asked.1, &mut result);
            if found.is_null() {
                return None;
            }
            let found = Pattern(self.0, found);
            let Some(ch) = ch else {
                return Some(found);
            };
            let mut set = null_mut();
            let covered = (self.0.FcPatternGetCharSet)(found.1, fc::FC_CHARSET.as_ptr(), 0, &mut set)
                == FcResultMatch
                && (self.0.FcCharSetHasChar)(set, ch as u32) != 0;
            covered.then_some(found)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_are_a_fonts_own() {
        assert_eq!(weight(80.).0, 400);
        assert_eq!(weight(180.).0, 600);
        assert_eq!(weight(0.).0, 100);
        assert_eq!(weight(190.).0, 650);
        assert_eq!(weight(900.).0, 950);
    }

    #[test]
    fn emoji_are_asked_of_the_emoji_font() {
        assert!(emoji('😀') && emoji('⚡') && !emoji('暮') && !emoji('→'));
    }
}
