# ADR-0055: Imported model covers are captured by rendering one frame

Status: Accepted (2026-09-22)
Depends on: ADR-0002 (GPUI for Settings UI), ADR-0003 (Native Overlay Renderers), ADR-0037 (In-app BongoCatMver model import), ADR-0047 (Model library only selects and edits metadata)

## Context

1. **The converted cover is the same placeholder image from the source package.** BongoCatMver conversion follows ADR-0037's output layout and takes
   the original bytes of `img/<mode>/cat.png` for each input mode to fill `resources/cover.png`. Upstream's `cat.png` for every mode is the same hand-drawn
   placeholder image, so the "standard / keyboard / gamepad" models have byte-identical covers after import, and the model page shows three duplicate cards.
2. **The cover can already be drawn by the model itself.** The overlay render path can render a model into a complete frame: the model's own background image,
   Live2D drawables, and the key layer; preset model card images use this composition. What is missing is not rendering capability but "who captures it, where, and
   when".
3. **The model to capture is not the active model.** A newly imported model is not being rendered by the overlay at that moment, so it must start a private
   runtime and its own native window — the same shape as the existing `run_model_preview`, except the window never shows and frames are read back
   before present. A native window can only be created on the thread that owns it: on macOS the AppKit main thread, on Windows the thread that created the HWND;
   in this product both are the GPUI thread (the overlay is ticked by it too).
4. **Import happens on the settings service worker thread.** That worker runs the import command and cannot create windows, so
   "render the model into a cover" must hand off across threads. `bongocat-ui` does not depend on runtime / render / Live2D (ADR-0002 and
   Technical Design crate boundaries), so the protocol layer cannot carry model types; handoff must go through a queue owned by the app and shared by both threads.
5. **ADR-0047's "explicitly not doing" says "do not let renderer or runtime participate in covers".** This overturns it: covers are from now on
   rendering output rather than source files copied verbatim. ADR-0047's other decisions (cover location contract, PNG contract, atomic replacement,
   errors only via the generic Notification) stay unchanged; the "preset models are read-only" item was later superseded by ADR-0047's own 2026-09-22
   revision (presets can be renamed and re-covered, with customization on the user side), and does not conflict with this item: this item only covers capture of imported models.

## Decision

### 1. After a successful import, queue one capture per installed model

`ApplicationMainThreadSignals` (renamed from `ApplicationShortcutSignals`, because it now carries more than shortcut signals)
gains a cover capture queue. After an import command succeeds, the settings worker enqueues each installed model together with its identity in the
settings protocol (`SettingsModelKey`, whose origin is always installed). The worker only enqueues: it does not render, does not read
the cover, does not write any bytes, and does not change the import result because of a capture failure.

### 2. The GPUI thread performs rendering in a 50 ms poll

A new GPUI task drains the queue every `COVER_CAPTURE_POLL_INTERVAL_MS = 50` milliseconds, and for each request:

1. captures frame by frame with `bongocat_overlay::ModelCoverCaptureSession` (hidden window + GPU readback; see decision 3 and
   the 2026-09-22 revision: each step draws one frame and yields the main thread between frames instead of blocking for the whole run);
2. hands the result back to the settings worker through `SettingsCommand::ReplaceModelCover` (bytes payload) to write to disk;
3. asks the settings window's `finish_model_cover_capture` to drop that model's image cache and release the display gate for this import.

Step 3 is the same dependency as ADR-0047 residual risk 3: replacement keeps the same in-package path, GPUI's image cache matches by path,
and without explicit invalidation it would keep drawing old bytes.

The settings page also keeps entries installed by this import out of the grid until this callback arrives: the model page's import
card **replaces** "Importing model…" with "Capturing cover…" (showing only the current step, not stacking steps), and what appears under the card
is the model with a ready cover rather than drawing the source package placeholder first and swapping images. This gate is settings-page display state and does not enter the
settings protocol. The import success notification is sent when the last cover callback for this import arrives and the card is revealed into the grid, not when the package
install result first arrives. ~~A capture failure also completes the gate and allows success, keeping the existing silent-failure behavior.~~
(2026-09-23: failure still completes the gate, but no longer allows success — the model is deleted at this step, see the revision at the end.)

### 3. Both platform backends share one "frame → cover" logic

`bongocat-overlay/src/cover.rs` holds the GPU-independent half, so ordinary unit tests can cover it on any platform: converting a premultiplied BGRA
readback to straight-alpha RGBA, cropping empty borders by visible pixels, scaling the longest side down to 640, and encoding PNG.
`macos.rs` and `windows.rs` each only produce that frame:

- a private runtime activates the model (`ActivateModel`) and waits for preparation to finish;
- a window sized from the model canvas is created and **never shown** (macOS never calls `orderFrontRegardless`, Windows neither sets
  `WS_VISIBLE` nor calls `ShowWindow`);
- the first frame gets the same smoke check as a committed model (failure to render anything must fail; a blank image cannot be a cover), then
  `COVER_CAPTURE_FRAMES = 30` frames are drawn to let the idle pose and physics settle, read back without present each frame;
- after readback, crop, and encode, close the runtime and window. The whole process has a time limit of `COVER_CAPTURE_TIMEOUT = 5s`.

It captures what the window shows (background image + drawables + key layer), which is the model's own appearance. Differences between modes come from the model's
background image, so no keys are pressed and no key highlights appear.

### 4. A capture failure changes nothing (~~from 2026-09-23 it aborts the import~~, see revision)

On failure, keep the source cover, do not retry, do not block the import, and do not report an error through UI. Covers are display art, not model data (ADR-0047 decision 4);
a wrong image is not a broken model. Zero observability is part of this section; see residual risk 2.

**This section was superseded by the 2026-09-23 revision**: a capture failure now rolls back this import and reports "Model import failed". The original text stays as the decision record
at that time; the reason for superseding it (capture and activation share the same GPU preparation path) is in the revision at the end.

### 5. Cover writes still go through the same store channel

`Application::set_model_cover_bytes` and `set_model_cover` share the same `install_model_cover` contract: PNG signature
+ not exceeding the package's per-file limit, then `ModelStore::replace_cover` writes original bytes to disk. `SettingsCommand::ReplaceModelCover`
and `SetModelCover` differ only in payload (bytes vs path), because a captured cover is not a file at all before installation.

### 6. The `capture-cover` subcommand as reproducible evidence

`bongocat-overlay capture-cover <standard|keyboard|gamepad> <out.png>` lets the whole chain (hidden window, GPU readback,
crop, encode) run outside the import flow, so the platform backend can be checked and regressed without UI.

## Revision (2026-09-22, same day)

**Capture became a yieldable frame-by-frame session instead of occupying the GPUI thread for the whole run** (eliminating residual risk 1). User testing found: the import card's
Spinner stops spinning at "Capturing cover…", and both the settings window and the overlay freeze.

- The reason is the same as decisions 2 and 3: the capture window can only be created on the thread owning product windows (macOS main thread / Windows
  overlay thread), and a fully synchronous capture keeps that thread away from its event loop for about 30 frames.
- Added `bongocat_overlay::ModelCoverCaptureSession` (`macos.rs` / `windows.rs` each have a
  `CoverCaptureSession` backend): `start` sets up the private runtime, hidden window, and first-frame smoke check; each `step` pumps events once,
  syncs the latest frame, and draws one frame; `finish` closes the runtime and encodes PNG. Frame count (`COVER_CAPTURE_FRAMES`),
  timeout (`COVER_CAPTURE_TIMEOUT`), first-frame check, readback/crop/encode, and "failure changes nothing" semantics are all unchanged.
- The app-side GPUI task yields between two `step`s with `Timer::after(frame_interval()).await`, placing the yield point on the
  foreground executor: the main loop still pumps events and repaints, and the settings-window Spinner and overlay frame loop run normally during capture.
- `capture_model_cover` stays as the blocking form (internally steps through the session and `thread::sleep`s), only for
  callers with exclusive threads such as the `capture-cover` subcommand; its output is byte-identical to before the revision (keyboard:
  186,091 bytes / 640×352).

## Revision (2026-09-23, capture failure aborts the import)

**Decision 4 changes from "a capture failure changes nothing" to "a capture failure abandons this import"**, and decision 2's last sentence and residual risk 2 become obsolete.

- Trigger: after importing two community MVer models (one with key bubbles, one without), user testing found enabling them reported
  "The selected model could not be activated". The root cause is not capture itself but the shared render-snapshot preflight in both backends treating a drawable with "vertices but no
  triangles" as a fatal error — the bubble-free model's drawable `#115` has 3 vertices / 0 indices / `visible = false`. Cubism allows this drawable;
  the official renderer simply does not draw it, while this project's preflight failed the whole model at GPU prepare, so the same model
  could neither capture a cover nor activate. The fix is in the 2026-09-23 status of the TODO item "D3D11/Metal behave consistently on the same snapshot".
- This bug also proved a fact original decision 4 did not consider: **capture and overlay activation take the same GPU preparation path**
  (`GpuModel::prepare` and its render-snapshot preflight). A model that cannot capture a cover also fails to activate. Treating "cannot capture a cover"
  as a pure display issue would leave the user with a card that only reports an error when clicked.
- Therefore the new semantics: when capture fails, the app main thread first calls `SettingsCommand::DeleteModel` to roll back this import, then invokes
  `finish_model_cover_capture(.., captured = false)`. The model never enters the grid (it stayed in `SettingsView::pending_model_reveal` during import);
  the user sees a "Model import failed" notification instead of a broken card.
- The failure notification uses the new `ModelImportFailedNotification` and `models.import.failed` (English "Model import failed", with localized copy in every shipped language), symmetric with the existing `models.import.success`. It is pushed **before** the success notification:
  when one import installs several models and one fails, it reads "this one failed" first and "the rest are ready" after.
- When only some models in one import fail capture, only the failed ones are deleted and successful ones are unaffected; both notifications appear.
- The `capture-cover` subcommand, `ModelCoverCaptureSession`, and the "frame → cover" interface are unchanged; what changed is how the app main thread
  handles a failed result, and the settings window's publishing logic.

## Explicit non-goals

- **No preference switch**: users want "after import it looks like the model itself", not another switch. The previously considered "add a cover field to preferences"
  was rejected.
- **Do not relax ADR-0047 decision 4's PNG contract**: still only validate signature and size, do not re-encode, do not enable the `image`
  feature for JPEG/WebP.
- **Do not backfill covers for existing models**: this only covers the import path (including import of each of the three MVer modes), does not scan historic models,
  and adds no "regenerate cover" entry.
- **Do not make `bongocat-ui` depend on runtime / render / Live2D**: the protocol only carries `Vec<u8>`, and handoff uses the app-side shared queue.
- **Do not modify preset model packages**: preset packages remain product files and are never written. A user's replacement cover for a preset lives on the user side
  (see ADR-0047 decision 2 revision); this decision's capture path only serves imported models, not preset covers.

## Residual risks and open verification items (must not be treated as confirmed)

1. **~~Capture runs synchronously on the GPUI thread~~ Eliminated (2026-09-22 revision)**: the initial implementation ran about 30 frames of capture
   synchronously on the GPUI thread, during which the overlay frame loop and settings window stalled. The same day it changed to the yieldable
   session described in decision 2; see the revision below.
2. ~~**Failure is silent**~~ **Eliminated (2026-09-23)**: capture failure now rolls back this import and reports "Model import failed"
   (`models.import.failed`, bilingual, key set validated by `tools/validate-locales.py`). The note at the time said "reporting failure would require
   a new `ApplicationLogCode`, bilingual i18n copy, or reusing `models.cover`'s failure notification, and this change introduced none of them" —
   the revision chose the new i18n copy route, and went beyond reporting: failed models are deleted, see the revision at the end.
3. **Windows backend is not compiled or verified on real hardware**: this machine (macOS) cannot cross-compile `windows-msvc` (`libdeflate-sys`'s C build
   needs the Windows SDK); repository Windows verification runs on the `windows-latest` runner. Windows-side risk is concentrated in
   `Renderer::draw_inner`'s new `capture` branch and `read_staging_frame`'s row copy.
4. **It captures one idle frame**: if the model's physics has not settled in the first second, the captured pose may differ slightly from what the user sees
   afterwards; 30 frames and the 5s limit are a settling window set for this, not a precision guarantee.
5. **Hidden windows still require a compositor environment**: D3D11 + DComp or an available Metal drawable. An environment without GPU or window server
   fails; since 2026-09-23 that model is not imported (the old behavior kept the source cover), so importing is entirely
   unavailable in GPU-less environments. The cost of this risk grew, but it is also the correct signal for "the model cannot be activated".
6. **Image-cache invalidation relies on the capturing side calling it explicitly**: skipped when the settings window is not open (handle is `None`),
   relying on the window reading new bytes when it reloads the same path later.
7. **Each import adds one hidden window + one separate runtime**: the three MVer modes are processed serially three times, and larger models take longer.

## Verification

Completed (2026-09-22, this machine macOS arm64):

- New unit tests: `cover.rs` covers premultiplied BGRA conversion, row pitch validation, content cropping, scaling, and PNG encoding (`bongocat-overlay`
  52 tests, previously 43); `bongocat-app` adds
  `service_queues_a_cover_capture_per_imported_model_and_installs_the_result`, which runs the full service chain and asserts that after import the queue has
  exactly one request, its id matches the installed entry's id in the snapshot, the bytes of `ReplaceModelCover` land at
  `<package root>/resources/cover.png` and appear in the snapshot `cover` field, and non-PNG is rejected while the original cover is unchanged (app lib 139 tests).
- End-to-end evidence: `cargo run --locked -p bongocat-overlay -- capture-cover keyboard /tmp/cover-check.png`
  → 186,091 bytes / 640×352 PNG, byte-identical to the same command's output before moving constants; the three preset models standard / keyboard / gamepad
  each produce differently composed covers (previously all three modes shared one placeholder image).
- All six gates of `just check` pass: `cargo fmt --all -- --check`; three strict Clippy runs (workspace excluding app, app
  `storage-test-injection`, app `production`); `cargo test --locked --workspace` all green (816 tests);
  `cargo check --locked --workspace --release`.

Revision verification (2026-09-22, this machine macOS arm64): `cargo fmt --all`; all three strict Clippy runs pass;
`cargo test --locked --workspace` all green (34 targets / 0 failed); `cargo check --locked --workspace --release`
passes; `capture-cover keyboard` through the new session path produces 186,091 bytes / 640×352, byte-identical to before the revision.

Revision verification (2026-09-23, this machine macOS arm64): `cargo test -p bongocat-ui --lib` 158 pass —
`model_import_success_waits_for_every_queued_cover_capture` was rewritten to express the same intent with a successful capture, and a new
`a_failed_cover_capture_abandons_the_import` was added (mutation check: removing the `model_import_failed_pending` assignment reports
"the failed capture must be reported to the user"); `cargo check --workspace --all-targets` passes;
`tools/validate-locales.py` 2 locales × 243 keys pass; all six gates of `just check` pass. Real-model evidence (this machine Metal):
after converting both sources into packages with `bongocat-model-store --example model_conversion_smoke`, ran `capture_model_cover`; before fixing
the render-snapshot preflight it reported `drawable geometry is empty`; after the fix both models captured covers — the bubble-free model
384423 B / 625×640 (2.10 s), the key-bubble model 384116 B / 625×640 (1.94 s). `GpuModel::prepare`
(including uploading 2 2048² model textures and 76 1200×1040 key images) measured 395 ms, well within runtime's 2 s activation timeout
— which also rules out "capture failure was actually a timeout".
**This real-model evidence comes from a one-time probe that was not left in the repository**; what stays in the repository are the two automated tests above.

Windows side (2026-09-23): `bongocat-overlay` cannot be cross-compiled to `x86_64-pc-windows-msvc` as a whole
(`bongocat-model-store` pulls in `libdeflate-sys`, whose C build needs the Windows SDK), so following the approach in
`bongocat-rust-ci-triage` §5.1 an isolated crate was built, copying verbatim `GpuModel::prepare`'s buffer creation and
`sync_snapshot`'s vertex upload guard; `cargo check --target x86_64-pc-windows-msvc` passed, and a
`compile_error!` probe plus an `E0308` mutation confirmed the check really compiles and really catches type errors.
**This is only type evidence; Windows real-machine capture and activation are still unverified.**

**Not run**: real-machine import on both platforms (observing the card cover change after import), `--settings-window-smoke`, model-page opt-in smoke,
Windows real-machine capture and activation, batch regression on real community MVer models; **the Spinner continuing to spin during capture is visual behavior,
not automated, and needs manual observation during import to confirm.**
