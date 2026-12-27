# ADR-0102: Picture kit import and pose preview in settings

## Status

Accepted (2026-12-25).

## Context

ADR-0101 and `crates/bongocat-kit` define and validate picture kits, but no
surface calls the validator yet. The next step in the plan is to wire the kit
crate into the product: import a folder or `.bckit` archive, keep the validated
`Kit`, and show a pose preview driven by a test box.

Three constraints shape the design:

- The window process owns no validation rules. Parsing manifests, checking PNG
  bytes, resolving poses and reporting art warnings stay in `bongocat-kit`.
- Kit import is an experiment yet: the user should be able to try a kit without
  the product writing files, changing `config.json`, or losing the current kit
  when a bad source is chosen.
- Snapshots clone often. The preview's pose PNG must travel as a shared buffer,
  not as a copied `Vec<u8>`, and the decoded GPUI image must be cached by a
  revision rather than rebuilt per frame.

The overlay renderer is still Live2D-only. This ADR wires the validated kit into
application state, the settings protocol and a settings page; it does not draw a
kit in the overlay.

## Decision

### Session state and worker commands

- A platform-neutral crate `crates/bongocat-kit-session` owns `KitSession`:
  `active: Option<ActiveKit>` and a monotonic preview `revision: u64`.
  `ActiveKit` holds the validated `Kit`, the current `BTreeSet<KitInput>` pressed
  set, the resolved `Pose` and the PNG bytes of that pose as `Arc<[u8]>`. The
  crate depends on `bongocat-kit`, `bongocat-input` and `bongocat-ui-protocol`,
  not on the Live2D runtime, so its unit tests and
  `crates/bongocat-kit-session/tests/kit.rs` run on hosts that cannot link
  Cubism Core.
- `KitSession::import(&Path)` calls `Kit::open`, which chooses the folder or
  archive reader from the source metadata and bounds archive reads. Only a
  successful validation replaces the active kit; a refused import leaves the
  previous kit and revision untouched.
- `KitSession::set_preview_inputs(impl IntoIterator<Item = SettingsKitTestInput>)`
  translates the test-box vocabulary into `bongocat-kit` inputs, requires an
  imported kit (reported as `KitUnavailable` otherwise), and rebuilds the
  cached pose bytes only when `Kit::resolve_pose` selects a different pose.
  The preview revision moves on every import and on every pose change, so a new
  import never reuses the previous image's key.
- Both commands return `KitCommandOutcome`: `Applied { changed }` on success and
  `Refused { error, log_reason }` on failure. The worker moves its snapshot
  revision from `changed`, logs `log_reason`, and returns `error` without
  re-deriving any kit rule.
- `Application` holds one `KitSession`; `Application::import_kit` and
  `Application::set_kit_preview_inputs` delegate to it, and the settings snapshot
  reads `KitSession::snapshot()`.
- Kit state is session-only. Nothing is persisted; restarting the app drops the
  kit. This keeps the first slice small and leaves persistence to the editor and
  kit-selection design.

### Protocol and worker

- `bongocat-ui-protocol` adds `SettingsKitSnapshot { info, preview }` under
  `SettingsSnapshot::kit: Option<SettingsKitSnapshot>`. `SettingsKitInfo`
  carries the name, optional author and description, canvas size, file count,
  keyboard layout and key count, keyboard/mouse visibility and art warnings.
  `SettingsKitPreview` carries a revision, the four-way pose, the pose PNG as
  `Arc<[u8]>` and the pressed test-box controls.
- `SettingsKitTestInput` is a fixed 13-control vocabulary in canonical order:
  W, A, S, D, L, Enter, Left Shift, Left Control, Space, Mouse Left, Mouse Right,
  Wheel Up, Wheel Down. It covers every required pose and both paw sides without
  shipping the 104-key vocabulary to the window. The canonical order is also the
  enum's `Ord` order, so the window's `BTreeSet` of pressed controls produces the
  same order the worker sends.
- Two commands are added: `ImportKit { source, reply }` and
  `SetKitPreviewInputs { inputs, reply }`. Neither checks a configuration
  revision, because neither writes configuration. `SetKitPreviewInputs` sends the
  whole pressed set, not an edge; duplicates collapse through the
  `BTreeSet<KitInput>`, and an empty list releases everything. The worker marks
  the snapshot clock changed only when the import succeeds or the pressed set
  changes. `ReadSnapshotRevision` relies on those two worker arms for kit
  changes; the snapshot clock does not observe kit state itself.
- `SettingsError::kit_failure()` carries a `SettingsKitFailure` problem family
  for `KitImportFailed`. Every `KitDiagnostic` maps onto one of 14 families
  (`SourceUnreadable`, `ManifestInvalid`, `ManifestUnsupportedVersion`,
  `FieldInvalid`, `PictureMissing`, `PictureInvalid`, `PictureTooLarge`,
  `PictureSizeMismatch`, `PackageTooLarge`, `UnsafePath`, `LinkUnsupported`,
  `ArchiveInvalid`, `ArchiveDuplicateEntry`, `UnsupportedFormat`).
  `bongocat-kit-session` owns that mapping and the internal log reason inside
  its kit command refusal outcome; the worker logs it under operation
  `kit_import` or `kit_preview_inputs` before replying with the mapped
  `SettingsError`; no diagnostic text or resource path reaches the window. New
  stable codes are `KitImportFailed`, `KitUnavailable` and
  `KitSourcePickerUnavailable`.

### Platform pickers and UI page

- `bongocat-platform` adds `pick_kit_folder` and `pick_kit_archive`, reusing the
  model pickers' worker and selection-validation rules. The archive dialog
  filters on `bckit`. The pickers vouch only for the shape of the selection:
  the application validates the kit bytes.
- The settings sidebar adds a `Kit` page between Model library and Model
  behavior (icon `Palette`). The page shows two import buttons, an empty state
  with the canvas-size guide, or the loaded kit: summary, neutral art warnings,
  the current pose label and PNG, and a test box of 13 toggle controls plus
  Release all.
- The page keeps the desired pressed set locally and sends one preview command at
  a time. A click that lands while a command is in flight marks the set dirty and
  is flushed as one whole set when the reply returns, so a fast two-key press
  does not drop the first key. Snapshots older than the current revision are
  discarded.
- The decoded GPUI image is cached in `SettingsView` by preview revision. Moving
  the split line or pressing a key that keeps the same pose does not allocate a
  new image; switching pose or importing another kit does.
- Kit errors are reported only through the global error notification. A kit
  failure notification names the problem family in the user's language; the
  source picker failure uses its own stable code and text. The picker and
  test-box state machine lives in `window/kit_actions.rs`, apart from the
  page's drawing code in `window/kit_page.rs`.

### Localization

- New keys are added to all nine catalogs: one navigation title, the kit page
  strings, 14 problem-family messages, the three new error-code messages and the
  page's labels. English copy for `errors.settings.kit_import_failed`,
  `kit_unavailable` and `kit_source_picker_unavailable` equals the protocol
  `SettingsError::message()` text for the same codes, so the existing parity test
  keeps holding. `docs/kit-format.md` stays the creator-facing format guide.

## Consequences

- A validated `Kit` reaches application state only through `KitSession::import`,
  so the overlay renderer can later read the same active kit without
  re-validating a source. Kit state, command errors, all 22 diagnostic mappings
  and the preview and refusal paths are tested in `bongocat-kit-session`
  without linking the Live2D runtime; the worker arms only apply
  `KitCommandOutcome`.
- A bad source never removes a preview the user is looking at; the notification
  names the problem family, and the log keeps the precise diagnostic.
- Kit import does not touch `config.json`, backups or `config_revision`.
- The page and protocol know nothing about key zones, layout math or PNG
  decoding; adding a new art warning or pose means changing `bongocat-kit`, the
  projection and the protocol, not the page's parsing logic.
- Not covered here: persistence or restart restore of the selected kit, overlay
  rendering of the kit, drag-and-drop import, a kit editor (style, layout, split
  line, save/export), or OBS output. The test box is a preview control, not the
  real global input hook.
