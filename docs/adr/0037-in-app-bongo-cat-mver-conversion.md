# ADR-0037: Importing BongoCatMver models inside the app

Status: Accepted (2026-09-17)
Depends on: ADR-0030 (reuse existing solutions first), ADR-0036 (identify model sources by content, shared validation for archives and directories; **that ADR was withdrawn on 2026-09-22**), ADR-0011 (progressive implementation and release gates), ADR-0060 (model/store boundary), ADR-0065 (model mode metadata and card badge)

Revision (2026-09-22): after ADR-0036 was withdrawn, **decision 4 "do not extract archive sources"** in this document, along with the `ArchivePlan` / `MverSource::Archive` it described, lost its implementation — Mver sources are now read in place only from a folder selected by the user, and `MverSource` has degraded to a struct holding a canonicalized root path. The other decisions (conversion boundary, multiple model outputs, key-image composition, re-encoding, diagnostic codes) are **all unchanged**. The archive-side read-limit logic (using declared sizes before extraction) was deleted with the implementation, but `LEGACY_RESOURCE_MAXIMUM_BYTES` still constrains a single read on the directory side.

## Background

`Bongo-Cat-Mver` is the upstream original implementation of BongoCat (`docs/migration/bongo-cat-mver-reference.md` pins the reference commit). Its model format differs from BongoCat's, and in two places:

| | BongoCatMver | BongoCat |
| --- | --- | --- |
| Live2D package location | `<source>/img/<mode>/cat_model/` | package root (entry discovery looks only at the root) |
| Key images | each key split into two layers, `hand/*.png` and `keyboard/*.png`, plus a background and a cover matching each mode | one composited image per key, placed under `resources/{left-keys,right-keys}` using the name resolved from HID usage |
| Key table | three sections `standard`/`keyboard`/`gamepad` in the root `config.json` | no key table; the model declares only Live2D resources |
| One "model" | one Live2D package + one key-image set per input mode | one directory = one model |

Historically this was done by an external tool, `BongoCat-Converter` (TypeScript/browser): the user selected the whole Mver application folder, the tool produced a `BongoCat - <mode>` directory per mode, and the user then imported each one into BongoCat. That required leaving the product, understanding the two formats, and manually moving files between the two outputs. The user asked for this step to be built into the product: import should detect a BongoCatMver model directly and trigger conversion, and the converted models should enter the existing model storage and management flow.

Three facts that only show up on real data shape this ADR:

1. **The key tables of the three modes are not in the same encoding space.** `standard`/`keyboard` use Windows virtual-key codes (`49` = `1`, `65` = `A`), while `gamepad` uses XInput button indices (`10` = D-pad left, `0` = A). The same `13` is `Return` in the former and D-pad down in the latter.
2. **One source maps to at most three models**, because the three modes carry three different `.moc3` files (in the reference sample, `demomodel.moc3`/`demomodel2.moc3`/`demomodel3.moc3`), which cannot be merged into one package.
3. **`gamepad.lefthand` and `righthand` share the same `keyboard` atlas**, and the right-hand atlas indices continue from the length of the left hand (`lefthand.length + index`) rather than restarting at 0.

## Decisions

### 1. Detection still works by content, and requires two independent pieces of evidence

`ModelStore::inspect_source` reuses ADR-0036's `detect_source_kind` (directory / zip signature), then asks whether the source carries an Mver key table. Two conditions are required, both of them:

* the root `config.json` exists and parses into the legacy section shape;
* at least one of those sections actually has **exactly** one `.model3.json` under `<resource root>/<mode>/cat_model/`.

The second condition makes misdetection almost impossible: a converted BongoCat package puts its entry at the package root, not under `cat_model/`, so the two cannot be confused from the outside. If `config.json` is unreadable, fails to parse, or no mode with a model is found, it falls back to normal package import and lets that path produce its own diagnostic — detection is **tentative** and is not responsible for reporting errors.

The resource root prefers `img/` (the actual layout of an Mver application), and falls back to the source root when it does not exist, to accommodate model packages that place the mode folders directly at the root.

Revision (2026-09-25): every Mver conversion entry now persists the actually selected `standard`/`keyboard`/`gamepad` source section in `imported_models[].input_mode`; that field is the mode fact, and the title suffix keeps only the existing display-compatibility semantics. For normal model packages, ModelStore determines the mode from `left-keys`/`right-keys` resources before committing staging, and rejects the import if that determination fails. See ADR-0065 for details.

Revision (2026-10-02, issue #1080): "parses into the legacy section shape" is now judged the way the application's own reader judges it, not by strict JSON. The pinned commit's `CatUILauncher/data.cpp` reads `config.json` with JsonCpp `CharReaderBuilder`, whose `setDefaults()` explicitly sets `allowComments = true` (`CharReaderBuilderDefaults` in `jsoncpp.cpp`), so `//` and `/* */` comments are content this format accepts. A key table with comments was previously rejected by the strict reader, and detection is tentative and reports no error on rejection — the folder was treated as a normal package and then ended with "invalid model package", so the explanation the user got had nothing to do with the model itself. Before reading, comments outside string literals are removed: `/` inside a string is data, `\"` does not end a literal, block comments keep their newlines so error positions do not drift, and multi-byte characters are not split. The relaxation goes only as far as comments — a file that is not config is still not config.

In the same revision, the convention that conversion copies a mode's Live2D package byte for byte gained one single exception. The real model in issue #1080 declared `Sound: live2d_motion1.flac` in the `keyboard` mode's model3.json, while the whole package contained no flac file — that mode was adapted from the official Cubism `demomodel2` sample package and left behind the sample's audio name; Mver actually plays sounds from its own per-mode `sounds/` list. Keeping that name would fail the whole mode's package validation (references must resolve per ADR-0060), and dropping it loses nothing. So it follows decision 5's existing judgment ("one missing key image does not mean this model is unusable"): during conversion, dangling references are determined from the set of files the source actually carries and that `Sound` key is discarded, with everything else unchanged. **Only missing references are discarded**: references that cannot be normalized (escaping the package root, absolute paths) are kept as-is and handed to package validation to report, so a path-safety finding is not erased by conversion; when there is no dangling reference, the entry is unchanged byte for byte. This revision applies only to the Mver conversion path; reference validation for normal package import is not relaxed.

### 2. One source produces multiple models, each installed independently

Each mode converts into one BongoCat package, each allocated a random UUID v4 storage key, and each writing one `imported_models` metadata record and its matching `input_mode`, so the three modes become three ordinary entries in the model list that can be enabled, renamed and deleted independently. The mode value comes from the legacy section selected for this import, not inferred back from the converted directory shape or the title.

**Commit per mode**, with no whole-operation rollback: if one mode's key images are corrupt, modes that already converted successfully are kept. The reason is that these models are independent of each other; discarding successfully converted modes together is worse than leaving a partial result the user can retry.

The title is "user title · localized mode name" (`My Cat · Standard Mode`), the same naming community-exported models already use. The mode name is **appended after truncation**: the mode name is the only difference between the three models, and a long source name must not push it out, so the source name is trimmed to the title limit minus the suffix length first.

### 3. Conversion writes into the store's own staging, sharing the commit tail with package sources

`ModelStore`'s import tail (`PreparedModel::prepare` validation + a single `rename` commit + failed staging cleanup) is extracted into `commit_installed_staging`, shared by the three paths: directory copy, archive extraction and legacy conversion. A conversion result therefore cannot bypass any package validation, and there is no second temporary location: failed conversions leave no trace, and successful conversions are still one atomic rename.

### 4. Archive sources are not extracted (**withdrawn with ADR-0036, see top**)

Directory sources are read in place; archive sources **read only the named entries on demand** (`ArchivePlan::read_file`, still re-verifying name/declared size/actual bytes per entry). Importing an Mver `.zip` does not extract the whole application — exe, DLLs and unused modes — to disk, and reads into memory only the few dozen files conversion actually needs.

Reading has a separate limit, `LEGACY_RESOURCE_MAXIMUM_BYTES` (64 MiB): it bounds the temporary read amount during conversion, which is a different thing from `ModelPackageLimits::maximum_file_bytes`, which bounds "a package that can be installed". On the archive side it is checked against the declared size before extraction, so exceeding the limit costs only one header read.

### 5. Key-image composition = Porter-Duff over on the smaller canvas

The compositing canvas takes the smaller width and height of the two layers, and both layers are drawn anchored at the origin, so a layer larger than the canvas is clipped rather than scaled — matching canvas `drawImage` behavior. Composition uses the integer form of the `over` operator: an opaque source replaces entirely, a fully transparent source changes nothing, and only anti-aliased edge pixels round once (the floating-point form differs by at most 1 step per channel here).

When a mode has no `keyboard/` atlas at all, nothing is composited and the paw images are installed byte for byte (retro models may already have both layers drawn together). If a binding's paw or matching keycap is missing, that binding is skipped instead of failing the whole conversion — matching the reference implementation, and "one missing key image" is not "this model is unusable".

### 6. Output images use lossless re-encoding, with `oxipng` as the only choice

`image`'s PNG encoder does no filtering or entropy-coding optimization by itself, so using its output directly makes files larger than the sources. The generated composite images are handed to `oxipng 10.2.1` for **lossless** re-encoding: bit depth/color type/palette/grayscale reduction all keep decoded pixels unchanged, `optimize_alpha` only rewrites color channels of fully transparent pixels (invisible to the eye), and interlace is disabled.

Measured trade-off (sample of 15 612×354 composite images, release build):

| Backend | Total bytes | Time |
| --- | --- | --- |
| `image` encoding only | 160 641 | — |
| oxipng + libdeflate | 91 470 (−43%) | 0.68 s |
| oxipng + Zopfli | 86 605 (−46%) | 10.25 s |

Zopfli trades 5% more size reduction for 15× the time, not worth it for an interactive import, so only `oxipng`'s library entry point is enabled (all three features `zopfli`, `parallel`, `binary` off). For comparison, the repository's existing built-in models have key images of 6.7–9.5 KB; comparable files produced by this conversion are 4.1–8.4 KB, the same order of magnitude.

**`imagequant` is explicitly excluded** (Rust bindings for pngquant, TinyPNG-style lossy quantization): its license is `GPL-3.0-or-later` (a commercial license from pngquant.org is sold separately), which conflicts with this project's Apache-2.0 `deny.toml` allowlist. The user's request to "keep dimensions and visual quality essentially unchanged" is fully met by lossless re-encoding without license risk.

If re-encoding fails, the ordinary encoding result is written back instead of failing the conversion: the file is a valid PNG either way, only the size differs.

### 7. Key names must fall within the product's own vocabulary

The converted output filenames are the names `bongocat-live2d-render` resolves from HID usage (`KeyA`, `Return`, `BackQuote`, `ControlLeft`/`Control`…), not a second naming scheme. One deliberate deviation from the reference implementation:

* `0x08`: the reference table writes `BackSpace`, while the product runtime and built-in models write `Backspace`; the product spelling is used.

`gamepad` maps XInput button indices to the product's own sixteen button names (`GamepadButton::key_image_name`), not to any backend's control names. The XInput order is 0–3 face buttons, 4/5 shoulder buttons, 6/7 analog triggers, 8/9 menu buttons, 10/11 stick buttons, 12–15 directional buttons (up/down/left/right).

> **Revision (ADR-0070)**: this section originally defined the `gamepad` output names as "the names the built-in gamepad model already carries"; those names were derived by the old Tauri input layer from a third-party backend (`DPad*`, `LeftTrigger` = shoulder button, `LeftTrigger2` = analog trigger, `LeftThumb`/`RightThumb` = stick button), and the index table at the time had six entries in wrong positions. The built-in models have been renamed to the product vocabulary, the index table has been rewritten to the real button order, and the rule that conversion output and `resources/models/gamepad/{left-keys,right-keys}` have the **same names one by one** still holds.

Control codes that cannot be named (mouse buttons, keys the product has no overlay for) produce no image and no error: there is no key image to show for them anyway, and producing something like `undefined.png` is worse than producing nothing.

### 8. Diagnostic codes: add one store code, reuse existing user-visible codes

Add `ModelStoreDiagnostic::SourceConversionFailed` (`model_store_source_conversion_failed`, with `ALL` growing from 12 to 13), used only for "this is recognized as a BongoCatMver source, but it cannot be turned into a BongoCat package": key images are not readable PNGs, a composite cannot be encoded, a binding references a resource beyond the read limit, or the requested mode is not in this source.

It is deliberately kept separate from `InvalidPackage`: the latter means "read as a package and package validation failed", while the former never became a package. The settings layer maps it to the existing `SettingsErrorCode::ModelImportSourceUnsupported` (following ADR-0036 §8), so no new user-visible error code is added; the specific reason stays in `detail`/`resource` and goes into logs and diagnostics bundles.

### 9. Progress stays monotonic across models

Settings' `report_progress` drops backward updates, while the store restarts from `Preparing` and 0 for each model. `Application` therefore folds progress across models: it accumulates the file count and bytes of finished models and takes the maximum stage value before reporting. So the user sees one sequence that never goes backward and ends at the sum of the three models, instead of being stuck at the first model's final value.

### 10. Mode selection and card projection

Mver import is still performed by the service layer with blocking file and model parsing; after inspecting the source, the user selects the sections to convert in the existing mode selection dialog. Each selected section produces an independent model and writes that section into the installed metadata's `input_mode`. The Models page consumes only `SettingsModelEntry.input_mode` and does not re-inspect resources or reverse-parse the mode from the title on the UI thread. `Application::import_models*` remains the only import entry point.

### 11. Key images install byte for byte; legacy window coordinates are reframed by the renderer (issue #1129)

Decision 5 composites key images into "one layer on the canvas", but composition only stacks the two layers into one image; it does not change that image's coordinate system. BongoCatMver's `mode98_live2d_standard.cpp` draws the model with `projection.Scale(l2d_correct, l2d_correct * window_size[0] / window_size[1])`, so the canvas **centers** inside the `window_size` window; while `drawhand`/`drawkeyboard` call only `window.draw(sprite)` on `hand/*.png`, with no `setPosition` and no `setScale`, so key images are **anchored at the window origin, one image pixel per window pixel**. Key-image dimensions exactly equal the canvas size in the window (the reference model is 986×1000 in a 1000×1000 window; the official sample is 612×354 in a 612×352 default window), so the difference between the two is exactly the margin left on each side of the window, `(window_size[0] − key-image width) / 2`.

The product lays key images on the canvas quad from `ModelBounds::from_canvas`, so key images are treated from the **window** coordinate system as if they were in the **canvas** coordinate system, shifting every key image right by that margin. Measured (the Bailu model in issue #1129, template-matching against the model's own keycap patches): the G/R/E/W/Q keys were consistently 6.2–7.2 pixels too far right, matching `(1000 − 986) / 2 = 7`.

The fix lives in the renderer, not the converter: `bongocat-render::legacy_key_overlay_bounds` derives that margin from the key image's own size (the window width takes the larger side of the image — the key image is the canvas size in the window, the window is never narrower than it, and an author who does not set the window to the canvas size uses a square containing it), and both platform renderers build one quad buffer per key image. There are three reasons to do it this way instead of shifting pixels at conversion time: converted bytes stay "the source's pixels" except for composition, consistent with the decision 5/6 contract; models already installed in the store display correctly without rewriting resources (old packages did not record `window_size`, so the converter cannot reconstruct this margin afterwards); and built-in models and all wide key-image models compute a 0 offset, keeping behavior byte-for-byte unchanged.

## Explicitly not done

- **Re-determining resources after normal package import**: the mode is determined once before committing staging and written into metadata; cards and runtime do not rescan resources on every render.
- **Letting the mode badge implicitly switch runtime input bindings**: in ADR-0065, `input_mode` is first of all import/build source metadata; making gamepad metadata drive actual input for an installed Mver would need a separate runtime/overlay task.
- **Mouse-button overlay**: `standard.mouse_left/right/side` and `mouse*.png` are not converted. The product currently has no overlay channel for mouse buttons (`InputControl::Mouse` does not produce `KeyPress`), and the reference implementation ignores them too.
- **`face/`, `sounds/`, `arm*.png`, `tablet*.png`**: the reference implementation does not handle them, and the product format has no corresponding location; mode-bundled sound effects are already copied with the package through `Sound` references in `cat_model/`. Revision (2026-10-02): when a `Sound` reference points to a file that does not exist in the source, the reference is discarded per decision 5's judgment (issue #1080); the `sounds/` directory itself is still not handled.
- **Lossy quantization / resolution reduction / frame reduction**: the user explicitly asked not to sacrifice image quality, and GPL lossy libraries are excluded by license.
- **`.rar`/`.7z`**: only zip is driven by real need, consistent with ADR-0036's scope.
- **"Upgrading" an Mver source in place into a BongoCat model**: the product does no in-place update; import is always "new id + new directory".
- **Changing the runtime to resolve F1–F12 per key**: conversion output is named `F1`…`F12` to preserve the model's own distinction, but `bongocat-live2d::key_name_candidates` currently falls back to the `Fn` alias for all function keys, so per-key F images are **temporarily unreachable**. This is a pre-existing runtime gap, not introduced by this change; the runtime was not changed because no data in the repository can verify that change (built-in models only have `Fn.png`, and the real sample's key table contains no function keys), so it is recorded as a follow-up.

## Residual risks and items to verify (must not be treated as confirmed)

1. **Two real samples exist** (the user-provided `bongo_cat_mver_0.1.6_64`, complete with all three modes, deflate archive, `<img>/<mode>` layout; and the Phoebe model in issue #1080, `<img>/<mode>` layout + commented key table + one dangling `Sound` reference). Mode folders flattened at the root, missing `keyboard/` atlas, non-UTF-8 filenames and non-ASCII paths are covered only by synthetic tests.
2. **Windows was verified on a real machine during the issue #1080 revision** (local Windows 11 / x86_64-pc-windows-msvc; `oxipng`'s C toolchain built on that platform and ran through the real model). This item was recorded as unverified before this revision.
3. **`gamepad` key images are currently unreachable**: `bongocat-runtime` produces `KeyPress` only for keyboard keys; gamepad buttons only set `left_hand_down`/`right_hand_down`/`stick_*_down`. Conversion output shares names with built-in gamepad models, but under the current runtime both are just resources carried with the package. This is a pre-existing gap, not introduced or fixed by this ADR.
4. **The 64 MiB read limit is not based on measured stress tests**; its value rests on "single files of real models are on the order of a few MB".
5. **Compression gains beyond Zopfli were not evaluated further**: only the libdeflate and Zopfli backends were measured; `oxipng`'s higher presets or filter-set tuning were not tried.
6. **`cargo update` also upgraded 3 unrelated transitive dependencies** (`granit-parser` 1.2.1 → 1.3.0, `serde-saphyr` 1.2.0 → 1.3.0, `redox_users` 0.5.2 → 0.5.3). This is the result of the full `cargo update` required by `AGENTS.md` §9, not needed by this feature.

## Verification

Completed (2026-09-17, local macOS / aarch64):

- `bongocat-model-store` 83 tests (18 new unit tests in `mver.rs` + 5 new in `store.rs`): the two pieces of detection evidence and skipping "mode configured but no model", layout with mode folders flattened at the root, shared left/right keyboard atlas `lefthand.length + index` indexing, byte copy when there is no `keyboard/` atlas, post-composition package-root layout and composite pixels `[128, 0, 127, 255]`, `over` operator boundaries (opaque / fully transparent / semi-transparent / empty canvas), lossless re-encoding shrinking files while keeping **every pixel with alpha > 0 unchanged per channel**, mouse keys and invalid codes skipped, skipping a binding when a layer is missing, duplicate bindings written once, symlinks rejected, archive source converted without extraction, over-limit resources rejected, key names in both encoding spaces.
- **Real model verification**: `cargo run -p bongocat-model-store --example model_conversion_smoke -- --source /Users/ayang/Downloads/bongo_cat_mver_0.1.6_64` (also covered by `converts_the_legacy_sample_named_by_the_environment` when `BONGOCAT_MVER_SAMPLE` is unset). Per-mode results: `standard` → 3 textures, 15 key images (`Num1..Num7`/`KeyQ`/`KeyE`/`KeyR`/`Space`/`KeyA`/`KeyD`/`KeyS`/`KeyW`, matching the 15 bindings in `config.json` one by one), 31 files / 1 081 672 bytes / 0.87 s; `keyboard` → `left-keys`{`Control`,`KeyR`,`Shift`} + `right-keys`{four directional keys}, 23 files / 1 015 987 bytes / 0.46 s; `gamepad` → `left-keys`{`DPadDown`,`DPadLeft`,`DPadRight`,`DPadUp`,`LeftTrigger`,`LeftTrigger2`} + `right-keys`{`East`,`North`,`RightTrigger`,`RightTrigger2`,`South`,`West`}, 28 files / 1 082 753 bytes / 0.74 s. The gamepad sets match the filenames in the repository's `resources/models/gamepad/{left-keys,right-keys}` **character for character**; the source directory was not modified.
- `bongocat-app` now also verifies: one Mver source imports into 3 models, 3 different UUIDs, three metadata records with `input_mode` `standard`/`keyboard`/`gamepad` respectively, renaming changes only the title, and the mode is still read back from config after restart; normal packages determine the mode from `left-keys`/`right-keys` resources, and an import lacking usable key images fails. `bongocat-ui` verifies visible labels and badge geometry for the three modes do not change the card editing surface.
- `bongocat-i18n`'s `models.mver.mode.*` is still used for title suffixes; `models.mode.*` is used for the short visible label on the card badge. The locale keys and placeholders of both match exactly.
- `cargo fmt --all --check`, three clippy runs (workspace `--all-targets --all-features`, `bongocat-app` `storage-test-injection`/`production`), `cargo test --locked --workspace` (all binaries green), `cargo check --locked --workspace --release` all passed.

**Not run**: Windows compilation and real-machine import, real interactions with `NSOpenPanel`/Windows dialogs (the picker was not changed here), any real UI clicks (only the service and copy layers changed here; the Models page control set is unchanged).

---

Completed (2026-10-02, local Windows 11 / x86_64-pc-windows-msvc, issue #1080):

- **Real model verification**: `cargo run --locked -p bongocat-model-store --example model_conversion_smoke -- --source <user-provided Phoebe model directory>`. This source was previously reported as "invalid model package"; after the fix it is detected as a three-mode BongoCatMver source, with per-mode results: `standard` → 126 files / 23 940 725 bytes / 0.17 s, 91 `left-keys`; `keyboard` → 18 files / 516 461 bytes / 1.50 s, 3 `left-keys` (`Tab`/`Num1`/`Num2` — that mode's `lefthand/` carried only the three images 0–2, the other bindings are skipped per decision 5); `gamepad` → 47 files / 16 574 934 bytes / 0.08 s, 6 each for `left-keys`/`right-keys`, matching the button vocabulary of the repository's built-in gamepad models. The entries of `standard` and `gamepad` are **byte-for-byte identical** to the source; only the `keyboard` entry with the dangling `Sound` was rewritten; the source directory was not modified.
- New `bongocat-model-store` tests: a commented key table is still recognized as a legacy source and the three modes' bindings correspond one by one; comment removal acts only outside strings (URLs, `\"` escapes, multi-byte Chinese comments, block comments preserving newlines, a comment with no trailing newline at end of file); non-JSON and non-UTF-8 are still not config; a dangling `Sound` is discarded while the rest of the declarations stay, a resolvable `Sound` keeps the entry byte-for-byte unchanged, and a `Sound` escaping the package root is left to package validation; a legacy mode with dangling audio installs successfully through the full import transaction and the source files are not rewritten.
- New `bongocat-app` tests: a commented legacy source reports three modes through `inspect_model_source` (entering the mode selection dialog instead of falling back to a package) and imports 3 models; a store failure written to the log carries the store's own code.
