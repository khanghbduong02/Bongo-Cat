//! Native pickers for a picture kit folder and a `.bckit` archive.
//!
//! A kit reaches the product in one of two shapes: a folder with `kit.json`
//! and its pose pictures, or one `.bckit` archive file. The launch code is the
//! model pickers': the dialog opens on the right platform thread, and the
//! selection is only checked to be a real folder or a real regular file. The
//! application validates the kit bytes with `bongocat-kit` after the selection
//! returns.

use crate::model_source_picker::{PickerTarget, pick_path};

pub use crate::model_source_picker::{
    ModelSourcePickerError as KitSourcePickerError,
    ModelSourcePickerOutcome as KitSourcePickerOutcome,
};

const KIT_ARCHIVE_EXTENSIONS: [&str; 1] = ["bckit"];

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
