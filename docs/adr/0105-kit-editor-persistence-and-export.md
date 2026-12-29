# ADR-0105: Picture kit editor, persistence and export

## Status

Accepted (2026-12-29). The kit, session, protocol and UI tests and the app
settings-worker kit tests pass on this Windows GNU host; the visible on-screen
session with a real kit and the macOS build were not verified here.

## Context

ADR-0102, ADR-0103 and ADR-0104 let a user import a picture kit, preview its
poses, draw it in the model window and clear it. The kit was session-only and
its input style, layout and paw split could only be changed by editing
`kit.json` by hand. PLAN.md section 7 asks for a kit editor in GPUI with
persistence and restore of the selected kit, style and layout controls, a
movable split line, and save/export; section 16 lists that as the next item.

Three constraints shaped the design:

- The window never decides kit rules. Range checks, layer-bounds checks and
  archive bytes stay in `bongocat-kit`, the editor state and patch projection
  stay in `bongocat-kit-session`, and the window only sends a typed patch.
- The overlay already draws the active kit from a shared `PictureKitHandle`.
  An edit replaces that kit with a newly validated one; the renderer's pointer
  identity check then redraws without any new overlay contract.
- A kit edit must not be able to lose the user's kit. Import and edit refusals
  keep the previous active kit and archive, and a saved kit that no longer
  validates never blocks startup.

## Decision

### Kit and session

- `Kit::with_input` rebuilds a validated kit from its current manifest, files
  and images with a new `InputConfig`. It runs the same validation an import
  runs: field ranges, custom picture references, and that every visible layer
  stays inside the pose canvas (hidden layers are ignored). A refusal returns
  the diagnostic and leaves the original kit untouched. `Kit` now stores its
  files as `BTreeMap<String, Arc<[u8]>>`, so an edited copy shares every
  picture buffer instead of copying the file bytes.
- `KitSession::update_input(&SettingsKitEdit)` applies a patch to the active
  kit. A `style.theme` change first resets the style to
  `InputStyle::from_theme(theme)` and then applies the rest of the patch, so a
  theme button only has to send the theme and the reply carries the resolved
  preset colors. Custom keyboard and mouse pictures and per-key mapping
  overrides are not part of the patch and stay as the kit has them.
- The pressed test-box set survives an edit. The pose is resolved again against
  the edited layout and split line; only a changed pose updates the cached pose
  picture and moves the preview revision. A patch equal to the current input is
  `Applied { changed: false }`. A refused patch is `Refused` with
  `SettingsErrorCode::KitEditFailed` and the diagnostic code as `log_reason`,
  and keeps the active kit, revision, pose and archive.

### Protocol

- `SettingsKitSnapshot::editor: SettingsKitEditor` carries the current editable
  values: style (theme, five RGBA colors, key shape, glow strength, key gap,
  corner roundness, opacity, size), keyboard (visible, size, function row,
  number row, gaming cluster, placement), mouse (visible, placement),
  `show_key_labels`, `split_x_percent` and `pin_wasd_left`.
- `SettingsKitEdit` is a patch of optional fields (`SettingsKitStyleEdit`,
  `SettingsKitKeyboardEdit`, `SettingsKitMouseEdit` plus the three top-level
  options). Two edits sent close together never overwrite each other's fields.
- Two commands and their async and blocking client methods are added:
  `UpdateKit { edit, reply }` and `ExportKit { destination, reply }`. Neither
  checks a configuration revision: the active kit lives in the kit archive,
  not in `config.json`. New stable error codes are `KitEditFailed` ("The kit
  change could not be applied") and `KitExportFailed` ("The kit could not be
  exported"); `SettingsKitTheme`, `SettingsKitKeyShape`,
  `SettingsKitPlacement`, `SettingsKitStyle`, `SettingsKitKeyboard` and
  `SettingsKitMouse` are new protocol types, and `SettingsKitKeyboardSize` and
  the new enums expose `ALL` for the editor's option buttons.

### Persistence and restore

- `StorageLayout` gains `kits: PathBuf` (`<environment root>/kits`), created
  with the other environment directories. Development and Production therefore
  keep separate active kits.
- `Application::import_kit` and `Application::update_kit` write the active kit
  as `kits/active.bckit` with `create_private_dir_all` and `write_private_atomic`
  after a successful change, then publish the new kit into `PictureKitHandle`.
  `Application::clear_kit` removes the archive (a missing file is not an error)
  and publishes the empty handle.
- `Application::restore_saved_kit` runs during startup after the application
  is constructed and before the overlay and settings service start. It loads
  `kits/active.bckit` through `KitSession::import` and publishes the kit so the
  first overlay frame and the first snapshot already show it. A missing archive
  is the normal Live2D start; an archive that no longer validates is logged
  (`ParsingFailed`, state `kit`, operation `kit_restore`) and ignored, so
  startup never fails because of a kit.
- A failed archive write is logged once (`StatePersistFailed`, state `kit`,
  operation `kit_persist`) and does not undo the in-memory change the user
  already sees; the previous archive stays on disk for the next start.

### Export

- `bongocat-platform` adds `pick_kit_export_path(default_name, on_complete)`,
  which opens the native save dialog through the same worker pattern as the
  other pickers. `validate_save_destination` checks the shape of the chosen
  destination (absolute path with a file name inside an existing folder) and
  appends `.bckit` when the name has no extension.
- The window builds the dialog's default name from the kit name, replacing path
  separators and control characters and falling back to `kit` for an empty
  name. `Application::export_kit` re-validates the destination, writes the
  deterministic `Kit::to_archive()` bytes with `write_private_atomic`, and maps
  a missing kit to `KitUnavailable` and a bad destination or write failure to
  `KitExportFailed`. Success shows the shared global success notification.

### Picture kits page

- The page header adds an `Export .bckit` button while a kit is loaded. Below
  the pose preview the loaded page renders three sections from
  `kit_editor.rs`: `Input style` (theme buttons, key shape buttons, five color
  pickers, glow strength, key gap, corner roundness, opacity, size), `Keyboard
  and mouse` (keyboard size buttons, switches for keyboard, mouse, function
  row, number row, gaming cluster and key labels, and keyboard/mouse x, y and
  width sliders) and `Paw split` (split line slider and Keep WASD on the left
  paw switch). Controls use `gpui-kit` buttons, switches, sliders and color
  pickers; each row carries a stable id and `test_support` for the render
  tests.
- Every control builds a one-field `SettingsKitEdit` patch. The view keeps an
  optimistic `SettingsKitEditor` draft and one pending patch while a command is
  in flight, so a slider drag updates the controls at once. Slider and color
  picker changes wait for `SETTINGS_PATCH_DEBOUNCE`; a slider release, switch,
  button or export flushes at once. A change that lands while an edit is in
  flight is merged into the pending patch and sent when the reply returns. A
  refused edit drops the draft, reports the error through the shared global
  error notification and sets the controls back to the accepted snapshot.
- Import and clear reset the editor draft and pending patch, and clear drops a
  queued edit so no edit command is sent after the clear. The import, export,
  clear and test-box buttons are disabled while an import, clear or export is
  in flight. The color pickers and sliders sync from the draft when present and
  from the snapshot otherwise; the pose preview image keeps its revision cache.
- New keys are added to all nine catalogs (editor labels, theme, shape and size
  names, export action and success, and the two new error messages). English
  copy for `kit_edit_failed` and `kit_export_failed` equals the protocol
  `SettingsError::message()` text, and the empty-state body now says the kit is
  saved rather than session-only.

## Consequences

- A saved kit is active again after a restart and its style, layout and split
  line survive because every applied edit rewrites the same deterministic
  archive. Clearing returns to Live2D on the next start too.
- The window sends only typed patches; a refused patch leaves the active kit,
  the snapshot and the archive unchanged.
- Not covered: a kit library with multiple named kits, choosing custom keyboard
  or mouse pictures from the editor (the format supports them and the editor
  preserves existing ones), editing per-key mapping overrides, and a composed
  style preview inside the settings page (the model window shows the styled
  result live). The editor shows the raw pose picture as before.
- Not verified here: a visible on-screen session clicking through the editor,
  the native save dialog on either platform, and the macOS build.

## Verification

- `cargo test -p bongocat-kit --offline --locked`: 42 tests, including
  `with_input` success/refusal, shared picture buffers and archive round-trip.
- `cargo test -p bongocat-kit-session --offline --locked`: unit tests plus
  `tests/editor.rs` (4 tests) and `tests/kit.rs` (3 tests) covering patches,
  theme presets, pose changes from layout/split edits, refusals and preserved
  custom pictures/overrides.
- `cargo test -p bongocat-ui-protocol --offline --locked`: 51 tests, including
  the `UpdateKit`/`ExportKit` command round trip and the new error messages.
- `cargo test -p bongocat-config --offline --locked` (82 tests),
  `cargo test -p bongocat-i18n --offline --locked` (14 tests, including the
  source/catalog coverage scans) and `cargo test -p bongocat-kit-render --offline
  --locked` (12 tests unchanged). The `bongocat-platform` save-destination test
  compiles under clippy, but its test binary did not start on this host (the
  Cubism-linked binary exited 127 with no output), so the save-destination
  validation was only compile-checked here.
- `cargo test -p bongocat-ui --offline --locked --lib kit_page_render` with the
  gpui resource link workaround: 12 tests, including the editor render test,
  the theme-button click and reply, export success/failure, and the debounce,
  in-flight queue and refusal-revert test; the settings error/catalog parity
  test also passed.
- `cargo test -p bongocat-app --offline --locked --lib settings::tests::kit`
  with the Cubism link workaround: 5 tests, including persistence, export,
  restart restore, clear removal, a corrupt saved kit not blocking startup, and
  a theme change through the worker.
- `python tools/validate-locales.py` (python 3.13 from Anaconda) validated 9
  locales × 425 keys. `cargo clippy -p bongocat-kit -p bongocat-kit-session -p
  bongocat-ui-protocol -p bongocat-config -p bongocat-platform -p bongocat-i18n
  -p bongocat-ui --all-targets --offline --locked -- -D warnings` and the same
  for `bongocat-app --features storage-test-injection` were clean; `rustfmt
  --edition 2024` was run on every changed file and `git diff --check` was
  clean.
