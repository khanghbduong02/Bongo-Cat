//! Safe relative paths inside a kit.
//!
//! A kit folder or archive is made by someone else, so every path it names is
//! checked before the product touches the filesystem: forward slashes only, no
//! absolute or drive-qualified paths, no `.` or `..` segments, no hidden names
//! and no Windows reserved device names. The same rule runs for folder files,
//! archive entries and the references inside `kit.json`, so a path accepted in
//! one place cannot be rejected in another.

use crate::error::{KitDiagnostic, KitError};

pub(crate) const MAXIMUM_REFERENCE_LENGTH: usize = 128;
const MAXIMUM_SEGMENT_LENGTH: usize = 64;
const PNG_EXTENSION: &str = ".png";

/// Check that `reference` is a safe relative kit path and that it names a PNG.
pub(crate) fn validate_png_reference(reference: &str) -> Result<(), KitError> {
    validate_reference(reference)?;
    if !reference.to_ascii_lowercase().ends_with(PNG_EXTENSION) {
        return Err(KitError::new(
            KitDiagnostic::KitUnsupportedFormat,
            Some(reference),
            "pictures must be PNG files with a `.png` extension",
        ));
    }
    Ok(())
}

/// Check that `reference` is a safe relative kit path.
pub(crate) fn validate_reference(reference: &str) -> Result<(), KitError> {
    let valid = !reference.is_empty()
        && reference.len() <= MAXIMUM_REFERENCE_LENGTH
        && !reference.contains('\\')
        && !reference.contains(':')
        && !reference.starts_with('/')
        && !reference.ends_with('/')
        && reference.split('/').all(valid_segment);
    if valid {
        Ok(())
    } else {
        Err(KitError::new(
            KitDiagnostic::KitReferenceInvalid,
            Some(reference),
            "kit paths must be relative, use forward slashes, and contain only letters, digits, `.`, `-` and `_`",
        ))
    }
}

fn valid_segment(segment: &str) -> bool {
    !segment.is_empty()
        && segment.len() <= MAXIMUM_SEGMENT_LENGTH
        && !segment.starts_with('.')
        && !segment.ends_with('.')
        && segment
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
        && !is_windows_reserved_name(segment)
}

fn is_windows_reserved_name(segment: &str) -> bool {
    let stem = segment.split('.').next().unwrap_or(segment);
    if ["CON", "PRN", "AUX", "NUL"]
        .iter()
        .any(|reserved| stem.eq_ignore_ascii_case(reserved))
    {
        return true;
    }
    let bytes = stem.as_bytes();
    bytes.len() == 4
        && (stem[..3].eq_ignore_ascii_case("COM") || stem[..3].eq_ignore_ascii_case("LPT"))
        && matches!(bytes[3], b'1'..=b'9')
}
