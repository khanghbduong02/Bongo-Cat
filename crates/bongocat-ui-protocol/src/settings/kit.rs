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

impl SettingsKitKeyboardSize {
    pub const ALL: [Self; 5] = [
        Self::Sixty,
        Self::SixtyFive,
        Self::SeventyFive,
        Self::Tenkeyless,
        Self::Full,
    ];
}

/// The built-in input style presets a kit can start from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettingsKitTheme {
    Classic,
    Dark,
    Light,
    Neon,
    Retro,
    Minimal,
}

impl SettingsKitTheme {
    pub const ALL: [Self; 6] = [
        Self::Classic,
        Self::Dark,
        Self::Light,
        Self::Neon,
        Self::Retro,
        Self::Minimal,
    ];
}

/// The shape of the product-drawn key caps and zones.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettingsKitKeyShape {
    Square,
    Rounded,
    Pill,
}

impl SettingsKitKeyShape {
    pub const ALL: [Self; 3] = [Self::Square, Self::Rounded, Self::Pill];
}

/// Where one input layer (keyboard or mouse) sits on the kit canvas.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SettingsKitPlacement {
    pub x_percent: u8,
    pub y_percent: u8,
    pub width_percent: u8,
}

/// The resolved look of a kit's input layer.
///
/// Colors are `[r, g, b, a]`; the alpha channel is kept because the kit
/// format allows translucent keys and backgrounds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SettingsKitStyle {
    pub theme: SettingsKitTheme,
    pub key_color: [u8; 4],
    pub glow_color: [u8; 4],
    pub label_color: [u8; 4],
    pub mouse_color: [u8; 4],
    pub background_color: [u8; 4],
    pub key_shape: SettingsKitKeyShape,
    pub glow_strength: u8,
    pub key_gap_percent: u8,
    pub corner_roundness_percent: u8,
    pub opacity_percent: u8,
    pub size_percent: u16,
}

/// The editable keyboard part of a kit's input layer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SettingsKitKeyboard {
    pub visible: bool,
    pub size: SettingsKitKeyboardSize,
    pub show_function_row: bool,
    pub show_number_row: bool,
    pub gaming_cluster: bool,
    pub placement: SettingsKitPlacement,
}

/// The editable mouse part of a kit's input layer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SettingsKitMouse {
    pub visible: bool,
    pub placement: SettingsKitPlacement,
}

/// One input layer that can carry a user-supplied picture.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettingsKitPictureLayer {
    Keyboard,
    Mouse,
}

/// Every value the Picture kits page can change, as the controls display it.
///
/// [`SettingsKitSnapshot::editor`] carries the active kit's current values; the
/// page sends changes back as a [`SettingsKitEdit`] patch. The two
/// `*_custom_picture` flags say whether that layer already has a user-supplied
/// picture stored in the kit; they change only through the
/// `SetKitInputPicture` command, not through an edit patch.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SettingsKitEditor {
    pub style: SettingsKitStyle,
    pub keyboard: SettingsKitKeyboard,
    pub mouse: SettingsKitMouse,
    pub keyboard_custom_picture: bool,
    pub mouse_custom_picture: bool,
    pub show_key_labels: bool,
    pub split_x_percent: u8,
    pub pin_wasd_left: bool,
}

/// One change to a kit's style. `None` leaves the current value in place.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SettingsKitStyleEdit {
    pub theme: Option<SettingsKitTheme>,
    pub key_color: Option<[u8; 4]>,
    pub glow_color: Option<[u8; 4]>,
    pub label_color: Option<[u8; 4]>,
    pub mouse_color: Option<[u8; 4]>,
    pub background_color: Option<[u8; 4]>,
    pub key_shape: Option<SettingsKitKeyShape>,
    pub glow_strength: Option<u8>,
    pub key_gap_percent: Option<u8>,
    pub corner_roundness_percent: Option<u8>,
    pub opacity_percent: Option<u8>,
    pub size_percent: Option<u16>,
}

/// One change to the keyboard part of a kit. `None` leaves the current value.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SettingsKitKeyboardEdit {
    pub visible: Option<bool>,
    pub size: Option<SettingsKitKeyboardSize>,
    pub show_function_row: Option<bool>,
    pub show_number_row: Option<bool>,
    pub gaming_cluster: Option<bool>,
    pub placement: Option<SettingsKitPlacement>,
}

/// One change to the mouse part of a kit. `None` leaves the current value.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SettingsKitMouseEdit {
    pub visible: Option<bool>,
    pub placement: Option<SettingsKitPlacement>,
}

/// A patch of editor changes. `None` fields keep the kit's current value, so
/// two edits sent close together never overwrite each other's fields.
///
/// Setting `style.theme` applies that theme's preset colors before any other
/// style field in the same patch; when only the theme is set, the kit takes the
/// whole preset. Custom keyboard and mouse pictures and per-key mapping
/// overrides are not part of the editor patch and stay as the kit has them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SettingsKitEdit {
    pub style: SettingsKitStyleEdit,
    pub keyboard: SettingsKitKeyboardEdit,
    pub mouse: SettingsKitMouseEdit,
    pub show_key_labels: Option<bool>,
    pub split_x_percent: Option<u8>,
    pub pin_wasd_left: Option<bool>,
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

/// The imported kit, its preview and the current editor values, or `None` in
/// [`SettingsSnapshot::kit`] when no kit is active.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SettingsKitSnapshot {
    pub info: SettingsKitInfo,
    pub preview: SettingsKitPreview,
    pub editor: SettingsKitEditor,
}

/// The local OBS browser-source stream output, as the Picture kits page shows it.
///
/// Session state like the active kit: the output starts when the user asks and
/// stops when it is asked to stop or the app exits. `url` is `Some` only while
/// the server is listening on localhost.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SettingsKitStream {
    pub enabled: bool,
    pub url: Option<String>,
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
