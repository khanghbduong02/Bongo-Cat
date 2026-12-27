//! Built-in input themes and the resolved style stored with a kit.
//!
//! A theme is a starting point, not a live reference: the manifest stores the
//! fully resolved style so a kit opened on another machine looks exactly as its
//! creator left it, even if a later product build adjusts a theme's preset.
//! Every field a user can change is bounded here, because this is where the
//! value becomes drawable geometry (glow, gap, corner radius, opacity, scale).

use serde::{Deserialize, Serialize};

use crate::color::Rgba;
use crate::error::KitError;
use crate::geometry::out_of_range;

pub const MAXIMUM_GLOW_STRENGTH: u8 = 100;
pub const MAXIMUM_KEY_GAP_PERCENT: u8 = 50;
pub const MAXIMUM_CORNER_ROUNDNESS_PERCENT: u8 = 50;
pub const MINIMUM_OPACITY_PERCENT: u8 = 1;
pub const MAXIMUM_OPACITY_PERCENT: u8 = 100;
pub const MINIMUM_SIZE_PERCENT: u16 = 25;
pub const MAXIMUM_SIZE_PERCENT: u16 = 400;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputTheme {
    Classic,
    Dark,
    Light,
    Neon,
    Retro,
    Minimal,
}

impl InputTheme {
    pub const ALL: [Self; 6] = [
        Self::Classic,
        Self::Dark,
        Self::Light,
        Self::Neon,
        Self::Retro,
        Self::Minimal,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Dark => "dark",
            Self::Light => "light",
            Self::Neon => "neon",
            Self::Retro => "retro",
            Self::Minimal => "minimal",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyShape {
    Square,
    Rounded,
    Pill,
}

/// The complete look of the keyboard and mouse layer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputStyle {
    pub theme: InputTheme,
    pub key_color: Rgba,
    pub glow_color: Rgba,
    pub label_color: Rgba,
    pub mouse_color: Rgba,
    pub background_color: Rgba,
    pub key_shape: KeyShape,
    pub glow_strength: u8,
    pub key_gap_percent: u8,
    pub corner_roundness_percent: u8,
    pub opacity_percent: u8,
    pub size_percent: u16,
}

impl InputStyle {
    /// The shipped preset for `theme`.
    ///
    /// `classic` is the white-key look most BongoCat viewers know; `dark`,
    /// `light`, `neon`, `retro` and `minimal` cover the common stream
    /// overlays. Every preset is valid on its own and can be changed field by
    /// field afterwards.
    pub const fn from_theme(theme: InputTheme) -> Self {
        match theme {
            InputTheme::Classic => Self {
                theme,
                key_color: Rgba::rgb(0xf4, 0xf4, 0xf5),
                glow_color: Rgba::rgb(0xff, 0x7a, 0xa8),
                label_color: Rgba::rgb(0x2b, 0x2b, 0x31),
                mouse_color: Rgba::rgb(0xf4, 0xf4, 0xf5),
                background_color: Rgba::TRANSPARENT,
                key_shape: KeyShape::Rounded,
                glow_strength: 60,
                key_gap_percent: 8,
                corner_roundness_percent: 18,
                opacity_percent: 100,
                size_percent: 100,
            },
            InputTheme::Dark => Self {
                theme,
                key_color: Rgba::rgb(0x2b, 0x2d, 0x33),
                glow_color: Rgba::rgb(0x4f, 0x8c, 0xff),
                label_color: Rgba::rgb(0xf2, 0xf4, 0xf8),
                mouse_color: Rgba::rgb(0x2b, 0x2d, 0x33),
                background_color: Rgba::TRANSPARENT,
                key_shape: KeyShape::Rounded,
                glow_strength: 65,
                key_gap_percent: 8,
                corner_roundness_percent: 18,
                opacity_percent: 100,
                size_percent: 100,
            },
            InputTheme::Light => Self {
                theme,
                key_color: Rgba::rgb(0xff, 0xff, 0xff),
                glow_color: Rgba::rgb(0xff, 0xb0, 0x20),
                label_color: Rgba::rgb(0x3a, 0x3a, 0x40),
                mouse_color: Rgba::rgb(0xff, 0xff, 0xff),
                background_color: Rgba::rgb(0xe9, 0xec, 0xf1),
                key_shape: KeyShape::Rounded,
                glow_strength: 50,
                key_gap_percent: 8,
                corner_roundness_percent: 18,
                opacity_percent: 100,
                size_percent: 100,
            },
            InputTheme::Neon => Self {
                theme,
                key_color: Rgba::rgb(0x14, 0x12, 0x1f),
                glow_color: Rgba::rgb(0x00, 0xf0, 0xff),
                label_color: Rgba::rgb(0xf6, 0xf6, 0xff),
                mouse_color: Rgba::rgb(0x14, 0x12, 0x1f),
                background_color: Rgba::with_alpha(0x0b, 0x0a, 0x14, 0xcc),
                key_shape: KeyShape::Pill,
                glow_strength: 90,
                key_gap_percent: 10,
                corner_roundness_percent: 45,
                opacity_percent: 100,
                size_percent: 100,
            },
            InputTheme::Retro => Self {
                theme,
                key_color: Rgba::rgb(0xd9, 0xc7, 0xa3),
                glow_color: Rgba::rgb(0xff, 0x8a, 0x3d),
                label_color: Rgba::rgb(0x3b, 0x2f, 0x22),
                mouse_color: Rgba::rgb(0xd9, 0xc7, 0xa3),
                background_color: Rgba::rgb(0x3a, 0x2f, 0x24),
                key_shape: KeyShape::Square,
                glow_strength: 50,
                key_gap_percent: 12,
                corner_roundness_percent: 0,
                opacity_percent: 100,
                size_percent: 100,
            },
            InputTheme::Minimal => Self {
                theme,
                key_color: Rgba::rgb(0xec, 0xec, 0xef),
                glow_color: Rgba::rgb(0xb9, 0xba, 0xc3),
                label_color: Rgba::rgb(0x3c, 0x3c, 0x44),
                mouse_color: Rgba::rgb(0xec, 0xec, 0xef),
                background_color: Rgba::TRANSPARENT,
                key_shape: KeyShape::Square,
                glow_strength: 25,
                key_gap_percent: 6,
                corner_roundness_percent: 8,
                opacity_percent: 100,
                size_percent: 100,
            },
        }
    }

    pub fn validate(&self) -> Result<(), KitError> {
        if self.glow_strength > MAXIMUM_GLOW_STRENGTH {
            return Err(out_of_range(format!(
                "input.style.glow_strength must be 0..={MAXIMUM_GLOW_STRENGTH} (got {})",
                self.glow_strength
            )));
        }
        if self.key_gap_percent > MAXIMUM_KEY_GAP_PERCENT {
            return Err(out_of_range(format!(
                "input.style.key_gap_percent must be 0..={MAXIMUM_KEY_GAP_PERCENT} (got {})",
                self.key_gap_percent
            )));
        }
        if self.corner_roundness_percent > MAXIMUM_CORNER_ROUNDNESS_PERCENT {
            return Err(out_of_range(format!(
                "input.style.corner_roundness_percent must be 0..={MAXIMUM_CORNER_ROUNDNESS_PERCENT} (got {})",
                self.corner_roundness_percent
            )));
        }
        if !(MINIMUM_OPACITY_PERCENT..=MAXIMUM_OPACITY_PERCENT).contains(&self.opacity_percent) {
            return Err(out_of_range(format!(
                "input.style.opacity_percent must be {MINIMUM_OPACITY_PERCENT}..={MAXIMUM_OPACITY_PERCENT} (got {})",
                self.opacity_percent
            )));
        }
        if !(MINIMUM_SIZE_PERCENT..=MAXIMUM_SIZE_PERCENT).contains(&self.size_percent) {
            return Err(out_of_range(format!(
                "input.style.size_percent must be {MINIMUM_SIZE_PERCENT}..={MAXIMUM_SIZE_PERCENT} (got {})",
                self.size_percent
            )));
        }
        Ok(())
    }
}
