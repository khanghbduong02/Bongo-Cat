//! Inspecting kit pictures, and the non-blocking warnings about their art.
//!
//! Structural problems are errors: a file that is not a PNG, a picture larger
//! than the product will hold, or pose pictures that do not share one canvas
//! size and therefore cannot line up. Art quality is only a warning: small
//! pictures and missing transparency still import, because the plan says to
//! warn about bad art rather than block it.

use std::io::Cursor;

use crate::error::{KitDiagnostic, KitError};

/// Recommended pose canvas size, for the image size guide shown before upload.
pub const RECOMMENDED_POSE_DIMENSION: u32 = 1024;
/// Pose pictures with a side below this get a low-resolution warning.
pub const MINIMUM_RECOMMENDED_POSE_DIMENSION: u32 = 512;
/// Keyboard and mouse pictures with a side below this get a low-resolution warning.
pub const MINIMUM_RECOMMENDED_INPUT_DIMENSION: u32 = 256;

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageInfo {
    pub width: u32,
    pub height: u32,
    pub has_alpha_channel: bool,
    pub uses_transparency: bool,
}

/// A non-blocking comment about a picture. Warnings never fail an import.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KitWarning {
    LowResolution {
        file: String,
        width: u32,
        height: u32,
    },
    MissingAlphaChannel {
        file: String,
    },
    FullyOpaque {
        file: String,
    },
}

impl KitWarning {
    pub fn file(&self) -> &str {
        match self {
            Self::LowResolution { file, .. }
            | Self::MissingAlphaChannel { file }
            | Self::FullyOpaque { file } => file,
        }
    }

    pub const fn code(&self) -> &'static str {
        match self {
            Self::LowResolution { .. } => "low_resolution",
            Self::MissingAlphaChannel { .. } => "missing_alpha_channel",
            Self::FullyOpaque { .. } => "fully_opaque",
        }
    }
}

pub(crate) fn inspect_png(
    bytes: &[u8],
    maximum_dimension: u32,
    resource: &str,
) -> Result<ImageInfo, KitError> {
    if !bytes.starts_with(&PNG_SIGNATURE) {
        return Err(KitError::new(
            KitDiagnostic::KitImageInvalidPng,
            Some(resource),
            "file does not start with the PNG signature",
        ));
    }
    // Read the header first: an oversized picture must be refused before its
    // pixels are allocated or decoded.
    let (width, height) =
        image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png)
            .into_dimensions()
            .map_err(|error| {
                KitError::new(
                    KitDiagnostic::KitImageInvalidPng,
                    Some(resource),
                    format!("PNG header cannot be read: {error}"),
                )
            })?;
    if width == 0 || height == 0 {
        return Err(KitError::new(
            KitDiagnostic::KitImageInvalidPng,
            Some(resource),
            "PNG has no pixels",
        ));
    }
    if width > maximum_dimension || height > maximum_dimension {
        return Err(KitError::new(
            KitDiagnostic::KitImageDimensionExceeded,
            Some(resource),
            format!("image is {width}x{height}; the maximum side is {maximum_dimension}"),
        ));
    }
    let image =
        image::load_from_memory_with_format(bytes, image::ImageFormat::Png).map_err(|error| {
            KitError::new(
                KitDiagnostic::KitImageInvalidPng,
                Some(resource),
                format!("PNG cannot be decoded: {error}"),
            )
        })?;
    let has_alpha_channel = image.color().has_alpha();
    let rgba = image.to_rgba8();
    let uses_transparency = rgba.pixels().any(|pixel| pixel[3] < 255);
    Ok(ImageInfo {
        width,
        height,
        has_alpha_channel,
        uses_transparency,
    })
}

pub(crate) fn image_warnings(
    file: &str,
    info: &ImageInfo,
    minimum_recommended: u32,
) -> Vec<KitWarning> {
    let mut warnings = Vec::new();
    if info.width.min(info.height) < minimum_recommended {
        warnings.push(KitWarning::LowResolution {
            file: file.to_owned(),
            width: info.width,
            height: info.height,
        });
    }
    if !info.uses_transparency {
        if info.has_alpha_channel {
            warnings.push(KitWarning::FullyOpaque {
                file: file.to_owned(),
            });
        } else {
            warnings.push(KitWarning::MissingAlphaChannel {
                file: file.to_owned(),
            });
        }
    }
    warnings
}
