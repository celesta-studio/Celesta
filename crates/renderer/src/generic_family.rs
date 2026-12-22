//! CSS generic font families (`sans-serif`, `serif`, `monospace`,
//! `cursive`, `fantasy`) and the installed family each draws with.

use cosmic_text::{Family, fontdb};
use std::borrow::Cow;
use std::sync::Arc;

/// A CSS generic family keyword that fontdb also has a generic family for.
/// `system-ui` and the other CSS Fonts 4 generics have none, so they stay
/// family names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum GenericFamily {
    SansSerif,
    Serif,
    Monospace,
    Cursive,
    Fantasy,
}

impl GenericFamily {
    const ALL: [Self; 5] = [
        Self::SansSerif,
        Self::Serif,
        Self::Monospace,
        Self::Cursive,
        Self::Fantasy,
    ];

    /// The generic family `name` is, ignoring ASCII case as CSS keywords do.
    fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|generic| name.eq_ignore_ascii_case(generic.keyword()))
    }

    fn keyword(self) -> &'static str {
        match self {
            Self::SansSerif => "sans-serif",
            Self::Serif => "serif",
            Self::Monospace => "monospace",
            Self::Cursive => "cursive",
            Self::Fantasy => "fantasy",
        }
    }

    fn fontdb_family(self) -> Family<'static> {
        match self {
            Self::SansSerif => Family::SansSerif,
            Self::Serif => Family::Serif,
            Self::Monospace => Family::Monospace,
            Self::Cursive => Family::Cursive,
            Self::Fantasy => Family::Fantasy,
        }
    }

    /// Families tried after the database's own choice, which cosmic-text
    /// sets to fonts many systems lack (Open Sans, DejaVu Serif, Noto Sans
    /// Mono): the browsers' defaults on macOS and Windows first, then common
    /// Linux fonts.
    fn candidates(self) -> &'static [&'static str] {
        match self {
            Self::SansSerif => &[
                "Helvetica",
                "Arial",
                "DejaVu Sans",
                "Noto Sans",
                "Liberation Sans",
                "Adwaita Sans",
                "Cantarell",
                "Ubuntu",
            ],
            Self::Serif => &[
                "Times",
                "Times New Roman",
                "DejaVu Serif",
                "Noto Serif",
                "Liberation Serif",
                "Nimbus Roman",
            ],
            Self::Monospace => &[
                "Menlo",
                "Consolas",
                "Courier New",
                "DejaVu Sans Mono",
                "Noto Sans Mono",
                "Liberation Mono",
                "Adwaita Mono",
                "Ubuntu Mono",
            ],
            Self::Cursive => &["Apple Chancery", "Comic Sans MS"],
            Self::Fantasy => &["Papyrus", "Impact"],
        }
    }
}

/// The installed family each generic family draws with, chosen once from
/// the system's fonts. A generic family with no installed candidate stays
/// its keyword, which names no face, so it is reported as a fallback.
#[derive(Clone, Debug, Default)]
pub(crate) struct GenericFamilies([Option<Arc<str>>; GenericFamily::ALL.len()]);

impl GenericFamilies {
    pub(crate) fn new(database: &fontdb::Database) -> Self {
        let installed = |name: &str| {
            database
                .faces()
                .any(|face| face.families.iter().any(|(family, _)| family == name))
        };
        Self(GenericFamily::ALL.map(|generic| {
            std::iter::once(database.family_name(&generic.fontdb_family()))
                .chain(generic.candidates().iter().copied())
                .find(|name| installed(name))
                .map(Arc::from)
        }))
    }

    /// `name`, or for a generic family keyword the installed family it
    /// draws with.
    pub(crate) fn resolve<'n>(&self, name: &'n str) -> Cow<'n, str> {
        GenericFamily::parse(name)
            .and_then(|generic| self.0[generic as usize].as_deref())
            .map_or(Cow::Borrowed(name), |family| Cow::Owned(family.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keywords_ignore_ascii_case_only() {
        assert_eq!(
            GenericFamily::parse("Sans-Serif"),
            Some(GenericFamily::SansSerif)
        );
        assert_eq!(
            GenericFamily::parse("MONOSPACE"),
            Some(GenericFamily::Monospace)
        );
        assert_eq!(GenericFamily::parse("sans serif"), None);
        assert_eq!(GenericFamily::parse("system-ui"), None);
        assert_eq!(GenericFamily::parse(" serif"), None);
    }

    #[test]
    fn a_generic_resolves_to_its_first_installed_candidate() {
        let mut database = fontdb::Database::new();
        database.load_font_data(
            include_bytes!("../../../examples/prism/assets/fonts/IBMPlexMono-Regular.ttf").to_vec(),
        );
        database.set_sans_serif_family("Celesta Missing Family");
        database.set_monospace_family("IBM Plex Mono");
        let families = GenericFamilies::new(&database);
        assert_eq!(families.resolve("Monospace"), "IBM Plex Mono");
        // No candidate is installed, so the keyword names no face.
        assert_eq!(families.resolve("sans-serif"), "sans-serif");
        assert_eq!(families.resolve("IBM Plex Mono"), "IBM Plex Mono");
    }
}
