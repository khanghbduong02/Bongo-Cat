//! Native pickers for a model folder and for a model's own cover image.
//!
//! A model reaches the product as the folder a user exported, and choosing that
//! folder is the only decision the source picker asks for: both supported
//! platforms open their own folder panel, so there is no mode for the user to
//! pick before they can browse.
//!
//! A model *archive* is not offered here, and nothing else reads one either: the
//! store's archive source was removed with its reader, its limits and its
//! diagnostics (ADR-0036, withdrawn), so the folder this picker returns is the only
//! shape the rest of the path accepts. Archive import comes back as a feature of
//! its own — see that ADR for the design it would restore.
//!
//! Selection is deliberately *not* where a source is judged. The picker requires
//! a real directory and stops there — the dialog carries no filter on purpose,
//! because what the directory contains is the store's judgement and it reports
//! its own stable diagnostic. The cover picker keeps the same split: it offers
//! PNG in the dialog as a convenience, and the settings service still validates
//! the bytes before they replace an existing cover.

use std::path::PathBuf;

use std::fs;

#[cfg(target_os = "macos")]
use objc2::{MainThreadMarker, rc::autoreleasepool};
#[cfg(target_os = "macos")]
use objc2_app_kit::NSApplication;

/// The file names the cover dialog offers. This is a convenience filter: the
/// settings service validates the selected bytes themselves.
const COVER_EXTENSIONS: [&str; 1] = ["png"];

/// What a picker dialog lets the user choose.
///
/// One dialog implementation serves the model folder, cover image, kit folder
/// and kit archive pickers: platform differences live in how the dialog is
/// opened, not in what is being chosen. A file target adds a convenience filter
/// to the dialog; the bytes behind a selected file are still judged later.
#[derive(Clone, Copy)]
pub(crate) enum PickerTarget {
    Folder,
    File {
        title: &'static str,
        extensions: &'static [&'static str],
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ModelSourcePickerOutcome {
    Selected(PathBuf),
    Cancelled,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum ModelSourcePickerError {
    #[error("{}", Self::WrongThread.as_str())]
    WrongThread,
    #[error("{}", Self::BackendUnavailable.as_str())]
    BackendUnavailable,
    #[error("{}", Self::SelectionUnavailable.as_str())]
    SelectionUnavailable,
    #[error("{}", Self::SelectionInvalid.as_str())]
    SelectionInvalid,
}

impl ModelSourcePickerError {
    pub const ALL: [Self; 4] = [
        Self::WrongThread,
        Self::BackendUnavailable,
        Self::SelectionUnavailable,
        Self::SelectionInvalid,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WrongThread => "model_source_picker_wrong_thread",
            Self::BackendUnavailable => "model_source_picker_backend_unavailable",
            Self::SelectionUnavailable => "model_source_picker_selection_unavailable",
            Self::SelectionInvalid => "model_source_picker_selection_invalid",
        }
    }
}

#[cfg(target_os = "macos")]
fn asynchronous_sheet_is_available(mtm: MainThreadMarker) -> bool {
    let application = NSApplication::sharedApplication(mtm);
    let has_window = application.mainWindow().is_some() || !application.windows().is_empty();
    application.isRunning() && has_window
}

fn spawn_picker_worker<F, P>(on_complete: F, pick: P) -> Result<(), ModelSourcePickerError>
where
    F: FnOnce(Result<ModelSourcePickerOutcome, ModelSourcePickerError>) + Send + 'static,
    P: FnOnce() -> Result<ModelSourcePickerOutcome, ModelSourcePickerError> + Send + 'static,
{
    std::thread::Builder::new()
        .name("bongocat-model-source-picker".to_owned())
        .spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(pick))
                .unwrap_or(Err(ModelSourcePickerError::BackendUnavailable));
            on_complete(result);
        })
        .map(|_| ())
        .map_err(|_| ModelSourcePickerError::BackendUnavailable)
}

/// Open the native picker for one target and validate the shape of what came
/// back.
#[cfg(target_os = "macos")]
pub(crate) fn pick_path<F>(
    target: PickerTarget,
    on_complete: F,
) -> Result<(), ModelSourcePickerError>
where
    F: FnOnce(Result<ModelSourcePickerOutcome, ModelSourcePickerError>) + Send + 'static,
{
    let mtm = MainThreadMarker::new().ok_or(ModelSourcePickerError::WrongThread)?;
    if !asynchronous_sheet_is_available(mtm) {
        // `rfd` falls back to a synchronous `runModal` when no sheet parent exists. That reenters
        // GPUI's event loop and previously caused `RefCell already borrowed`, so reject the call.
        return Err(ModelSourcePickerError::BackendUnavailable);
    }

    match target {
        PickerTarget::Folder => {
            let task = autoreleasepool(|_| {
                rfd::AsyncFileDialog::new()
                    .set_can_create_directories(false)
                    .pick_folder()
            });
            spawn_picker_worker(on_complete, move || {
                // `rfd` maps both cancellation and backend failure to `None`; cancellation is the
                // only outcome the public API can represent without inventing information.
                match async_io::block_on(task) {
                    Some(handle) => validate_selected_folder(handle.path().to_path_buf()),
                    None => Ok(ModelSourcePickerOutcome::Cancelled),
                }
            })
        }
        PickerTarget::File { title, extensions } => {
            let task = autoreleasepool(|_| {
                rfd::AsyncFileDialog::new()
                    .set_can_create_directories(false)
                    .add_filter(title, extensions)
                    .pick_file()
            });
            spawn_picker_worker(on_complete, move || match async_io::block_on(task) {
                Some(handle) => validate_selected_file(handle.path().to_path_buf()),
                None => Ok(ModelSourcePickerOutcome::Cancelled),
            })
        }
    }
}

/// Open the native picker for one target and validate the shape of what came
/// back.
#[cfg(target_os = "windows")]
pub(crate) fn pick_path<F>(
    target: PickerTarget,
    on_complete: F,
) -> Result<(), ModelSourcePickerError>
where
    F: FnOnce(Result<ModelSourcePickerOutcome, ModelSourcePickerError>) + Send + 'static,
{
    spawn_picker_worker(on_complete, move || {
        // The Windows backend runs the common item dialog on this dedicated worker's STA.
        let picked = match target {
            PickerTarget::Folder => rfd::FileDialog::new()
                .set_can_create_directories(false)
                .pick_folder(),
            PickerTarget::File { title, extensions } => rfd::FileDialog::new()
                .set_can_create_directories(false)
                .add_filter(title, extensions)
                .pick_file(),
        };
        match picked {
            Some(path) => match target {
                PickerTarget::Folder => validate_selected_folder(path),
                PickerTarget::File { .. } => validate_selected_file(path),
            },
            None => Ok(ModelSourcePickerOutcome::Cancelled),
        }
    })
}

/// Open the native save dialog for a file the product writes.
///
/// The destination does not exist yet, so [`validate_save_destination`] checks
/// the folder it will be written into instead of the file itself.
#[cfg(target_os = "macos")]
pub(crate) fn pick_save_path<F>(
    title: &'static str,
    extensions: &'static [&'static str],
    default_name: String,
    on_complete: F,
) -> Result<(), ModelSourcePickerError>
where
    F: FnOnce(Result<ModelSourcePickerOutcome, ModelSourcePickerError>) + Send + 'static,
{
    let mtm = MainThreadMarker::new().ok_or(ModelSourcePickerError::WrongThread)?;
    if !asynchronous_sheet_is_available(mtm) {
        return Err(ModelSourcePickerError::BackendUnavailable);
    }
    let task = autoreleasepool(|_| {
        rfd::AsyncFileDialog::new()
            .set_title(title)
            .set_file_name(&default_name)
            .add_filter(title, extensions)
            .save_file()
    });
    spawn_picker_worker(on_complete, move || match async_io::block_on(task) {
        Some(handle) => validate_save_destination(handle.path().to_path_buf()),
        None => Ok(ModelSourcePickerOutcome::Cancelled),
    })
}

/// Open the native save dialog for a file the product writes.
#[cfg(target_os = "windows")]
pub(crate) fn pick_save_path<F>(
    title: &'static str,
    extensions: &'static [&'static str],
    default_name: String,
    on_complete: F,
) -> Result<(), ModelSourcePickerError>
where
    F: FnOnce(Result<ModelSourcePickerOutcome, ModelSourcePickerError>) + Send + 'static,
{
    spawn_picker_worker(on_complete, move || {
        let picked = rfd::FileDialog::new()
            .set_title(title)
            .set_file_name(&default_name)
            .add_filter(title, extensions)
            .save_file();
        match picked {
            Some(path) => validate_save_destination(path),
            None => Ok(ModelSourcePickerOutcome::Cancelled),
        }
    })
}

/// Validate where a save dialog will write a file.
///
/// A save destination cannot be canonicalized because it does not exist yet,
/// so the rule is about its shape: an absolute path with a file name inside an
/// existing folder. A name without an extension gets the dialog's `.bckit`
/// extension, because Windows dialogs do not always append the filter's
/// default extension on every backend.
pub(crate) fn validate_save_destination(
    selected: PathBuf,
) -> Result<ModelSourcePickerOutcome, ModelSourcePickerError> {
    if !selected.is_absolute() {
        return Err(ModelSourcePickerError::SelectionInvalid);
    }
    let Some(file_name) = selected.file_name() else {
        return Err(ModelSourcePickerError::SelectionInvalid);
    };
    if file_name.is_empty() {
        return Err(ModelSourcePickerError::SelectionInvalid);
    }
    let Some(parent) = selected.parent() else {
        return Err(ModelSourcePickerError::SelectionInvalid);
    };
    let parent = parent
        .canonicalize()
        .map_err(|_| ModelSourcePickerError::SelectionInvalid)?;
    if !parent.is_dir() {
        return Err(ModelSourcePickerError::SelectionInvalid);
    }
    let mut destination = parent.join(file_name);
    if destination.extension().is_none() {
        destination.set_extension("bckit");
    }
    if destination.is_dir() {
        return Err(ModelSourcePickerError::SelectionInvalid);
    }
    Ok(ModelSourcePickerOutcome::Selected(destination))
}

/// Let the user choose the model folder to import.
pub(crate) fn pick_model_folder<F>(on_complete: F) -> Result<(), ModelSourcePickerError>
where
    F: FnOnce(Result<ModelSourcePickerOutcome, ModelSourcePickerError>) + Send + 'static,
{
    pick_path(PickerTarget::Folder, on_complete)
}

/// Let the user choose the cover image to import.
pub(crate) fn pick_model_cover<F>(on_complete: F) -> Result<(), ModelSourcePickerError>
where
    F: FnOnce(Result<ModelSourcePickerOutcome, ModelSourcePickerError>) + Send + 'static,
{
    pick_path(
        PickerTarget::File {
            title: "Cover image",
            extensions: &COVER_EXTENSIONS,
        },
        on_complete,
    )
}

/// Validate a selected model folder.
///
/// "A real directory" is the whole rule. Which model package that directory
/// contains, and whether it contains one at all, stays the store's judgement —
/// it reads the bytes and reports its own stable diagnostic — so nothing about
/// the folder's contents is decided at the dialog layer.
pub(crate) fn validate_selected_folder(
    selected: PathBuf,
) -> Result<ModelSourcePickerOutcome, ModelSourcePickerError> {
    let canonical = canonicalize_selection(&selected)?;
    if !canonical.is_dir() {
        return Err(ModelSourcePickerError::SelectionInvalid);
    }
    Ok(ModelSourcePickerOutcome::Selected(canonical))
}

/// Validate a selected regular file.
///
/// The cover picker and the kit archive picker share this boundary: the file
/// must exist as a real file, and what its bytes mean is decided further in.
fn validate_selected_file(
    selected: PathBuf,
) -> Result<ModelSourcePickerOutcome, ModelSourcePickerError> {
    let canonical = canonicalize_selection(&selected)?;
    if !canonical.is_file() {
        return Err(ModelSourcePickerError::SelectionInvalid);
    }
    Ok(ModelSourcePickerOutcome::Selected(canonical))
}

fn canonicalize_selection(selected: &std::path::Path) -> Result<PathBuf, ModelSourcePickerError> {
    if !selected.is_absolute() {
        return Err(ModelSourcePickerError::SelectionInvalid);
    }
    let metadata = fs::metadata(selected).map_err(|_| ModelSourcePickerError::SelectionInvalid)?;
    if !metadata.is_dir() && !metadata.is_file() {
        return Err(ModelSourcePickerError::SelectionInvalid);
    }
    let canonical = selected
        .canonicalize()
        .map_err(|_| ModelSourcePickerError::SelectionInvalid)?;
    if !canonical.is_absolute() {
        return Err(ModelSourcePickerError::SelectionInvalid);
    }
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn a_selected_folder_is_revalidated_and_canonicalized() {
        let root = tempdir().expect("selected directory");
        validate_selected_folder(root.path().to_owned()).expect("valid selected directory");
        // Only a directory is a model source. A regular file is not a folder a
        // user exported, so it is rejected here instead of being passed on to the
        // store, which would only have to report a layout it cannot use.
        let file = root.path().join("Mèo của tôi · Chế độ tiêu chuẩn");
        fs::write(&file, b"payload").expect("selected file");
        assert_eq!(
            validate_selected_folder(file).expect_err("a regular file is not a folder"),
            ModelSourcePickerError::SelectionInvalid
        );
    }

    #[test]
    fn selected_cover_image_is_revalidated_and_canonicalized() {
        let root = tempdir().expect("selected cover root");
        let cover = root.path().join("cover.png");
        fs::write(&cover, b"\x89PNG\r\n\x1a\n").expect("selected cover");
        assert_eq!(
            validate_selected_file(cover.clone()).expect("valid selected cover"),
            ModelSourcePickerOutcome::Selected(cover.canonicalize().expect("canonical cover"))
        );
        // Whether the bytes are a usable PNG is the settings service's judgement
        // rather than the dialog layer's, so a file that is not a PNG is still a
        // valid selection.
        let plain = root.path().join("not-an-image.bin");
        fs::write(&plain, b"payload").expect("selected plain file");
        assert!(validate_selected_file(plain).is_ok());
        // A directory is not a regular file, so it never passes this check.
        assert_eq!(
            validate_selected_file(root.path().to_owned()).expect_err("directory as cover"),
            ModelSourcePickerError::SelectionInvalid
        );
    }

    #[test]
    fn missing_paths_and_relative_paths_are_rejected_without_path_details() {
        let root = tempdir().expect("picker root");
        for selected in [root.path().join("missing"), PathBuf::from("relative")] {
            let error = validate_selected_folder(selected).expect_err("invalid selection");
            assert_eq!(error, ModelSourcePickerError::SelectionInvalid);
            assert_eq!(error.to_string(), "model_source_picker_selection_invalid");
        }
    }

    #[test]
    fn stable_error_codes_cover_every_picker_failure() {
        let mut codes = ModelSourcePickerError::ALL
            .iter()
            .map(|error| error.as_str())
            .collect::<Vec<_>>();
        assert!(
            codes
                .iter()
                .all(|code| code.starts_with("model_source_picker_"))
        );
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), ModelSourcePickerError::ALL.len());
        for (error, expected) in [
            (
                ModelSourcePickerError::WrongThread,
                "model_source_picker_wrong_thread",
            ),
            (
                ModelSourcePickerError::BackendUnavailable,
                "model_source_picker_backend_unavailable",
            ),
            (
                ModelSourcePickerError::SelectionUnavailable,
                "model_source_picker_selection_unavailable",
            ),
            (
                ModelSourcePickerError::SelectionInvalid,
                "model_source_picker_selection_invalid",
            ),
        ] {
            assert_eq!(error.as_str(), expected);
            assert_eq!(error.to_string(), expected);
        }
    }

    #[test]
    fn save_destinations_are_validated_and_get_the_archive_extension() {
        let root = tempdir().expect("save root");
        let canonical = root.path().canonicalize().expect("canonical root");
        let named = root.path().join("mochi.bckit");
        assert_eq!(
            validate_save_destination(named.clone()).expect("named destination"),
            ModelSourcePickerOutcome::Selected(canonical.join("mochi.bckit"))
        );
        assert_eq!(
            validate_save_destination(root.path().join("mochi")).expect("extensionless"),
            ModelSourcePickerOutcome::Selected(canonical.join("mochi.bckit"))
        );
        assert_eq!(
            validate_save_destination(root.path().join("mochi.custom"))
                .expect("explicit extension"),
            ModelSourcePickerOutcome::Selected(canonical.join("mochi.custom"))
        );
        for invalid in [
            PathBuf::from("relative.bckit"),
            root.path().join("missing-folder").join("mochi.bckit"),
        ] {
            assert_eq!(
                validate_save_destination(invalid).expect_err("invalid destination"),
                ModelSourcePickerError::SelectionInvalid
            );
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn pickers_reject_background_threads_before_touching_appkit() {
        let source = std::thread::spawn(|| pick_model_folder(|_| {}))
            .join()
            .expect("picker test thread");
        let cover = std::thread::spawn(|| pick_model_cover(|_| {}))
            .join()
            .expect("picker test thread");
        assert_eq!(
            source.expect_err("background picker"),
            ModelSourcePickerError::WrongThread
        );
        assert_eq!(
            cover.expect_err("background picker"),
            ModelSourcePickerError::WrongThread
        );
    }
}
