//! The text face key labels are drawn with.
//!
//! The product does not bundle a font, for the same reason the plugin panel
//! does not: the platform's own face keeps the binary free of a font licence
//! obligation and matches the text the user sees everywhere else. The
//! candidate list mirrors `bongocat-plugin-hud`: a face that covers the arrow
//! glyphs and CJK labels comes first, and a platform without a usable face
//! simply draws the picture without key labels.

use fontdue::{Font, FontSettings};

#[cfg(target_os = "macos")]
const PLATFORM_FONT_CANDIDATES: &[(&str, u32)] = &[
    ("/System/Library/Fonts/Hiragino Sans GB.ttc", 0),
    ("/System/Library/Fonts/Supplemental/Arial.ttf", 0),
    ("/System/Library/Fonts/Helvetica.ttc", 0),
    ("/System/Library/Fonts/Supplemental/Arial Unicode.ttf", 0),
    ("/System/Library/Fonts/SFNSMono.ttf", 0),
];

#[cfg(target_os = "windows")]
const PLATFORM_FONT_CANDIDATES: &[(&str, u32)] = &[
    (r"C:\Windows\Fonts\msyh.ttc", 0),
    (r"C:\Windows\Fonts\segoeui.ttf", 0),
    (r"C:\Windows\Fonts\arial.ttf", 0),
    (r"C:\Windows\Fonts\tahoma.ttf", 0),
    (r"C:\Windows\Fonts\malgun.ttf", 0),
];

#[cfg(not(target_os = "macos"))]
#[cfg(not(target_os = "windows"))]
const PLATFORM_FONT_CANDIDATES: &[(&str, u32)] = &[];

/// A font the kit renderer can measure and rasterize labels with.
pub struct PictureFont {
    font: Font,
}

impl PictureFont {
    /// Load a font from bytes; `collection_index` picks a face in a collection.
    pub fn from_bytes(bytes: &[u8], collection_index: u32) -> Option<Self> {
        let settings = FontSettings {
            collection_index,
            ..FontSettings::default()
        };
        Font::from_bytes(bytes, settings)
            .ok()
            .map(|font| Self { font })
    }

    /// Load the first platform face that reads and parses, if any.
    pub fn platform() -> Option<Self> {
        for (path, collection_index) in PLATFORM_FONT_CANDIDATES {
            let Ok(bytes) = std::fs::read(path) else {
                continue;
            };
            if let Some(font) = Self::from_bytes(&bytes, *collection_index) {
                return Some(font);
            }
        }
        None
    }

    pub(crate) fn has_glyph(&self, character: char) -> bool {
        self.font.has_glyph(character)
    }

    pub(crate) fn measure(&self, text: &str, size: f32) -> f32 {
        text.chars()
            .filter(|character| self.has_glyph(*character))
            .map(|character| self.font.metrics(character, size).advance_width)
            .sum()
    }

    pub(crate) fn line_metrics(&self, size: f32) -> fontdue::LineMetrics {
        self.font
            .horizontal_line_metrics(size)
            .unwrap_or(fontdue::LineMetrics {
                ascent: size * 0.8,
                descent: -size * 0.2,
                line_gap: 0.0,
                new_line_size: size,
            })
    }

    pub(crate) fn rasterize(&self, character: char, size: f32) -> (fontdue::Metrics, Vec<u8>) {
        self.font.rasterize(character, size)
    }
}
