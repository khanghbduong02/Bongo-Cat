//! Why a kit was refused.
//!
//! A refusal has to say what was wrong with the kit: the editor shows the
//! diagnostic next to the import, and a creator cannot act on "invalid kit".
//! Every code is stable because the settings protocol maps it to a localized
//! message by name.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KitDiagnostic {
    KitArchiveDuplicateEntry,
    KitArchiveInvalid,
    KitArchivePathInvalid,
    KitArchiveSymlinkUnsupported,
    KitFieldOutOfRange,
    KitFileCountExceeded,
    KitFileTooLarge,
    KitImageDimensionExceeded,
    KitImageInvalidPng,
    KitIoError,
    KitJsonInvalid,
    KitJsonTooLarge,
    KitManifestInvalid,
    KitNameInvalid,
    KitPackageSizeExceeded,
    KitPoseSizeMismatch,
    KitReferenceInvalid,
    KitReferenceMissing,
    KitReferenceNotFile,
    KitReferenceSymlinkEscape,
    KitUnsupportedFormat,
    KitUnsupportedVersion,
}

impl KitDiagnostic {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::KitArchiveDuplicateEntry => "kit_archive_duplicate_entry",
            Self::KitArchiveInvalid => "kit_archive_invalid",
            Self::KitArchivePathInvalid => "kit_archive_path_invalid",
            Self::KitArchiveSymlinkUnsupported => "kit_archive_symlink_unsupported",
            Self::KitFieldOutOfRange => "kit_field_out_of_range",
            Self::KitFileCountExceeded => "kit_file_count_exceeded",
            Self::KitFileTooLarge => "kit_file_too_large",
            Self::KitImageDimensionExceeded => "kit_image_dimension_exceeded",
            Self::KitImageInvalidPng => "kit_image_invalid_png",
            Self::KitIoError => "kit_io_error",
            Self::KitJsonInvalid => "kit_json_invalid",
            Self::KitJsonTooLarge => "kit_json_too_large",
            Self::KitManifestInvalid => "kit_manifest_invalid",
            Self::KitNameInvalid => "kit_name_invalid",
            Self::KitPackageSizeExceeded => "kit_package_size_exceeded",
            Self::KitPoseSizeMismatch => "kit_pose_size_mismatch",
            Self::KitReferenceInvalid => "kit_reference_invalid",
            Self::KitReferenceMissing => "kit_reference_missing",
            Self::KitReferenceNotFile => "kit_reference_not_file",
            Self::KitReferenceSymlinkEscape => "kit_reference_symlink_escape",
            Self::KitUnsupportedFormat => "kit_unsupported_format",
            Self::KitUnsupportedVersion => "kit_unsupported_version",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{message}", message = self.message())]
pub struct KitError {
    pub code: KitDiagnostic,
    pub resource: Option<String>,
    pub detail: String,
}

impl KitError {
    pub(crate) fn new(
        code: KitDiagnostic,
        resource: Option<&str>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            code,
            resource: resource.map(str::to_owned),
            detail: detail.into(),
        }
    }

    pub(crate) fn message(&self) -> String {
        match &self.resource {
            Some(resource) => format!("{} ({resource}): {}", self.code.as_str(), self.detail),
            None => format!("{}: {}", self.code.as_str(), self.detail),
        }
    }
}
