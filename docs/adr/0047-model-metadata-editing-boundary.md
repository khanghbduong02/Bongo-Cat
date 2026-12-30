# ADR-0047: The model library only selects and edits metadata

Status: Accepted (2026-09-18; revised 2026-09-25)
Depends on: ADR-0036 (archive source and extraction boundary for model import), ADR-0037 (importing BongoCatMver models in the app), ADR-0020 (single GPUI Kit dependency entry), ADR-0065 (model mode metadata and card badge)

Revision (2026-09-25, task-oriented navigation): ADR-0066 splits the model object into two
independent top-level pages, Model library and Model behavior. Therefore the exact scope of
"the model management page only selects and edits metadata" in this ADR narrows to the
**Model library page**: the import card and model cards are still only responsible for
selection, title, cover, location and deletion, and do not restore behavior preview, the
motion/expression catalog or shortcut editing. The separate Model behavior page does not
change the responsibility boundary of model cards.

Revision (2026-09-22): the import entry described in Decision 1 and in "No drag-and-drop
import" has changed: the import card no longer uses two buttons "Choose folder / Choose
.zip" plus a title input, but opens a folder picker on press and starts importing
automatically (revision at the top of ADR-0036). **The entry only accepts folders**: archive
upload is not part of this work, and neither the picker nor the copy mentions archives any
more. The conclusion "no drag-and-drop import" at that time applied only to the
implementation before this revision; the window-level drop entry is superseded by the
2026-09-24 revision. This ADR's decision that the page only selects and edits metadata is
unchanged.

Revision (2026-09-24, window-level file drop): the settings window root view now receives
GPUI `ExternalPaths`, and dropping onto any page shows an import overlay covering the whole
window. Only one folder is accepted at a time; the dropped path is first re-validated and
canonicalized on the background executor, then enters the existing source inspection,
conversion choice, import and cover capture flow. The overlay itself also registers a
drag/drop handler, so it does not cover the root view after rendering and make the actual
release fail; leaving the window is caught by a paint-phase window listener through
`FileDropEvent::Exited`, without relying on a hitbox that is no longer hovered. Normal, busy
and multi-item selection show an actionable, wait-free and rejected hint respectively;
rejection uses the stable `SettingsErrorCode::ModelImportDropInvalid` notification, and
paths are not carried into UI copy or logs.

Revision (2026-09-22, card editing changed to in place): the card's "edit" shape in
Decision 1 has changed. The editor no longer inserts three rows (cover button, title input
and Save/Cancel) below the cover, but replaces them **in place within the card's existing
rows**:

- Title row: the card builds only one title row (fixed at control height, `Size::Medium`);
  in display state it holds the model name, and in edit state it holds a GPUI Kit `Input` of
  the same size (keeping the component's own border, background and focus ring), so the
  title row's box is unchanged; the only addition is that input, and the 10px left padding
  the name itself yields.
- Cover: the change-cover button becomes an overlay button at the bottom-right corner of
  the cover, and no longer takes a whole row.
- Action row: "Use / Open model folder / Edit / Delete" is replaced by "Save / Cancel" in
  edit state, and the row itself is unchanged.

Therefore the card has identical geometry on both faces (same width and height, title row
and cover in the same positions); opening the editor does not change the card height, does
not shift the row, and does not move the cards below it. The only row content in the card
that changes with edit state is the status row: it is kept on both faces, because hiding it
in edit state would also change the height. The copy accordingly merges
`models.edit.cover.choose`/`.replace` into `models.edit.cover.label` ("Choose cover") —
this button always acts on the card's cover area (whether it has a cover
image or only a placeholder), so distinguishing "choose" from "replace" is no longer
meaningful. This ADR's decision that the page only selects and edits metadata is unchanged.

## Background

1. **The old model page interaction was a cover-card grid**: each card showed the model's
   `cover.png` and title, and the bottom of the card had only entries such as "Select" and
   "Open containing folder". BongoCat had previously implemented "import panel + row list
   (select/delete) + behavior preview list for the active model", which had a completely
   different information hierarchy from the old page. The user asked for a redo that kept
   the old interaction style, and explicitly asked to remove the expression entry.
2. **At the time the page could not get the cover or directory.** `SettingsModelEntry` had
   only `id`/`title`/`origin`/`availability`: no package directory (so it could not offer
   "Open containing folder") and no cover path (so it could not draw the cover). The page
   could neither show the model's own image nor take the user to the model folder.
3. **The layout fact for `resources/cover.png` existed only in conversion code at the
   time.** BongoCatMver conversion used private `OUTPUT_RESOURCES`/`OUTPUT_COVER` constants
   to install the old `cat.png` as `resources/cover.png`; if the settings page built that
   path itself, any drift between the two would produce "conversion installed it but the
   page cannot find it".
4. **The title is editable metadata, and only imported models had a record.** The display
   name came from `config.model.imported_models[].title`; preset models had no record and
   the display name fell back to the stable id, while preset models themselves lived in
   `resources/models/` shipped with the product. `Application::delete_model` already
   refused to delete presets.
5. **Behavior preview was the only behavior UI on the model page at the time, while the
   shortcuts page already listed the same behaviors.** The model tab of the shortcuts page
   produced motion/expression rows from the currently active and Ready model catalog for
   binding; the preview list on the model page was a second entry to the same data, which
   the user considered redundant.
6. **Error hints on the model page used four presentations interchangeably**: import
   failures were a danger-colored `Tag`, catalog failures were danger-colored text,
   behavior preview failures and other command failures used the generic `Notification`,
   and cover selection failures were once inline in the card. Failures of the same level on
   the same page had different styles and lifetimes.

## Decisions

### 1. Page = import card in the first grid slot + cover cards

The Model library page is responsible for only two things: **selecting a model** and
**editing that model's title/cover**. The import card occupies the first grid slot; clicking
it still goes through the existing source selection flow (when written: "Choose folder /
Choose .zip" buttons plus a title input; from 2026-09-22: a single folder picker plus
automatic import, with the archive entry deferred). The settings window root view also
receives `ExternalPaths` file drops, so dropping does not require first switching to the
Model library page, nor does the pointer have to land on the import card; after a successful
drop the same source inspection, import, cancel and cover capture flow handles it. Each
other card is `cover.png` + mode badge + title + availability + action row (Select / Open
containing folder / Edit / Delete; a confirmation overlay appears before deletion).

### 2. Preset models can be renamed and have their cover changed, but not deleted

Preset models ship with the product and have **no** import, delete or trim path; renaming
and cover replacement are completely identical on both origins:
`ModelRowActions::can_edit` no longer distinguishes origin (`!commands_blocked`),
`can_delete` is still true only for installed, and `Application::set_model_title`/
`set_model_cover` also route by origin rather than refusing.

Custom content must live on the user side, because preset packages live inside the app
bundle (macOS `Contents/Resources/models`, Windows installation directory
`resources/models`), and neither signed bundles nor Program Files are writable:

- **Title** is written into `config.model.built_in_models`; that list stores only `id` and
  `title`, but each list has its own duplicate check and its own lifecycle: import creates
  an installed record, deletion removes it, and a preset record is created only by renaming
  and is never deleted. An empty list means all presets still use the names given by the
  build. Preset mode is derived from the stable id and is not written into user config.
- **Mode** is projected from `SettingsModelEntry.input_mode` into a GPUI Kit `Badge` + `Tag`
  combination above the cover; the page does not scan resources or parse titles. The mode
  of installed models is persisted in import metadata; an ordinary package that cannot be
  classified through the `left-keys`/`right-keys` resources does not enter the store; see
  ADR-0065 for details.
- **Cover** is written into `StorageLayout::model_overrides`
  (`<data>/model-overrides/<id>/resources/cover.png`), with
  `bongocat-model-store::PresetCoverStore` as the only write entry, sharing
  `package_cover_path` with the in-package cover layout. The snapshot projection prefers
  this replacement cover, and the in-package cover is used only as fallback.
- The preset **package itself is never written**: `service_renames_and_covers_a_model_of_either_origin`
  in `crates/bongocat-app/src/settings.rs` asserts that the in-package `cover.png` is
  byte-for-byte unchanged after replacement.

### 3. Cover location becomes a cross-crate contract

`bongocat-model` exposes the layout facts, and `bongocat-model-store` provides two user-side
write entries:

- `PACKAGE_RESOURCES_DIRECTORY`, `PACKAGE_COVER_FILE` and `package_cover_path(root)` are
  the single source; BongoCatMver conversion now uses the same constants (the former private
  `OUTPUT_*` constants are removed).
- `ModelStore::replace_cover(id, bytes)` handles atomic replacement with "temporary file in
  the same directory + rename" and writes with the existing Unix private mode; a failure
  leaves no half-written cover. `PresetCoverStore::replace_cover(id, bytes)` is the same
  write shape, only with its root on the user side (Decision 2), so the cover paths on both
  sides are derived from the same `package_cover_path`.
- The settings page **does not derive paths**: it only consumes
  `SettingsModelEntry.directory`/`cover`, both filled by the app layer after reading disk
  (`cover` is `None` when the model has no cover; the page draws a placeholder instead of
  guessing a path that does not exist).

### 4. Covers accept PNG only, written byte for byte

A cover is display art, not model data, so validation stops at "PNG signature + no more
than the package's per-file limit (`ModelPackageLimits::maximum_file_bytes`)"; once it
passes, the original bytes are written as-is, consistent with conversion installing the old
`cat.png`, with no re-encoding. This also avoids introducing a decoding feature for JPEG and
other formats (the workspace's `image` enables only `png`).

### 5. "Open containing folder" reuses the capability injection of the backup directory

`bongocat-platform::open_directory` already exists (`opener` + absolute path/existence
validation) and can be reused; the settings service injects it through
`ModelLocationCapability`, the same seam as the config backup directory. The reason is that
unit tests must be able to assert the result of "Open containing folder", while the real
implementation launches the system file manager.

### 6. Model page errors use only the generic Notification component

Page-level errors (source picker failure, import failure, cover picker failure, catalog
read failure, rename/cover change/open location failure) are always presented through
`Window::push_notification` + `NotificationType::Error`; inline `Tag`/text expresses only
**progress and selection state** (not selected/selected/selecting/import progress/done/
cancelled), and the failure state's label is left empty. A catalog read failure is pushed
only once when the catalog goes "from readable to unreadable"; the page remembers it with
`model_catalog_error_reported`, avoiding repeating the same message on every snapshot.

### 7. Behavior preview leaves the model page

The model page no longer lists or previews behaviors; `SettingsCommand::PreviewModelBehavior`,
`SettingsErrorCode::ModelBehaviorPreviewUnavailable/Failed` and their copy are removed
accordingly. The behavior catalog is still consumed by the shortcuts page (inactive or
undeclared behaviors produce no edit entry). Runtime-side preview capabilities
(`Application::preview_motion`/`set_expression`) remain unchanged; restoring settings-page
preview is a matter of adding one command.

### 8. Window-level drag and drop uses a single-folder contract

Both the root view of the settings window and the temporary overlay register a GPUI
`ExternalPaths` drag/drop handler; a paint-phase window listener also receives
`FileDropEvent::Exited`, without relying on a hitbox that becomes invalid after leaving the
window. The overlay exists only while files are being dragged in and covers the full
viewport of the settings window, so the current page, scroll position and child control
under the pointer do not change the import semantics; after appearing, the overlay must
keep its own drop handler and cannot rely only on the root view's hit test.

- `Ready`: exactly one path and no other model source operation in progress; after release
  it first calls `bongocat_platform::validate_model_folder` on the background executor and
  passes only the canonical directory to the existing `InspectModelSource` flow. `Ready`,
  `Busy` and `InvalidSelection` show only their own title, with no extra explanation.
- `Busy`: an existing picker, drop validation, source inspection, conversion dialog, import
  or cover capture is running; release does not start a second flow.
- `InvalidSelection`: zero or multiple paths; the overlay immediately states "one model
  folder at a time", and after release it ends through a stable error notification without
  writing the user's path to the notification or logs. If a single path is a regular file,
  no longer exists, or cannot be canonicalized, it goes through the same stable
  notification after background re-validation fails.

Drag and drop only changes how a source enters; it does not duplicate model parsing/copying
logic, nor bypass `ModelStore`'s security validation, cancellation or atomic commit. The
directory/type/canonicalize checks for dropped paths belong to the platform adapter; the UI
executor does not traverse, copy or parse model files.

## Explicitly not doing

- **No deletion for preset models**: the preset refusal in `delete_model`
  (`PresetModelDeletion`) stays unchanged. Renaming and cover replacement are open for
  presets since the 2026-09-22 revision (Decision 2); deletion still belongs only to
  user-imported models.
- **Covers are not written into config**: a cover is image bytes, not a config field; the
  user-side replacement cover is a file with the same layout, and config contains only the
  title line of text. The mode metadata of installed models is the exception: it is a
  strongly typed small field rather than an image resource.
- **Ordinary package mode is not re-determined in the UI**: before staging commit,
  ModelStore classifies once using resource rules such as `right-keys`, `East`, `DPad*` and
  writes the result into metadata; the page does not rescan resources, and a failed
  classification rejects the import directly.
- **No cover re-encoding and no new image dependency**: only the PNG signature bytes are
  validated.
- **No behavior/expression entry is restored on the model page**: the expression list is
  already on the shortcuts page.
- **Drag and drop does not support multiple items or regular files**: the drop contract
  accepts only one directory at a time; multi-selection is rejected at the overlay stage,
  and a single file, missing directory or non-canonicalizable directory is rejected after
  background re-validation; both explain the boundary with a stable notification. Archives
  still are not a current source.
- **Renderer and runtime do not participate in covers**: covers are read only by the
  settings page.

## Residual risks and items to verify (must not be treated as confirmed)

1. **No "restore built-in" entry**: after renaming, you can only type the name back
   yourself; a replaced cover takes the built-in cover's place on the page, and the original
   image inside the package still exists, but no entry points back to it. This is symmetric
   with installed models (their original cover is overwritten in place and is equally
   unrecoverable), but a preset's original cover still sits in the app package, so this is
   a **deliberate asymmetry** rather than data loss.
2. **Config backup does not include user-side covers**: `model-overrides/` is a new user
   data root, and config backup covers only `config.json`; a restored config will point
   again at the user-side override file. When the file is deleted, the page falls back to
   the in-package cover, which is not an error.
3. **Preset metadata records are not pruned**: when a preset disappears from a build, its
   record remains (invisible, no side effect); if a future build includes the same id
   again, the name will be taken over by that old record. The opposite trade-off is that
   not pruning means never accidentally deleting a name the user changed.
4. **Covers must be PNG**: selecting JPEG/WebP is rejected (`model_cover_invalid`).
   Relaxing this requires enabling the corresponding feature for `image` and deciding
   whether to re-encode.
5. **The image cache must be explicitly invalidated after cover replacement**: replacement
   keeps the same path (including the user-side copy) and GPUI's asset cache matches by
   path, so after a successful save the page calls `ImageSource::remove_asset`. This
   dependency is implicit; switching covers to versioned file names in the future would
   remove it.
6. **Covers are cropped with `object_fit(Cover)`**: covers with a non-card aspect ratio are
   cropped at the edges rather than stretched, and extreme ratios lose content.
7. **Pre-import title input still exists**: this item keeps naming inside the import card,
   so both "rename on the card" and "name at import time" are title sources; both write the
   same metadata, so there is no conflict, but they are not one entry point.
8. **Real-device UI not verified**: `--settings-window-smoke` / model page opt-in smoke
   were not run, nor were clicking a card, choosing a cover or opening a folder verified on
   real devices on both platforms.
9. **Windows `open_directory` not verified on a real device**: on this machine only macOS
   proves the call shape and macOS behavior.
10. **The title is no longer an accent color while editing the active model**: the text
    color inside the input is determined by the input control's own editor style
    (`theme.foreground`), and the row's text color cannot affect it, so the display-state
    accent color is lost in edit state.
11. **Card body height 232 → 238**: after the title row changes from "one line of text"
    (about 26px) to "one control height" (32px), the card's natural height increases by
    6px, and `MODEL_CARD_MIN_HEIGHT` is changed to 238 and pinned by tests. Cover, action
    row and spacing are unchanged.
12. **The title stays in place in edit state, but text yields padding inside the box**: the
    input is GPUI Kit's `Input` as-is (border + background + focus ring), and the component
    has built-in `px 10 / py 8` padding, so opening the editor moves the name 10px to the
    right (vertically unchanged because the padding is symmetric and the box has the same
    height). The display-state title has no such indent — it aligns with the cover's left
    edge — which is kept deliberately: adding padding to the display state too would make
    the card title permanently indented 10px relative to the cover.
13. **The edit-state input text is one step larger than the component default**: to make
    the text the same size on both faces, the input text uses `text_base()` (16px) instead
    of the 14px the component prepares for that size; vertical padding inside the 32px box
    is therefore a bit tighter than the component's design value. To return to the
    component's default, remove `.text_base()` (at the cost of the edit font size dropping
    from 16px to 14px).
14. **A preset card's "Open containing folder" still points at the model directory inside
    the app package (read-only)**: Decision 5 calls this entry a fallback for "manually
    replacing art", which no longer holds for presets — putting a `cover.png` there does not
    take effect; the cover must go through "Choose cover" in the editor. The button itself
    is unchanged (it really opens the directory the model lives in), so this is a **known
    asymmetry**, not an ignored defect; if it is to be closed later, the direction is to
    point this preset entry at `model-overrides/<id>/`, at the cost of no longer matching
    "where the model is".
15. **Drag and drop has not completed real-device acceptance on both platforms**: current
    coverage includes the full window overlay in headless GPUI, leave cleanup, single
    directory entering the existing inspection command, and multi-item rejection; real file
    drops in Windows Explorer and macOS Finder have not been done, nor visual checks at
    125/150/200% DPI, Retina and real themes. Implementation and automated contracts do not
    mean these two platform gates have passed.

## Verification

Done (2026-09-18, local macOS arm64, pinned toolchain 1.97.1. **Historical record**: the
several items about "preset models are read-only" were superseded by the 2026-09-22
revision, see below):

- `bongocat-model` 95 tests (2 new):
  `a_cover_replacement_lands_on_the_package_cover_and_leaves_no_staging_file` asserts the
  replacement lands at `<package root>/resources/cover.png`, content is byte-for-byte equal
  and no `.cover.png.new` is left;
  `a_cover_cannot_be_replaced_on_a_model_that_is_not_installed` asserts a missing model
  returns `NotFound`.
- `bongocat-platform` 58 tests (1 new, 1 rewritten):
  `a_cover_selection_is_a_canonical_regular_file` asserts the cover picker requires only a
  "real regular file" and canonicalizes the selection, while directories and missing files
  still report `SelectionInvalid`; the background thread case is extended to
  `pick_model_cover`.
- `bongocat-app` 130 tests (2 new, 2 rewritten):
  `service_renames_and_recovers_an_installed_models_title_and_cover` goes through the full
  service chain and asserts renaming persists to config, an empty title reports
  `ModelTitleInvalid`, cover bytes land in the package and appear in the snapshot, non-PNG
  reports `ModelCoverInvalid` with the original cover unchanged, and preset rename/cover
  change reports `PresetModelMetadataImmutable`;
  `service_opens_a_models_own_folder_without_advancing_revision` uses an injected file
  manager to assert the opened folder is exactly the model directory, the config revision
  does not change, and both backend refusal and a missing model directory report
  `ModelLocationOpenFailed`.
- `bongocat-ui` 115 tests (6 rewritten): `model_row_actions` asserts presets are always
  non-editable/non-deletable and a missing directory shows no open entry; tab-order
  assertions cover five controls and the delete-confirmation state; import-state assertions
  change to "failure state inline text is empty, failure is presented through a
  notification"; behavior-identity scoping is asserted through shortcut rows instead
  (`shortcut_behavior_rows` distinguishes motion/expression of the same model and the same
  behavior of two different models).
- Copy: `tools/validate-locales.py` passes (386 keys × 2, 12 keys deleted, 15 keys added);
  a separate script also checked that all 203 literal keys referenced in Rust exist in the
  catalog and that the `models.`/`errors.settings.` namespaces have no orphan keys (that
  script found and fixed a silent mismatch `models.edit.cover.selected` →
  `models.edit.cover.replace`, exactly the semantic drift `validate-locales.py` does not
  cover).
- All six gates of `just check` pass: `cargo fmt --all -- --check`; three strict Clippy
  runs (workspace excluding app, app `storage-test-injection`, app `production`);
  `cargo test --locked --workspace` all green (app 130 + bin 21, ui 115, model 95, platform
  58, runtime 73, config 51, live2d 53, overlay 43, update 36, packaging 23, render 15, i18n
  4, etc.); `cargo check --locked --workspace --release`; `tools/validate-fixtures.py`
  (9 input + 8 model cases), `tools/validate-json-schema.py` (14 config + 6 state + 9/9)
  and `tools/tests` (63 items).

**Not run**: real-device settings page clicks on both platforms (select/edit/change
cover/open folder), `--settings-window-smoke`, model page opt-in smoke, Windows real-device
`open_directory`, and regression with real community models.

### Revision (2026-09-22, card editing changed to in place) completed

Local macOS arm64, pinned toolchain 1.97.1:

- `bongocat-ui` adds `opening_a_models_editor_does_not_change_the_card`: it renders the
  model page with real cards, records the `Bounds` of the card and title row, opens the
  editor through `ModelRowAction::Edit` and re-renders, then asserts that card and title
  row bounds are exactly equal and that the input's own box (including border) equals the
  title row's box; it also asserts that the card height equals `MODEL_CARD_MIN_HEIGHT`
  (otherwise the two faces might only be equal inside a cell stretched by the grid), and
  that the cover button sits above the title row (i.e. drawn on the cover, not on a new row
  below it).
- Copy: `models.edit.cover.choose`/`.replace` are merged into `models.edit.cover.label`,
  both locales updated in sync (239 keys × 2), `tools/validate-locales.py` passes;
  `bongocat-i18n`'s two catalog-scan tests pass (new literal resolves, no orphan keys).
- All six gates of `just check` pass: `cargo fmt --all -- --check`, three strict Clippy
  runs, `cargo test --locked --workspace` (`bongocat-ui` 141, all green),
  `cargo check --locked --workspace --release`.
- Python: `tools/validate-fixtures.py`, `tools/validate-json-schema.py` and `tools/tests`
  (63 items) pass.

**Not run**: real-device clicks on both platforms (open editor, click "Change cover
image", save/cancel), real-device appearance check in dark theme,
`--settings-window-smoke`.

### Revision (2026-09-22, preset models are equally editable) completed

Local macOS arm64, pinned toolchain 1.97.1:

- `bongocat-model` adds 4 `preset_covers` tests: replacement lands at
  `<override root>/<id>/resources/cover.png` (same shape as `package_cover_path`), leaves
  no `.new` staging file, a second replacement overwrites the first, reading the path
  without a replacement creates nothing, and the root/`<id>`/`resources` are `0o700` and
  the file is `0o600`.
- `bongocat-app` rewrites `service_renames_and_covers_a_model_of_either_origin` (formerly
  `service_renames_and_recovers_an_installed_models_title_and_cover`): through the full
  service chain it asserts the snapshot title changes after renaming a preset,
  `config.model.built_in_models` has exactly one record (installed records are unaffected),
  the snapshot points at the user-side override file after changing the cover with equal
  bytes, and asserts the in-package `cover.png` is **byte-for-byte unchanged**.
- `bongocat-ui`: `model_row_actions_preserve_origin_availability_and_active_identity`
  asserts a preset has `can_edit == true` and `can_delete == false`; a new
  `a_preset_models_card_opens_the_same_in_place_editor` opens the editor on a preset card
  and asserts the draft's origin/id/initial title are correct and survive re-projection,
  and the card draws both the title input and the cover button. This case covers **two
  origin guards the compiler cannot catch** (`begin_model_edit` directly rejecting presets,
  and `sync_model_row_focus` dropping non-installed drafts on the next projection); both
  were verified separately by mutation: reverting either one turns the test red. The smoke
  model-page check changes from "presets must not expose editing" to "there must be at
  least one editable preset".
- Config contract: `shared/config/config.schema.json` keeps the `id/title` shape of
  `built_in_models`, while `imported_models` uses a dedicated definition with a required
  `input_mode`; 14 existing fixtures add `"built_in_models": []`, and there are installed
  mode accept/reject fixtures; the semantic check in `tools/validate-json-schema.py` checks
  duplicates per list independently and rejects missing/unknown mode.
- Error vocabulary: remove `SettingsErrorCode::PresetModelMetadataImmutable` (`ALL` 36 →
  35) and two locale keys; `ModelNotInstalled` is renamed `ModelNotFound` because it now
  serves both origins (copy changed to "The model was not found"), with
  the same rename in `ApplicationError`.
- Fixed a **pre-existing false assertion** along the way:
  `selecting_a_model_keeps_the_behavior_bindings_the_user_recorded` used
  `config_revision() > revision_before` to judge "config was rewritten". The config
  revision is a content hash of the persisted document (`revision_for_bytes`), so the
  magnitude relation has no meaning; adding fields changed the hash and this assertion
  immediately failed. It is changed to `!=` with the reason noted.
- All six gates of `just check` pass (`cargo test --locked --workspace`: ui 142, app 138 +
  bin 22, model 88, config 57, runtime 75, platform 64, live2d 55, overlay 52, i18n 11,
  etc., 34 test binaries with no failures); the three Python validators and `tools/tests`
  (63 items) pass.
- Real device: `cargo run --locked -p bongocat-app --release --features
  storage-test-injection --target-dir target/storage-test-injection --
  --models-page-smoke --run-seconds 4` exits 0 with empty stderr. It runs the whole model
  page check with a real window, real settings service and the repository's three presets,
  covering the new "there must be at least one editable preset" smoke assertion from this
  decision.

**Not run**: real-device clicks on both platforms (rename/change cover of a preset card,
confirming in-package files are not written), real-device appearance in dark theme, and
opt-in smokes other than `--settings-window-smoke` and `--models-page-smoke`.

### Revision (2026-09-24, window-level file drop) automated part completed

- `bongocat-platform` exposes `validate_model_folder`, reusing the native folder picker's
  absolute path, directory type and canonicalize re-validation; the call site is explicitly
  placed on `background_executor`, and the UI does not perform file I/O.
- `bongocat-ui` adds `ModelImportState::ValidatingDrop`, window-level
  `ModelDragOverlayState` and a themed overlay. The `Inspecting` state after the picker
  obtains a path and drop re-validation share the folder-reading copy of
  `models.import.step.validating_source`. Both the root view and overlay register an
  `ExternalPaths` drag/drop handler, and a paint-phase window listener receives the exit
  event; `Ready`, `Busy` and `InvalidSelection` each have their own title, multi-item drop
  does not start an import, and it explains the one-folder-at-a-time boundary through the
  `SettingsErrorCode::ModelImportDropInvalid` notification. The hint content area drops its
  border and background color, keeping only the themed icon and text hierarchy.
- Automated coverage: full-viewport overlay and leave cleanup (including pointer leaving
  the viewport), busy state not starting a second source flow, a single directory entering
  the existing `InspectModelSource` command, multi-item rejection, and the picker-after-
  path and drop sharing folder-reading copy and state transitions; targeted tests for
  `bongocat-platform`, `bongocat-ui-protocol`, `bongocat-ui` and the locale validator pass.
- **Not run**: real file drops in Windows Explorer and macOS Finder, visual hit testing on
  different pages while dragging, DPI/Retina themed layout on both platforms, and real
  keyboard/pointer interaction. Therefore this ADR's implementation decisions are in code,
  but real-device acceptance on both platforms is still incomplete, and automated test
  results must not be written up as confirmed cross-platform behavior.
