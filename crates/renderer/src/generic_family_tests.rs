//! CSS generic family keywords in `fontFamily`, font stacks, and font runs.

use crate::font_run_tests::{glyph_families, run, two_family_rasterizer};
use crate::fonts::TextRasterizer;
use crate::generic_family::GenericFamilies;
use celesta_composition::{AssetLocation, FontFamily, ResolvedAsset, TextStyle};
use std::path::Path;

/// Bebas Neue and IBM Plex Mono loaded, with `monospace` drawn with Plex as
/// if it were the installed monospace family.
fn monospace_rasterizer() -> TextRasterizer {
    let mut rasterizer = two_family_rasterizer();
    let mut database = rasterizer.font_system.db().clone();
    database.set_monospace_family("IBM Plex Mono");
    rasterizer.generic_families = GenericFamilies::new(&database);
    rasterizer
}

fn style(family: FontFamily) -> TextStyle {
    TextStyle {
        font_family: Some(family),
        font_size: Some(48.0),
        ..TextStyle::default()
    }
}

fn families(rasterizer: &mut TextRasterizer, text: &str, style: &TextStyle) -> Vec<String> {
    glyph_families(rasterizer, text, style, None)
        .into_iter()
        .map(|(_, _, _, family)| family)
        .collect()
}

#[test]
fn a_generic_family_draws_with_its_family_without_a_fallback() {
    let mut rasterizer = monospace_rasterizer();
    let named = rasterizer
        .rasterize("AB", &style("IBM Plex Mono".into()), None, 1.0)
        .unwrap();
    for keyword in ["monospace", "Monospace", "MONOSPACE"] {
        let generic = style(keyword.into());
        assert!(
            rasterizer.font_fallback("title", &generic).is_empty(),
            "{keyword}"
        );
        assert_eq!(
            families(&mut rasterizer, "AB", &generic),
            ["IBM Plex Mono"; 2]
        );
        let drawn = rasterizer.rasterize("AB", &generic, None, 1.0).unwrap();
        assert!(drawn == named, "{keyword} did not draw with IBM Plex Mono");
    }
}

#[test]
fn a_generic_family_matches_the_weight_of_its_family() {
    let mut rasterizer = monospace_rasterizer();
    // Plex Mono Regular is the only face, so a bold request draws it.
    let bold = TextStyle {
        font_weight: Some(700),
        ..style("monospace".into())
    };
    assert!(rasterizer.font_fallback("title", &bold).is_empty());
    assert_eq!(families(&mut rasterizer, "A", &bold), ["IBM Plex Mono"]);
}

#[test]
fn a_generic_family_is_a_family_of_a_font_stack() {
    let mut rasterizer = monospace_rasterizer();
    let stack = style(FontFamily::Stack(vec![
        "Celesta Missing Family".to_owned(),
        "monospace".to_owned(),
    ]));
    assert!(rasterizer.font_fallback("title", &stack).is_empty());
    assert_eq!(
        families(&mut rasterizer, "AB", &stack),
        ["IBM Plex Mono"; 2]
    );
    // Plex has Б; only 日 is missing from the stack's families.
    let missing = rasterizer.missing_glyphs("title", "AБ日", &stack);
    assert_eq!(missing.len(), 1, "{missing:?}");
    assert_eq!(missing[0].characters, ['日']);
    assert_eq!(missing[0].families, ["Celesta Missing Family", "monospace"]);
}

#[test]
fn a_font_run_can_name_a_generic_family() {
    let mut rasterizer = monospace_rasterizer();
    let spanned = TextStyle {
        font_runs: vec![run(1, 3, None, Some("monospace"))],
        ..style("Bebas Neue".into())
    };
    assert!(rasterizer.font_fallback("title", &spanned).is_empty());
    assert_eq!(
        families(&mut rasterizer, "ABCD", &spanned),
        ["Bebas Neue", "IBM Plex Mono", "IBM Plex Mono", "Bebas Neue"]
    );
}

#[test]
fn a_generic_family_draws_a_variable_family_at_the_requested_weight() {
    let mut rasterizer = TextRasterizer::new();
    rasterizer
        .load_fonts(
            &[ResolvedAsset {
                id: "variable".to_owned(),
                location: AssetLocation::File {
                    path: "tests/fixtures/CelestaVariableTest.ttf".to_owned(),
                },
            }],
            Path::new(env!("CARGO_MANIFEST_DIR")),
        )
        .unwrap();
    let mut database = rasterizer.font_system.db().clone();
    database.set_serif_family("CelestaVariableTest");
    rasterizer.generic_families = GenericFamilies::new(&database);
    for weight in [437, 900] {
        let weighted = |family: &str| TextStyle {
            font_weight: Some(weight),
            ..style(family.into())
        };
        let generic = rasterizer
            .rasterize("A", &weighted("serif"), None, 1.0)
            .unwrap();
        let named = rasterizer
            .rasterize("A", &weighted("CelestaVariableTest"), None, 1.0)
            .unwrap();
        assert!(generic == named, "serif at {weight} drew another weight");
        assert!(
            rasterizer
                .font_fallback("title", &weighted("serif"))
                .is_empty()
        );
    }
}
