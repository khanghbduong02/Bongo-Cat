//! The `kit.json` document: poses, input configuration and the manifest.
//!
//! The manifest is the one entry point of a kit. It is parsed strictly: unknown
//! fields, a missing required pose or an out-of-range style value are refused
//! with a named diagnostic. `schema_version` is checked before the strict parse
//! so a document written by a future version reports "unsupported version"
//! instead of a field error.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use crate::error::{KitDiagnostic, KitError};
use crate::kit::KitLimits;
use crate::layout::{KeyboardLayout, MouseLayout};
use crate::mapping::KeyMapping;
use crate::reference::validate_png_reference;
use crate::style::{InputStyle, InputTheme};

pub const KIT_SCHEMA_VERSION: u32 = 1;
pub const MAXIMUM_KIT_NAME_CHARS: usize = 64;
pub const MAXIMUM_AUTHOR_CHARS: usize = 64;
pub const MAXIMUM_DESCRIPTION_CHARS: usize = 280;

/// The six picture slots of a kit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PoseRole {
    Idle,
    LeftPaw,
    RightPaw,
    BothPaws,
    Blink,
    MouthOpen,
}

impl PoseRole {
    pub const REQUIRED: [Self; 4] = [Self::Idle, Self::LeftPaw, Self::RightPaw, Self::BothPaws];
    pub const ALL: [Self; 6] = [
        Self::Idle,
        Self::LeftPaw,
        Self::RightPaw,
        Self::BothPaws,
        Self::Blink,
        Self::MouthOpen,
    ];

    pub const fn is_required(self) -> bool {
        matches!(
            self,
            Self::Idle | Self::LeftPaw | Self::RightPaw | Self::BothPaws
        )
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::LeftPaw => "left_paw",
            Self::RightPaw => "right_paw",
            Self::BothPaws => "both_paws",
            Self::Blink => "blink",
            Self::MouthOpen => "mouth_open",
        }
    }

    pub fn reference(self, poses: &PoseSet) -> Option<&str> {
        match self {
            Self::Idle => Some(&poses.idle),
            Self::LeftPaw => Some(&poses.left_paw),
            Self::RightPaw => Some(&poses.right_paw),
            Self::BothPaws => Some(&poses.both_paws),
            Self::Blink => poses.blink.as_deref(),
            Self::MouthOpen => poses.mouth_open.as_deref(),
        }
    }
}

/// References to the pose pictures inside the kit.
///
/// The four required poses are never optional: a kit without an idle or a
/// paw-down picture cannot draw the character at all. Blink and mouth-open are
/// optional extras the product can use when they are present.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoseSet {
    pub idle: String,
    pub left_paw: String,
    pub right_paw: String,
    pub both_paws: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blink: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mouth_open: Option<String>,
}

impl PoseSet {
    pub fn required(
        idle: impl Into<String>,
        left_paw: impl Into<String>,
        right_paw: impl Into<String>,
        both_paws: impl Into<String>,
    ) -> Self {
        Self {
            idle: idle.into(),
            left_paw: left_paw.into(),
            right_paw: right_paw.into(),
            both_paws: both_paws.into(),
            blink: None,
            mouth_open: None,
        }
    }

    pub(crate) fn validate(&self) -> Result<(), KitError> {
        for role in PoseRole::ALL {
            if let Some(reference) = role.reference(self) {
                validate_png_reference(reference)?;
            }
        }
        Ok(())
    }

    pub(crate) fn unique_references(&self) -> BTreeSet<String> {
        let mut references = BTreeSet::new();
        for role in PoseRole::ALL {
            if let Some(reference) = role.reference(self) {
                references.insert(reference.to_owned());
            }
        }
        references
    }
}

/// The input half of a kit: style, keyboard, mouse, mapping and key labels.
///
/// The glow and the key zones are always drawn by the product; this document
/// only chooses their look, their template and which parts are visible.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputConfig {
    pub style: InputStyle,
    pub keyboard: KeyboardLayout,
    pub mouse: MouseLayout,
    pub mapping: KeyMapping,
    pub show_key_labels: bool,
}

impl Default for InputConfig {
    fn default() -> Self {
        Self {
            style: InputStyle::from_theme(InputTheme::Classic),
            keyboard: KeyboardLayout::default(),
            mouse: MouseLayout::default(),
            mapping: KeyMapping::default(),
            show_key_labels: true,
        }
    }
}

impl InputConfig {
    pub fn validate(&self) -> Result<(), KitError> {
        self.style.validate()?;
        self.keyboard.validate()?;
        self.mouse.validate()?;
        self.mapping.validate()?;
        Ok(())
    }

    /// True when both the keyboard and the mouse are hidden, leaving only the
    /// cat's paws on screen.
    pub fn hides_input_layer(&self) -> bool {
        !self.keyboard.visible && !self.mouse.visible
    }

    pub(crate) fn referenced_pictures(&self) -> BTreeSet<String> {
        let mut pictures = BTreeSet::new();
        if let Some(picture) = &self.keyboard.custom_picture {
            pictures.insert(picture.clone());
        }
        if let Some(picture) = &self.mouse.custom_picture {
            pictures.insert(picture.clone());
        }
        pictures
    }
}

/// The validated top-level document of a kit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitManifest {
    pub schema_version: u32,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub poses: PoseSet,
    pub input: InputConfig,
}

impl KitManifest {
    /// A manifest with the default input look and the given name and poses.
    pub fn new(name: impl Into<String>, poses: PoseSet) -> Self {
        Self {
            schema_version: KIT_SCHEMA_VERSION,
            name: name.into(),
            author: None,
            description: None,
            poses,
            input: InputConfig::default(),
        }
    }

    pub fn validate(&self) -> Result<(), KitError> {
        if self.schema_version != KIT_SCHEMA_VERSION {
            return Err(KitError::new(
                KitDiagnostic::KitUnsupportedVersion,
                Some("kit.json"),
                format!(
                    "kit schema version {} is not supported; this build reads version {KIT_SCHEMA_VERSION}",
                    self.schema_version
                ),
            ));
        }
        validate_kit_name(&self.name)?;
        if let Some(author) = &self.author {
            validate_metadata_text(author, MAXIMUM_AUTHOR_CHARS, "author")?;
        }
        if let Some(description) = &self.description {
            validate_metadata_text(description, MAXIMUM_DESCRIPTION_CHARS, "description")?;
        }
        self.poses.validate()?;
        self.input.validate()?;
        Ok(())
    }

    /// Every file the manifest names, sorted and without duplicates.
    pub fn referenced_files(&self) -> BTreeSet<String> {
        let mut files = self.poses.unique_references();
        files.extend(self.input.referenced_pictures());
        files
    }

    /// Each present pose slot with its role, in the fixed role order.
    pub fn pose_references(&self) -> impl Iterator<Item = (PoseRole, &str)> {
        PoseRole::ALL.into_iter().filter_map(|role| {
            role.reference(&self.poses)
                .map(|reference| (role, reference))
        })
    }
}

fn validate_kit_name(name: &str) -> Result<(), KitError> {
    let valid = !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= MAXIMUM_KIT_NAME_CHARS
        && !name.chars().any(char::is_control);
    if valid {
        Ok(())
    } else {
        Err(KitError::new(
            KitDiagnostic::KitNameInvalid,
            None,
            format!(
                "kit name must be 1..={MAXIMUM_KIT_NAME_CHARS} trimmed characters with no control characters"
            ),
        ))
    }
}

fn validate_metadata_text(value: &str, max_chars: usize, field: &str) -> Result<(), KitError> {
    let valid = !value.is_empty()
        && value.trim() == value
        && value.chars().count() <= max_chars
        && !value.chars().any(char::is_control);
    if valid {
        Ok(())
    } else {
        Err(KitError::new(
            KitDiagnostic::KitManifestInvalid,
            None,
            format!(
                "{field} must be 1..={max_chars} trimmed characters with no control characters"
            ),
        ))
    }
}

pub(crate) fn parse_manifest_json(
    bytes: &[u8],
    limits: &KitLimits,
) -> Result<KitManifest, KitError> {
    if bytes.len() as u64 > limits.maximum_json_bytes {
        return Err(KitError::new(
            KitDiagnostic::KitJsonTooLarge,
            Some("kit.json"),
            format!(
                "kit.json is {} bytes; the limit is {}",
                bytes.len(),
                limits.maximum_json_bytes
            ),
        ));
    }
    let value: serde_json::Value = serde_json::from_slice(bytes).map_err(|error| {
        KitError::new(
            KitDiagnostic::KitJsonInvalid,
            Some("kit.json"),
            format!("kit.json is not valid JSON: {error}"),
        )
    })?;
    let Some(object) = value.as_object() else {
        return Err(KitError::new(
            KitDiagnostic::KitJsonInvalid,
            Some("kit.json"),
            "kit.json must contain a JSON object",
        ));
    };
    match object.get("schema_version") {
        None => {
            return Err(KitError::new(
                KitDiagnostic::KitJsonInvalid,
                Some("kit.json"),
                "schema_version is required",
            ));
        }
        Some(version) if version.as_u64() != Some(u64::from(KIT_SCHEMA_VERSION)) => {
            return Err(KitError::new(
                KitDiagnostic::KitUnsupportedVersion,
                Some("kit.json"),
                format!(
                    "kit schema version {version} is not supported; this build reads version {KIT_SCHEMA_VERSION}"
                ),
            ));
        }
        Some(_) => {}
    }
    let manifest: KitManifest = serde_json::from_value(value).map_err(|error| {
        KitError::new(
            KitDiagnostic::KitJsonInvalid,
            Some("kit.json"),
            format!("kit.json does not match the kit schema: {error}"),
        )
    })?;
    manifest.validate()?;
    Ok(manifest)
}

pub(crate) fn manifest_to_json(manifest: &KitManifest) -> Result<Vec<u8>, KitError> {
    let mut bytes = serde_json::to_vec_pretty(manifest).map_err(|error| {
        KitError::new(
            KitDiagnostic::KitJsonInvalid,
            Some("kit.json"),
            format!("kit manifest cannot be encoded: {error}"),
        )
    })?;
    bytes.push(b'\n');
    Ok(bytes)
}
