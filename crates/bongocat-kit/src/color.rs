//! Colors stored in a kit: `#rrggbb` or `#rrggbbaa`.
//!
//! A kit is meant to be hand-editable and shareable, so colors are hex strings
//! rather than byte arrays. The short form means a fully opaque color; the long
//! form carries alpha, which the keyboard and mouse themes use for translucent
//! backplates.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

use crate::error::{KitDiagnostic, KitError};

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const TRANSPARENT: Self = Self::with_alpha(0, 0, 0, 0);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn with_alpha(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Read `#rrggbb` or `#rrggbbaa`.
    ///
    /// The leading `#` is required, the hex digits may use either case, and
    /// nothing else is accepted: a color that silently resolved to black would
    /// turn a typo into an invisible key.
    pub fn parse(text: &str) -> Result<Self, KitError> {
        let Some(hex) = text.strip_prefix('#') else {
            return Err(invalid_color(text));
        };
        if (hex.len() != 6 && hex.len() != 8) || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(invalid_color(text));
        }
        let channel = |range: std::ops::Range<usize>| {
            u8::from_str_radix(&hex[range], 16).map_err(|_| invalid_color(text))
        };
        Ok(Self {
            r: channel(0..2)?,
            g: channel(2..4)?,
            b: channel(4..6)?,
            a: if hex.len() == 8 { channel(6..8)? } else { 255 },
        })
    }

    /// The canonical spelling: six digits when opaque, eight otherwise.
    pub fn to_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }
}

fn invalid_color(text: &str) -> KitError {
    KitError::new(
        KitDiagnostic::KitFieldOutOfRange,
        None,
        format!("color `{text}` must be `#rrggbb` or `#rrggbbaa`"),
    )
}

impl fmt::Display for Rgba {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.to_hex())
    }
}

impl Serialize for Rgba {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Rgba::parse(&text).map_err(serde::de::Error::custom)
    }
}
