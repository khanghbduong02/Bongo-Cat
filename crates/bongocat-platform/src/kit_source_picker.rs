//! Native pickers for a picture kit folder and a `.bckit` archive.
//!
//! A kit reaches the product in one of two shapes: a folder with `kit.json`
//! and its pose pictures, or one `.bckit` archive file. The launch code is the
//! model pickers': the dialog opens on the right platform thread, and the
//! selection is only checked to be a real folder or a real regular file. The
//! application validates the kit bytes with `bongocat-kit` after the selection
//! returns.

use crate::model_source_picker::{PickerTarget, pick_path, pick_save_path};

pub use crate::model_source_picker::{
    ModelSourcePickerError as KitSourcePickerError,
    ModelSourcePickerOutcome as KitSourcePickerOutcome,
};

const KIT_ARCHIVE_EXTENSIONS: [&str; 1] = ["bckit"];
const KIT_PICTURE_EXTENSIONS: [&str; 1] = ["png"];

/// Let the user choose the kit folder to import.
pub(crate) fn pick_kit_folder<F>(on_complete: F) -> Result<(), KitSourcePickerError>
where
    F: FnOnce(Result<KitSourcePickerOutcome, KitSourcePickerError>) + Send + 'static,
{
    pick_path(PickerTarget::Folder, on_complete)
}

/// Let the user choose one `.bckit` archive to import.
pub(crate) fn pick_kit_archive<F>(on_complete: F) -> Result<(), KitSourcePickerError>
where
    F: FnOnce(Result<KitSourcePickerOutcome, KitSourcePickerError>) + Send + 'static,
{
    pick_path(
        PickerTarget::File {
            title: "Picture kit",
            extensions: &KIT_ARCHIVE_EXTENSIONS,
        },
        on_complete,
    )
}

/// Let the user choose a PNG picture for their own keyboard or mouse layer.
///
/// The dialog only filters for PNG files; the application validates the chosen
/// bytes with `bongocat-kit` after the selection returns.
pub(crate) fn pick_kit_picture<F>(on_complete: F) -> Result<(), KitSourcePickerError>
where
    F: FnOnce(Result<KitSourcePickerOutcome, KitSourcePickerError>) + Send + 'static,
{
    pick_path(
        PickerTarget::File {
            title: "Keyboard or mouse picture",
            extensions: &KIT_PICTURE_EXTENSIONS,
        },
        on_complete,
    )
}

/// Let the user choose where to save the active kit as a `.bckit` archive.
pub(crate) fn pick_kit_export_path<F>(
    default_name: String,
    on_complete: F,
) -> Result<(), KitSourcePickerError>
where
    F: FnOnce(Result<KitSourcePickerOutcome, KitSourcePickerError>) + Send + 'static,
{
    pick_save_path(
        "Picture kit",
        &KIT_ARCHIVE_EXTENSIONS,
        default_name,
        on_complete,
    )
}
