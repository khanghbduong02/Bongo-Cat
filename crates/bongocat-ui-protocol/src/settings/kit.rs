//! Picture kit import and preview: what the window asks for and reads back.
//!
//! A kit is validated in the application by `bongocat-kit`; the window never
//! parses a kit folder or archive. It receives the imported kit's summary, the
//! pose that matches the test box, and the PNG bytes of that pose picture. The
//! bytes travel as a shared buffer so snapshot clones stay cheap.

use super::*;

/// One test-box control the preview can press.
///
/// The set stays small on purpose: the seven keys of the gaming cluster, two
/// right-hand typing keys and the mouse buttons and wheel cover every pose and
/// both paw sides without shipping the whole 104-key vocabulary to the window.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum SettingsKitTestInput {
    KeyW,
    KeyA,
    KeyS,
    KeyD,
    KeyL,
    Enter,
    LeftShift,
    LeftControl,
    Space,
    MouseLeft,
    MouseRight,
    WheelUp,
    WheelDown,
}

impl SettingsKitTestInput {
    /// Canonical order used for the snapshot's pressed list and the test box.
    pub const ALL: [Self; 13] = [
        Self::KeyW,
        Self::KeyA,
        Self::KeyS,
        Self::KeyD,
        Self::KeyL,
        Self::Enter,
        Self::LeftShift,
        Self::LeftControl,
        Self::Space,
        Self::MouseLeft,
        Self::MouseRight,
        Self::WheelUp,
        Self::WheelDown,
    ];
}

/// The four required poses a kit must provide.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettingsKitPose {
    Idle,
    LeftPaw,
    RightPaw,
    BothPaws,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettingsKitKeyboardSize {
    Sixty,
    SixtyFive,
    SeventyFive,
    Tenkeyless,
    Full,
}

/// A non-blocking comment about a picture's art. Warnings never fail import.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SettingsKitWarning {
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

/// What the imported kit is, as the preview page describes it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SettingsKitInfo {
    pub name: String,
    pub author: Option<String>,
    pub description: Option<String>,
    pub canvas_width: u32,
    pub canvas_height: u32,
    pub file_count: usize,
    pub keyboard_size: SettingsKitKeyboardSize,
    pub keyboard_key_count: usize,
    pub keyboard_visible: bool,
    pub mouse_visible: bool,
    pub warnings: Vec<SettingsKitWarning>,
}

/// The test box's answer: the pose for the pressed inputs and its picture.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SettingsKitPreview {
    /// Changes whenever the imported kit or the chosen pose picture changes.
    /// The window keys its decoded image cache by this value.
    pub revision: u64,
    pub pose: SettingsKitPose,
    /// PNG bytes of the pose picture, straight from the validated kit.
    pub pose_image: Arc<[u8]>,
    /// Pressed test-box inputs in [`SettingsKitTestInput::ALL`] order.
    pub pressed: Vec<SettingsKitTestInput>,
}

/// The imported kit and its preview, or `None` in [`SettingsSnapshot::kit`]
/// when no kit has been imported in this session.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SettingsKitSnapshot {
    pub info: SettingsKitInfo,
    pub preview: SettingsKitPreview,
}

/// Why a kit import was refused, grouped for the one notification a user sees.
///
/// The application maps every `bongocat-kit` diagnostic onto one of these
/// families, so the window can name the problem in the user's language without
/// receiving internal diagnostics or file paths.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettingsKitFailure {
    /// The chosen folder or file cannot be read.
    SourceUnreadable,
    /// `kit.json` is missing, not JSON, or does not match the schema.
    ManifestInvalid,
    /// `kit.json` uses a schema version this build does not read.
    ManifestUnsupportedVersion,
    /// A value in `kit.json` is outside the allowed range or vocabulary.
    FieldInvalid,
    /// The kit does not contain a picture its manifest names.
    PictureMissing,
    /// A picture is not a readable PNG or is not a regular file.
    PictureInvalid,
    /// A picture is larger than the import limit.
    PictureTooLarge,
    /// Pose pictures do not share one canvas size.
    PictureSizeMismatch,
    /// The kit is larger than the file, content, count or archive limit.
    PackageTooLarge,
    /// A referenced path or archive entry is not a safe relative path.
    UnsafePath,
    /// The kit contains a symbolic link or resolves outside its folder.
    LinkUnsupported,
    /// The archive is damaged, encrypted or not a ZIP file.
    ArchiveInvalid,
    /// The archive contains the same entry more than once.
    ArchiveDuplicateEntry,
    /// The kit format itself is not supported.
    UnsupportedFormat,
}
