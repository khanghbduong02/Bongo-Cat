//! Reading and writing validated kits.
//!
//! A kit is either a folder with `kit.json` and the pictures it names, or one
//! `.bckit` archive with the same layout. Both paths run the same checks: safe
//! relative paths, no symbolic links, bounded sizes and file counts, readable
//! PNGs, and one shared canvas size across all pose pictures. A validated
//! [`Kit`] keeps only the manifest and the referenced pictures, so a folder
//! with unrelated files still saves as a clean single-file kit.
//!
//! The archive writer is deterministic: entries are sorted, timestamps fixed
//! and permissions constant, so saving the same kit twice produces the same
//! bytes.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, System, ZipArchive, ZipWriter};

use crate::error::{KitDiagnostic, KitError};
use crate::geometry::{NormalizedRect, out_of_range};
use crate::images::{
    ImageInfo, KitWarning, MINIMUM_RECOMMENDED_INPUT_DIMENSION, MINIMUM_RECOMMENDED_POSE_DIMENSION,
    image_warnings, inspect_png,
};
use crate::layout::{KeyboardGeometry, MOUSE_TEMPLATE_ASPECT_RATIO};
use crate::pose::{KitInput, Pose};
use crate::reference::validate_reference;
use crate::schema::{InputConfig, KitManifest, PoseRole, manifest_to_json, parse_manifest_json};

/// Name of the manifest entry at the root of a kit folder or archive.
pub const KIT_ENTRY_FILE: &str = "kit.json";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KitLimits {
    pub maximum_image_dimension: u32,
    pub maximum_json_bytes: u64,
    pub maximum_file_bytes: u64,
    pub maximum_package_bytes: u64,
    pub maximum_file_count: usize,
    pub maximum_archive_bytes: u64,
}

impl Default for KitLimits {
    fn default() -> Self {
        Self {
            maximum_image_dimension: 4096,
            maximum_json_bytes: 256 * 1024,
            maximum_file_bytes: 16 * 1024 * 1024,
            maximum_package_bytes: 64 * 1024 * 1024,
            maximum_file_count: 64,
            maximum_archive_bytes: 96 * 1024 * 1024,
        }
    }
}

/// The input layer a user-supplied picture belongs to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputPictureLayer {
    Keyboard,
    Mouse,
}

/// A validated kit: its manifest, its referenced pictures and their metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kit {
    manifest: KitManifest,
    /// Shared picture buffers so an edited copy of the kit (same pictures, new
    /// input configuration) does not copy every file's bytes.
    files: BTreeMap<String, Arc<[u8]>>,
    images: BTreeMap<String, ImageInfo>,
    warnings: Vec<KitWarning>,
}

impl Kit {
    pub fn from_folder(root: &Path) -> Result<Self, KitError> {
        Self::from_folder_with_limits(root, &KitLimits::default())
    }

    pub fn from_folder_with_limits(root: &Path, limits: &KitLimits) -> Result<Self, KitError> {
        let canonical_root = root.canonicalize().map_err(|error| {
            KitError::new(
                KitDiagnostic::KitIoError,
                None,
                format!("kit folder cannot be opened: {error}"),
            )
        })?;
        if !canonical_root.is_dir() {
            return Err(KitError::new(
                KitDiagnostic::KitIoError,
                None,
                "kit path is not a folder",
            ));
        }
        let manifest_bytes =
            read_folder_file(&canonical_root, KIT_ENTRY_FILE, limits.maximum_json_bytes).map_err(
                |error| {
                    if error.code == KitDiagnostic::KitFileTooLarge {
                        KitError::new(
                            KitDiagnostic::KitJsonTooLarge,
                            error.resource.as_deref(),
                            error.detail,
                        )
                    } else {
                        error
                    }
                },
            )?;
        let manifest = parse_manifest_json(&manifest_bytes, limits)?;
        let references = manifest.referenced_files();
        let mut files = BTreeMap::new();
        let mut total = manifest_bytes.len() as u64;
        files.insert(KIT_ENTRY_FILE.to_owned(), Arc::from(manifest_bytes));
        for reference in &references {
            let bytes = read_folder_file(&canonical_root, reference, limits.maximum_file_bytes)?;
            total = total.saturating_add(bytes.len() as u64);
            if total > limits.maximum_package_bytes {
                return Err(KitError::new(
                    KitDiagnostic::KitPackageSizeExceeded,
                    None,
                    format!("kit files exceed {} bytes", limits.maximum_package_bytes),
                ));
            }
            files.insert(reference.clone(), Arc::from(bytes));
        }
        Self::from_partial_files(manifest, files, limits)
    }

    /// Load a kit from a folder or a `.bckit` archive file.
    ///
    /// The source itself decides which reader runs: a directory is read as a
    /// kit folder and a regular file is read as a kit archive. The archive is
    /// read through a bounded buffer, so a file larger than the archive limit
    /// is refused before its bytes are loaded.
    pub fn open(source: &Path) -> Result<Self, KitError> {
        Self::open_with_limits(source, &KitLimits::default())
    }

    pub fn open_with_limits(source: &Path, limits: &KitLimits) -> Result<Self, KitError> {
        let metadata = fs::metadata(source).map_err(|error| {
            KitError::new(
                KitDiagnostic::KitIoError,
                None,
                format!("kit source cannot be opened: {error}"),
            )
        })?;
        if metadata.is_dir() {
            return Self::from_folder_with_limits(source, limits);
        }
        if !metadata.is_file() {
            return Err(KitError::new(
                KitDiagnostic::KitIoError,
                None,
                "kit source is not a folder or a file",
            ));
        }
        if metadata.len() > limits.maximum_archive_bytes {
            return Err(KitError::new(
                KitDiagnostic::KitPackageSizeExceeded,
                None,
                format!(
                    "kit archive is {} bytes; the limit is {}",
                    metadata.len(),
                    limits.maximum_archive_bytes
                ),
            ));
        }
        let file = File::open(source).map_err(|error| {
            KitError::new(
                KitDiagnostic::KitIoError,
                None,
                format!("kit archive cannot be opened: {error}"),
            )
        })?;
        let mut bytes = Vec::new();
        file.take(limits.maximum_archive_bytes + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| {
                KitError::new(
                    KitDiagnostic::KitIoError,
                    None,
                    format!("kit archive cannot be read: {error}"),
                )
            })?;
        if bytes.len() as u64 > limits.maximum_archive_bytes {
            return Err(KitError::new(
                KitDiagnostic::KitPackageSizeExceeded,
                None,
                format!(
                    "kit archive is at least {} bytes; the limit is {}",
                    bytes.len(),
                    limits.maximum_archive_bytes
                ),
            ));
        }
        Self::from_archive_with_limits(&bytes, limits)
    }

    pub fn from_archive(bytes: &[u8]) -> Result<Self, KitError> {
        Self::from_archive_with_limits(bytes, &KitLimits::default())
    }

    pub fn from_archive_with_limits(bytes: &[u8], limits: &KitLimits) -> Result<Self, KitError> {
        if bytes.len() as u64 > limits.maximum_archive_bytes {
            return Err(KitError::new(
                KitDiagnostic::KitPackageSizeExceeded,
                None,
                format!(
                    "kit archive is {} bytes; the limit is {}",
                    bytes.len(),
                    limits.maximum_archive_bytes
                ),
            ));
        }
        reject_duplicate_archive_entries(bytes)?;
        let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|error| {
            KitError::new(
                KitDiagnostic::KitArchiveInvalid,
                None,
                format!("kit archive is not a readable ZIP file: {error}"),
            )
        })?;
        if archive.len() > limits.maximum_file_count {
            return Err(KitError::new(
                KitDiagnostic::KitFileCountExceeded,
                None,
                format!(
                    "kit archive has {} entries; the limit is {}",
                    archive.len(),
                    limits.maximum_file_count
                ),
            ));
        }
        let mut entries: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        let mut total = 0_u64;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).map_err(|error| {
                KitError::new(
                    KitDiagnostic::KitArchiveInvalid,
                    None,
                    format!("kit archive entry {index} cannot be read: {error}"),
                )
            })?;
            let name = entry
                .name()
                .map_err(|_| {
                    KitError::new(
                        KitDiagnostic::KitArchivePathInvalid,
                        None,
                        "kit archive entry name is not valid UTF-8",
                    )
                })?
                .into_owned();
            if entry.encrypted() {
                return Err(KitError::new(
                    KitDiagnostic::KitArchiveInvalid,
                    Some(&name),
                    "encrypted kit archive entries are not supported",
                ));
            }
            let mode = entry.unix_mode();
            if mode.is_some_and(|mode| mode & 0o170000 == 0o120000) {
                return Err(KitError::new(
                    KitDiagnostic::KitArchiveSymlinkUnsupported,
                    Some(&name),
                    "symbolic links are not allowed in a kit archive",
                ));
            }
            let is_directory = entry.is_dir()
                || name.ends_with('/')
                || mode.is_some_and(|mode| mode & 0o170000 == 0o040000);
            if is_directory {
                let trimmed = name.trim_end_matches('/');
                if !trimmed.is_empty() {
                    validate_archive_path(trimmed)?;
                }
                continue;
            }
            validate_archive_path(&name)?;
            let limit = if name == KIT_ENTRY_FILE {
                limits.maximum_json_bytes
            } else {
                limits.maximum_file_bytes
            };
            if entry.size() > limit {
                return Err(entry_too_large(&name, entry.size(), limit));
            }
            let mut data = Vec::new();
            (&mut entry)
                .take(limit + 1)
                .read_to_end(&mut data)
                .map_err(|error| {
                    KitError::new(
                        KitDiagnostic::KitArchiveInvalid,
                        Some(&name),
                        format!("kit archive entry cannot be decompressed: {error}"),
                    )
                })?;
            if data.len() as u64 > limit {
                return Err(entry_too_large(&name, data.len() as u64, limit));
            }
            total = total.saturating_add(data.len() as u64);
            if total > limits.maximum_package_bytes {
                return Err(KitError::new(
                    KitDiagnostic::KitPackageSizeExceeded,
                    None,
                    format!(
                        "kit archive contents exceed {} bytes",
                        limits.maximum_package_bytes
                    ),
                ));
            }
            entries.insert(name, data);
        }
        let Some(manifest_bytes) = entries.remove(KIT_ENTRY_FILE) else {
            return Err(KitError::new(
                KitDiagnostic::KitReferenceMissing,
                Some(KIT_ENTRY_FILE),
                "kit archive does not contain kit.json",
            ));
        };
        let manifest = parse_manifest_json(&manifest_bytes, limits)?;
        let mut files = BTreeMap::new();
        files.insert(KIT_ENTRY_FILE.to_owned(), Arc::from(manifest_bytes));
        for reference in manifest.referenced_files() {
            let Some(bytes) = entries.remove(&reference) else {
                return Err(KitError::new(
                    KitDiagnostic::KitReferenceMissing,
                    Some(&reference),
                    "the kit archive does not contain this referenced file",
                ));
            };
            files.insert(reference, Arc::from(bytes));
        }
        Self::from_partial_files(manifest, files, limits)
    }

    /// Validate the manifest's pictures and build the stored kit.
    ///
    /// `files` must already hold `kit.json` and every referenced picture, and
    /// nothing else; the folder and archive readers differ only in how they got
    /// those bytes. The map becomes the kit's file store instead of being copied.
    fn from_partial_files(
        manifest: KitManifest,
        files: BTreeMap<String, Arc<[u8]>>,
        limits: &KitLimits,
    ) -> Result<Self, KitError> {
        let references = manifest.referenced_files();
        let mut images = BTreeMap::new();
        let manifest_len = files
            .get(KIT_ENTRY_FILE)
            .ok_or_else(|| {
                KitError::new(
                    KitDiagnostic::KitReferenceMissing,
                    Some(KIT_ENTRY_FILE),
                    "the kit does not contain kit.json",
                )
            })?
            .len() as u64;
        let mut total = manifest_len;
        for reference in &references {
            let Some(bytes) = files.get(reference) else {
                return Err(KitError::new(
                    KitDiagnostic::KitReferenceMissing,
                    Some(reference),
                    "the kit does not contain this referenced file",
                ));
            };
            if bytes.len() as u64 > limits.maximum_file_bytes {
                return Err(KitError::new(
                    KitDiagnostic::KitFileTooLarge,
                    Some(reference),
                    format!(
                        "file is {} bytes; the limit is {}",
                        bytes.len(),
                        limits.maximum_file_bytes
                    ),
                ));
            }
            let info = inspect_png(bytes, limits.maximum_image_dimension, reference)?;
            images.insert(reference.clone(), info);
            total = total.saturating_add(bytes.len() as u64);
        }
        if total > limits.maximum_package_bytes {
            return Err(KitError::new(
                KitDiagnostic::KitPackageSizeExceeded,
                None,
                format!(
                    "kit files total {total} bytes; the limit is {}",
                    limits.maximum_package_bytes
                ),
            ));
        }
        if files.len() > limits.maximum_file_count {
            return Err(KitError::new(
                KitDiagnostic::KitFileCountExceeded,
                None,
                format!(
                    "kit has {} files; the limit is {}",
                    files.len(),
                    limits.maximum_file_count
                ),
            ));
        }
        let idle = &images[&manifest.poses.idle];
        for role in PoseRole::ALL {
            let Some(reference) = role.reference(&manifest.poses) else {
                continue;
            };
            let info = &images[reference];
            if (info.width, info.height) != (idle.width, idle.height) {
                return Err(KitError::new(
                    KitDiagnostic::KitPoseSizeMismatch,
                    Some(reference),
                    format!(
                        "{} picture is {}x{} but idle is {}x{}; all pose pictures must use one canvas size",
                        role.name(),
                        info.width,
                        info.height,
                        idle.width,
                        idle.height
                    ),
                ));
            }
        }
        // Visible layers must fit inside the pose canvas; height depends on
        // the canvas aspect ratio, so this can only be checked once the pose
        // pictures are known.
        let canvas_aspect = idle.width as f32 / idle.height as f32;
        validate_input_layers(&manifest, canvas_aspect)?;
        let pose_pictures: BTreeSet<&str> = manifest
            .pose_references()
            .map(|(_, reference)| reference)
            .collect();
        let mut warnings = Vec::new();
        for reference in &references {
            let info = &images[reference];
            let minimum = if pose_pictures.contains(reference.as_str()) {
                MINIMUM_RECOMMENDED_POSE_DIMENSION
            } else {
                MINIMUM_RECOMMENDED_INPUT_DIMENSION
            };
            warnings.extend(image_warnings(reference, info, minimum));
        }
        Ok(Self {
            manifest,
            files,
            images,
            warnings,
        })
    }

    pub fn manifest(&self) -> &KitManifest {
        &self.manifest
    }

    /// Non-blocking warnings about art quality, in sorted file order.
    pub fn warnings(&self) -> &[KitWarning] {
        &self.warnings
    }

    pub fn image_info(&self, reference: &str) -> Option<&ImageInfo> {
        self.images.get(reference)
    }

    /// The bytes of a stored file: `kit.json` or one referenced picture.
    pub fn file(&self, reference: &str) -> Option<&[u8]> {
        self.files.get(reference).map(Arc::as_ref)
    }

    /// Rebuild this validated kit with a new input configuration.
    ///
    /// The pose pictures and every stored file stay the same; only
    /// `manifest.input` changes. The edited configuration runs the same checks
    /// an import runs: field ranges, custom picture references and that every
    /// visible layer stays inside the pose canvas. A refused edit returns the
    /// diagnostic and leaves the original kit untouched.
    pub fn with_input(&self, input: InputConfig) -> Result<Self, KitError> {
        let mut manifest = self.manifest.clone();
        manifest.input = input;
        manifest.validate()?;
        validate_input_layers(&manifest, self.canvas_aspect())?;
        // The pose pictures did not change, so their decoded images and
        // warnings are kept; only the stored kit.json is refreshed.
        let mut files = self.files.clone();
        files.insert(
            KIT_ENTRY_FILE.to_owned(),
            Arc::from(manifest_to_json(&manifest)?),
        );
        Ok(Self {
            manifest,
            files,
            images: self.images.clone(),
            warnings: self.warnings.clone(),
        })
    }

    /// Rebuild this validated kit with a custom picture for one input layer.
    ///
    /// `picture` is the PNG of the user's own keyboard or mouse picture;
    /// `None` removes the layer's custom picture so the product-drawn template
    /// is used alone. The picture is stored inside the kit at a safe path under
    /// `input/` and referenced from `input.keyboard.custom_picture` or
    /// `input.mouse.custom_picture`. Attaching runs the same checks as an
    /// import: readable PNG within the file, dimension and package limits, and
    /// every visible layer inside the pose canvas. A replacement keeps the
    /// existing reference path unless another picture also uses it; pose
    /// pictures and every other stored file stay unchanged.
    pub fn with_input_picture(
        &self,
        layer: InputPictureLayer,
        picture: Option<&[u8]>,
    ) -> Result<Self, KitError> {
        let (current, other) = match layer {
            InputPictureLayer::Keyboard => (
                self.manifest.input.keyboard.custom_picture.clone(),
                self.manifest.input.mouse.custom_picture.clone(),
            ),
            InputPictureLayer::Mouse => (
                self.manifest.input.mouse.custom_picture.clone(),
                self.manifest.input.keyboard.custom_picture.clone(),
            ),
        };
        if picture.is_none() && current.is_none() {
            // Nothing to remove: keep the kit byte-for-byte as it is.
            return Ok(self.clone());
        }
        let mut manifest = self.manifest.clone();
        let pose_references: BTreeSet<String> = manifest
            .pose_references()
            .map(|(_, reference)| reference.to_owned())
            .collect();
        let mut files = self.files.clone();
        let next_reference = match picture {
            Some(_) => {
                let reusable = current
                    .as_ref()
                    .filter(|reference| {
                        other.as_deref() != Some(reference.as_str())
                            && !pose_references.contains(reference.as_str())
                    })
                    .cloned();
                Some(reusable.unwrap_or_else(|| {
                    let mut taken: BTreeSet<&str> =
                        pose_references.iter().map(String::as_str).collect();
                    if let Some(other) = other.as_deref() {
                        taken.insert(other);
                    }
                    input_picture_reference(layer, &taken)
                }))
            }
            None => None,
        };
        if let Some(old) = current.as_deref()
            && Some(old) != next_reference.as_deref()
            && other.as_deref() != Some(old)
            && !pose_references.contains(old)
        {
            files.remove(old);
        }
        let slot = match layer {
            InputPictureLayer::Keyboard => &mut manifest.input.keyboard.custom_picture,
            InputPictureLayer::Mouse => &mut manifest.input.mouse.custom_picture,
        };
        *slot = next_reference.clone();
        if let (Some(reference), Some(bytes)) = (next_reference, picture) {
            files.insert(reference, Arc::from(bytes));
        }
        manifest.validate()?;
        Self::rebuild_manifest(manifest, files)
    }

    /// Store `manifest` as `kit.json` and rebuild the kit from the stored
    /// files, so the archive, images and warnings match the new manifest.
    fn rebuild_manifest(
        manifest: KitManifest,
        mut files: BTreeMap<String, Arc<[u8]>>,
    ) -> Result<Self, KitError> {
        files.insert(
            KIT_ENTRY_FILE.to_owned(),
            Arc::from(manifest_to_json(&manifest)?),
        );
        Self::from_partial_files(manifest, files, &KitLimits::default())
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    /// The pose canvas size, taken from the idle picture.
    pub fn canvas_size(&self) -> (u32, u32) {
        let idle = self
            .images
            .get(&self.manifest.poses.idle)
            .expect("a validated kit has an idle pose");
        (idle.width, idle.height)
    }

    pub fn canvas_aspect(&self) -> f32 {
        let (width, height) = self.canvas_size();
        width as f32 / height as f32
    }

    pub fn keyboard_geometry(&self) -> KeyboardGeometry {
        KeyboardGeometry::from_layout(&self.manifest.input.keyboard)
    }

    /// Where the whole keyboard layer sits on the pose canvas.
    pub fn keyboard_rect(&self) -> NormalizedRect {
        let geometry = self.keyboard_geometry();
        self.manifest
            .input
            .keyboard
            .placement
            .rect(geometry.aspect_ratio, self.canvas_aspect())
    }

    /// Where the mouse layer sits on the pose canvas.
    pub fn mouse_rect(&self) -> NormalizedRect {
        self.manifest
            .input
            .mouse
            .placement
            .rect(MOUSE_TEMPLATE_ASPECT_RATIO, self.canvas_aspect())
    }

    /// The pose for the currently pressed inputs.
    pub fn resolve_pose(&self, pressed: &BTreeSet<KitInput>) -> Pose {
        self.manifest
            .input
            .mapping
            .resolve_pose(self.manifest.input.keyboard.size, pressed)
    }

    /// Save the kit as one deterministic `.bckit` archive.
    pub fn to_archive(&self) -> Result<Vec<u8>, KitError> {
        let manifest_json = manifest_to_json(&self.manifest)?;
        // The Unix system and mode keep the archive bytes identical on every
        // host; without a fixed system, `zip` writes DOS attributes on Windows
        // and Unix attributes on macOS.
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .last_modified_time(DateTime::default())
            .unix_permissions(0o644)
            .system(System::Unix);
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file(KIT_ENTRY_FILE, options)
            .map_err(archive_error)?;
        writer.write_all(&manifest_json).map_err(archive_error)?;
        for (path, bytes) in &self.files {
            if path == KIT_ENTRY_FILE {
                continue;
            }
            writer
                .start_file(path.as_str(), options)
                .map_err(archive_error)?;
            writer.write_all(bytes).map_err(archive_error)?;
        }
        let cursor = writer.finish().map_err(archive_error)?;
        Ok(cursor.into_inner())
    }
}

/// The path a newly attached input picture is stored at inside the kit.
///
/// The conventional `input/keyboard.png` or `input/mouse.png` is used when it
/// is free; a name suffix keeps the picture apart from another layer's or a
/// pose picture's reference.
fn input_picture_reference(layer: InputPictureLayer, taken: &BTreeSet<&str>) -> String {
    let stem = match layer {
        InputPictureLayer::Keyboard => "keyboard",
        InputPictureLayer::Mouse => "mouse",
    };
    let mut candidate = format!("input/{stem}.png");
    let mut suffix = 2_u32;
    while taken.contains(candidate.as_str()) {
        candidate = format!("input/{stem}-{suffix}.png");
        suffix = suffix.saturating_add(1);
    }
    candidate
}

fn read_folder_file(root: &Path, reference: &str, max_bytes: u64) -> Result<Vec<u8>, KitError> {
    validate_reference(reference)?;
    let segments: Vec<&str> = reference.split('/').collect();
    let mut path = PathBuf::from(root);
    let mut last_metadata = None;
    for (index, segment) in segments.iter().enumerate() {
        path.push(segment);
        let metadata = fs::symlink_metadata(&path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                KitError::new(
                    KitDiagnostic::KitReferenceMissing,
                    Some(reference),
                    format!("the kit folder does not contain {reference}"),
                )
            } else {
                KitError::new(
                    KitDiagnostic::KitIoError,
                    Some(reference),
                    format!("kit file metadata cannot be read: {error}"),
                )
            }
        })?;
        if metadata.file_type().is_symlink() {
            return Err(KitError::new(
                KitDiagnostic::KitReferenceSymlinkEscape,
                Some(reference),
                "symbolic links are not allowed in a kit",
            ));
        }
        let is_last = index + 1 == segments.len();
        if is_last {
            if !metadata.is_file() {
                return Err(KitError::new(
                    KitDiagnostic::KitReferenceNotFile,
                    Some(reference),
                    "kit path is not a regular file",
                ));
            }
            last_metadata = Some(metadata);
        } else if !metadata.is_dir() {
            return Err(KitError::new(
                KitDiagnostic::KitReferenceNotFile,
                Some(reference),
                "kit path parent is not a folder",
            ));
        }
    }
    let metadata = last_metadata.expect("a reference has at least one segment");
    if metadata.len() > max_bytes {
        return Err(KitError::new(
            KitDiagnostic::KitFileTooLarge,
            Some(reference),
            format!("file is {} bytes; the limit is {max_bytes}", metadata.len()),
        ));
    }
    let canonical = path.canonicalize().map_err(|error| {
        KitError::new(
            KitDiagnostic::KitIoError,
            Some(reference),
            format!("kit file cannot be opened: {error}"),
        )
    })?;
    if !canonical.starts_with(root) {
        return Err(KitError::new(
            KitDiagnostic::KitReferenceSymlinkEscape,
            Some(reference),
            "kit file resolves outside the kit folder",
        ));
    }
    let file = File::open(&canonical).map_err(|error| {
        KitError::new(
            KitDiagnostic::KitIoError,
            Some(reference),
            format!("kit file cannot be opened: {error}"),
        )
    })?;
    let mut bytes = Vec::new();
    file.take(max_bytes + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| {
            KitError::new(
                KitDiagnostic::KitIoError,
                Some(reference),
                format!("kit file cannot be read: {error}"),
            )
        })?;
    if bytes.len() as u64 > max_bytes {
        return Err(KitError::new(
            KitDiagnostic::KitFileTooLarge,
            Some(reference),
            format!("file exceeds the limit of {max_bytes} bytes"),
        ));
    }
    Ok(bytes)
}

/// Every visible input layer must fit inside the pose canvas; hidden layers
/// are ignored.
fn validate_input_layers(manifest: &KitManifest, canvas_aspect: f32) -> Result<(), KitError> {
    if manifest.input.keyboard.visible {
        let geometry = KeyboardGeometry::from_layout(&manifest.input.keyboard);
        let rect = manifest
            .input
            .keyboard
            .placement
            .rect(geometry.aspect_ratio, canvas_aspect);
        validate_layer_rect(rect, "input.keyboard.placement")?;
    }
    if manifest.input.mouse.visible {
        let rect = manifest
            .input
            .mouse
            .placement
            .rect(MOUSE_TEMPLATE_ASPECT_RATIO, canvas_aspect);
        validate_layer_rect(rect, "input.mouse.placement")?;
    }
    Ok(())
}

/// Visible layers must stay inside the pose canvas; hidden layers are ignored.
fn validate_layer_rect(rect: NormalizedRect, field: &str) -> Result<(), KitError> {
    const EPSILON: f32 = 1e-4;
    if rect.right() > 1.0 + EPSILON || rect.bottom() > 1.0 + EPSILON {
        return Err(out_of_range(format!(
            "{field} places its layer outside the pose canvas (right edge {:.2}, bottom edge {:.2}); move it up or left, or make it smaller",
            rect.right(),
            rect.bottom()
        )));
    }
    Ok(())
}

const ZIP_END_OF_CENTRAL_DIRECTORY: [u8; 4] = [0x50, 0x4b, 0x05, 0x06];
const ZIP_CENTRAL_DIRECTORY_ENTRY: [u8; 4] = [0x50, 0x4b, 0x01, 0x02];
const ZIP_END_RECORD_BYTES: usize = 22;
const ZIP_MAXIMUM_COMMENT_BYTES: usize = 65_535;

/// Refuse archives with repeated entry names before the ZIP reader folds them
/// into one entry.
///
/// The reader keeps entries in a map keyed by name, so a crafted archive with
/// two `kit.json` entries would silently let the second replace the first.
/// Scanning the central directory keeps "duplicate entries are refused" true
/// for every entry, including directories. ZIP64 is refused because a kit
/// archive never exceeds the 32-bit fields.
fn reject_duplicate_archive_entries(bytes: &[u8]) -> Result<(), KitError> {
    let archive_invalid = |detail: &str| {
        KitError::new(
            KitDiagnostic::KitArchiveInvalid,
            None,
            format!("kit archive is not a readable ZIP file: {detail}"),
        )
    };
    if bytes.len() < ZIP_END_RECORD_BYTES {
        return Err(archive_invalid("file is too short"));
    }
    let search_start = bytes
        .len()
        .saturating_sub(ZIP_END_RECORD_BYTES + ZIP_MAXIMUM_COMMENT_BYTES);
    let mut eocd = None;
    for position in (search_start..=bytes.len() - ZIP_END_RECORD_BYTES).rev() {
        if bytes[position..].starts_with(&ZIP_END_OF_CENTRAL_DIRECTORY) {
            let comment = usize::from(read_u16(bytes, position + 20));
            if position + ZIP_END_RECORD_BYTES + comment == bytes.len() {
                eocd = Some(position);
                break;
            }
        }
    }
    let Some(eocd) = eocd else {
        return Err(archive_invalid(
            "end of central directory record is missing",
        ));
    };
    let entry_count = read_u16(bytes, eocd + 10);
    let directory_size = read_u32(bytes, eocd + 12);
    let directory_offset = read_u32(bytes, eocd + 16);
    if entry_count == u16::MAX || directory_size == u32::MAX || directory_offset == u32::MAX {
        return Err(archive_invalid("ZIP64 archives are not supported"));
    }
    let start = directory_offset as usize;
    let Some(end) = start.checked_add(directory_size as usize) else {
        return Err(archive_invalid("central directory is out of bounds"));
    };
    if end > eocd {
        return Err(archive_invalid("central directory is out of bounds"));
    }
    let mut position = start;
    let mut names: BTreeSet<&[u8]> = BTreeSet::new();
    for _ in 0..entry_count {
        if position + 46 > end || !bytes[position..].starts_with(&ZIP_CENTRAL_DIRECTORY_ENTRY) {
            return Err(archive_invalid("central directory is damaged"));
        }
        let name_length = usize::from(read_u16(bytes, position + 28));
        let extra_length = usize::from(read_u16(bytes, position + 30));
        let comment_length = usize::from(read_u16(bytes, position + 32));
        let name_start = position + 46;
        let Some(record_end) = name_start
            .checked_add(name_length)
            .and_then(|value| value.checked_add(extra_length))
            .and_then(|value| value.checked_add(comment_length))
        else {
            return Err(archive_invalid("central directory is damaged"));
        };
        if record_end > end {
            return Err(archive_invalid("central directory is damaged"));
        }
        let name = &bytes[name_start..name_start + name_length];
        if !names.insert(name) {
            return Err(KitError::new(
                KitDiagnostic::KitArchiveDuplicateEntry,
                std::str::from_utf8(name).ok(),
                "kit archive contains the same entry twice",
            ));
        }
        position = record_end;
    }
    if position != end {
        return Err(archive_invalid(
            "central directory size does not match its entries",
        ));
    }
    Ok(())
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn validate_archive_path(name: &str) -> Result<(), KitError> {
    validate_reference(name).map_err(|_| {
        KitError::new(
            KitDiagnostic::KitArchivePathInvalid,
            Some(name),
            "archive entry path is not a safe relative path",
        )
    })
}

fn entry_too_large(name: &str, size: u64, limit: u64) -> KitError {
    let code = if name == KIT_ENTRY_FILE {
        KitDiagnostic::KitJsonTooLarge
    } else {
        KitDiagnostic::KitFileTooLarge
    };
    KitError::new(
        code,
        Some(name),
        format!("entry is {size} bytes; the limit is {limit}"),
    )
}

fn archive_error(error: impl std::fmt::Display) -> KitError {
    KitError::new(
        KitDiagnostic::KitArchiveInvalid,
        None,
        format!("kit archive cannot be written: {error}"),
    )
}
