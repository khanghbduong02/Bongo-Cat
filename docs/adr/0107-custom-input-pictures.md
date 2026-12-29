# ADR-0107: Custom keyboard and mouse pictures

## Status

Accepted (2026-12-29). Extends ADR-0105, which left choosing custom keyboard
and mouse pictures out of the editor.

## Context

- The kit format already supports `input.keyboard.custom_picture` and
  `input.mouse.custom_picture`: each is a reference to a picture stored inside
  the kit, drawn inside the input layer bounds and checked on import.
- PLAN section 7 item 5 asks for the user's own keyboard and mouse pictures.
  The editor already preserved existing custom pictures and per-key overrides
  on every edit, but the app had no way to attach, replace or remove one.
- The overlay already draws those pictures from the active kit, so a changed
  kit needs no new renderer or format.
- A picture change must follow the same validation as an import, must not lose
  the active kit on refusal, and must persist and export like any other edit.

## Decision

### Kit and session

- `bongocat-kit` adds `InputPictureLayer { Keyboard, Mouse }` and
  `Kit::with_input_picture(layer, Option<&[u8]>)`. `Some(png)` rebuilds a
  validated kit with the picture stored at `input/keyboard.png` or
  `input/mouse.png`; a numeric suffix keeps the path apart when another layer
  or a pose already uses it. A replacement keeps the existing reference path
  unless another layer or pose shares it. `None` removes the reference and the
  stored file, but keeps a file another layer or pose still uses. The manifest
  is re-validated and re-serialised, so the kit stays a valid, deterministic
  archive.
- `KitSession::set_input_picture(layer, Option<&Path>)` reads the chosen file
  with the import size bound (`KitLimits::default().maximum_file_bytes`): a
  missing or unreadable file is `KitIoError`, a folder is `KitReferenceNotFile`
  and an oversized file is `KitFileTooLarge`. The bytes then run the same PNG,
  dimension, layer-bounds and package checks as an import. The pose and the
  test-box pressed set do not change.
- An applied change answers `changed: true`; an identical picture or removing
  a layer that has no custom picture answers `changed: false`; a refused
  picture keeps the active kit and revision and answers `KitImportFailed` with
  the diagnostic family. With no active kit the answer is `KitUnavailable`.

### Protocol, platform and application

- `bongocat-ui-protocol` adds `SettingsKitPictureLayer { Keyboard, Mouse }` and
  the `keyboard_custom_picture` / `mouse_custom_picture` flags on
  `SettingsKitEditor`. The new command `SetKitInputPicture { layer, source:
  Option<PathBuf> }` has async (`set_kit_input_picture`) and blocking
  (`set_kit_input_picture_blocking`) client methods and no configuration
  revision check, like import and edit. The picture is not part of
  `SettingsKitEdit`.
- `bongocat-platform` adds `pick_kit_picture`, an open dialog filtered to PNG
  files; validation stays in the app.
- `Application::set_kit_input_picture` calls the session. An applied change
  rewrites `kits/active.bckit` and publishes the kit to the overlay handle, so
  the picture survives a restart and is part of every export. A refusal keeps
  the kit, the archive and the handle. The worker logs operation
  `kit_input_picture` on failure.

### Picture kits page

- The editor layout section gets a "Custom pictures" subgroup
  (`kit-editor-pictures`) with one row per layer
  (`kit-custom-picture-keyboard`, `kit-custom-picture-mouse`): a Choose button
  (`kit-choose-keyboard-picture`, `kit-choose-mouse-picture`) and a Remove
  button (`kit-remove-keyboard-picture`, `kit-remove-mouse-picture`) shown
  only while that layer has a custom picture.
- One picture pick or change runs at a time (`kit_picture_pending`); editor
  controls and Export wait while it is pending. The picker cancels through
  `cancel_kit_pick`, which clears the pending flag, shows any picker error and
  flushes a queued edit.
- Export is disabled while an editor edit is unsettled (pending or in flight),
  and `apply_kit_import_result` flushes a queued edit after a refused import,
  so a queued edit is never dropped silently.
- New keys in all nine catalogs: `kit.editor.custom_picture.title`, `.hint`,
  `.keyboard`, `.mouse`, `.choose` and `.remove` (441 keys per catalog).

## Consequences

- Users can attach, replace and remove their own keyboard or mouse PNG in the
  editor. The picture lives inside the active kit, survives a restart and
  travels in every `.bckit` export.
- The window sends only a layer and an optional chosen path; validation,
  storage and persistence stay in `bongocat-kit` and the application.
- Not covered: per-key picture overrides, image editing or cropping inside the
  app, editing an arbitrary pose picture, and a named kit library.
- Not verified here: clicking through the native open dialog, a visible
  on-screen session with a custom picture, and the macOS build.

## Verification

- `cargo test -p bongocat-kit --offline --locked`: 48 tests, including the 6
  new tests in `src/tests/pictures.rs` (attach, replace with a reused or new
  reference, shared references, pose references, remove, refused pictures).
- `cargo test -p bongocat-kit-session --offline --locked`: 3 unit, 6 editor
  (including attach, replace, remove, identical-no-op and refusal tests) and 3
  kit tests.
- `cargo test -p bongocat-ui-protocol --offline --locked`: 54 tests, including
  the `SetKitInputPicture` command round trip with `Some(path)` and `None`.
- `cargo test -p bongocat-ui --offline --locked --lib` (with the gpui resource
  link workaround): 276 tests, including the custom-picture buttons and flags
  and the export/import-cancel flush tests.
- `cargo test -p bongocat-app --offline --locked --lib` (with the Cubism link
  workaround): 178 tests, including attach, overlay handle, saved archive,
  export archive, refusal and restart restore for a custom picture.
- `python tools/validate-locales.py`: 9 locales, 441 keys each.
