use crate::*;
use std::collections::BTreeSet;

#[test]
fn colors_parse_and_format_both_hex_forms() {
    assert_eq!(Rgba::parse("#ff7aa8").unwrap(), Rgba::rgb(0xff, 0x7a, 0xa8));
    assert_eq!(
        Rgba::parse("#FF7AA880").unwrap(),
        Rgba::with_alpha(0xff, 0x7a, 0xa8, 0x80)
    );
    assert_eq!(Rgba::rgb(1, 2, 3).to_hex(), "#010203");
    assert_eq!(Rgba::with_alpha(1, 2, 3, 4).to_hex(), "#01020304");
    assert_eq!(Rgba::TRANSPARENT.to_hex(), "#00000000");
    assert_eq!(Rgba::rgb(1, 2, 3).to_string(), "#010203");
    for bad in ["ff7aa8", "#ff7aa", "#ff7aa8g", "#ff7aa80", "", "#123456789"] {
        assert_eq!(
            Rgba::parse(bad).unwrap_err().code,
            KitDiagnostic::KitFieldOutOfRange,
            "input {bad:?}"
        );
    }
}

#[test]
fn input_style_round_trips_through_json() {
    let mut style = InputStyle::from_theme(InputTheme::Neon);
    style.key_color = Rgba::rgb(1, 2, 3);
    style.glow_color = Rgba::with_alpha(4, 5, 6, 7);
    let json = serde_json::to_string(&style).unwrap();
    let parsed: InputStyle = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, style);
    assert!(json.contains("\"key_color\":\"#010203\""));
    assert!(json.contains("\"glow_color\":\"#04050607\""));
    assert!(json.contains("\"theme\":\"neon\""));
    assert!(json.contains("\"key_shape\":\"pill\""));
}

#[test]
fn every_theme_is_a_valid_distinct_preset() {
    let mut seen = BTreeSet::new();
    for theme in InputTheme::ALL {
        let style = InputStyle::from_theme(theme);
        assert_eq!(style.theme, theme);
        style.validate().unwrap();
        assert!(
            seen.insert((style.key_color, style.glow_color, style.label_color)),
            "theme {theme:?} duplicates another"
        );
        assert_eq!(
            InputTheme::ALL
                .iter()
                .filter(|other| other.name() == theme.name())
                .count(),
            1
        );
        assert_eq!(InputTheme::ALL.len(), 6);
    }
    assert_eq!(InputTheme::Classic.name(), "classic");
    assert_eq!(InputTheme::Dark.name(), "dark");
    assert_eq!(InputTheme::Light.name(), "light");
    assert_eq!(InputTheme::Neon.name(), "neon");
    assert_eq!(InputTheme::Retro.name(), "retro");
    assert_eq!(InputTheme::Minimal.name(), "minimal");
}

#[test]
fn out_of_range_style_values_are_refused() {
    let base = InputStyle::from_theme(InputTheme::Classic);
    let cases = [
        (
            "glow_strength",
            InputStyle {
                glow_strength: 101,
                ..base.clone()
            },
        ),
        (
            "key_gap_percent",
            InputStyle {
                key_gap_percent: 51,
                ..base.clone()
            },
        ),
        (
            "corner_roundness_percent",
            InputStyle {
                corner_roundness_percent: 51,
                ..base.clone()
            },
        ),
        (
            "opacity_percent",
            InputStyle {
                opacity_percent: 0,
                ..base.clone()
            },
        ),
        (
            "size_percent",
            InputStyle {
                size_percent: 24,
                ..base.clone()
            },
        ),
        (
            "size_percent",
            InputStyle {
                size_percent: 401,
                ..base.clone()
            },
        ),
    ];
    for (field, style) in cases {
        let error = style.validate().unwrap_err();
        assert_eq!(error.code, KitDiagnostic::KitFieldOutOfRange);
        assert!(error.detail.contains(field), "{}", error.detail);
    }
}
