# ADR-0036: Archive sources and extraction boundaries for model import

Status: Accepted (2026-09-16) → **Withdrawn (2026-09-22)**
Depends on: ADR-0030 (reuse existing solutions first), ADR-0027 (the diagnostics bundle already uses the `zip` writer), ADR-0011 (progressive implementation and release gates)

> This document is a withdrawn historical design record; the current `ModelStore`, Mver conversion and user-facing cover writer live in `bongocat-model-store`, while read-only package parsing and `PreparedModel` still live in `bongocat-model`.

## Withdrawal (2026-09-22)

The maintainer decided to **delete the archive-source implementation first** and confirm separately before restoring it. The following were removed with it:

- the entire `crates/bongocat-model/src/archive.rs` module (source detection, `plan_archive`, `extract_archive`, entry-name normalization, wrapper-directory stripping, file-manager metadata filtering);
- the archive branches of `ModelStore` (`import_with_observer`, `inspect_source`, `import_mver_with_observer`), and the `MverSource::Archive` variant;
- `ModelStoreDiagnostic::SourceArchiveUnsupported` (`ALL` returns from 13 items to 12), and its branches in the two mapping functions and two exhaustiveness tests in `bongocat-app`;
- `ModelPackageLimits::maximum_archive_bytes`;
- `bongocat-model`'s dependencies on `zip` (`deflate-flate2`) and `flate2`; `zip 8.6.0` in `Cargo.lock` therefore no longer carries `flate2` either;
- related tests: the 11 archive cases and the `ArchiveBuilder`/`write_archive_tree`/`write_package_archive` test helpers in `bongocat-model`, the archive conversion cases in `mver.rs`, and `application_imports_folder_and_archive_sources_of_the_same_model` plus the `archive_fixture` helper in `bongocat-app`;
- `examples/model_conversion_smoke.rs` narrowed `--source <folder|archive>` to `<folder>`.

**All decisions in this document remain**, as design input for restoring the feature — especially decision 1 (detect by content, not extension), decision 2 (an archive is not a second parser; it shares `PreparedModel` validation), and the safety boundary that validates the central directory before extraction. **Confirm with the maintainer before restoring**: archive upload needs a set of new features not done at the time, so it is not as simple as adding the code back.

`bongocat-ui-protocol::model_source_display_name`'s "strip the archive extension" rule **stays**: the settings service fallback title still shares it, and removing it would leave that contract without a single implementation when restoration happens; the caller is responsible for saying whether the source is a directory.

Two earlier UI revisions on the same day also became historical records and are kept below: decision 10's "one button per source" was first replaced by a single upload card (based on `rfd 0.17.2`'s new `pick_file_or_folder` — `NSOpenPanel` can accept both files and directories in one call, so decision 10's premise that "native panels have no unified shape" no longer held on macOS; `pick_model_directory`/`pick_model_archive` were merged into `pick_model_source`, and `validate_selected_directory`/`validate_selected_archive` into `validate_selected_source`), and then the entry point was narrowed further to a folder-only `pick_model_folder` + `validate_selected_folder`. The outputs of those two steps (`pick_model_source`, `validate_selected_source`) are now removed together with this withdrawal, leaving only `pick_model_folder`.

## Original decisions (withdrawn, kept as design input)

## Background

Until this change, users could import models only through "Choose folder": `ModelStore::import_with_observer` takes a directory, `PreparedModel::prepare` validates it in place, `copy_package` copies it into the store's own staging directory, and finally `rename` commits it atomically.

But model sites and community exports overwhelmingly distribute `.zip` files. Two real samples already exposed this:

| Archive file | Inner root directory | Entry |
| --- | --- | --- |
| `Classic Numpad · Standard Mode.zip` | `Classic Numpad · Standard Mode/` | `cat.model3.json` |
| `Undertaker · Standard Mode.zip` | `Tudi · Standard Mode/` | `demomodel.model3.json` |

Two things are worth noting: both archives put the package under **one wrapper directory**, and the second archive's wrapper directory name **does not match** its archive filename. Users had to unzip manually before importing, and after unzipping they still had to guess which directory level to choose.

At the same time, Technical Design had long stated that "model import prevents path traversal, symlink escape, zip bombs and overwriting existing user data", but before this there was no implementation corresponding to "zip bombs" — because no extraction path existed. This ADR records the decisions used to make archives a first-class source, and the safety boundary of the extraction step.

## Decisions

### 1. The source type is detected from content, not from the extension or a caller flag

`detect_source_kind` looks only at the filesystem type and the file header: directory → directory source; regular file starting with `PK\x03\x04` / `PK\x05\x06` / `PK\x07\x08` → archive source; anything else → `model_store_source_archive_unsupported`.

Therefore: an archive that was renamed (`model.package`) still imports; a **directory** named `looks-like.zip` is still treated as a directory; `.rar` or a broken download produces one stable diagnostic instead of "extraction fails first, then the package is invalid". Users do not have to tell the product what they chose, and the product does not guess from strings.

### 2. An archive is not a second parser

Archive sources and directory sources **share the same validation**: after extraction fills staging, the same `PreparedModel::prepare` is still called. An archive is only "another way to put the same bytes into staging", so it cannot bypass path normalization, symlink rejection, JSON/PNG/FLAC sidecar validation, texture dimension limits or package-level limits.

This is the most important decision in this ADR: any "write the checks once separately for archives" approach would drift on the two sides.

### 3. Extraction writes into the store's own staging directory

The extraction target is the `.importing-<id>-<pid>-<seq>` directory created by `create_staging_directory`; no second temporary directory is introduced, and the system temp directory is not reused. The properties this gives are all existing ones and need no new mechanism:

- committing is still **one `rename`**; on failure `StagingCleanup` deletes the whole staging directory, leaving no trace in the store root.
- permissions are still the store's owner-only (directory 0700, files 0600), so extracted bytes never pass through a "looser intermediate location".
- no configuration references a temporary path, and cancellation and crash recovery reuse the existing `recover_abandoned_operations`.

### 4. Validate first, extract second: two passes, plan → extract

`plan_archive` reads only the central directory (`by_index_raw`, without extracting or decrypting). In this pass it normalizes entry names and checks entry type, compression method, encryption flag, entry count, depth, per-file and whole-archive declared bytes. `extract_archive` does the actual extraction.

The direct benefit is that **a zip bomb is rejected while it is still only a header number**: a malicious archive fails without extracting a single byte, and the store does not create staging first and then fail.

The cost is that files are read twice, and the archive may be replaced between the two passes. The latter is handled by **per-entry re-verification** in the second pass: the entry name at the index position, the declared size and `is_file` must match the plan, and the actual bytes written must equal the declared value, otherwise `model_store_source_changed`. `zip` verifies CRC32 by default, so corrupted payloads are not treated as success either.

### 5. Wrapper directory stripping

Archiving a folder necessarily adds one prefix level to every entry, so "zip this directory" is always `X/...`. Keeping that level would make entry discovery fail (`model_entry_missing`), so `strip_wrapper_directories` removes it, and removes it **repeatedly** (`a/b/...` nested zips are just as common), until the remaining entries no longer share the same first segment.

The rule is deliberately narrow:

- strip only when **all** entries start with the same first segment;
- cancel stripping if any **file** sits directly at the archive root (the root itself is the package);
- do not cancel stripping when a **directory** entry at the root equals that first segment — that is the wrapper directory declaring itself.

The last point is necessary: the `X/` directory entry exists in every "zip a folder" output; if it cancelled stripping, the feature would not work at all on real archives. This defect actually occurred during development and is pinned by `wrapper_prefix_requires_one_directory_shared_by_every_entry`.

### 6. Archive tool metadata is discarded

`__MACOSX/**` and `._*` / `.DS_Store` / `.localized` / `Thumbs.db` / `desktop.ini` are not part of the package: they neither participate in wrapper detection nor get extracted. The reason matches why `ModelStore::list` ignores the same files — they belong to the file manager, not the model. A side effect is that when `__MACOSX/` sits next to the real package directory, the wrapper directory is still detected correctly (otherwise this common shape would fail to import outright).

If a model really references a discarded `._*` file, it gets "missing resource", which is the honest result: the package really is incomplete.

### 7. Limits: give the "container" its own bound

`ModelPackageLimits` adds `maximum_archive_bytes` (default 1 GiB, same value as `maximum_package_bytes`).

It cannot reuse `maximum_package_bytes`: that limit bounds the package an archive **produces**, and must stop the input **before** the archive reader parses the central directory; while "a `Stored` archive holding an 8-byte package limit" can itself be far larger than 8 bytes. Merging the two would make the package byte limit unreachable for archive sources. It also cannot reuse `maximum_file_bytes`, for the same reason: the per-file limit would become unreachable too.

There is also a separate **structural limit**: more than `maximum_file_count × 4` entries is rejected immediately. The multiplier leaves room for directory entries and discarded metadata entries, while ensuring an input declaring a huge number of entries never enters the per-entry loop.

### 8. Diagnostic codes: add one, reuse the rest

A new `ModelStoreDiagnostic::SourceArchiveUnsupported` (`model_store_source_archive_unsupported`) is used only when "this file is not a usable archive at all": cannot open as zip, encrypted, unsupported compression method, entry type neither file nor directory, container exceeds `maximum_archive_bytes`, no entries, or directories only with no files.

Other cases deliberately reuse existing codes, because they describe the same thing:

| Case | Code |
| --- | --- |
| Entry path absolute / traversal / platform prefix / duplicate / file-directory conflict | `SourceEntryUnsupported` |
| Entry is a symlink | `SourceSymlinkUnsupported` |
| Entry type is device/FIFO/etc. | `SourceEntryUnsupported` |
| Depth, entry count, per-file or whole-archive bytes exceed limit | `SourceChanged` |
| Actual bytes differ from declared, or archive changed between the two reads | `SourceChanged` |

`SourceChanged` is used for limits and declared-size mismatches because the directory source also uses it for the same thing ("the source no longer matches the validated shape"), and for an archive the declared value is the archive's own metadata, so an inconsistency means the source contradicts itself. This keeps the convergence to "one set of stable codes as the user-visible result" rather than inventing a second vocabulary for the same outcome.

The settings layer maps the new code to the existing `SettingsErrorCode::ModelImportSourceUnsupported` ("the model source contains an unsupported file"), so no new user-visible error code is added.

### 9. Dependencies: `zip`'s `deflate-flate2`, and an explicit `flate2` dependency

`zip =8.6.0` was already among the workspace dependencies (the diagnostics bundle uses it to write `.zip`), but at the time it was `default-features = false` and only used `Stored`, with no extraction capability. Real model archives use deflate (both samples use compression method 8), so enable `features = ["deflate-flate2"]`.

`zip` declares `default-features = false` for `flate2` and does not pick a backend itself; and `flate2` fails to compile with `compile_error!` when no backend is selected. So `bongocat-model` depends **directly** on the workspace's `flate2 =1.1.10`, making `rust_backend` (miniz_oxide, pure Rust) a definite fact for this crate in any build graph, instead of relying on "some sibling crate happens to enable the default feature" — which only held in test builds.

All other features stay off (no AES, no bzip2/zstd/lzma/ppmd/deflate64): model archives do not need them, and unenabled compression methods are rejected with a stable diagnostic (which is also the rejection path for "encrypted archives"). Per ADR-0030 and `AGENTS.md` §9, both crates' versions were checked against the latest non-yanked stable release on crates.io with `cargo info` at the time: `zip` 8.6.0 (`9.0.0-pre3` is a pre-release and not used), `flate2` 1.1.10.

### 10. UI: one button per source (withdrawn, see top)

Native panels have no unified "choose folder or file" shape (macOS has two different panels, `pick_folder` and `pick_file`, and Windows's common item dialog makes the same distinction), so the Models page provides two buttons: **Choose folder** and **Choose archive**, each with its own tab index, focus handle and AccessKit node.

Alternatives not taken: one button plus a mode switch (users have to guess the current mode), or one button that shows a chooser and then a panel (one extra step, and still needs explanation). **The button decides the source kind; the bytes decide what it actually is.**

The archive button's dialog filters `.zip` only as a convenience, **not as a criterion**: `validate_selected_archive` requires only "absolute path + real regular file", so a renamed archive still passes, while "not an archive" is reported by the store with a stable code — having the dialog layer reject a usable archive would turn an importable file into a dialog-level failure.

Status copy distinguishes the selected source (`models.import.archive.*`) and no longer calls an archive a "folder". The three copy strings that are source-independent during picking (cancel, keep the last selection after cancel, selector must be on the UI thread) moved up to `models.import.picker.*`, because they describe the picker, not the folder.

### 11. Picker module and stable-code renaming

The `directory_picker` module in `bongocat-platform` is renamed to `model_source_picker`, `DirectoryPickerOutcome` / `DirectoryPickerError` become `ModelSourcePickerOutcome` / `ModelSourcePickerError`, the stable-code prefix changes from `directory_picker_*` to `model_source_picker_*`, and the example is renamed to `examples/model_source_picker_smoke.rs` with a new `--kind directory|archive`.

The reason is that this change **introduced** an inaccuracy: having the "archive picker" return `DirectoryPickerError` is wrong. Adjacent existing module names were corrected together; the cost was mechanical replacement in 4 files and one example rename.

### 12. `zip` archive contents and third-party models do not enter the repository

The two real samples are third-party models (containing Live2D model data) and are not committed to the repository. Verification against real archives became a test driven by an environment variable and skipped when it is unset: `imports_the_archive_samples_named_by_the_environment` (`BONGOCAT_MODEL_ARCHIVE_SAMPLES` points at a directory containing `.zip` files). Permanent repository tests use archives generated at test time (real deflate streams) to cover structure and rejection surfaces.

## Explicitly not done

- **`.rar` / `.7z` / `.tar.gz`**: only zip is driven by real need. New formats would each need their own boundary analysis (tar symlinks and hard links, gzip's single-stream nature, 7z/rar licenses) and are out of scope for this ADR.
- **Encrypted archives**: there is no password input surface and no need. Encrypted entries are rejected.
- **A new "extracting" progress stage**: the typed operation contract's stage set (prepare/copy/validate/commit) is unchanged; extraction counts as `Copying` — it describes "materializing source bytes into staging", which for archives means extracting. Adding a stage would change the monotonicity contract and tests in model/ui/app together for only a finer verb, which is not worth it.
- **Extracting an archive into an installed directory**: the product allows no in-place update semantics; import is always "new id + new directory".
- **Selecting multiple models inside an archive**: one archive = one model, still the entry discovery rule (0 → missing, ≥2 → ambiguous).

## Residual risks and items to verify (must not be treated as confirmed)

1. **Central-directory allocation is not bounded before parsing**. `maximum_archive_bytes` limits the input file size, but `ZipArchive::new` allocates from the central directory's declarations before we get `len()` **after** it returns. The entry-count limit (`× 4`) takes effect only after that. Worst-case memory has not been measured, and there is no test for "1 GiB input + a huge number of declared entries".
2. **Only two real samples exist**, and both are single-layer wrappers, deflate, unencrypted, with < 70 entries. zip64, data descriptors, non-UTF-8 entry names and mixed-case extensions are covered only by synthetic tests.
3. **Windows has not been verified on a real machine**: this machine is macOS. The archive extraction path itself is platform-independent (`std::fs` + `zip`), but the real trigger path for `SourceArchiveUnsupported` on Windows (for example a zip dragged out of Explorer) has not been tested; the Windows part of `just check` runs on real Windows/CI per repository convention.
4. **Real UI interaction has not been exercised**: the two buttons, archive panel and `SelectionInvalid` copy are covered only by headless tests. The real `NSOpenPanel` zip selection path counts as verified only after running `cargo run -p bongocat-platform --example model_source_picker_smoke -- --expect-selected-any --kind archive` on macOS.
5. **The value of `maximum_archive_bytes` (1 GiB) is not based on measured stress tests**; using the same value as the package byte limit is only a judgement that "a container is usually not larger than its contents".
6. **This `cargo update` also carried 4 unrelated patch upgrades of transitive dependencies** (`synstructure` 0.13.2 → 0.14.0, which also moved to `syn 3`; `yoke-derive`, `zerofrom-derive`, `zlib-rs`). This is the result of the full `cargo update` required by `AGENTS.md` §9, not needed by this feature, but it makes the diff larger.

## Verification

> The evidence below belongs to the **withdrawn** implementation; its tests and helpers were deleted with it. It is kept only to show that these decisions really were verified at the time, so the same cases can be reused directly when restoring.

Completed (2026-09-16, local macOS 26.5 / aarch64):

- `bongocat-model` 60 tests passed, including 15 new ones (10 in `store.rs` + 5 in `archive.rs`); the new `store.rs` cases directly target archive sources:
  importing the same package from directory and archive sources produces a **field-for-field equal** `ModelPackageIndex` (`zip_and_directory_sources_of_the_same_package_import_identically`, built with the shape where "wrapper directory name differs from archive name"); detection by content rather than name (no extension, `Stored` archive, directory named `.zip`); nested wrapper stripping and depth limit; `__MACOSX` / `.DS_Store` discarded without disturbing wrapper detection; non-archive / truncated / empty / directories-only archives; path traversal (`../`, absolute, platform prefix) and duplicate entries (`cat//model.moc3` and `cat/model.moc3` colliding after normalization), file-directory conflict; symlink entries; all four limit classes (file count, whole-archive bytes, per-file bytes, structural entry count) rejected before extraction; monotonic progress + no leftover staging after cancel, with no effect on installed models.
  Another 5 unit tests inside `archive.rs` cover wrapper detection, stripping, ancestor conflicts, entry-name normalization and metadata recognition.
- **Real archive verification**: `BONGOCAT_MODEL_ARCHIVE_SAMPLES=/tmp/bongocat-samples cargo test -p bongocat-model imports_the_archive_samples` passed (samples = two real zips). Field-by-field result: `Classic Numpad · Standard Mode.zip` → entry `cat.model3.json`, moc `demomodel.moc3`, 3 textures of 1024x512, cdi3, 3 expressions, 2 motion groups (2 each, 1 with a FLAC audio track), 31 files / 1 218 791 bytes; `Undertaker · Standard Mode.zip` → entry `demomodel.model3.json`, 1 texture of 1024x512, cdi3, 61 files / 791 595 bytes. Both archives' wrapper directories were stripped (the install root directly contains `.model3.json`), and the source archives were not modified.
- `bongocat-app` 120 (lib) + 21 (bin) tests passed, with a new `application_imports_folder_and_archive_sources_of_the_same_model`:
  the same model imported as a folder and as a `.zip` gets two independent UUID ids, identical indexes, folder-side title `Non-ASCII Model` and archive-side title equal to the archive name without `.zip`; both appear in the installed directory.
- `bongocat-ui` 115 tests passed, including new UTF-8 boundary and case regressions for `model_source_display_name`, keeping the original name when a directory is called `something.zip`, archive-draft status copy "archive selected / selected archive is unavailable", and AccessKit nodes plus disabled propagation for both buttons.
- `bongocat-platform` adds validation tests for `pick_model_archive` (both an archive and a "file that is not an archive" count as valid choices, directory/file mutual exclusion is rejected, relative and nonexistent paths are rejected, stable codes are unique), and the example now supports `--kind`.
- `cargo fmt --all --check`, three clippy runs (workspace `--all-targets --all-features`, `bongocat-app` with `storage-test-injection` and `production`), `cargo test --locked --workspace`, and `cargo check --locked --workspace --release` all passed.

**Pre-existing defect fixed along the way (unrelated to this feature, needs separate review)**: the `bongocat-platform` example `model_source_picker_smoke` **did not compile before** (reproduced on HEAD with `git stash`): it referenced `objc2_app_kit::NSBackingStoreType`, which belongs to the `NSGraphics` feature, not enabled in the manifest. Because this change needed to modify the example, `"NSGraphics"` was added; that is also a prerequisite for `cargo check --all-targets` to pass. If this fix is not accepted, that manifest line should be rolled back separately and the example handled on its own.
