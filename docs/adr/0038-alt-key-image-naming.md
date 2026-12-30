# ADR-0038: Left/Right Alt key-image naming and legacy-name compatibility

Status: Accepted (2026-09-17)
Depends on: ADR-0037 (in-app BongoCatMver model import), ADR-0036 (model import source detection
and staging boundary; **that ADR was withdrawn on 2026-09-22**), ADR-0004 (reconcilable input state)

Revision (2026-09-22): after ADR-0036 was withdrawn, the only model source left is a directory; the
archive half of "both sources get the same result" and "the source directory/archive the user
selects always stays read-only" no longer applies. The call site also moves from "after directory
copy and archive extraction" to "after directory copy"; its position before
`commit_installed_staging` is unchanged. **The naming decision itself is unchanged.**

## Context

Older BongoCat used `rdev` for input. `rdev` names the two Alt keys `Alt` (left) and `AltGr`
(right), so models exported under the old naming draw left and right Alt as
`resources/left-keys/Alt.png` and `resources/left-keys/AltGr.png`; the three bundled models in the
repository use the same names (`git log` shows the existing layout of 141 key images).

BongoCat's input layer starts from HID usage, where left and right modifiers are distinguishable
canonical names (`shared/behavior/input-semantics.md`: `AltLeft`/`AltRight`). `bongocat-live2d`
therefore looks up resources by `AltLeft` and `AltRight`, while the bundled models have neither
`AltLeft.png`, and `AltGr.png` is not in any candidate list, so:

| Key | Candidates before the fix | Actual match | Result |
| --- | --- | --- | --- |
| Left Alt (HID `0xe2`) | `AltLeft`, `Alt` | `Alt.png` | Correct |
| Right Alt (HID `0xe6`) | `AltRight`, `Alt` | `Alt.png` | **Draws the left Alt image**, the model's own `AltGr.png` is unreachable |

Two real facts determine the shape of this ADR:

1. **`Alt.png` and `AltGr.png` are two different images** (the bundled model has different SHA-256
   values for them, same 612×354 size), so right Alt matching `Alt.png` is a visible error, not
   "they are the same anyway".
2. **BongoCatMver's key table does not distinguish left and right Alt.** The tutorial original image
   at the pinned upstream commit (`BongoCatMverUI/Resources/tutorial/img_tutorial_8.jpg`) numbers
   both Alt keys as `18`, and the C++ side queries that code with
   `GetKeyState(pkeynotecurrent->key)` — `VK_MENU` is true for either Alt. The old format simply
   carries no "which side" bit.

## Decision

### 1. Bundled models are renamed to canonical names

Under `resources/models/{standard,keyboard}/resources/left-keys/`:

```text
Alt.png   → AltLeft.png
AltGr.png → AltRight.png
```

The rename uses `git mv` with unchanged bytes; `shared/fixtures/model-fixtures/preset-model3-index.json`
is a frozen snapshot produced by the `spikes/model-package` parser, so its `id` and `file` are
updated to match (re-running that parser and comparing field by field passes). ASCII file-name
order is unchanged (`.` < `L`), so the `left_keys` array order needs no adjustment.

No generic `Alt.png` is added: after the rename each side has its own dedicated image, so the
family image has no meaning for the bundled models anymore.

### 2. Runtime prefers the exact name; `AltGr` is the only legacy name left

The candidate order in `bongocat-live2d::key_name_candidates`:

```text
0xe2 (Left Alt)  → AltLeft, Alt
0xe6 (Right Alt) → AltRight, AltGr, Alt
```

`AltGr` appears only in right Alt's candidates, after `AltRight` and before the family name `Alt`,
so:

- models exported under the new names hit their own image;
- un-normalized old models hit `AltGr.png` for right Alt (the correct right-side image), while left
  Alt still goes through `Alt.png`;
- models with only one shared `Alt.png` still draw on both sides.

Keeping `AltGr` rather than letting un-normalized models "fall back to the shared image" exists so
**already installed** models do not regress: import normalization only acts on new imports and
never rewrites existing model directories in the user data root, and those directories have no
migration path available (AGENTS.md §4.1).

The `Alt`/`Control`/`Shift`/`Meta` family fallback stays as it was; this ADR does not change
existing behavior for `ControlLeft`/`ShiftLeft` and the like.

### 3. Normalize on package import, on the store's own staging

`bongocat-model-store` owns a `key_names` module that renames `Alt.png` and `AltGr.png` under
`resources/{left-,right-}keys/` in the staging tree to the canonical names. The call site is
**after** directory copy and **before** the shared `commit_installed_staging`, so:

- the source directory the user selects always stays read-only, consistent with ADR-0036's
  boundary (that ADR's archive half was withdrawn on 2026-09-22);
- renaming changes neither file count nor byte count, so `ModelImportProgress` counts stay truthful.

Conflicts are not guessed: when the canonical file already exists it is kept and the old-name file
is left as-is — runtime prefers the canonical one and the model keeps working. Only one level of
regular files under `resources/*-keys` is handled; a directory with the same name, or `Alt.png` in
another location, is left to the existing package validation to reject under its own rules.

The Mver conversion path does **not** do this normalization: its output already uses the product
vocabulary (ADR-0037 §7), every name it writes is derived backwards from HID usage, and there is no
"old name" to translate.

### 4. Mver Alt mapping: write both sides when no side information exists

`mver::legacy_key_names` replaces the former single-value `legacy_key_name`:

| Control code | Output | Basis |
| --- | --- | --- |
| `0x12` `VK_MENU` (the tutorial image's `18`) | `AltLeft` + `AltRight` | The old table records both sides under this code; conversion installs the same composited image on both sides, so neither loses behavior and the shared `Alt` name is no longer used |
| `0xA4` `VK_LMENU` | `AltLeft` | A hand-written key table can name one side; matches this code's meaning in the product's Windows input layer (`bongocat-platform`) |
| `0xA5` `VK_RMENU` | `AltRight` | Same as above |

One binding can therefore produce more than one target name; duplicate targets are still
de-duplicated "first one wins", and the composited image of one binding is encoded only once
(`MverSlotImage` reuse).

`0x10` (Shift), `0x11` (Control) and `0x12` share the same ambiguity, but **are not changed this
time**: they keep the `Shift`/`Control` family names, runtime resolves the family image for both
sides, and the conversion result of the real sample (`bongo_cat_mver_0.1.6_64`),
`left-keys{Control, KeyR, Shift}`, is already recorded by ADR-0037 as verification evidence;
changing it would invalidate that evidence at the same time. If this is unified later, it should be
a separate change that updates the evidence together.

## Explicitly not doing

- **No key names beyond the `Alt` family-image compatibility alias**: no third spelling such as
  `LeftAlt`/`RightAlt` is introduced.
- **No in-place upgrade of installed models**: this product does not migrate; existing installs stay
  correct through the runtime `AltGr` alias.
- **No change to the candidate order or family fallback of `Control`/`Shift`/`Meta`** (reason in
  decision 4).
- **No dynamic mapping at model load time**: the package on disk should use the product's own
  vocabulary, otherwise every consumer would have to implement old-name detection again.

## Residual risks and items to verify (must not be treated as confirmed)

1. **No real "Mver model with Alt bound" sample**: the upstream tutorial image marks both sides as
   `18`, but the only real sample in the repository (`bongo_cat_mver_0.1.6_64`) has a key table
   containing only `17`/`16` (Control/Shift), letters and arrow keys, with no Alt, so the
   `0xA4`/`0xA5` and `0x12` expansions are covered only by synthetic tests.
2. **A model that provides only `Alt.png`**: after normalization it becomes `AltLeft.png`, and right
   Alt has no dedicated image and can only draw the same image through family fallback. This is not
   identical to old `rdev` behavior — old right Alt reported `AltGr`, and when the model had no
   `AltGr.png` it **drew nothing**. Choosing "both sides draw the same image" over "leave the right
   side blank" is because the latter looks like a new gap ("some key does nothing") to users, while
   the former only affects old models that could not distinguish the two sides anyway. Such models
   exist among real samples (`Bongo Cat v0.16/BongoCat - Standard mode` has only `Alt.png`).
3. **Expanding `0x12` to two images** can, in extreme cases, hide divergence in old data: if a Mver
   model really configures one binding for each of left and right Alt (two `18` entries), conversion
   keeps only the first image and applies it to both sides — the old implementation also kept only
   one, but then it was the shared name; now the bytes are shared by both sides.
4. **Windows not verified on device**: all verification this time ran on macOS/aarch64; the actual
   event source for `0xe2`/`0xe6` (Raw Input's E0 extended-code path) is outside this change and was
   not re-verified on device either.
5. **The `AltGr` alias is verified only in unit tests**: the full path has not been run on an old
   model in a real user data root.

## Verification

Completed (2026-09-17, this machine macOS / aarch64):

- `bongocat-live2d`: 45 tests (2 new).
  `alt_keys_resolve_their_own_image_and_keep_the_legacy_alias` pins the three candidate sets and
  match results (new name, old name, shared image);
  `shipped_keyboard_models_draw_both_alt_keys_with_their_own_artwork` uses the real bundled models
  to assert left Alt hits `resources/left-keys/AltLeft.png`, right Alt hits `.../AltRight.png`,
  their bytes differ, and `Alt.png`/`AltGr.png` no longer exist in the bundled models.
- `bongocat-model-store`: 92 tests (6 new): 3 for `key_names` (both-side directory renames,
  conflict keeps canonical, missing directory/non-PNG names untouched), 3 for `store` (directory
  source does not modify the source, archive source works the same, canonical wins when both sides
  exist), 2 for `mver` (`0x12`/`0xA4`/`0xA5` expansion; one binding produces same name and image on
  both sides and both hit disk).
- **Real community model verification** (new env-gated case
  `imports_the_bongo_cat_sample_named_by_the_environment`, named by `BONGOCAT_PACKAGE_SAMPLE`, returns
  immediately when unset): ran through real models under this machine's `~/Downloads` and
  `~/Documents/BongoCat` one by one, each once from a directory and once from a `.zip`:

  | Sample | left-keys | old names | Result |
  | --- | ---: | ---: | --- |
  | `Undertaker · Standard mode` (directory / zip) | 56 | 2 | `Alt.png`→`AltLeft.png`, `AltGr.png`→`AltRight.png`, bytes identical |
  | `Classic keypad · Standard mode` (directory / zip) | 15 | 0 | No rename, 15 images byte-for-byte identical |
  | `Bongo Cat v0.16/BongoCat - Standard mode` | 50 | 1 | `Alt.png`→`AltLeft.png` |

  The case also asserts that after import the **complete file set and per-file bytes** of
  `resources/{left-,right}-keys` equal "the source set renamed by the rule", and that **a fresh
  read of the source yields a snapshot identical to before import** (the directory is not rewritten,
  archive entries are unchanged).
- **Real Mver sample regression**: `cargo run -p bongocat-model-store --example model_conversion_smoke -- --source
  /Users/ayang/Downloads/bongo_cat_mver_0.1.6_64` outputs per mode exactly what ADR-0037 recorded
  (`standard` 15 key images / 31 files / 1 081 672 bytes; `keyboard` 23 files / 1 015 987 bytes
  with `left-keys{Control, KeyR, Shift}`; `gamepad` 28 files / 1 082 753 bytes), showing the
  expansion change did not alter the real sample's output.
- Frozen snapshot: regenerating the index for the repository's bundled models with the
  `spikes/model-package` parser is **field-for-field equal** to the updated
  `preset-model3-index.json` (the untracked
  `resources/models/standard/resources/.DS_Store` in the work tree must be excluded, otherwise
  there would be one extra `package_file_count` and one unreferenced file).
- `cargo fmt --all --check`, three clippy groups (workspace
  `--all-targets --all-features --exclude bongocat-app`, `bongocat-app`'s
  `storage-test-injection` and `production`, all with `-D warnings`),
  `cargo test --locked --workspace` (all test binaries green: `bongocat-app` 126, `bongocat-ui`
  115, `bongocat-model-store` 92, `bongocat-runtime` 73+2, `bongocat-platform` 50, `bongocat-live2d`
  45, `bongocat-update` 36+10, `bongocat-render` 15, `bongocat-overlay` 28, `bongocat-packaging`
  23, `bongocat-config` 51, `bongocat-audio` 10, `bongocat-i18n` 4, `bongocat-log` 3), and
  `cargo check --locked --workspace --release` all passed with exit code 0 (only the unrelated
  `block v0.1.6` future-incompatibility warning remains).

**Not run**: Windows build and on-device key presses, the `AltGr` compatibility path for models
already installed in a real old-version data root, and any real UI clicks.
