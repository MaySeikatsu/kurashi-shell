//! Settings' page catalogue (W102, `docs/ux/settings-rework.md`): the groups of the sidebar, each page's group, icon,
//! related pages and the action that opens what it configures, and each section's name and icon — in the order Settings
//! shows them. A key still names its page and section by `#[kurashi(page, section)]`; the catalogue only says how those
//! pages and sections are shown, and [`Catalogue::check`] keeps the two in step (a page or section a key names must be
//! listed, a listed one must be used), so there is no parallel list to drift (rule 3).

use std::collections::BTreeSet;

use crate::error::SchemaError;
use crate::meta::KeyMeta;

/// A heading in Settings' sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group {
    pub id: &'static str,
    /// English name (`settings.group.<id>`).
    pub text: &'static str,
}

/// The action a page's "Open" button sends: what the page configures, on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Open {
    pub action: &'static str,
    /// The action's arguments, as JSON.
    pub args: &'static str,
}

/// A page of Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    pub id: &'static str,
    pub group: &'static str,
    /// English name (`settings.page.<id>`).
    pub text: &'static str,
    /// A Material Symbols name.
    pub icon: &'static str,
    /// Pages whose settings act on this one's ("Related" at the page's foot).
    pub related: &'static [&'static str],
    pub open: Option<Open>,
}

/// A section of a page: a card in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Section {
    pub id: &'static str,
    /// The page it is on (a section id names one card on one page).
    pub page: &'static str,
    /// English name (`settings.section.<id>`).
    pub text: &'static str,
    /// A Material Symbols name.
    pub icon: &'static str,
    /// English words the search finds the section's rows by beside their own names (`settings.words.<id>`): synonyms,
    /// and the place the rows stood at before; "" for none.
    pub words: &'static str,
}

impl Section {
    /// The section with its search words (W117).
    #[must_use]
    pub const fn words(mut self, words: &'static str) -> Self {
        self.words = words;
        self
    }
}

/// Groups, pages and sections, each in the order Settings shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Catalogue {
    pub groups: &'static [Group],
    pub pages: &'static [Page],
    pub sections: &'static [Section],
}

impl Catalogue {
    pub fn page(&self, id: &str) -> Option<&'static Page> {
        self.pages.iter().find(|p| p.id == id)
    }

    pub fn section(&self, id: &str) -> Option<&'static Section> {
        self.sections.iter().find(|s| s.id == id)
    }

    /// Where a page stands in the catalogue (unlisted pages after every listed one).
    pub fn page_rank(&self, id: &str) -> usize {
        self.pages
            .iter()
            .position(|p| p.id == id)
            .unwrap_or(usize::MAX)
    }

    /// Where a section stands in the catalogue (unlisted sections after every listed one).
    pub fn section_rank(&self, id: &str) -> usize {
        self.sections
            .iter()
            .position(|s| s.id == id)
            .unwrap_or(usize::MAX)
    }

    /// Every problem between the catalogue and the keys: a page or section a shown key names that the catalogue lacks
    /// (or lists on another page), one the catalogue lists that no shown key uses, a page in an unknown group, a related
    /// page that is not a page, and ids listed twice.
    pub fn check(&self, keys: &[KeyMeta]) -> Vec<SchemaError> {
        let mut errors = Vec::new();
        let mut seen = BTreeSet::new();
        for id in self.groups.iter().map(|g| g.id) {
            if !seen.insert(("group", id)) {
                errors.push(SchemaError::Catalogue(format!(
                    "group `{id}` is listed twice"
                )));
            }
        }
        for p in self.pages {
            if !seen.insert(("page", p.id)) {
                errors.push(SchemaError::Catalogue(format!(
                    "page `{}` is listed twice",
                    p.id
                )));
            }
            if !self.groups.iter().any(|g| g.id == p.group) {
                errors.push(SchemaError::Catalogue(format!(
                    "page `{}` is in unknown group `{}`",
                    p.id, p.group
                )));
            }
            for r in p.related {
                if self.page(r).is_none() {
                    errors.push(SchemaError::Catalogue(format!(
                        "page `{}` relates to unknown page `{r}`",
                        p.id
                    )));
                }
            }
        }
        for s in self.sections {
            if !seen.insert(("section", s.id)) {
                errors.push(SchemaError::Catalogue(format!(
                    "section `{}` is listed twice",
                    s.id
                )));
            }
            if self.page(s.page).is_none() {
                errors.push(SchemaError::Catalogue(format!(
                    "section `{}` is on unknown page `{}`",
                    s.id, s.page
                )));
            }
        }
        let shown: Vec<&KeyMeta> = keys.iter().filter(|m| !m.flags.hidden).collect();
        for m in &shown {
            if self.page(&m.page).is_none() {
                errors.push(SchemaError::Catalogue(format!(
                    "`{}` names page `{}`, which the catalogue does not list",
                    m.key, m.page
                )));
            }
            match self.section(&m.section) {
                None => errors.push(SchemaError::Catalogue(format!(
                    "`{}` names section `{}`, which the catalogue does not list",
                    m.key, m.section
                ))),
                Some(s) if s.page != m.page => errors.push(SchemaError::Catalogue(format!(
                    "`{}` puts section `{}` on page `{}`; the catalogue has it on `{}`",
                    m.key, m.section, m.page, s.page
                ))),
                Some(_) => {}
            }
        }
        for p in self.pages {
            if !shown.iter().any(|m| m.page == p.id) {
                errors.push(SchemaError::Catalogue(format!(
                    "page `{}` has no key",
                    p.id
                )));
            }
        }
        for s in self.sections {
            if !shown.iter().any(|m| m.section == s.id) {
                errors.push(SchemaError::Catalogue(format!(
                    "section `{}` has no key",
                    s.id
                )));
            }
        }
        errors
    }
}
