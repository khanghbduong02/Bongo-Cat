#![forbid(unsafe_code)]

//! The active picture kit and the settings commands that drive its preview.
//!
//! This crate is the kit-specific half of the settings worker, kept apart from
//! the application crate so its tests can run on hosts that cannot link Cubism
//! Core. It owns the validated kit in memory, the test-box pressed set, the pose
//! picture cache, the projection onto the settings protocol and the outcome of
//! the three kit settings commands.
//!
//! Kit state is session-only: nothing is written to disk, and configuration
//! revisions do not move. A failed import leaves the previously imported kit in
//! place, so a bad file never takes away art the user can still preview.

use bongocat_input::MouseButton;
use bongocat_kit::{
    KeyCode, KeyboardSize, Kit, KitDiagnostic, KitInput, KitWarning, Pose, WheelDirection,
};
use bongocat_ui_protocol::{
    SettingsError, SettingsErrorCode, SettingsKitFailure, SettingsKitInfo, SettingsKitKeyboardSize,
    SettingsKitPose, SettingsKitPreview, SettingsKitSnapshot, SettingsKitTestInput,
    SettingsKitWarning,
};
use std::collections::BTreeSet;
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
        })
    }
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
