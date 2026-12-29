#![forbid(unsafe_code)]

//! The active picture kit and the settings commands that drive its preview.
//!
//! This crate is the kit-specific half of the settings worker, kept apart from
//! the application crate so its tests can run on hosts that cannot link Cubism
//! Core. It owns the validated kit in memory, the test-box pressed set, the pose
//! picture cache, the projection onto the settings protocol and the outcome of
//! the three kit settings commands.
//!
//! Kit state is memory state here: this crate never writes to disk, and
//! configuration revisions do not move. The application persists the active
//! kit archive and restores it at startup. A failed import or edit leaves the
//! previously active kit in place, so a bad file never takes away art the user
//! can still preview.

use bongocat_input::MouseButton;
use bongocat_kit::{
    InputConfig, InputPictureLayer, InputStyle, KeyCode, KeyShape, KeyboardSize, Kit,
    KitDiagnostic, KitInput, KitLimits, KitWarning, Placement, Pose, Rgba, WheelDirection,
};
use bongocat_ui_protocol::{
    SettingsError, SettingsErrorCode, SettingsKitEdit, SettingsKitEditor, SettingsKitFailure,
    SettingsKitInfo, SettingsKitKeyShape, SettingsKitKeyboard, SettingsKitKeyboardSize,
    SettingsKitMouse, SettingsKitPictureLayer, SettingsKitPlacement, SettingsKitPose,
    SettingsKitPreview, SettingsKitSnapshot, SettingsKitStyle, SettingsKitTestInput,
    SettingsKitTheme, SettingsKitWarning,
};
use std::collections::BTreeSet;
use std::io::Read as _;
use std::path::Path;
use std::sync::Arc;

#[cfg(test)]
mod tests;

/// The result of one kit settings command, as the settings worker needs it.
#[derive(Debug, Eq, PartialEq)]
pub enum KitCommandOutcome {
    /// The command changed kit state. When `changed` is true the worker moves
    /// its snapshot revision; the snapshot's kit field comes from
    /// [`KitSession::snapshot`].
    Applied { changed: bool },
    /// The command was refused. The worker logs `log_reason` for diagnostics
    /// and returns `error` to the window.
    Refused {
        error: SettingsError,
        log_reason: &'static str,
    },
}

fn refusal(diagnostic: KitDiagnostic) -> KitCommandOutcome {
    KitCommandOutcome::Refused {
        error: SettingsError::kit(kit_failure(diagnostic)),
        log_reason: diagnostic.as_str(),
    }
}

struct ActiveKit {
    kit: Arc<Kit>,
    pressed: BTreeSet<KitInput>,
    pose: Pose,
    pose_image: Arc<[u8]>,
}

impl ActiveKit {
    fn new(kit: Arc<Kit>) -> Self {
        let pose = Pose::Idle;
        let pose_image = pose_image(&kit, pose);
        Self {
            kit,
            pressed: BTreeSet::new(),
            pose,
            pose_image,
        }
    }
}

fn pose_image(kit: &Kit, pose: Pose) -> Arc<[u8]> {
    let reference = pose
        .reference(&kit.manifest().poses)
        .expect("a validated kit has a reference for every required pose");
    let bytes = kit
        .file(reference)
        .expect("a validated kit stores every referenced pose picture");
    Arc::from(bytes)
}

/// The picture kit imported in this session and its test-box preview.
///
/// The three settings commands that touch kit state go through this type:
/// [`Self::import`] validates a folder or archive, [`Self::set_preview_inputs`]
/// replaces the whole pressed set from the protocol vocabulary, and
/// [`Self::clear`] removes the active kit. Each returns the
/// [`KitCommandOutcome`] the worker acts on, so the change flag, mapped error
/// and log reason are decided here.
#[derive(Default)]
pub struct KitSession {
    active: Option<ActiveKit>,
    revision: u64,
}

impl KitSession {
    /// Validate a kit folder or `.bckit` archive and make it the active preview.
    ///
    /// A refused import leaves the previous kit and preview revision in place.
    pub fn import(&mut self, source: &Path) -> KitCommandOutcome {
        match Kit::open(source) {
            Ok(kit) => {
                self.revision = self.revision.saturating_add(1);
                self.active = Some(ActiveKit::new(Arc::new(kit)));
                KitCommandOutcome::Applied { changed: true }
            }
            Err(error) => refusal(error.code),
        }
    }

    /// Clear the active kit so the model window returns to the Live2D model.
    ///
    /// Clearing an empty session changes nothing, so its outcome carries
    /// `changed: false` and the snapshot clock does not move.
    pub fn clear(&mut self) -> KitCommandOutcome {
        if self.active.take().is_none() {
            return KitCommandOutcome::Applied { changed: false };
        }
        self.revision = self.revision.saturating_add(1);
        KitCommandOutcome::Applied { changed: true }
    }

    /// Replace the pressed set of the test box with a protocol input list.
    ///
    /// The outcome carries whether the pressed set changed. The cached pose
    /// picture is rebuilt, and the preview revision moves, only when the set
    /// resolves to a different pose.
    pub fn set_preview_inputs(
        &mut self,
        inputs: impl IntoIterator<Item = SettingsKitTestInput>,
    ) -> KitCommandOutcome {
        let Some(active) = self.active.as_mut() else {
            return KitCommandOutcome::Refused {
                error: SettingsError::new(SettingsErrorCode::KitUnavailable),
                log_reason: "kit_not_loaded",
            };
        };
        let inputs = inputs.into_iter().map(kit_input).collect::<BTreeSet<_>>();
        if active.pressed == inputs {
            return KitCommandOutcome::Applied { changed: false };
        }
        let pose = active.kit.resolve_pose(&inputs);
        if pose != active.pose {
            self.revision = self.revision.saturating_add(1);
            active.pose_image = pose_image(&active.kit, pose);
            active.pose = pose;
        }
        active.pressed = inputs;
        KitCommandOutcome::Applied { changed: true }
    }

    /// Apply one editor patch to the active kit's input configuration.
    ///
    /// The pose pictures and stored files stay as they are; the patched
    /// configuration runs the same validation as an import, including that
    /// visible layers stay inside the pose canvas. A refused patch keeps the
    /// active kit, revision and pose, and reports `KitEditFailed` with the
    /// diagnostic code as the log reason. A patch that changes nothing reports
    /// `changed: false`.
    pub fn update_input(&mut self, edit: &SettingsKitEdit) -> KitCommandOutcome {
        let Some(active) = self.active.as_mut() else {
            return KitCommandOutcome::Refused {
                error: SettingsError::new(SettingsErrorCode::KitUnavailable),
                log_reason: "kit_not_loaded",
            };
        };
        let next_input = edited_input(active.kit.manifest().input.clone(), edit);
        if next_input == active.kit.manifest().input {
            return KitCommandOutcome::Applied { changed: false };
        }
        let kit = match active.kit.with_input(next_input) {
            Ok(kit) => Arc::new(kit),
            Err(error) => {
                return KitCommandOutcome::Refused {
                    error: SettingsError::new(SettingsErrorCode::KitEditFailed),
                    log_reason: error.code.as_str(),
                };
            }
        };
        let pose = kit.resolve_pose(&active.pressed);
        let pose_changed = pose != active.pose;
        active.kit = kit;
        if pose_changed {
            active.pose_image = pose_image(&active.kit, pose);
            active.pose = pose;
            self.revision = self.revision.saturating_add(1);
        }
        KitCommandOutcome::Applied { changed: true }
    }

    /// Attach, replace or remove a custom picture for the active kit's
    /// keyboard or mouse input layer.
    ///
    /// `source` names a PNG file chosen by the window; `None` removes the
    /// layer's custom picture. The file is read with the import's size bound,
    /// then the picture runs the import validation and is stored inside the
    /// kit. The test-box pressed set and pose stay as they are. A refused
    /// picture keeps the active kit and revision and answers `KitImportFailed`
    /// with the diagnostic family; a picture identical to the one already
    /// stored reports `changed: false`.
    pub fn set_input_picture(
        &mut self,
        layer: SettingsKitPictureLayer,
        source: Option<&Path>,
    ) -> KitCommandOutcome {
        let Some(active) = self.active.as_mut() else {
            return KitCommandOutcome::Refused {
                error: SettingsError::new(SettingsErrorCode::KitUnavailable),
                log_reason: "kit_not_loaded",
            };
        };
        let layer = match layer {
            SettingsKitPictureLayer::Keyboard => InputPictureLayer::Keyboard,
            SettingsKitPictureLayer::Mouse => InputPictureLayer::Mouse,
        };
        let picture = match source {
            Some(path) => match read_picture_source(path) {
                Ok(bytes) => Some(bytes),
                Err(diagnostic) => return refusal(diagnostic),
            },
            None => None,
        };
        let kit = match active.kit.with_input_picture(layer, picture.as_deref()) {
            Ok(kit) => Arc::new(kit),
            Err(error) => {
                return KitCommandOutcome::Refused {
                    error: SettingsError::kit(kit_failure(error.code)),
                    log_reason: error.code.as_str(),
                };
            }
        };
        if kit.as_ref() == &*active.kit {
            return KitCommandOutcome::Applied { changed: false };
        }
        active.kit = kit;
        KitCommandOutcome::Applied { changed: true }
    }

    /// The active validated kit, shared so the overlay can draw it without
    /// cloning the kit's files.
    pub fn active_kit(&self) -> Option<Arc<Kit>> {
        self.active.as_ref().map(|active| Arc::clone(&active.kit))
    }

    /// Project the active kit onto the settings snapshot, or `None` until a kit
    /// is imported in this session.
    pub fn snapshot(&self) -> Option<SettingsKitSnapshot> {
        let active = self.active.as_ref()?;
        Some(SettingsKitSnapshot {
            info: settings_kit_info(active),
            preview: settings_kit_preview(active, self.revision),
            editor: settings_kit_editor(&active.kit.manifest().input),
        })
    }
}

/// Read a chosen picture with the same bound an imported kit file has.
///
/// The file is opened and read up to one byte past the limit, so a huge or
/// special file cannot make the app allocate without bound; a folder or a
/// missing file is refused before reading.
fn read_picture_source(path: &Path) -> Result<Vec<u8>, KitDiagnostic> {
    let limit = KitLimits::default().maximum_file_bytes;
    let metadata = std::fs::metadata(path).map_err(|_| KitDiagnostic::KitIoError)?;
    if !metadata.is_file() {
        return Err(KitDiagnostic::KitReferenceNotFile);
    }
    if metadata.len() > limit {
        return Err(KitDiagnostic::KitFileTooLarge);
    }
    let file = std::fs::File::open(path).map_err(|_| KitDiagnostic::KitIoError)?;
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|_| KitDiagnostic::KitIoError)?;
    if bytes.len() as u64 > limit {
        return Err(KitDiagnostic::KitFileTooLarge);
    }
    Ok(bytes)
}

/// The kit input one test-box control stands for.
fn kit_input(input: SettingsKitTestInput) -> KitInput {
    match input {
        SettingsKitTestInput::KeyW => KitInput::Key(KeyCode::KeyW),
        SettingsKitTestInput::KeyA => KitInput::Key(KeyCode::KeyA),
        SettingsKitTestInput::KeyS => KitInput::Key(KeyCode::KeyS),
        SettingsKitTestInput::KeyD => KitInput::Key(KeyCode::KeyD),
        SettingsKitTestInput::KeyL => KitInput::Key(KeyCode::KeyL),
        SettingsKitTestInput::Enter => KitInput::Key(KeyCode::Enter),
        SettingsKitTestInput::LeftShift => KitInput::Key(KeyCode::ShiftLeft),
        SettingsKitTestInput::LeftControl => KitInput::Key(KeyCode::ControlLeft),
        SettingsKitTestInput::Space => KitInput::Key(KeyCode::Space),
        SettingsKitTestInput::MouseLeft => KitInput::Mouse(MouseButton::Left),
        SettingsKitTestInput::MouseRight => KitInput::Mouse(MouseButton::Right),
        SettingsKitTestInput::WheelUp => KitInput::Wheel(WheelDirection::Up),
        SettingsKitTestInput::WheelDown => KitInput::Wheel(WheelDirection::Down),
    }
}

/// Apply one editor patch onto the kit's current input configuration.
///
/// A theme change resets the style to that theme's preset before the rest of
/// the patch is applied, because the window sends the old style fields it can
/// still see and needs the reply to learn the preset colors. The custom
/// keyboard and mouse pictures and the per-key mapping overrides are not part
/// of the patch and stay as the kit has them.
fn edited_input(mut current: InputConfig, edit: &SettingsKitEdit) -> InputConfig {
    if let Some(theme) = edit.style.theme {
        let theme = kit_theme(theme);
        if theme != current.style.theme {
            current.style = InputStyle::from_theme(theme);
        }
    }
    let style = &mut current.style;
    if let Some(color) = edit.style.key_color {
        style.key_color = rgba(color);
    }
    if let Some(color) = edit.style.glow_color {
        style.glow_color = rgba(color);
    }
    if let Some(color) = edit.style.label_color {
        style.label_color = rgba(color);
    }
    if let Some(color) = edit.style.mouse_color {
        style.mouse_color = rgba(color);
    }
    if let Some(color) = edit.style.background_color {
        style.background_color = rgba(color);
    }
    if let Some(shape) = edit.style.key_shape {
        style.key_shape = kit_key_shape(shape);
    }
    if let Some(value) = edit.style.glow_strength {
        style.glow_strength = value;
    }
    if let Some(value) = edit.style.key_gap_percent {
        style.key_gap_percent = value;
    }
    if let Some(value) = edit.style.corner_roundness_percent {
        style.corner_roundness_percent = value;
    }
    if let Some(value) = edit.style.opacity_percent {
        style.opacity_percent = value;
    }
    if let Some(value) = edit.style.size_percent {
        style.size_percent = value;
    }

    let keyboard = &mut current.keyboard;
    if let Some(visible) = edit.keyboard.visible {
        keyboard.visible = visible;
    }
    if let Some(size) = edit.keyboard.size {
        keyboard.size = kit_keyboard_size(size);
    }
    if let Some(value) = edit.keyboard.show_function_row {
        keyboard.show_function_row = value;
    }
    if let Some(value) = edit.keyboard.show_number_row {
        keyboard.show_number_row = value;
    }
    if let Some(value) = edit.keyboard.gaming_cluster {
        keyboard.gaming_cluster = value;
    }
    if let Some(placement) = edit.keyboard.placement {
        keyboard.placement = kit_placement(placement);
    }

    let mouse = &mut current.mouse;
    if let Some(visible) = edit.mouse.visible {
        mouse.visible = visible;
    }
    if let Some(placement) = edit.mouse.placement {
        mouse.placement = kit_placement(placement);
    }

    if let Some(split) = edit.split_x_percent {
        current.mapping.split_x_percent = split;
    }
    if let Some(pin) = edit.pin_wasd_left {
        current.mapping.pin_wasd_left = pin;
    }
    if let Some(show) = edit.show_key_labels {
        current.show_key_labels = show;
    }
    current
}

const fn rgba(color: [u8; 4]) -> Rgba {
    Rgba::with_alpha(color[0], color[1], color[2], color[3])
}

const fn rgba_array(color: Rgba) -> [u8; 4] {
    [color.r, color.g, color.b, color.a]
}

const fn kit_theme(theme: SettingsKitTheme) -> bongocat_kit::InputTheme {
    match theme {
        SettingsKitTheme::Classic => bongocat_kit::InputTheme::Classic,
        SettingsKitTheme::Dark => bongocat_kit::InputTheme::Dark,
        SettingsKitTheme::Light => bongocat_kit::InputTheme::Light,
        SettingsKitTheme::Neon => bongocat_kit::InputTheme::Neon,
        SettingsKitTheme::Retro => bongocat_kit::InputTheme::Retro,
        SettingsKitTheme::Minimal => bongocat_kit::InputTheme::Minimal,
    }
}

const fn settings_theme(theme: bongocat_kit::InputTheme) -> SettingsKitTheme {
    match theme {
        bongocat_kit::InputTheme::Classic => SettingsKitTheme::Classic,
        bongocat_kit::InputTheme::Dark => SettingsKitTheme::Dark,
        bongocat_kit::InputTheme::Light => SettingsKitTheme::Light,
        bongocat_kit::InputTheme::Neon => SettingsKitTheme::Neon,
        bongocat_kit::InputTheme::Retro => SettingsKitTheme::Retro,
        bongocat_kit::InputTheme::Minimal => SettingsKitTheme::Minimal,
    }
}

const fn kit_key_shape(shape: SettingsKitKeyShape) -> KeyShape {
    match shape {
        SettingsKitKeyShape::Square => KeyShape::Square,
        SettingsKitKeyShape::Rounded => KeyShape::Rounded,
        SettingsKitKeyShape::Pill => KeyShape::Pill,
    }
}

const fn settings_key_shape(shape: KeyShape) -> SettingsKitKeyShape {
    match shape {
        KeyShape::Square => SettingsKitKeyShape::Square,
        KeyShape::Rounded => SettingsKitKeyShape::Rounded,
        KeyShape::Pill => SettingsKitKeyShape::Pill,
    }
}

const fn kit_keyboard_size(size: SettingsKitKeyboardSize) -> KeyboardSize {
    match size {
        SettingsKitKeyboardSize::Sixty => KeyboardSize::Sixty,
        SettingsKitKeyboardSize::SixtyFive => KeyboardSize::SixtyFive,
        SettingsKitKeyboardSize::SeventyFive => KeyboardSize::SeventyFive,
        SettingsKitKeyboardSize::Tenkeyless => KeyboardSize::Tenkeyless,
        SettingsKitKeyboardSize::Full => KeyboardSize::Full,
    }
}

const fn kit_placement(placement: SettingsKitPlacement) -> Placement {
    Placement::new(
        placement.x_percent,
        placement.y_percent,
        placement.width_percent,
    )
}

const fn settings_placement(placement: &Placement) -> SettingsKitPlacement {
    SettingsKitPlacement {
        x_percent: placement.x_percent,
        y_percent: placement.y_percent,
        width_percent: placement.width_percent,
    }
}

fn settings_kit_editor(input: &InputConfig) -> SettingsKitEditor {
    let style = &input.style;
    SettingsKitEditor {
        style: SettingsKitStyle {
            theme: settings_theme(style.theme),
            key_color: rgba_array(style.key_color),
            glow_color: rgba_array(style.glow_color),
            label_color: rgba_array(style.label_color),
            mouse_color: rgba_array(style.mouse_color),
            background_color: rgba_array(style.background_color),
            key_shape: settings_key_shape(style.key_shape),
            glow_strength: style.glow_strength,
            key_gap_percent: style.key_gap_percent,
            corner_roundness_percent: style.corner_roundness_percent,
            opacity_percent: style.opacity_percent,
            size_percent: style.size_percent,
        },
        keyboard: SettingsKitKeyboard {
            visible: input.keyboard.visible,
            size: settings_keyboard_size(input.keyboard.size),
            show_function_row: input.keyboard.show_function_row,
            show_number_row: input.keyboard.show_number_row,
            gaming_cluster: input.keyboard.gaming_cluster,
            placement: settings_placement(&input.keyboard.placement),
        },
        mouse: SettingsKitMouse {
            visible: input.mouse.visible,
            placement: settings_placement(&input.mouse.placement),
        },
        keyboard_custom_picture: input.keyboard.custom_picture.is_some(),
        mouse_custom_picture: input.mouse.custom_picture.is_some(),
        show_key_labels: input.show_key_labels,
        split_x_percent: input.mapping.split_x_percent,
        pin_wasd_left: input.mapping.pin_wasd_left,
    }
}

fn settings_kit_info(active: &ActiveKit) -> SettingsKitInfo {
    let kit = &active.kit;
    let manifest = kit.manifest();
    let geometry = kit.keyboard_geometry();
    let (canvas_width, canvas_height) = kit.canvas_size();
    SettingsKitInfo {
        name: manifest.name.clone(),
        author: manifest.author.clone(),
        description: manifest.description.clone(),
        canvas_width,
        canvas_height,
        file_count: kit.file_count(),
        keyboard_size: settings_keyboard_size(manifest.input.keyboard.size),
        keyboard_key_count: geometry.zones().len(),
        keyboard_visible: manifest.input.keyboard.visible,
        mouse_visible: manifest.input.mouse.visible,
        warnings: kit.warnings().iter().map(settings_kit_warning).collect(),
    }
}

fn settings_kit_preview(active: &ActiveKit, revision: u64) -> SettingsKitPreview {
    SettingsKitPreview {
        revision,
        pose: settings_kit_pose(active.pose),
        pose_image: Arc::clone(&active.pose_image),
        pressed: SettingsKitTestInput::ALL
            .into_iter()
            .filter(|input| active.pressed.contains(&kit_input(*input)))
            .collect(),
    }
}

const fn settings_kit_pose(pose: Pose) -> SettingsKitPose {
    match pose {
        Pose::Idle => SettingsKitPose::Idle,
        Pose::LeftPaw => SettingsKitPose::LeftPaw,
        Pose::RightPaw => SettingsKitPose::RightPaw,
        Pose::BothPaws => SettingsKitPose::BothPaws,
    }
}

const fn settings_keyboard_size(size: KeyboardSize) -> SettingsKitKeyboardSize {
    match size {
        KeyboardSize::Sixty => SettingsKitKeyboardSize::Sixty,
        KeyboardSize::SixtyFive => SettingsKitKeyboardSize::SixtyFive,
        KeyboardSize::SeventyFive => SettingsKitKeyboardSize::SeventyFive,
        KeyboardSize::Tenkeyless => SettingsKitKeyboardSize::Tenkeyless,
        KeyboardSize::Full => SettingsKitKeyboardSize::Full,
    }
}

fn settings_kit_warning(warning: &KitWarning) -> SettingsKitWarning {
    match warning {
        KitWarning::LowResolution {
            file,
            width,
            height,
        } => SettingsKitWarning::LowResolution {
            file: file.clone(),
            width: *width,
            height: *height,
        },
        KitWarning::MissingAlphaChannel { file } => {
            SettingsKitWarning::MissingAlphaChannel { file: file.clone() }
        }
        KitWarning::FullyOpaque { file } => SettingsKitWarning::FullyOpaque { file: file.clone() },
    }
}

const fn kit_failure(diagnostic: KitDiagnostic) -> SettingsKitFailure {
    match diagnostic {
        KitDiagnostic::KitArchiveDuplicateEntry => SettingsKitFailure::ArchiveDuplicateEntry,
        KitDiagnostic::KitArchiveInvalid => SettingsKitFailure::ArchiveInvalid,
        KitDiagnostic::KitArchivePathInvalid
        | KitDiagnostic::KitReferenceInvalid
        | KitDiagnostic::KitReferenceSymlinkEscape => SettingsKitFailure::UnsafePath,
        KitDiagnostic::KitArchiveSymlinkUnsupported => SettingsKitFailure::LinkUnsupported,
        KitDiagnostic::KitFieldOutOfRange | KitDiagnostic::KitNameInvalid => {
            SettingsKitFailure::FieldInvalid
        }
        KitDiagnostic::KitFileCountExceeded
        | KitDiagnostic::KitFileTooLarge
        | KitDiagnostic::KitJsonTooLarge
        | KitDiagnostic::KitPackageSizeExceeded => SettingsKitFailure::PackageTooLarge,
        KitDiagnostic::KitImageDimensionExceeded => SettingsKitFailure::PictureTooLarge,
        KitDiagnostic::KitImageInvalidPng | KitDiagnostic::KitReferenceNotFile => {
            SettingsKitFailure::PictureInvalid
        }
        KitDiagnostic::KitIoError => SettingsKitFailure::SourceUnreadable,
        KitDiagnostic::KitJsonInvalid | KitDiagnostic::KitManifestInvalid => {
            SettingsKitFailure::ManifestInvalid
        }
        KitDiagnostic::KitPoseSizeMismatch => SettingsKitFailure::PictureSizeMismatch,
        KitDiagnostic::KitReferenceMissing => SettingsKitFailure::PictureMissing,
        KitDiagnostic::KitUnsupportedFormat => SettingsKitFailure::UnsupportedFormat,
        KitDiagnostic::KitUnsupportedVersion => SettingsKitFailure::ManifestUnsupportedVersion,
    }
}
